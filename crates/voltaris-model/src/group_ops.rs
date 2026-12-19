//! Groups and clones as ops. One home for the recipes: the document mirrors the edits of a
//! group's structure into its clones, so these only build the ops; applying them is up to the
//! caller. The MCP tools and the interface both get their ops from here.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::{
    twin_name, Block, Group, ModelError, Op, PortRef, Pos, Project, Uuid, Wire, MAX_GROUP_NAME,
};

/// Space between a clone and the lowest block of its family, in canvas units.
pub const CLONE_GAP: f64 = 170.0;

/// A clone of a group, ready to apply.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CloneOps {
    pub op: Op,
    /// The name of the new group.
    pub name: String,
    /// The new blocks, in the order of their originals; the interface selects them.
    pub blocks: Vec<Block>,
}

fn members(project: &Project, group: Uuid) -> Vec<&Block> {
    project
        .blocks
        .iter()
        .filter(|b| b.group == Some(group))
        .collect()
}

fn group_of(project: &Project, id: Uuid) -> Result<&Group, ModelError> {
    project
        .groups
        .iter()
        .find(|g| g.id == id)
        .ok_or(ModelError::UnknownGroup(id))
}

/// "Group 1", "Group 2", … the first one that is free.
pub fn next_group_name(project: &Project) -> String {
    let taken: BTreeSet<&str> = project.groups.iter().map(|g| g.name.as_str()).collect();
    (1..)
        .map(|n| format!("Group {n}"))
        .find(|n| !taken.contains(n.as_str()))
        .expect("an endless range")
}

/// "Channel 1" -> "Channel 2" (the next free number); a name without a number gets one.
pub fn next_clone_name(project: &Project, name: &str) -> String {
    let taken: BTreeSet<&str> = project.groups.iter().map(|g| g.name.as_str()).collect();
    let digits = name.chars().rev().take_while(char::is_ascii_digit).count();
    let (stem, first) = if digits > 0 {
        let split = name.len() - digits;
        let n: u64 = name[split..].parse().unwrap_or(0);
        (name[..split].to_owned(), n + 1)
    } else {
        (format!("{name} "), 2)
    };
    (first..)
        .map(|n| format!("{stem}{n}"))
        .find(|n| !taken.contains(n.as_str()))
        .expect("an endless range")
}

/// Puts `blocks` into a new group called `name` (an empty name takes the next free "Group N").
/// Returns the op and the id of the group. A block that is in a group already is an error.
pub fn group_blocks(
    project: &Project,
    blocks: &[Uuid],
    name: &str,
) -> Result<(Op, Uuid), ModelError> {
    if blocks.is_empty() {
        return Err(ModelError::BadGroup);
    }
    for id in blocks {
        if project.block(*id)?.group.is_some() {
            return Err(ModelError::BlockInGroup(*id));
        }
    }
    let name = match name.trim() {
        "" => next_group_name(project),
        clean => clean.to_owned(),
    };
    let id = Uuid::new_v4();
    let mut ops = vec![Op::SetGroup {
        id,
        group: Some(Group {
            id,
            name,
            family: id,
        }),
    }];
    ops.extend(blocks.iter().map(|b| Op::SetBlockGroup {
        id: *b,
        group: Some(id),
        twin: Some(*b),
    }));
    Ok((Op::Batch { ops }, id))
}

/// A clone of the group below the lowest block of its family. The blocks go in before the group
/// record exists, so they are not mirrored into the other clones.
pub fn clone_group(project: &Project, group: Uuid) -> Result<CloneOps, ModelError> {
    let source = group_of(project, group)?;
    let own = members(project, source.id);
    if own.is_empty() {
        return Err(ModelError::EmptyGroup(source.id));
    }
    let name = next_clone_name(project, &source.name);
    let id = Uuid::new_v4();
    let y = |b: &Block| project.layout.get(&b.id).map_or(0.0, |p| p.y);
    let lowest = project
        .groups
        .iter()
        .filter(|g| g.family == source.family)
        .flat_map(|g| members(project, g.id))
        .map(y)
        .fold(f64::MIN, f64::max);
    let top = own.iter().map(|b| y(b)).fold(f64::MAX, f64::min);
    let shift = lowest - top + CLONE_GAP;
    let mut new_ids: HashMap<Uuid, Uuid> = HashMap::new();
    let mut ops = Vec::new();
    let mut blocks = Vec::new();
    for b in &own {
        let mut block = (*b).clone();
        block.id = Uuid::new_v4();
        block.group = Some(id);
        block.twin = Some(b.twin.unwrap_or(b.id));
        block.name = twin_name(&b.name, &name);
        new_ids.insert(b.id, block.id);
        let at = project
            .layout
            .get(&b.id)
            .copied()
            .unwrap_or(Pos { x: 0.0, y: 0.0 });
        blocks.push(block.clone());
        ops.push(Op::AddBlock {
            block,
            pos: Pos {
                x: at.x,
                y: at.y + shift,
            },
        });
    }
    for w in &project.wires {
        let (Some(from), Some(to)) = (new_ids.get(&w.from.block), new_ids.get(&w.to.block)) else {
            continue;
        };
        ops.push(Op::Connect {
            wire: Wire {
                id: Uuid::new_v4(),
                from: PortRef {
                    block: *from,
                    port: w.from.port.clone(),
                },
                to: PortRef {
                    block: *to,
                    port: w.to.port.clone(),
                },
                bend: None,
            },
        });
    }
    ops.push(Op::SetGroup {
        id,
        group: Some(Group {
            id,
            name: name.clone(),
            family: source.family,
        }),
    });
    Ok(CloneOps {
        op: Op::Batch { ops },
        name,
        blocks,
    })
}

