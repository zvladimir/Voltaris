//! Invariants of the edit layer, checked on random edit sequences (groups and clones included):
//!
//! - an op that fails leaves the project as it was;
//! - the inverse of an op restores the project exactly, and the inverse of that redoes it exactly;
//! - undo and redo walk through the very same states that the edits produced;
//! - the changes each step reports rebuild the new project from the old one;
//! - the project stays consistent: sorted lists, wires between existing ports, a place on the
//!   canvas for everything that is drawn, groups that exist.
//!
//! Ids come from a counter, so a failing case replays and shrinks deterministically.

use std::collections::BTreeSet;

use proptest::prelude::*;
use voltaris_model::{
    Block, BlockKind, ChartSource, ChartUnit, ChartWidget, Document, Group, Op, PageWidget,
    PortDirection, PortRef, Pos, Project, ProjectPatch, Range, TextWidget, Touched, Uuid, Variable,
    Wire, LIMIT_KEYS,
};

/// An edit described by indices into whatever the project holds when it is applied.
#[derive(Debug, Clone)]
enum Action {
    Add {
        kind: u8,
        x: i16,
        y: i16,
        group: Option<u8>,
    },
    Remove(u8),
    Move {
        block: u8,
        dx: i16,
        dy: i16,
    },
    Rename(u8, u8),
    Param {
        block: u8,
        key: u8,
        value: f64,
    },
    Formula {
        block: u8,
        key: u8,
        formula: Option<u8>,
    },
    Limit {
        block: u8,
        key: u8,
        value: Option<i16>,
    },
    Range {
        block: u8,
        key: u8,
        range: Option<(i16, i16)>,
    },
    Variable {
        name: u8,
        value: Option<f64>,
    },
    Connect(u8, u8),
    Disconnect(u8),
    Group(Vec<u8>),
    Clone {
        group: u8,
        dy: i16,
    },
    Ungroup(u8),
    Chart {
        slot: u8,
        pos: Option<(i16, i16)>,
        remove: bool,
    },
    Text {
        slot: u8,
        pos: Option<(i16, i16)>,
        remove: bool,
    },
    Page {
        slot: u8,
        pos: Option<(i16, i16)>,
        remove: bool,
    },
    Batch(Vec<Action>),
    Undo,
    Redo,
}

const KINDS: [BlockKind; 6] = [
    BlockKind::Source,
    BlockKind::Converter,
    BlockKind::Load,
    BlockKind::Cable,
    BlockKind::Oring,
    BlockKind::HotSwap,
];
const NAMES: [&str; 3] = ["A", "Buck (Channel 1)", "Load 2"];
const FORMULAS: [&str; 5] = ["2 * 3", "vbat", "vbat * 2 + 1", "1 +", ""];
/// Valid, reserved and malformed names.
const VARIABLES: [&str; 4] = ["vbat", "imax", "Vin", "2x"];

fn number() -> impl Strategy<Value = f64> {
    prop_oneof![
        8 => (-1000i16..1000).prop_map(|v| f64::from(v) / 10.0),
        1 => Just(f64::NAN),
        1 => Just(f64::INFINITY),
    ]
}

fn place() -> impl Strategy<Value = Option<(i16, i16)>> {
    proptest::option::of((-500i16..500, -500i16..500))
}

