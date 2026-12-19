//! Synthetic projects for benchmarks: power trees of a chosen size that look like real ones.
//!
//! One bus source feeds channels of six blocks each (input cable, converter, output cable, three
//! loads). The first half of the channels are clones in families of eight, the rest are plain.
//! Formulas, ranges, scenarios, load profiles and widgets are there too, so that every part of
//! the per-edit work (formulas, scenarios, hash, serialization) has something to chew on.
//!
//! Ids come from a counter: the same size always gives the same project.

use std::collections::BTreeMap;

use voltaris_model::{
    Block, BlockKind, ChartSource, ChartUnit, ChartWidget, Group, LoadProfile, Op, Pick, PortRef,
    Pos, ProfileQuantity, ProfileShape, Project, Range, Scenario, ScenarioPick, TableColumn,
    TableWidget, TextWidget, Uuid, Variable, Wire,
};

/// Blocks per channel.
pub const CHANNEL: usize = 6;
/// Clones per family.
pub const FAMILY: usize = 8;

/// A synthetic project and the ids the benchmarks edit.
pub struct Synthetic {
    pub project: Project,
    /// Converter of a plain channel (not in a group).
    pub plain_block: Uuid,
    /// Converter of the first channel, which has clones: its edits are mirrored.
    pub cloned_block: Uuid,
    /// Group of the first channel.
    pub cloned_group: Uuid,
    /// Load of a plain channel, for parameter edits.
    pub param_block: Uuid,
    /// The first blocks, as a marquee selection would pick them.
    pub selection: Vec<Uuid>,
}

struct Builder {
    next: u128,
    ops: Vec<Op>,
}

impl Builder {
    fn id(&mut self) -> Uuid {
        self.next += 1;
        Uuid::from_u128(self.next)
    }

    fn block(&mut self, kind: BlockKind, name: String, pos: Pos) -> Block {
        let mut b = Block::new(kind, name);
        b.id = self.id();
        self.ops.push(Op::AddBlock {
            block: b.clone(),
            pos,
        });
        b
    }

    fn wire(&mut self, from: Uuid, to: Uuid) {
        let id = self.id();
        self.ops.push(Op::Connect {
            wire: Wire {
                id,
                bend: None,
                from: PortRef {
                    block: from,
                    port: "out".into(),
                },
                to: PortRef {
                    block: to,
                    port: "in".into(),
                },
            },
        });
    }
}