/// Takes the group apart; its blocks stay, the other clones keep their link.
pub fn ungroup(project: &Project, group: Uuid) -> Result<Op, ModelError> {
    let group = group_of(project, group)?;
    let mut ops: Vec<Op> = members(project, group.id)
        .into_iter()
        .map(|b| Op::SetBlockGroup {
            id: b.id,
            group: None,
            twin: None,
        })
        .collect();
    ops.push(Op::SetGroup {
        id: group.id,
        group: None,
    });
    Ok(Op::Batch { ops })
}

/// Renames a group. `None` when the name is the same, so there is nothing to do.
pub fn rename_group(project: &Project, group: Uuid, name: &str) -> Result<Option<Op>, ModelError> {
    let group = group_of(project, group)?;
    let clean = name.trim();
    if clean.is_empty() || clean.chars().count() > MAX_GROUP_NAME {
        return Err(ModelError::BadGroup);
    }
    if clean == group.name {
        return Ok(None);
    }
    Ok(Some(Op::SetGroup {
        id: group.id,
        group: Some(Group {
            name: clean.to_owned(),
            ..group.clone()
        }),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BlockKind, Document};

    fn two_blocks() -> (Document, Uuid, Uuid) {
        let mut doc = Document::new(Project::default());
        let a = Block::new(BlockKind::Source, "A");
        let b = Block::new(BlockKind::Load, "B");
        let (ia, ib) = (a.id, b.id);
        doc.apply(Op::AddBlock {
            block: a,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        doc.apply(Op::AddBlock {
            block: b,
            pos: Pos { x: 200.0, y: 0.0 },
        })
        .unwrap();
        (doc, ia, ib)
    }

    #[test]
    fn a_group_takes_the_next_free_name_and_refuses_grouped_blocks() {
        let (mut doc, a, b) = two_blocks();
        let (op, id) = group_blocks(doc.project(), &[a, b], "").unwrap();
        doc.apply(op).unwrap();
        let g = doc.project().groups.iter().find(|g| g.id == id).unwrap();
        assert_eq!(g.name, "Group 1");
        assert_eq!(
            group_blocks(doc.project(), &[a], "x").unwrap_err(),
            ModelError::BlockInGroup(a)
        );
        assert_eq!(
            group_blocks(doc.project(), &[], "x").unwrap_err(),
            ModelError::BadGroup
        );
    }

    #[test]
    fn a_clone_copies_blocks_below_and_numbers_the_name() {
        let (mut doc, a, b) = two_blocks();
        let (op, id) = group_blocks(doc.project(), &[a, b], "Channel 1").unwrap();
        doc.apply(op).unwrap();
        let clone = clone_group(doc.project(), id).unwrap();
        assert_eq!(clone.name, "Channel 2");
        assert_eq!(clone.blocks.len(), 2);
        doc.apply(clone.op).unwrap();
        let p = doc.project();
        assert_eq!(p.groups.len(), 2);
        let twin = clone
            .blocks
            .iter()
            .find(|b| b.name == "A (Channel 2)")
            .unwrap();
        assert!((p.layout[&twin.id].y - CLONE_GAP).abs() < 1e-9);
    }

    #[test]
    fn ungroup_and_rename_check_the_group() {
        let (mut doc, a, _) = two_blocks();
        let (op, id) = group_blocks(doc.project(), &[a], "G").unwrap();
        doc.apply(op).unwrap();
        assert_eq!(rename_group(doc.project(), id, "G").unwrap(), None);
        assert_eq!(
            rename_group(doc.project(), id, "  ").unwrap_err(),
            ModelError::BadGroup
        );
        let op = rename_group(doc.project(), id, "H").unwrap().unwrap();
        doc.apply(op).unwrap();
        doc.apply(ungroup(doc.project(), id).unwrap()).unwrap();
        assert!(doc.project().groups.is_empty());
        assert!(doc.project().block(a).unwrap().group.is_none());
        let missing = Uuid::new_v4();
        assert_eq!(
            ungroup(doc.project(), missing).unwrap_err(),
            ModelError::UnknownGroup(missing)
        );
    }
}