fn edit() -> impl Strategy<Value = Action> {
    prop_oneof![
        6 => (any::<u8>(), -500i16..500, -500i16..500, proptest::option::weighted(0.4, any::<u8>()))
            .prop_map(|(kind, x, y, group)| Action::Add { kind, x, y, group }),
        2 => any::<u8>().prop_map(Action::Remove),
        3 => (any::<u8>(), -100i16..100, -100i16..100)
            .prop_map(|(block, dx, dy)| Action::Move { block, dx, dy }),
        1 => (any::<u8>(), any::<u8>()).prop_map(|(b, n)| Action::Rename(b, n)),
        2 => (any::<u8>(), any::<u8>(), number())
            .prop_map(|(block, key, value)| Action::Param { block, key, value }),
        1 => (any::<u8>(), any::<u8>(), proptest::option::of(any::<u8>()))
            .prop_map(|(block, key, formula)| Action::Formula { block, key, formula }),
        1 => (any::<u8>(), any::<u8>(), proptest::option::of(any::<i16>()))
            .prop_map(|(block, key, value)| Action::Limit { block, key, value }),
        1 => (any::<u8>(), any::<u8>(), proptest::option::of((any::<i16>(), any::<i16>())))
            .prop_map(|(block, key, range)| Action::Range { block, key, range }),
        1 => (any::<u8>(), proptest::option::of(number()))
            .prop_map(|(name, value)| Action::Variable { name, value }),
        5 => (any::<u8>(), any::<u8>()).prop_map(|(a, b)| Action::Connect(a, b)),
        1 => any::<u8>().prop_map(Action::Disconnect),
        2 => proptest::collection::vec(any::<u8>(), 1..4).prop_map(Action::Group),
        2 => (any::<u8>(), 50i16..300).prop_map(|(group, dy)| Action::Clone { group, dy }),
        1 => any::<u8>().prop_map(Action::Ungroup),
        1 => (any::<u8>(), place(), proptest::bool::weighted(0.3))
            .prop_map(|(slot, pos, remove)| Action::Chart { slot, pos, remove }),
        1 => (any::<u8>(), place(), proptest::bool::weighted(0.3))
            .prop_map(|(slot, pos, remove)| Action::Text { slot, pos, remove }),
        1 => (any::<u8>(), place(), proptest::bool::weighted(0.3))
            .prop_map(|(slot, pos, remove)| Action::Page { slot, pos, remove }),
    ]
}

fn action() -> impl Strategy<Value = Action> {
    prop_oneof![
        20 => edit(),
        3 => proptest::collection::vec(edit(), 1..4).prop_map(Action::Batch),
        3 => Just(Action::Undo),
        2 => Just(Action::Redo),
    ]
}

/// Turns actions into ops against the current project; ids come from a counter.
struct Interp {
    next: u128,
}

fn pick<T>(items: &[T], i: u8) -> Option<&T> {
    (!items.is_empty()).then(|| &items[usize::from(i) % items.len()])
}

fn pos(x: i16, y: i16) -> Pos {
    Pos {
        x: f64::from(x),
        y: f64::from(y),
    }
}

impl Interp {
    fn id(&mut self) -> Uuid {
        self.next += 1;
        Uuid::from_u128(self.next)
    }