/// A project with about `blocks` blocks (rounded to whole channels, at least one).
pub fn synthetic(blocks: usize) -> Synthetic {
    let mut b = Builder {
        next: 0,
        ops: Vec::new(),
    };
    let channels = (blocks.saturating_sub(1) / CHANNEL).max(1);
    let cloned = channels / 2;

    for (name, value, unit) in [("vbat", 24.0, "V"), ("pload", 1.5, "W"), ("eff", 0.92, "")] {
        b.ops.push(Op::SetVariable {
            name: name.into(),
            var: Some(Variable {
                name: name.into(),
                value,
                unit: unit.into(),
                formula: None,
            }),
        });
    }
    let profiles: Vec<Uuid> = (0..2).map(|_| b.id()).collect();
    for (i, id) in profiles.iter().enumerate() {
        b.ops.push(Op::SetProfile {
            id: *id,
            profile: Some(LoadProfile {
                id: *id,
                name: format!("Profile {}", i + 1),
                quantity: ProfileQuantity::Power,
                shape: ProfileShape::Periodic {
                    period: 2.0 + i as f64,
                    duty: 0.3,
                    low: 0.2,
                    high: 2.0,
                    delay: 0.0,
                },
            }),
        });
    }

    let bus = b.block(BlockKind::Source, "Bus".into(), Pos { x: 0.0, y: 0.0 });
    b.ops.push(Op::SetFormula {
        id: bus.id,
        key: "voltage".into(),
        formula: Some("vbat".into()),
    });
    b.ops.push(Op::SetRange {
        id: bus.id,
        key: "voltage".into(),
        range: Some(Range {
            min: 20.0,
            max: 28.0,
        }),
    });

    // Group per channel in the cloned half; the twin of a block is its counterpart in the first
    // channel of the family.
    let mut groups: Vec<Option<Uuid>> = Vec::with_capacity(channels);
    let mut family_twins: BTreeMap<usize, Vec<Uuid>> = BTreeMap::new();
    let mut converters = Vec::with_capacity(channels);
    let mut loads = Vec::with_capacity(channels);
    let mut first_blocks = Vec::new();
    let mut ranged_loads = Vec::new();
    for c in 0..channels {
        let y = c as f64 * 120.0;
        let at = |i: usize| Pos {
            x: 200.0 + i as f64 * 160.0,
            y,
        };
        let group = (c < cloned).then(|| b.id());
        if let Some(g) = group {
            let family_head = c - c % FAMILY;
            let family = if c == family_head {
                g
            } else {
                groups[family_head].expect("the head of a family has a group")
            };
            b.ops.push(Op::SetGroup {
                id: g,
                group: Some(Group {
                    id: g,
                    name: format!("Channel {}", c + 1),
                    family,
                }),
            });
        }
        groups.push(group);

        let cin = b.block(BlockKind::Cable, format!("Ch{c} cable in"), at(0));
        let mut conv = Block::new(BlockKind::Converter, format!("Ch{c} buck"));
        conv.id = b.id();
        conv.formulas.insert("efficiency".into(), "eff".into());
        conv.limits.insert("i_out_max".into(), 2.0);
        b.ops.push(Op::AddBlock {
            block: conv.clone(),
            pos: at(1),
        });
        let cout = b.block(BlockKind::Cable, format!("Ch{c} cable out"), at(2));
        let ls: Vec<Block> = (0..3)
            .map(|i| b.block(BlockKind::Load, format!("Ch{c} load {i}"), at(3 + i)))
            .collect();
        b.ops.push(Op::SetFormula {
            id: ls[0].id,
            key: "power".into(),
            formula: Some("pload * 1".into()),
        });
        b.ops.push(Op::SetRange {
            id: ls[1].id,
            key: "power".into(),
            range: Some(Range { min: 0.5, max: 2.0 }),
        });
        ranged_loads.push(ls[1].id);
        if c % 4 == 0 {
            b.ops.push(Op::SetBlockProfile {
                id: ls[2].id,
                profile: Some(profiles[c / 4 % 2]),
            });
        }

        b.wire(bus.id, cin.id);
        b.wire(cin.id, conv.id);
        b.wire(conv.id, cout.id);
        for l in &ls {
            b.wire(cout.id, l.id);
        }

        let members: Vec<Uuid> = [cin.id, conv.id, cout.id]
            .into_iter()
            .chain(ls.iter().map(|l| l.id))
            .collect();
        if let Some(g) = group {
            let head = c - c % FAMILY;
            let twins = family_twins.entry(head).or_insert_with(|| members.clone());
            for (id, twin) in members.iter().zip(twins.clone()) {
                b.ops.push(Op::SetBlockGroup {
                    id: *id,
                    group: Some(g),
                    twin: Some(twin),
                });
            }
        }
        if first_blocks.len() < 50 {
            first_blocks.extend(members.iter().copied());
        }
        converters.push(conv.id);
        loads.push(ls[0].id);
    }

    let corner = |b: &mut Builder, name: &str, picks: Vec<ScenarioPick>| {
        let id = b.id();
        b.ops.push(Op::SetScenario {
            id,
            scenario: Some(Scenario {
                id,
                name: name.into(),
                picks,
                profiles: Vec::new(),
                switches: Vec::new(),
            }),
        });
    };
    let bus_pick = |pick| ScenarioPick {
        block: bus.id,
        key: "voltage".into(),
        pick,
    };
    corner(&mut b, "Low bus", vec![bus_pick(Pick::Min)]);
    corner(&mut b, "High bus", vec![bus_pick(Pick::Max)]);
    let high_load = std::iter::once(bus_pick(Pick::Min))
        .chain(ranged_loads.iter().map(|id| ScenarioPick {
            block: *id,
            key: "power".into(),
            pick: Pick::Max,
        }))
        .collect();
    corner(&mut b, "High load", high_load);

    let chart = b.id();
    b.ops.push(Op::SetChart {
        id: chart,
        chart: Some(ChartWidget {
            id: chart,
            title: "Bus".into(),
            source: ChartSource::Timeline,
            unit: ChartUnit::W,
            series: Vec::new(),
            width: 400.0,
            height: 240.0,
        }),
        pos: Some(Pos { x: -500.0, y: 0.0 }),
    });
    let table = b.id();
    b.ops.push(Op::SetTable {
        id: table,
        table: Some(TableWidget {
            id: table,
            title: "Converters".into(),
            blocks: converters.iter().take(20).copied().collect(),
            system: true,
            columns: vec![TableColumn::VOut, TableColumn::IOut, TableColumn::Eta],
            width: 500.0,
            height: 300.0,
        }),
        pos: Some(Pos {
            x: -500.0,
            y: 300.0,
        }),
    });
    let text = b.id();
    b.ops.push(Op::SetText {
        id: text,
        text: Some(TextWidget {
            id: text,
            text: "# Synthetic\nBus at {vbat} V".into(),
            font_size: 14.0,
            width: 260.0,
            height: 90.0,
        }),
        pos: Some(Pos {
            x: -500.0,
            y: -200.0,
        }),
    });

    let mut project = Project {
        name: format!("Synthetic {blocks}"),
        ..Project::default()
    };
    project
        .apply(Op::Batch { ops: b.ops })
        .expect("the synthetic project is valid");

    let plain = cloned.min(channels - 1);
    first_blocks.truncate(50);
    Synthetic {
        plain_block: converters[plain],
        cloned_block: converters[0],
        cloned_group: groups[0].unwrap_or_default(),
        param_block: loads[plain],
        selection: first_blocks,
        project,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_structure() {
        let s = synthetic(500);
        let p = &s.project;
        assert_eq!(p.blocks.len(), 1 + 83 * CHANNEL);
        assert_eq!(p.groups.len(), 41);
        assert_eq!(p.scenarios.len(), 3);
        assert!(voltaris_model::resolve(p).is_ok());
        assert!(voltaris_engine::netlist_text(p).is_ok());
        assert!(p.suggested_horizon().is_some());
        // An edit of a cloned block is mirrored into the seven other clones of its family.
        let mut q = p.clone();
        let before = q.layout[&s.cloned_block];
        q.apply_synced(Op::MoveBlock {
            id: s.cloned_block,
            pos: Pos {
                x: before.x + 10.0,
                y: before.y,
            },
        })
        .unwrap();
        let moved = q
            .blocks
            .iter()
            .filter(|b| q.layout[&b.id] != p.layout[&b.id])
            .count();
        assert_eq!(moved, FAMILY);
    }

    #[test]
    fn the_same_size_gives_the_same_project() {
        assert_eq!(synthetic(100).project, synthetic(100).project);
    }
}
