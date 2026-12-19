//! Where the two engines disagree on the same project.

use voltaris_engine::OpResult;
use voltaris_model::Project;

use crate::EngineDifference;

/// At most this many differences are reported.
const MAX_DIFFERENCES: usize = 100;

/// Whether two numbers from the two engines are the same result. Below 20 mV a net is dead
/// (behind an off diode) and only leak currents set it.
fn same_number(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) if a.abs() < 0.02 && b.abs() < 0.02 => true,
        (Some(a), Some(b)) => (a - b).abs() <= 1e-6 + 1e-4 * a.abs().max(b.abs()),
        (None, None) => true,
        _ => false,
    }
}

/// The number of blocks both results have, and the quantities they disagree on, the largest
/// relative disagreement first.
pub(crate) fn differences(
    project: &Project,
    ngspice: &OpResult,
    voltaris: &OpResult,
) -> (u32, Vec<EngineDifference>) {
    let mut found = Vec::new();
    let mut blocks = 0;
    for b in &project.blocks {
        let (Some(x), Some(y)) = (ngspice.blocks.get(&b.id), voltaris.blocks.get(&b.id)) else {
            continue;
        };
        blocks += 1;
        for (quantity, p, q) in [
            ("v_in", x.v_in, y.v_in),
            ("v_out", x.v_out, y.v_out),
            ("i_in", x.i_in, y.i_in),
            ("i_out", x.i_out, y.i_out),
        ] {
            if !same_number(p, q) {
                found.push(EngineDifference {
                    block: b.id,
                    name: b.name.clone(),
                    quantity: quantity.into(),
                    ngspice: p,
                    voltaris: q,
                });
            }
        }
    }
    let size = |d: &EngineDifference| match (d.ngspice, d.voltaris) {
        (Some(a), Some(b)) => (a - b).abs() / a.abs().max(b.abs()).max(1e-12),
        _ => f64::INFINITY,
    };
    found.sort_by(|a, b| size(b).total_cmp(&size(a)));
    found.truncate(MAX_DIFFERENCES);
    (blocks, found)
}

#[cfg(test)]
mod tests {
    use voltaris_engine::BlockResult;
    use voltaris_model::{Block, BlockKind, Op, Pos};

    use super::*;

    fn result_of(project: &Project, v_in: f64, i_in: Option<f64>) -> OpResult {
        let mut r = OpResult::default();
        for b in &project.blocks {
            r.blocks.insert(
                b.id,
                BlockResult {
                    v_in: Some(v_in),
                    i_in,
                    ..BlockResult::default()
                },
            );
        }
        r
    }

    #[test]
    fn dead_nets_and_small_rounding_are_the_same_result() {
        assert!(same_number(Some(0.01), Some(-0.015)));
        assert!(same_number(Some(12.0), Some(12.0005)));
        assert!(!same_number(Some(12.0), Some(12.1)));
        assert!(same_number(None, None));
        assert!(!same_number(Some(1.0), None));
    }

    #[test]
    fn the_largest_disagreement_comes_first() {
        let mut project = Project::default();
        let mut add = |name: &str| {
            project
                .apply(Op::AddBlock {
                    block: Block::new(BlockKind::Load, name.to_owned()),
                    pos: Pos { x: 0.0, y: 0.0 },
                })
                .unwrap();
        };
        add("A");
        add("B");
        let ng = result_of(&project, 12.0, Some(1.0));
        let mut own = result_of(&project, 12.0, Some(1.0));
        // One block disagrees a little on v_in, the other a lot on i_in.
        let (first, second) = (project.blocks[0].id, project.blocks[1].id);
        own.blocks.get_mut(&first).unwrap().v_in = Some(12.5);
        own.blocks.get_mut(&second).unwrap().i_in = Some(2.0);
        let (blocks, found) = differences(&project, &ng, &own);
        assert_eq!(blocks, 2);
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].block, found[0].quantity.as_str()),
            (second, "i_in")
        );
        assert_eq!(
            (found[1].block, found[1].quantity.as_str()),
            (first, "v_in")
        );
    }
}