    fn op(&mut self, p: &Project, action: &Action) -> Option<Op> {
        let block = |i: u8| pick(&p.blocks, i);
        Some(match action {
            Action::Add { kind, x, y, group } => {
                let kind = KINDS[usize::from(*kind) % KINDS.len()];
                let mut b = Block::new(kind, format!("{kind:?}"));
                b.id = self.id();
                b.group = group.and_then(|g| pick(&p.groups, g)).map(|g| g.id);
                Op::AddBlock {
                    block: b,
                    pos: pos(*x, *y),
                }
            }
            Action::Remove(i) => Op::RemoveBlock { id: block(*i)?.id },
            Action::Move { block: i, dx, dy } => {
                let id = block(*i)?.id;
                let at = p.layout.get(&id).copied().unwrap_or(pos(0, 0));
                Op::MoveBlock {
                    id,
                    pos: Pos {
                        x: at.x + f64::from(*dx),
                        y: at.y + f64::from(*dy),
                    },
                }
            }
            Action::Rename(i, n) => Op::Rename {
                id: block(*i)?.id,
                name: NAMES[usize::from(*n) % NAMES.len()].into(),
            },
            Action::Param {
                block: i,
                key,
                value,
            } => {
                let b = block(*i)?;
                Op::SetParam {
                    id: b.id,
                    key: param_key(b, *key),
                    value: *value,
                }
            }
            Action::Formula {
                block: i,
                key,
                formula,
            } => {
                let b = block(*i)?;
                Op::SetFormula {
                    id: b.id,
                    key: param_key(b, *key),
                    formula: formula.map(|f| FORMULAS[usize::from(f) % FORMULAS.len()].into()),
                }
            }
            Action::Limit {
                block: i,
                key,
                value,
            } => {
                let keys: Vec<&str> = LIMIT_KEYS.iter().copied().chain(["bogus"]).collect();
                Op::SetLimit {
                    id: block(*i)?.id,
                    key: (*pick(&keys, *key)?).into(),
                    value: value.map(f64::from),
                }
            }
            Action::Range {
                block: i,
                key,
                range,
            } => {
                let b = block(*i)?;
                Op::SetRange {
                    id: b.id,
                    key: param_key(b, *key),
                    range: range.map(|(a, c)| Range {
                        min: f64::from(a),
                        max: f64::from(c),
                    }),
                }
            }
            Action::Variable { name, value } => {
                let name = VARIABLES[usize::from(*name) % VARIABLES.len()];
                Op::SetVariable {
                    name: name.into(),
                    var: value.map(|value| Variable {
                        name: name.into(),
                        value,
                        unit: "V".into(),
                        formula: None,
                    }),
                }
            }
            Action::Connect(a, c) => {
                let with = |d| -> Vec<&Block> {
                    p.blocks
                        .iter()
                        .filter(|b| b.ports.iter().any(|x| x.direction == d))
                        .collect()
                };
                let from = *pick(&with(PortDirection::Out), *a)?;
                let to = *pick(&with(PortDirection::In), *c)?;
                Op::Connect {
                    wire: Wire {
                        id: self.id(),
                        bend: None,
                        from: PortRef {
                            block: from.id,
                            port: "out".into(),
                        },
                        to: PortRef {
                            block: to.id,
                            port: "in".into(),
                        },
                    },
                }
            }
            Action::Disconnect(i) => Op::Disconnect {
                id: pick(&p.wires, *i)?.id,
            },
            Action::Group(members) => {
                let free: Vec<&Block> = p.blocks.iter().filter(|b| b.group.is_none()).collect();
                let chosen: BTreeSet<Uuid> = members
                    .iter()
                    .filter_map(|i| pick(&free, *i))
                    .map(|b| b.id)
                    .collect();
                if chosen.is_empty() {
                    return None;
                }
                let gid = self.id();
                let mut ops = vec![Op::SetGroup {
                    id: gid,
                    group: Some(Group {
                        id: gid,
                        name: format!("Group {}", p.groups.len() + 1),
                        family: gid,
                    }),
                }];
                ops.extend(chosen.into_iter().map(|id| Op::SetBlockGroup {
                    id,
                    group: Some(gid),
                    twin: Some(id),
                }));
                Op::Batch { ops }
            }
            Action::Clone { group, dy } => self.clone_group(p, pick(&p.groups, *group)?, *dy)?,
            Action::Ungroup(g) => {
                let gid = pick(&p.groups, *g)?.id;
                let mut ops: Vec<Op> = p
                    .blocks
                    .iter()
                    .filter(|b| b.group == Some(gid))
                    .map(|b| Op::SetBlockGroup {
                        id: b.id,
                        group: None,
                        twin: None,
                    })
                    .collect();
                ops.push(Op::SetGroup {
                    id: gid,
                    group: None,
                });
                Op::Batch { ops }
            }
            Action::Chart {
                slot,
                pos: at,
                remove,
            } => {
                let id = slot_id(0xC4A7, *slot);
                Op::SetChart {
                    id,
                    chart: (!remove).then(|| ChartWidget {
                        id,
                        title: "Chart".into(),
                        source: ChartSource::Timeline,
                        unit: ChartUnit::V,
                        series: Vec::new(),
                        width: 300.0,
                        height: 200.0,
                    }),
                    pos: at.map(|(x, y)| pos(x, y)),
                }
            }
            Action::Text {
                slot,
                pos: at,
                remove,
            } => {
                let id = slot_id(0x7E47, *slot);
                Op::SetText {
                    id,
                    text: (!remove).then(|| TextWidget {
                        id,
                        text: "# Note".into(),
                        font_size: 14.0,
                        width: 260.0,
                        height: 90.0,
                    }),
                    pos: at.map(|(x, y)| pos(x, y)),
                }
            }
            Action::Page {
                slot,
                pos: at,
                remove,
            } => {
                let id = slot_id(0x9A6E, *slot);
                Op::SetPage {
                    id,
                    page: (!remove).then(|| PageWidget {
                        id,
                        title: "Page".into(),
                        width: 420.0,
                        height: 594.0,
                    }),
                    pos: at.map(|(x, y)| pos(x, y)),
                }
            }
            Action::Batch(actions) => Op::Batch {
                ops: actions.iter().filter_map(|a| self.op(p, a)).collect(),
            },
            Action::Undo | Action::Redo => return None,
        })
    }

