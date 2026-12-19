//! Rule: single points of failure. A block is one if removing it cuts power from a load that is
//! powered now. Parallel paths (several sources, OR-ing) are what avoids it.
//!
//! Removing block `b` cuts load `l` exactly when every path from a source to `l` goes through
//! `b`, that is when `b` dominates `l` in the wire graph rooted at a virtual node that feeds every
//! source. One dominator tree answers that for all blocks at once, instead of one walk of the
//! graph per block.

use std::collections::HashMap;

use voltaris_model::{BlockKind, Project, Uuid};

use crate::{Finding, FindingCode, FindingSeverity};

/// For every block, the number of loads that lose power without it (powered loads only).
fn loads_lost(project: &Project) -> Vec<usize> {
    let n = project.blocks.len();
    let root = n;
    let index: HashMap<Uuid, usize> = project
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| (b.id, i))
        .collect();
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
    let mut pred: Vec<Vec<usize>> = vec![Vec::new(); n + 1];
    let mut edge = |from: usize, to: usize| {
        succ[from].push(to);
        pred[to].push(from);
    };
    for (i, b) in project.blocks.iter().enumerate() {
        if b.gives_energy() && b.is_enabled() {
            edge(root, i);
        }
    }
    for w in &project.wires {
        if let (Some(&from), Some(&to)) = (index.get(&w.from.block), index.get(&w.to.block)) {
            // A switched-off block carries no power, so it is not on any path.
            if project.blocks[from].is_enabled() && project.blocks[to].is_enabled() {
                edge(from, to);
            }
        }
    }

    // Postorder of the nodes reachable from the root (iterative depth-first search).
    const UNSEEN: usize = usize::MAX;
    let mut post = vec![UNSEEN; n + 1];
    let mut order = Vec::with_capacity(n + 1);
    let mut seen = vec![false; n + 1];
    let mut stack = vec![(root, 0)];
    seen[root] = true;
    while let Some((node, next)) = stack.last_mut() {
        if let Some(&s) = succ[*node].get(*next) {
            *next += 1;
            if !seen[s] {
                seen[s] = true;
                stack.push((s, 0));
            }
        } else {
            post[*node] = order.len();
            order.push(*node);
            stack.pop();
        }
    }

    // Cooper, Harvey and Kennedy, "A Simple, Fast Dominance Algorithm" (2001).
    let mut idom = vec![UNSEEN; n + 1];
    idom[root] = root;
    let intersect = |idom: &[usize], mut a: usize, mut b: usize| {
        while a != b {
            while post[a] < post[b] {
                a = idom[a];
            }
            while post[b] < post[a] {
                b = idom[b];
            }
        }
        a
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &node in order.iter().rev().skip(1) {
            let mut new = UNSEEN;
            for &p in &pred[node] {
                if idom[p] == UNSEEN {
                    continue;
                }
                new = if new == UNSEEN {
                    p
                } else {
                    intersect(&idom, p, new)
                };
            }
            if idom[node] != new {
                idom[node] = new;
                changed = true;
            }
        }
    }

    // Loads in the dominator subtree of every node, children before parents (postorder).
    let mut lost = vec![0usize; n + 1];
    for &node in &order {
        if node != root && project.blocks[node].kind == BlockKind::Load {
            lost[node] += 1;
        }
    }
    for &node in &order {
        if node != root {
            lost[idom[node]] += lost[node];
        }
    }
    // A load does not lose itself: only sources and converters are reported anyway.
    lost.truncate(n);
    lost
}

