//! Edits the core builds for the frontend, and which edits leave the calculation alone.

use voltaris_model::{
    Block, BlockKind, Component, Op, PortDirection, PortRef, Pos, Project, Uuid, Wire,
};

/// Distance between blocks the automatic placement keeps, in canvas units.
const GRID_STEP: f64 = 260.0;

/// Where a new block goes when nobody gave a place: right of its source block, or right of
/// everything, and below blocks already there. A given `x` or `y` is kept.
pub fn free_place(p: &Project, from: Option<Uuid>, x: Option<f64>, y: Option<f64>) -> Pos {
    let origin = from.and_then(|id| p.layout.get(&id)).copied();
    let right = p.layout.values().map(|q| q.x).fold(f64::MIN, f64::max);
    let mut pos = Pos {
        x: x.unwrap_or_else(|| {
            origin.map_or(
                if right.is_finite() && right > f64::MIN {
                    right + GRID_STEP
                } else {
                    0.0
                },
                |o| o.x + GRID_STEP,
            )
        }),
        y: y.unwrap_or_else(|| origin.map_or(0.0, |o| o.y)),
    };
    while p
        .layout
        .values()
        .any(|q| (q.x - pos.x).abs() < GRID_STEP / 2.0 && (q.y - pos.y).abs() < GRID_STEP / 2.0)
    {
        pos.y += GRID_STEP / 2.0;
    }
    pos
}

/// The name of a new block: `"{base} {n}"` with the first `n` (counting from one more than the
/// blocks of the same origin) that no block has yet. Names are what formulas refer to, so a name
/// that is already taken (after a delete or a rename) must not be handed out again.
fn free_name(project: &Project, base: &str, same: usize) -> String {
    (same + 1..)
        .map(|n| format!("{base} {n}"))
        .find(|name| !project.blocks.iter().any(|b| &b.name == name))
        .expect("an unbounded range has a free name")
}

/// What a new block is made from.
pub enum NewBlockSource<'a> {
    /// A bare block of a kind with its default ports and parameters.
    Kind(BlockKind),
    Component(&'a Component),
}

/// A block to add: where it comes from, an optional name, its place and an optional block to
/// wire it to.
pub struct NewBlock<'a> {
    pub source: NewBlockSource<'a>,
    /// Checked like a rename: not empty, not used by another block.
    pub name: Option<&'a str>,
    pub pos: Pos,
    pub connect_from: Option<Uuid>,
}

/// The one op that adds a block, and what the caller wants to know about it.
pub struct NewBlockOps {
    pub op: Op,
    /// The block that was asked for. Next to a block of a group the model adds a twin to every
    /// clone too; this is the one in the group of `connect_from`.
    pub id: Uuid,
    /// Whether a wire from `connect_from` is part of the op: it needs an OUT port there and an
    /// IN port on the new block.
    pub wired: bool,
}

/// The ops that add a block (and name and wire it): one batch, so undo removes all of it.
pub fn new_block_ops(project: &Project, new: &NewBlock<'_>) -> NewBlockOps {
    let mut block = match &new.source {
        NewBlockSource::Kind(kind) => {
            let same = project.blocks.iter().filter(|b| b.kind == *kind).count();
            Block::new(*kind, free_name(project, &format!("{kind:?}"), same))
        }
        NewBlockSource::Component(component) => {
            let reference = component.reference();
            let same = project
                .blocks
                .iter()
                .filter(|b| b.component.as_ref() == Some(&reference))
                .count();
            // The block's name stays English: it is project data (shown on the schematic and used
            // in formulas), so it must not change with the language of the interface.
            component.instantiate(free_name(project, component.display_name("en"), same))
        }
    };
    // Added next to a block of a group, the new block joins that group (and its clones).
    block.group = new
        .connect_from
        .and_then(|from| project.block(from).ok())
        .and_then(|from| from.group)
        .filter(|g| project.groups.iter().any(|o| o.id == *g));
    let id = block.id;
    let wire = new.connect_from.and_then(|from| {
        let out = project
            .block(from)
            .ok()?
            .ports
            .iter()
            .find(|p| p.direction == PortDirection::Out)?;
        let input = block
            .ports
            .iter()
            .find(|p| p.direction == PortDirection::In)?;
        Some(Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: from,
                port: out.name.clone(),
            },
            to: PortRef {
                block: id,
                port: input.name.clone(),
            },
        })
    });
    let wired = wire.is_some();
    let mut ops = vec![Op::AddBlock {
        block,
        pos: new.pos,
    }];
    if let Some(name) = new.name {
        ops.push(Op::Rename {
            id,
            name: name.to_owned(),
        });
    }
    ops.extend(wire.map(|wire| Op::Connect { wire }));
    NewBlockOps {
        op: Op::Batch { ops },
        id,
        wired,
    }
}