    /// What the UI sends to clone a group: the blocks and inner wires go in before the group
    /// record exists, so that they are not mirrored into the other clones.
    fn clone_group(&mut self, p: &Project, from: &Group, dy: i16) -> Option<Op> {
        let gid = self.id();
        let name = format!("Clone {}", p.groups.len() + 1);
        let mut ids = std::collections::BTreeMap::new();
        let mut ops = Vec::new();
        for b in p.blocks.iter().filter(|b| b.group == Some(from.id)) {
            let mut copy = b.clone();
            copy.id = self.id();
            copy.group = Some(gid);
            copy.name = voltaris_model::twin_name(&b.name, &name);
            ids.insert(b.id, copy.id);
            let at = p.layout.get(&b.id).copied().unwrap_or(pos(0, 0));
            ops.push(Op::AddBlock {
                block: copy,
                pos: Pos {
                    x: at.x,
                    y: at.y + f64::from(dy),
                },
            });
        }
        if ids.is_empty() {
            return None;
        }
        for w in p
            .wires
            .iter()
            .filter(|w| ids.contains_key(&w.from.block) && ids.contains_key(&w.to.block))
        {
            ops.push(Op::Connect {
                wire: Wire {
                    id: self.id(),
                    bend: None,
                    from: PortRef {
                        block: ids[&w.from.block],
                        port: w.from.port.clone(),
                    },
                    to: PortRef {
                        block: ids[&w.to.block],
                        port: w.to.port.clone(),
                    },
                },
            });
        }
        ops.push(Op::SetGroup {
            id: gid,
            group: Some(Group {
                id: gid,
                name,
                family: from.family,
            }),
        });
        Some(Op::Batch { ops })
    }
}

/// A parameter of the block, or now and then one it does not have.
fn param_key(b: &Block, i: u8) -> String {
    let keys: Vec<&str> = b
        .params
        .keys()
        .map(String::as_str)
        .chain(["bogus"])
        .collect();
    keys[usize::from(i) % keys.len()].into()
}

/// A few fixed ids per widget kind, so that widgets get replaced and removed, not only added.
fn slot_id(tag: u128, slot: u8) -> Uuid {
    Uuid::from_u128((tag << 64) | u128::from(slot % 3))
}

fn strictly_sorted<T, K: Ord>(items: &[T], key: impl Fn(&T) -> K) -> bool {
    items.windows(2).all(|w| key(&w[0]) < key(&w[1]))
}

/// Problems with the structure of the project; empty when it is consistent.
fn inconsistencies(p: &Project) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |ok: bool, what: String| {
        if !ok {
            out.push(what);
        }
    };
    check(
        strictly_sorted(&p.blocks, |b| b.id),
        "blocks sorted by id".into(),
    );
    check(
        strictly_sorted(&p.wires, |w| w.id),
        "wires sorted by id".into(),
    );
    check(
        strictly_sorted(&p.variables, |v| v.name.clone()),
        "variables sorted by name".into(),
    );
    check(strictly_sorted(&p.charts, |c| c.id), "charts sorted".into());
    check(strictly_sorted(&p.texts, |t| t.id), "texts sorted".into());
    check(strictly_sorted(&p.pages, |t| t.id), "pages sorted".into());
    check(strictly_sorted(&p.groups, |g| g.id), "groups sorted".into());

    let direction = |r: &PortRef| {
        p.blocks
            .iter()
            .find(|b| b.id == r.block)
            .and_then(|b| b.port(&r.port))
            .map(|port| port.direction)
    };
    let mut ends = BTreeSet::new();
    for w in &p.wires {
        check(
            direction(&w.from) == Some(PortDirection::Out)
                && direction(&w.to) == Some(PortDirection::In),
            format!("wire {} joins an OUT port to an IN port", w.id),
        );
        check(
            w.from.block != w.to.block,
            format!("wire {} is no self loop", w.id),
        );
        check(
            ends.insert((w.from.clone(), w.to.clone())),
            format!("wire {} is not a duplicate", w.id),
        );
    }

    let drawn: BTreeSet<Uuid> = p
        .blocks
        .iter()
        .map(|b| b.id)
        .chain(p.charts.iter().map(|c| c.id))
        .chain(p.tables.iter().map(|t| t.id))
        .chain(p.texts.iter().map(|t| t.id))
        .chain(p.pages.iter().map(|g| g.id))
        .collect();
    for b in &p.blocks {
        check(
            p.layout.contains_key(&b.id),
            format!("block {} has a place", b.id),
        );
    }
    for id in p.layout.keys() {
        check(
            drawn.contains(id),
            format!("layout entry {id} belongs to something drawn"),
        );
    }

    let mut twins = BTreeSet::new();
    for b in &p.blocks {
        if let Some(g) = b.group {
            check(
                p.groups.iter().any(|o| o.id == g),
                format!("group {g} of block {} exists", b.id),
            );
            if let Some(t) = b.twin {
                check(
                    twins.insert((g, t)),
                    format!("twin {t} is unique in group {g}"),
                );
            }
        }
    }
    out
}