pub fn check(project: &Project) -> Vec<Finding> {
    let lost = loads_lost(project);
    project
        .blocks
        .iter()
        .zip(lost)
        .filter(|(b, lost)| b.is_enabled() && b.kind != BlockKind::Load && *lost > 0)
        .map(|(b, lost)| Finding {
            severity: FindingSeverity::Warning,
            code: FindingCode::SinglePointOfFailure,
            block: Some(b.id),
            key: None,
            values: vec![lost as f64],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use voltaris_model::{Block, Op, PortRef, Pos, Wire};

    use super::*;

    /// The rule as first written: one walk from the sources per removed block.
    fn naive(project: &Project) -> Vec<Finding> {
        fn powered(project: &Project, removed: Option<Uuid>) -> BTreeSet<Uuid> {
            let mut next: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
            for w in &project.wires {
                next.entry(w.from.block).or_default().push(w.to.block);
            }
            let mut seen = BTreeSet::new();
            let mut stack: Vec<Uuid> = project
                .blocks
                .iter()
                .filter(|b| b.gives_energy() && Some(b.id) != removed)
                .map(|b| b.id)
                .collect();
            while let Some(id) = stack.pop() {
                if !seen.insert(id) {
                    continue;
                }
                for &n in next.get(&id).into_iter().flatten() {
                    if Some(n) != removed {
                        stack.push(n);
                    }
                }
            }
            project
                .blocks
                .iter()
                .filter(|b| b.kind == BlockKind::Load && seen.contains(&b.id))
                .map(|b| b.id)
                .collect()
        }
        let base = powered(project, None);
        if base.is_empty() {
            return Vec::new();
        }
        project
            .blocks
            .iter()
            .filter(|b| b.kind != BlockKind::Load)
            .filter_map(|b| {
                let lost = base.difference(&powered(project, Some(b.id))).count();
                (lost > 0).then(|| Finding {
                    severity: FindingSeverity::Warning,
                    code: FindingCode::SinglePointOfFailure,
                    block: Some(b.id),
                    key: None,
                    values: vec![lost as f64],
                })
            })
            .collect()
    }

    /// A random scheme: sources, converters, OR-ing elements and loads, with random wires
    /// (cycles and unpowered parts included).
    fn random_project(seed: u64) -> Project {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut rand = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        let kinds = [
            BlockKind::Source,
            BlockKind::Converter,
            BlockKind::Converter,
            BlockKind::Oring,
            BlockKind::Load,
            BlockKind::Load,
        ];
        let mut p = Project::default();
        let count = 2 + rand(25);
        for i in 0..count {
            let mut b = Block::new(kinds[rand(kinds.len())], format!("B{i}"));
            b.id = Uuid::from_u128(i as u128 + 1);
            p.apply(Op::AddBlock {
                block: b,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        }
        for i in 0..rand(count * 2) {
            let from = &p.blocks[rand(count)];
            let to = &p.blocks[rand(count)];
            let wire = Wire {
                id: Uuid::from_u128(1000 + i as u128),
                bend: None,
                from: PortRef {
                    block: from.id,
                    port: "out".into(),
                },
                to: PortRef {
                    block: to.id,
                    port: "in".into(),
                },
            };
            // Wires the model refuses (wrong ports, self loops, duplicates) are skipped.
            let _ = p.apply(Op::Connect { wire });
        }
        p
    }

    #[test]
    fn dominators_find_the_same_single_points_as_one_walk_per_block() {
        let mut with_findings = 0;
        for seed in 0..3000 {
            let p = random_project(seed);
            let found = check(&p);
            assert_eq!(found, naive(&p), "seed {seed}");
            with_findings += usize::from(!found.is_empty());
        }
        // The schemes are varied enough to have single points of failure most of the time.
        assert!(
            with_findings > 1000,
            "only {with_findings} schemes had findings"
        );
    }

    #[test]
    fn a_custom_block_without_input_is_a_source_here_as_in_the_checks() {
        let mut p = Project::default();
        let mut add = |kind, name: &str, id: u128, no_input: bool| {
            let mut b = Block::new(kind, name.to_owned());
            b.id = Uuid::from_u128(id);
            if no_input {
                b.ports.retain(|port| port.name != "in");
            }
            p.apply(Op::AddBlock {
                block: b,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        };
        add(BlockKind::Custom, "Supply", 1, true);
        add(BlockKind::Converter, "Buck", 2, false);
        add(BlockKind::Load, "Load", 3, false);
        for (id, from, to) in [(10, 1, 2), (11, 2, 3)] {
            let end = |n: u128, port: &str| PortRef {
                block: Uuid::from_u128(n),
                port: port.into(),
            };
            p.apply(Op::Connect {
                wire: Wire {
                    id: Uuid::from_u128(id),
                    bend: None,
                    from: end(from, "out"),
                    to: end(to, "in"),
                },
            })
            .unwrap();
        }
        let found = check(&p);
        assert_eq!(found, naive(&p));
        assert!(
            found.iter().any(|f| f.block == Some(Uuid::from_u128(2))),
            "the only converter on the path is a single point of failure: {found:?}"
        );
    }
}