/// A rename that also points the formulas that refer to the block (`Old.param`) at the new name, as
/// one step: without it the formulas of other blocks break silently.
pub fn rename_with_references(project: &Project, op: Op) -> Op {
    let Op::Rename { id, name } = &op else {
        return op;
    };
    let Ok(block) = project.block(*id) else {
        return op;
    };
    let (old, new) = (block.name.clone(), name.trim().to_owned());
    let mut ops = Vec::new();
    for b in &project.blocks {
        for (key, text) in b.formulas.iter().chain(&b.limit_formulas) {
            let Ok(parsed) = voltaris_model::parse_formula(text) else {
                continue;
            };
            if let Some(changed) = voltaris_model::rename_refs(&parsed, &old, &new) {
                ops.push(if b.limit_formulas.contains_key(key) {
                    Op::SetLimitFormula {
                        id: b.id,
                        key: key.clone(),
                        formula: Some(changed.to_string()),
                    }
                } else {
                    Op::SetFormula {
                        id: b.id,
                        key: key.clone(),
                        formula: Some(changed.to_string()),
                    }
                });
            }
        }
    }
    if ops.is_empty() {
        return op;
    }
    ops.push(op);
    Op::Batch { ops }
}

#[cfg(test)]
mod tests {
    /// The ops that add a block made from `component` at `pos`. With `connect_from`, the new block
    /// is also wired to that block (its first OUT port to the new block's first IN port), if both
    /// exist and the wire is allowed; one batch, so undo removes both.
    pub fn add_component_ops(
        project: &Project,
        component: &Component,
        pos: Pos,
        connect_from: Option<Uuid>,
    ) -> Op {
        new_block_ops(
            project,
            &NewBlock {
                source: NewBlockSource::Component(component),
                name: None,
                pos,
                connect_from,
            },
        )
        .op
    }

    use voltaris_model::Document;

    use super::*;

    fn component(id: &str) -> Component {
        voltaris_library::builtin()
            .iter()
            .find(|c| c.id == id)
            .unwrap()
            .clone()
    }

    #[test]
    fn a_component_added_next_to_a_group_member_joins_the_group_and_its_clones() {
        use voltaris_model::Group;
        let mut doc = Document::default();
        let at = Pos { x: 0.0, y: 0.0 };
        let mut ops = Vec::new();
        let mut ids = Vec::new();
        for (kind, name) in [(BlockKind::Converter, "Buck"), (BlockKind::Load, "Load")] {
            let b = Block::new(kind, name);
            ids.push(b.id);
            ops.push(Op::AddBlock { block: b, pos: at });
        }
        let g1 = Uuid::new_v4();
        let g2 = Uuid::new_v4();
        // Channel 1 is the group; channel 2 is made of blocks that are added first.
        let b2 = Block::new(BlockKind::Converter, "Buck (Channel 2)");
        let l2 = Block::new(BlockKind::Load, "Load (Channel 2)");
        for (b, twin, g) in [(b2, ids[0], g2), (l2, ids[1], g2)] {
            let mut b = b;
            b.group = Some(g);
            b.twin = Some(twin);
            ops.push(Op::AddBlock { block: b, pos: at });
        }
        let group = |id, name: &str| Op::SetGroup {
            id,
            group: Some(Group {
                id,
                name: name.into(),
                family: g1,
            }),
        };
        ops.push(group(g1, "Channel 1"));
        ops.push(group(g2, "Channel 2"));
        for (id, twin) in [(ids[0], ids[0]), (ids[1], ids[1])] {
            ops.push(Op::SetBlockGroup {
                id,
                group: Some(g1),
                twin: Some(twin),
            });
        }
        doc.apply(Op::Batch { ops }).unwrap();

        let op = add_component_ops(
            doc.project(),
            &component("converter.ldo"),
            Pos { x: 300.0, y: 0.0 },
            Some(ids[0]),
        );
        doc.apply(op).unwrap();
        let p = doc.project();
        let ldos: Vec<&Block> = p
            .blocks
            .iter()
            .filter(|b| b.name.starts_with("LDO"))
            .collect();
        assert_eq!(ldos.len(), 2, "one LDO per channel");
        assert!(ldos.iter().any(|b| b.group == Some(g1)));
        assert!(ldos
            .iter()
            .any(|b| b.group == Some(g2) && b.name.ends_with("(Channel 2)")));
        assert_eq!(
            p.wires.len(),
            2,
            "each LDO is wired to the buck of its own channel"
        );
        doc.undo().unwrap();
        assert_eq!(doc.project().blocks.len(), 4);
    }