/// The changes an edit reports, sent as JSON and applied to the project before it, give the
/// project after it.
fn check_patch(before: &Project, after: &Project, touched: &Touched) -> Result<(), TestCaseError> {
    let patch = after.patch(touched);
    let json = serde_json::to_string(&patch).expect("the patch serializes");
    let patch: ProjectPatch = serde_json::from_str(&json).expect("the patch deserializes");
    let mut rebuilt = before.clone();
    patch.apply_to(&mut rebuilt);
    prop_assert_eq!(
        &rebuilt,
        after,
        "the patch {:?} rebuilds the project",
        patch
    );
    Ok(())
}

/// Applies `actions` and checks the invariants after every step.
fn run(actions: &[Action]) -> Result<(), TestCaseError> {
    let mut doc = Document::default();
    let mut interp = Interp { next: 0 };
    // States before each step that can be undone, and after each step that can be redone.
    let mut past: Vec<Project> = Vec::new();
    let mut future: Vec<Project> = Vec::new();

    for action in actions {
        let before = doc.project().clone();
        match action {
            Action::Undo => match past.pop() {
                Some(expected) => {
                    let touched = doc.undo().map_err(|e| TestCaseError::fail(e.to_string()))?;
                    prop_assert_eq!(doc.project(), &expected, "undo restores the earlier state");
                    check_patch(&before, doc.project(), &touched)?;
                    future.push(before);
                }
                None => prop_assert!(doc.undo().is_err(), "nothing to undo"),
            },
            Action::Redo => match future.pop() {
                Some(expected) => {
                    let touched = doc.redo().map_err(|e| TestCaseError::fail(e.to_string()))?;
                    prop_assert_eq!(doc.project(), &expected, "redo replays the same state");
                    check_patch(&before, doc.project(), &touched)?;
                    past.push(before);
                }
                None => prop_assert!(doc.redo().is_err(), "nothing to redo"),
            },
            _ => {
                let Some(op) = interp.op(&before, action) else {
                    continue;
                };
                let mut p = before.clone();
                match p.apply_synced(op.clone()) {
                    Err(e) => {
                        prop_assert_eq!(&p, &before, "failed op ({}) changes nothing", e);
                        prop_assert!(doc.apply(op).is_err());
                        prop_assert_eq!(doc.project(), &before);
                    }
                    Ok(inverse) => {
                        let problems = inconsistencies(&p);
                        prop_assert!(problems.is_empty(), "after {:?}: {:?}", op, problems);
                        // Undo and redo apply the recorded ops without mirroring.
                        let mut undone = p.clone();
                        let redo = undone.apply(inverse).expect("the inverse applies");
                        prop_assert_eq!(&undone, &before, "inverse of {:?} restores", op);
                        let mut redone = undone;
                        redone.apply(redo).expect("the redo op applies");
                        prop_assert_eq!(&redone, &p, "redo of {:?} replays it", op);

                        let touched = doc
                            .apply(op)
                            .expect("the document accepts what the project did");
                        prop_assert_eq!(doc.project(), &p);
                        check_patch(&before, &p, &touched)?;
                        past.push(before);
                        future.clear();
                    }
                }
            }
        }
    }

    // Unwinding the whole history ends at the empty project.
    while doc.can_undo() {
        doc.undo().map_err(|e| TestCaseError::fail(e.to_string()))?;
    }
    prop_assert_eq!(doc.project(), &Project::default());
    Ok(())
}

/// 512 cases by default; `PROPTEST_CASES=50000 cargo test --release` for a longer hunt.
fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|n| n.parse().ok())
        .unwrap_or(512)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    #[test]
    fn edits_undo_and_redo_keep_the_project_consistent(
        actions in proptest::collection::vec(action(), 1..60)
    ) {
        run(&actions)?;
    }
}
