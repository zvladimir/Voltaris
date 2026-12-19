//! Splitting a wire at a junction. A junction is a point where wires meet: a block whose two
//! ports are one net. Attaching a wire to another wire splits that wire at a junction and
//! connects the new wire to it. Like the group recipes, this only builds the op.

use serde::{Deserialize, Serialize};

use crate::{Block, BlockKind, ModelError, Op, PortRef, Pos, Project, Uuid, Wire};

/// Which end of a connection was dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "lowercase")]
pub enum DragSide {
    /// An output port was dragged: it feeds the junction.
    Source,
    /// An input port was dragged: the junction feeds it.
    Target,
}

/// The end of a dragged connection: a port of a block and whether it is an output or an input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DraggedPort {
    pub block: Uuid,
    pub port: String,
    pub side: DragSide,
}

/// The op that puts a junction block at `top_left` on `wire` (the wire becomes two) and, when a
/// port was dragged onto the wire, connects that port to the junction. A dragged port that
/// already is an end of the wire needs no new wire. Nothing is applied.
pub fn split_wire(
    project: &Project,
    wire: Uuid,
    top_left: Pos,
    dragged: Option<&DraggedPort>,
) -> Result<Op, ModelError> {
    let wire = project
        .wires
        .iter()
        .find(|w| w.id == wire)
        .ok_or(ModelError::UnknownWire(wire))?;
    let junction = Block::new(BlockKind::Junction, "");
    let port = |name: &str| PortRef {
        block: junction.id,
        port: name.to_owned(),
    };
    let (jin, jout) = (port("in"), port("out"));
    let join = |from: PortRef, to: PortRef| Op::Connect {
        wire: Wire {
            id: Uuid::new_v4(),
            bend: None,
            from,
            to,
        },
    };
    let mut ops = vec![
        Op::Disconnect { id: wire.id },
        join(wire.from.clone(), jin.clone()),
        join(jout.clone(), wire.to.clone()),
    ];
    if let Some(d) = dragged {
        let end = PortRef {
            block: d.block,
            port: d.port.clone(),
        };
        match d.side {
            DragSide::Source if end != wire.from => ops.push(join(end, jin)),
            DragSide::Target if end != wire.to => ops.push(join(jout, end)),
            _ => {}
        }
    }
    // The junction goes in before the wires that name it.
    ops.insert(
        1,
        Op::AddBlock {
            block: junction,
            pos: top_left,
        },
    );
    Ok(Op::Batch { ops })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (Project, Uuid, PortRef, PortRef) {
        let mut p = Project::default();
        let a = Block::new(BlockKind::Source, "A");
        let b = Block::new(BlockKind::Load, "B");
        let from = PortRef {
            block: a.id,
            port: "out".into(),
        };
        let to = PortRef {
            block: b.id,
            port: "in".into(),
        };
        let wire = Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: from.clone(),
            to: to.clone(),
        };
        let id = wire.id;
        p.blocks.extend([a, b]);
        p.wires.push(wire);
        (p, id, from, to)
    }

    fn ops(op: Op) -> Vec<Op> {
        let Op::Batch { ops } = op else {
            panic!("one batch")
        };
        ops
    }

    #[test]
    fn a_wire_is_split_in_two_at_a_junction() {
        let (p, id, from, to) = project();
        let list = ops(split_wire(&p, id, Pos { x: 0.0, y: 0.0 }, None).unwrap());
        assert_eq!(list.len(), 4);
        assert!(matches!(list[0], Op::Disconnect { .. }));
        let Op::AddBlock { block, .. } = &list[1] else {
            panic!("junction first")
        };
        assert_eq!(block.kind, BlockKind::Junction);
        let (Op::Connect { wire: first }, Op::Connect { wire: second }) = (&list[2], &list[3])
        else {
            panic!("two wires")
        };
        assert_eq!(first.from, from);
        assert_eq!(first.to.block, block.id);
        assert_eq!(second.from.block, block.id);
        assert_eq!(second.to, to);
    }

    #[test]
    fn a_dragged_port_is_joined_unless_it_already_is_an_end_of_the_wire() {
        let (p, id, from, to) = project();
        let c = Uuid::new_v4();
        let drag = |block, port: &str, side| DraggedPort {
            block,
            port: port.into(),
            side,
        };
        let at = Pos { x: 0.0, y: 0.0 };

        let list = ops(split_wire(&p, id, at, Some(&drag(c, "out", DragSide::Source))).unwrap());
        assert_eq!(list.len(), 5);
        let Op::Connect { wire } = &list[4] else {
            panic!()
        };
        assert_eq!((wire.from.block, wire.to.port.as_str()), (c, "in"));

        let list = ops(split_wire(&p, id, at, Some(&drag(c, "in", DragSide::Target))).unwrap());
        let Op::Connect { wire } = &list[4] else {
            panic!()
        };
        assert_eq!((wire.from.port.as_str(), wire.to.block), ("out", c));

        let own = drag(from.block, "out", DragSide::Source);
        assert_eq!(ops(split_wire(&p, id, at, Some(&own)).unwrap()).len(), 4);
        let own = drag(to.block, "in", DragSide::Target);
        assert_eq!(ops(split_wire(&p, id, at, Some(&own)).unwrap()).len(), 4);
    }

    #[test]
    fn an_unknown_wire_is_an_error_and_the_result_applies() {
        let mut doc = crate::Document::default();
        let a = Block::new(BlockKind::Source, "A");
        let b = Block::new(BlockKind::Load, "B");
        let from = PortRef {
            block: a.id,
            port: "out".into(),
        };
        let to = PortRef {
            block: b.id,
            port: "in".into(),
        };
        let wire = Wire {
            id: Uuid::new_v4(),
            bend: None,
            from,
            to,
        };
        let id = wire.id;
        let at = Pos { x: 0.0, y: 0.0 };
        for op in [
            Op::AddBlock { block: a, pos: at },
            Op::AddBlock {
                block: b,
                pos: Pos { x: 300.0, y: 0.0 },
            },
            Op::Connect { wire },
        ] {
            doc.apply(op).unwrap();
        }
        assert!(split_wire(doc.project(), Uuid::new_v4(), at, None).is_err());
        let op = split_wire(doc.project(), id, Pos { x: 150.0, y: 0.0 }, None).unwrap();
        doc.apply(op).expect("the split is a valid edit");
        assert_eq!(doc.project().wires.len(), 2);
        assert_eq!(doc.project().blocks.len(), 3);
        doc.undo().unwrap();
        assert_eq!(
            doc.project().wires.len(),
            1,
            "one undo step puts the wire back"
        );
    }
}