    #[test]
    fn adding_a_component_can_wire_it_to_a_block_in_one_undo_step() {
        let mut doc = Document::default();
        let pos = Pos { x: 0.0, y: 0.0 };
        let add = |doc: &mut Document, id: &str, from: Option<Uuid>| {
            // Blocks are kept sorted by id, so the new one is the id that was not there before.
            let before: Vec<Uuid> = doc.project().blocks.iter().map(|b| b.id).collect();
            let op = add_component_ops(doc.project(), &component(id), pos, from);
            doc.apply(op).unwrap();
            doc.project()
                .blocks
                .iter()
                .map(|b| b.id)
                .find(|id| !before.contains(id))
                .unwrap()
        };
        let bat = add(&mut doc, "source.ideal", None);
        assert!(doc.project().wires.is_empty());
        let buck = add(&mut doc, "converter.buck-generic", Some(bat));
        assert_eq!(doc.project().wires.len(), 1);
        let w = &doc.project().wires[0];
        assert_eq!((w.from.block, w.to.block), (bat, buck));
        // A source has no input: nothing to wire, but the block is still added.
        let before = doc.project().blocks.len();
        add(&mut doc, "source.ideal", Some(buck));
        assert_eq!(
            (doc.project().blocks.len(), doc.project().wires.len()),
            (before + 1, 1)
        );
        // A load has no output: the anchor would be unusable, so no wire either.
        let load = add(&mut doc, "load.constant-power", Some(buck));
        let _ = add(&mut doc, "load.constant-power", Some(load));
        assert_eq!(doc.project().wires.len(), 2);
        // Block and wire go away with a single undo.
        doc.undo().unwrap();
        doc.undo().unwrap();
        assert_eq!(doc.project().wires.len(), 1);
        doc.undo().unwrap();
        doc.undo().unwrap();
        assert_eq!(
            doc.project().wires.len(),
            0,
            "the wire to buck is undone with the buck"
        );
    }

    #[test]
    fn one_op_adds_names_and_wires_a_block_and_says_which_block_it_is() {
        let mut doc = Document::default();
        let pos = Pos { x: 0.0, y: 0.0 };
        let src = NewBlock {
            source: NewBlockSource::Component(&component("source.ideal")),
            name: Some("Battery"),
            pos,
            connect_from: None,
        };
        let first = new_block_ops(doc.project(), &src);
        doc.apply(first.op).unwrap();
        let load = NewBlock {
            source: NewBlockSource::Kind(BlockKind::Load),
            name: Some("Motor"),
            pos: Pos { x: 260.0, y: 0.0 },
            connect_from: Some(first.id),
        };
        let second = new_block_ops(doc.project(), &load);
        assert!(second.wired);
        doc.apply(second.op).unwrap();
        let p = doc.project();
        assert_eq!(p.block(second.id).unwrap().name, "Motor");
        assert_eq!(p.wires.len(), 1);
        // A name that is taken fails the whole batch: nothing is added.
        let again = new_block_ops(doc.project(), &load);
        assert!(doc.apply(again.op).is_err());
        assert_eq!(doc.project().blocks.len(), 2);
        // One undo removes block, name and wire.
        doc.undo().unwrap();
        assert_eq!(
            (doc.project().blocks.len(), doc.project().wires.len()),
            (1, 0)
        );
    }

    #[test]
    fn free_place_goes_right_of_the_source_and_avoids_taken_spots() {
        let mut p = Project::default();
        let a = Block::new(BlockKind::Source, "A");
        let id = a.id;
        p.layout.insert(id, Pos { x: 0.0, y: 0.0 });
        p.blocks.push(a);
        let at = free_place(&p, Some(id), None, None);
        assert_eq!((at.x, at.y), (GRID_STEP, 0.0));
        p.layout.insert(Uuid::new_v4(), at);
        let next = free_place(&p, Some(id), None, None);
        assert_eq!((next.x, next.y), (GRID_STEP, GRID_STEP / 2.0));
        assert_eq!(free_place(&Project::default(), None, None, None).x, 0.0);
        // A given place is kept, moved down only while it is taken.
        let keep = free_place(&p, None, Some(900.0), Some(40.0));
        assert_eq!((keep.x, keep.y), (900.0, 40.0));
        p.layout.insert(Uuid::new_v4(), keep);
        let moved = free_place(&p, None, Some(900.0), Some(40.0));
        assert_eq!((moved.x, moved.y), (900.0, 40.0 + GRID_STEP / 2.0));
    }

    #[test]
    fn a_new_block_never_takes_a_name_that_is_in_use() {
        let mut project = Project::default();
        for name in ["Load 1", "Load 3"] {
            project.blocks.push(Block::new(BlockKind::Load, name));
        }
        // Two loads exist, so the count says "Load 3": it is taken, "Load 4" is free.
        let new = new_block_ops(
            &project,
            &NewBlock {
                source: NewBlockSource::Kind(BlockKind::Load),
                name: None,
                pos: Pos { x: 0.0, y: 0.0 },
                connect_from: None,
            },
        );
        let Op::Batch { ops } = new.op else {
            panic!("one batch")
        };
        let Op::AddBlock { block, .. } = &ops[0] else {
            panic!("adds a block")
        };
        assert_eq!(block.name, "Load 4");
    }
}
