//! Groups of blocks and their clones.
//!
//! A [`Group`] is a part of the schematic that can be cloned. The clones of a group form a
//! *family*; blocks in different clones that correspond to each other share a `twin` id. An edit
//! of the structure of one clone (add, remove or move a block, add or remove a wire inside the
//! group) is mirrored to the others by [`Project::apply_synced`], as one undo step. Everything
//! else is separate per clone: names, the wires that leave the group, and the calculation, which
//! sees plain blocks and wires as before.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Block, ModelError, Op, PortRef, Pos, Project, Uuid, Wire};

/// Longest name of a group, in bytes.
pub const MAX_GROUP_NAME: usize = 100;

/// A named set of blocks; groups of one `family` are clones of each other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Group {
    pub id: Uuid,
    pub name: String,
    pub family: Uuid,
}

/// Name of the twin of a block called `base` in the clone called `group`:
/// `Buck` → `Buck (Channel 2)`, and `Buck (Channel 1)` → `Buck (Channel 2)`.
pub fn twin_name(base: &str, group: &str) -> String {
    let stem = match base.rfind(" (") {
        Some(i) if base.ends_with(')') => &base[..i],
        _ => base,
    };
    format!("{stem} ({group})")
}

/// Id of the block or wire that mirrors `id` in the clone `group`. The same inputs always give the
/// same id, so redoing an edit recreates exactly what undo removed.
fn derived(id: Uuid, group: Uuid) -> Uuid {
    let mut hi: u64 = 0xcbf2_9ce4_8422_2325;
    let mut lo: u64 = 0x8422_2325_cbf2_9ce4;
    for byte in id.as_bytes().iter().chain(group.as_bytes()) {
        hi = (hi ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        lo = (lo ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3 | 1);
    }
    Uuid::from_u128((u128::from(hi) << 64) | u128::from(lo))
}

/// Blocks whose whole group is moved or removed in one step. That is a move or removal of the
/// clone itself, not an edit of the shared structure, so it is not mirrored.
#[derive(Default, Clone)]
struct Whole {
    moved: BTreeSet<Uuid>,
    removed: BTreeSet<Uuid>,
}

impl Project {
    fn group_record(&self, id: Option<Uuid>) -> Option<&crate::Group> {
        let id = id?;
        self.groups.iter().find(|g| g.id == id)
    }

    fn clones_of(&self, group: &Group) -> Vec<&Group> {
        self.groups
            .iter()
            .filter(|o| o.family == group.family && o.id != group.id)
            .collect()
    }

    fn twin_in(&self, twin: Uuid, group: Uuid) -> Option<&Block> {
        self.blocks
            .iter()
            .find(|b| b.group == Some(group) && b.twin == Some(twin))
    }

    fn position(&self, id: Uuid) -> Pos {
        self.layout
            .get(&id)
            .copied()
            .unwrap_or(Pos { x: 0.0, y: 0.0 })
    }

    /// Where the blocks of clone `to` are relative to the blocks of clone `from`.
    fn clone_offset(&self, from: Uuid, to: Uuid) -> Pos {
        for b in self.blocks.iter().filter(|b| b.group == Some(from)) {
            let Some(twin) = b.twin else { continue };
            if let Some(other) = self.twin_in(twin, to) {
                let (a, c) = (self.position(b.id), self.position(other.id));
                return Pos {
                    x: c.x - a.x,
                    y: c.y - a.y,
                };
            }
        }
        Pos { x: 0.0, y: 0.0 }
    }

    /// Blocks of the groups all of whose blocks are in `ids`.
    fn covered(&self, ids: &BTreeSet<Uuid>) -> BTreeSet<Uuid> {
        if ids.is_empty() {
            return BTreeSet::new();
        }
        let mut members: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
        for b in &self.blocks {
            if let Some(g) = b.group {
                members.entry(g).or_default().push(b.id);
            }
        }
        members
            .into_values()
            .filter(|m| m.iter().all(|id| ids.contains(id)))
            .flatten()
            .collect()
    }

    fn whole_of(&self, ops: &[Op], parent: &Whole) -> Whole {
        let mut moved = BTreeSet::new();
        let mut removed = BTreeSet::new();
        for op in ops {
            match op {
                Op::MoveBlock { id, .. } => {
                    moved.insert(*id);
                }
                Op::RemoveBlock { id } => {
                    removed.insert(*id);
                }
                _ => {}
            }
        }
        let mut whole = parent.clone();
        whole.moved.extend(self.covered(&moved));
        whole.removed.extend(self.covered(&removed));
        whole
    }

    /// The ops that repeat `op` in the other clones of the group it touches.
    fn mirror_ops(&self, op: &Op, whole: &Whole) -> Vec<Op> {
        let mut out = Vec::new();
        match op {
            Op::AddBlock { block, pos } => {
                let (Some(g), Some(_)) = (self.group_record(block.group), block.twin) else {
                    return out;
                };
                for c in self.clones_of(g) {
                    let off = self.clone_offset(g.id, c.id);
                    let mut twin = block.clone();
                    twin.id = derived(block.id, c.id);
                    twin.group = Some(c.id);
                    twin.name = twin_name(&block.name, &c.name);
                    out.push(Op::AddBlock {
                        block: twin,
                        pos: Pos {
                            x: pos.x + off.x,
                            y: pos.y + off.y,
                        },
                    });
                }
            }
            Op::RemoveBlock { id } if !whole.removed.contains(id) => {
                let Ok(block) = self.block(*id) else {
                    return out;
                };
                let (Some(g), Some(twin)) = (self.group_record(block.group), block.twin) else {
                    return out;
                };
                for c in self.clones_of(g) {
                    if let Some(t) = self.twin_in(twin, c.id) {
                        out.push(Op::RemoveBlock { id: t.id });
                    }
                }
            }
            Op::MoveBlock { id, pos } if !whole.moved.contains(id) => {
                let Ok(block) = self.block(*id) else {
                    return out;
                };
                let (Some(g), Some(twin)) = (self.group_record(block.group), block.twin) else {
                    return out;
                };
                let before = self.position(*id);
                for c in self.clones_of(g) {
                    if let Some(t) = self.twin_in(twin, c.id) {
                        let at = self.position(t.id);
                        out.push(Op::MoveBlock {
                            id: t.id,
                            pos: Pos {
                                x: at.x + pos.x - before.x,
                                y: at.y + pos.y - before.y,
                            },
                        });
                    }
                }
            }
            Op::Connect { wire } => {
                for (c, from, to) in self.wire_twins(&wire.from, &wire.to) {
                    out.push(Op::Connect {
                        wire: Wire {
                            id: derived(wire.id, c),
                            bend: None,
                            from,
                            to,
                        },
                    });
                }
            }
            Op::Disconnect { id } => {
                let Some(w) = self.wires.iter().find(|w| w.id == *id) else {
                    return out;
                };
                for (_, from, to) in self.wire_twins(&w.from, &w.to) {
                    if let Some(t) = self.wires.iter().find(|x| x.from == from && x.to == to) {
                        out.push(Op::Disconnect { id: t.id });
                    }
                }
            }
            _ => {}
        }
        out
    }

    /// For a wire inside one group: its ends in every other clone (clone id, from, to).
    fn wire_twins(&self, from: &PortRef, to: &PortRef) -> Vec<(Uuid, PortRef, PortRef)> {
        let (Ok(a), Ok(b)) = (self.block(from.block), self.block(to.block)) else {
            return Vec::new();
        };
        let (Some(g), true) = (self.group_record(a.group), a.group == b.group) else {
            return Vec::new();
        };
        let (Some(ta), Some(tb)) = (a.twin, b.twin) else {
            return Vec::new();
        };
        self.clones_of(g)
            .into_iter()
            .filter_map(|c| {
                let (x, y) = (self.twin_in(ta, c.id)?, self.twin_in(tb, c.id)?);
                Some((
                    c.id,
                    PortRef {
                        block: x.id,
                        port: from.port.clone(),
                    },
                    PortRef {
                        block: y.id,
                        port: to.port.clone(),
                    },
                ))
            })
            .collect()
    }

    /// Like [`Project::apply`], but an edit of the structure of a group is repeated in its clones
    /// (a block added, removed or moved, a wire between two blocks of the group added or removed).
    /// Returns one op that reverts everything; on error the project is unchanged.
    pub fn apply_synced(&mut self, op: Op) -> Result<Op, ModelError> {
        let whole = self.whole_of(std::slice::from_ref(&op), &Whole::default());
        let inverse = self.apply_in(op, &whole)?;
        // Inside a batch a block may name a group that comes later (a clone is built that way);
        // once the whole edit is done, every group a block names must exist.
        if let Some(missing) = self.missing_group() {
            self.revert(vec![inverse]);
            return Err(ModelError::UnknownGroup(missing));
        }
        Ok(inverse)
    }

    /// A group that some block belongs to but that does not exist.
    fn missing_group(&self) -> Option<Uuid> {
        let groups: BTreeSet<Uuid> = self.groups.iter().map(|g| g.id).collect();
        self.blocks
            .iter()
            .filter_map(|b| b.group)
            .find(|g| !groups.contains(g))
    }

    fn apply_in(&mut self, op: Op, whole: &Whole) -> Result<Op, ModelError> {
        if let Op::Batch { ops } = op {
            let whole = self.whole_of(&ops, whole);
            return Ok(Op::Batch {
                ops: self.apply_all(ops, |p, o| p.apply_in(o, &whole))?,
            });
        }
        let mut op = op;
        if let Op::AddBlock { block, .. } = &mut op {
            if block.group.is_some() && block.twin.is_none() {
                block.twin = Some(block.id);
            }
        }
        let extras = self.mirror_ops(&op, whole);
        // A block that leaves its group may leave the group empty: that needs the bookkeeping below.
        let leaving = matches!(&op, Op::RemoveBlock { id }
            if self.block(*id).is_ok_and(|b| b.group.is_some()));
        if extras.is_empty() && !leaving {
            return self.apply(op);
        }
        // Groups that may be left without blocks once the removals are done.
        let touched: BTreeSet<Uuid> = std::iter::once(&op)
            .chain(&extras)
            .filter_map(|o| match o {
                Op::RemoveBlock { id } => self.block(*id).ok().and_then(|b| b.group),
                _ => None,
            })
            .collect();
        self.run_mirrored(op, extras, touched)
    }

    /// Applies `op`, its mirrors and the removal of groups left empty; on error reverts them all.
    fn run_mirrored(
        &mut self,
        op: Op,
        extras: Vec<Op>,
        touched: BTreeSet<Uuid>,
    ) -> Result<Op, ModelError> {
        let mut undo = vec![self.apply(op)?];
        for extra in extras {
            match self.apply(extra) {
                Ok(inverse) => undo.push(inverse),
                // The clone already has this wire: nothing to repeat there.
                Err(ModelError::DuplicateWire) => {}
                Err(e) => {
                    self.revert(undo);
                    return Err(e);
                }
            }
        }
        for id in touched {
            if self.groups.iter().any(|g| g.id == id)
                && !self.blocks.iter().any(|b| b.group == Some(id))
            {
                match self.apply(Op::SetGroup { id, group: None }) {
                    Ok(inverse) => undo.push(inverse),
                    Err(e) => {
                        self.revert(undo);
                        return Err(e);
                    }
                }
            }
        }
        if undo.len() == 1 {
            return Ok(undo.remove(0));
        }
        undo.reverse();
        Ok(Op::Batch { ops: undo })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockKind, Document};

    fn pos(x: f64, y: f64) -> Pos {
        Pos { x, y }
    }

    fn wire(from: &Block, to: &Block) -> Wire {
        Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: from.id,
                port: "out".into(),
            },
            to: PortRef {
                block: to.id,
                port: "in".into(),
            },
        }
    }

    fn named<'a>(doc: &'a Document, name: &str) -> &'a Block {
        doc.project()
            .blocks
            .iter()
            .find(|b| b.name == name)
            .unwrap_or_else(|| panic!("no block {name}"))
    }

    /// `Source` outside, and a group "Channel 1" of `Buck` -> `Load`, wired from the source.
    fn channel() -> (Document, Uuid) {
        let mut doc = Document::default();
        let src = Block::new(BlockKind::Source, "Source");
        let buck = Block::new(BlockKind::Converter, "Buck");
        let load = Block::new(BlockKind::Load, "Load");
        for (b, p) in [
            (&src, pos(0.0, 0.0)),
            (&buck, pos(200.0, 0.0)),
            (&load, pos(400.0, 0.0)),
        ] {
            doc.apply(Op::AddBlock {
                block: b.clone(),
                pos: p,
            })
            .unwrap();
        }
        let gid = Uuid::new_v4();
        doc.apply(Op::Batch {
            ops: vec![
                Op::SetGroup {
                    id: gid,
                    group: Some(Group {
                        id: gid,
                        name: "Channel 1".into(),
                        family: gid,
                    }),
                },
                Op::SetBlockGroup {
                    id: buck.id,
                    group: Some(gid),
                    twin: Some(buck.id),
                },
                Op::SetBlockGroup {
                    id: load.id,
                    group: Some(gid),
                    twin: Some(load.id),
                },
                Op::Connect {
                    wire: wire(&buck, &load),
                },
                Op::Connect {
                    wire: wire(&src, &buck),
                },
            ],
        })
        .unwrap();
        (doc, gid)
    }

    /// What the UI sends to clone a group: the blocks go in before the group record exists, so
    /// that they are not mirrored into the other clones.
    fn clone_group(doc: &mut Document, from: Uuid, name: &str, shift: Pos) -> Uuid {
        let p = doc.project().clone();
        let family = p.groups.iter().find(|g| g.id == from).unwrap().family;
        let gid = Uuid::new_v4();
        let mut ids = std::collections::BTreeMap::new();
        let mut ops = Vec::new();
        for b in p.blocks.iter().filter(|b| b.group == Some(from)) {
            let mut copy = b.clone();
            copy.id = Uuid::new_v4();
            copy.group = Some(gid);
            copy.name = twin_name(&b.name, name);
            ids.insert(b.id, copy.id);
            let at = p.layout[&b.id];
            ops.push(Op::AddBlock {
                block: copy,
                pos: pos(at.x + shift.x, at.y + shift.y),
            });
        }
        for w in p
            .wires
            .iter()
            .filter(|w| ids.contains_key(&w.from.block) && ids.contains_key(&w.to.block))
        {
            ops.push(Op::Connect {
                wire: Wire {
                    id: Uuid::new_v4(),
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
                name: name.into(),
                family,
            }),
        });
        doc.apply(Op::Batch { ops }).unwrap();
        gid
    }

    #[test]
    fn cloning_does_not_mirror_into_other_clones() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        clone_group(&mut doc, g1, "Channel 3", pos(0.0, 300.0));
        let p = doc.project();
        assert_eq!(p.blocks.len(), 3 + 4);
        assert_eq!(p.wires.len(), 2 + 2);
        assert_eq!(p.groups.len(), 3);
        assert!(p.blocks.iter().any(|b| b.name == "Buck (Channel 3)"));
        // One undo step removes a whole clone.
        doc.undo().unwrap();
        assert_eq!(doc.project().blocks.len(), 5);
        assert_eq!(doc.project().groups.len(), 2);
    }

    #[test]
    fn a_new_block_and_its_wire_appear_in_every_clone() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        let (buck, load) = (named(&doc, "Buck").clone(), named(&doc, "Load").clone());
        let mut fuse = Block::new(BlockKind::Cable, "Fuse");
        fuse.group = Some(g1);
        doc.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: fuse.clone(),
                    pos: pos(300.0, 40.0),
                },
                Op::Connect {
                    wire: wire(&buck, &fuse),
                },
                Op::Connect {
                    wire: wire(&fuse, &load),
                },
            ],
        })
        .unwrap();
        let twin = named(&doc, "Fuse (Channel 2)");
        assert_eq!(twin.group.map(|g| g != g1), Some(true));
        assert_eq!(twin.twin, Some(fuse.id));
        assert_eq!(doc.project().layout[&twin.id], pos(300.0, 190.0));
        assert_eq!(doc.project().wires.len(), 3 + 4);
        let (b2, l2) = (
            named(&doc, "Buck (Channel 2)"),
            named(&doc, "Load (Channel 2)"),
        );
        assert!(doc
            .project()
            .wires
            .iter()
            .any(|w| w.from.block == b2.id && w.to.block == twin.id));
        assert!(doc
            .project()
            .wires
            .iter()
            .any(|w| w.from.block == twin.id && w.to.block == l2.id));

        // One undo step takes the block and its wires out of both clones; redo brings back the same ids.
        let ids: Vec<Uuid> = doc.project().blocks.iter().map(|b| b.id).collect();
        doc.undo().unwrap();
        assert_eq!(doc.project().blocks.len(), 3 + 2);
        doc.redo().unwrap();
        let mut again: Vec<Uuid> = doc.project().blocks.iter().map(|b| b.id).collect();
        again.sort();
        let mut want = ids;
        want.sort();
        assert_eq!(again, want);
    }

    #[test]
    fn wires_leaving_the_group_are_not_mirrored() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        let src = named(&doc, "Source").clone();
        let buck2 = named(&doc, "Buck (Channel 2)").clone();
        let before = doc.project().wires.len();
        doc.apply(Op::Connect {
            wire: wire(&src, &buck2),
        })
        .unwrap();
        assert_eq!(doc.project().wires.len(), before + 1);
        // The original channel keeps its own input wire only.
        let buck = named(&doc, "Buck");
        assert_eq!(
            doc.project()
                .wires
                .iter()
                .filter(|w| w.to.block == buck.id)
                .count(),
            1
        );
    }

    #[test]
    fn moving_a_block_moves_its_twins_but_moving_a_whole_clone_does_not() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        let buck = named(&doc, "Buck").clone();
        let buck2 = named(&doc, "Buck (Channel 2)").clone();
        doc.apply(Op::MoveBlock {
            id: buck.id,
            pos: pos(230.0, 10.0),
        })
        .unwrap();
        assert_eq!(doc.project().layout[&buck2.id], pos(230.0, 160.0));
        doc.undo().unwrap();
        assert_eq!(doc.project().layout[&buck2.id], pos(200.0, 150.0));

        // Every block of channel 2 moves together: that is moving the channel.
        let load2 = named(&doc, "Load (Channel 2)").clone();
        doc.apply(Op::Batch {
            ops: vec![
                Op::MoveBlock {
                    id: buck2.id,
                    pos: pos(200.0, 500.0),
                },
                Op::MoveBlock {
                    id: load2.id,
                    pos: pos(400.0, 500.0),
                },
            ],
        })
        .unwrap();
        assert_eq!(doc.project().layout[&buck.id], pos(200.0, 0.0));
        assert_eq!(doc.project().layout[&buck2.id], pos(200.0, 500.0));
    }

    #[test]
    fn removing_a_block_removes_its_twins_and_removing_a_whole_clone_only_that_clone() {
        let (mut doc, g1) = channel();
        let g2 = clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        clone_group(&mut doc, g1, "Channel 3", pos(0.0, 300.0));
        let buck = named(&doc, "Buck").clone();
        doc.apply(Op::RemoveBlock { id: buck.id }).unwrap();
        assert!(doc
            .project()
            .blocks
            .iter()
            .all(|b| !b.name.starts_with("Buck")));
        doc.undo().unwrap();
        assert_eq!(
            doc.project()
                .blocks
                .iter()
                .filter(|b| b.name.starts_with("Buck"))
                .count(),
            3
        );
        assert_eq!(doc.project().wires.len(), 4);

        let ids: Vec<Uuid> = doc
            .project()
            .blocks
            .iter()
            .filter(|b| b.group == Some(g2))
            .map(|b| b.id)
            .collect();
        doc.apply(Op::Batch {
            ops: ids.iter().map(|id| Op::RemoveBlock { id: *id }).collect(),
        })
        .unwrap();
        assert_eq!(doc.project().groups.len(), 2, "the emptied group goes away");
        assert!(doc
            .project()
            .blocks
            .iter()
            .any(|b| b.name == "Buck (Channel 3)"));
        assert!(doc
            .project()
            .blocks
            .iter()
            .all(|b| b.name != "Buck (Channel 2)"));
        doc.undo().unwrap();
        assert_eq!(doc.project().groups.len(), 3);
        assert!(doc
            .project()
            .blocks
            .iter()
            .any(|b| b.name == "Buck (Channel 2)"));
    }

    #[test]
    fn a_failing_mirror_leaves_the_project_unchanged() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        let before = doc.project().clone();
        let mut bad = Block::new(BlockKind::Cable, "Fuse");
        bad.group = Some(g1);
        // The same id twice: the second add fails after the first one was mirrored.
        let r = doc.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: bad.clone(),
                    pos: pos(0.0, 0.0),
                },
                Op::AddBlock {
                    block: bad,
                    pos: pos(0.0, 0.0),
                },
            ],
        });
        assert!(r.is_err());
        assert_eq!(*doc.project(), before);
    }

    #[test]
    fn group_names_are_checked_and_properties_are_not_mirrored_yet() {
        let (mut doc, g1) = channel();
        clone_group(&mut doc, g1, "Channel 2", pos(0.0, 150.0));
        let nameless = Group {
            id: g1,
            name: "  ".into(),
            family: g1,
        };
        assert_eq!(
            doc.apply(Op::SetGroup {
                id: g1,
                group: Some(nameless)
            }),
            Err(ModelError::BadGroup)
        );
        let load = named(&doc, "Load").clone();
        doc.apply(Op::SetParam {
            id: load.id,
            key: "power".into(),
            value: 9.0,
        })
        .unwrap();
        assert_eq!(named(&doc, "Load (Channel 2)").params["power"], 1.0);
    }
}
