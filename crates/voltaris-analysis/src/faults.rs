//! Faults: the minimal cut sets of every load and the effect of one block failing open or
//! short.
//!
//! The graph is the same one the redundancy rule uses: an edge for every wire between two
//! enabled blocks, and a virtual root feeding every source. A *cut set* of a load is a set of
//! blocks whose removal leaves the load without a path from any source. It is *minimal* when no
//! proper subset is a cut set too. A cut set of one block is a single point of failure; one of
//! two or more means the scheme is redundant, but only as long as all of those blocks hold.
//!
//! Cut sets are enumerated by branching on a path: every cut set must contain a block of any
//! path that still exists, so removing each block of one path in turn covers all of them. The
//! search is bounded by a size, a number of sets per load and a work budget.

use std::collections::{HashMap, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use voltaris_model::{BlockKind, Project, Uuid};

/// The largest cut set searched by default: enough to see common-cause failures of a
/// duplicated path, without the combinatorial explosion of a big mesh.
pub const DEFAULT_MAX_CUT_SIZE: usize = 3;
/// Cut sets kept for one load; beyond this the list is truncated.
pub const MAX_CUT_SETS_PER_LOAD: usize = 64;
/// Paths tried for one load; a busy mesh stops here instead of running for minutes.
const MAX_SEARCH_STATES: usize = 200_000;

/// How a block failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum FaultMode {
    /// The block is gone: a broken wire, an open switch, a dead converter.
    Open,
    /// The block is bypassed: a shorted series element.
    Short,
}

/// A minimal set of blocks whose failure leaves `load` without power.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CutSet {
    pub load: Uuid,
    /// Sorted, never empty.
    pub blocks: Vec<Uuid>,
}

/// One injected fault and the loads that lose power because of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FaultImpact {
    pub block: Uuid,
    pub mode: FaultMode,
    /// Loads powered before the fault and not after it, in project order.
    pub lost_loads: Vec<Uuid>,
}

/// What the structural fault analysis found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StructuralFaults {
    pub cut_sets: Vec<CutSet>,
    pub impacts: Vec<FaultImpact>,
    /// A limit of the search was hit: the lists are incomplete.
    pub truncated: bool,
}

/// Whether a short of this kind means anything: the scenario code bypasses these, while a
/// source or converter has no short of its own and a junction is already one node.
pub fn can_short(kind: BlockKind) -> bool {
    matches!(
        kind,
        BlockKind::Cable
            | BlockKind::Fuse
            | BlockKind::Shunt
            | BlockKind::Connector
            | BlockKind::Oring
            | BlockKind::HotSwap
    )
}

/// The enabled blocks of a project as a directed graph.
struct Graph {
    succ: HashMap<Uuid, Vec<Uuid>>,
    sources: Vec<Uuid>,
    loads: Vec<Uuid>,
}

impl Graph {
    fn new(project: &Project) -> Self {
        let enabled: HashSet<Uuid> = project
            .blocks
            .iter()
            .filter(|b| b.is_enabled())
            .map(|b| b.id)
            .collect();
        let mut succ: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
        for w in &project.wires {
            if enabled.contains(&w.from.block) && enabled.contains(&w.to.block) {
                succ.entry(w.from.block).or_default().push(w.to.block);
            }
        }
        Self {
            succ,
            sources: project
                .blocks
                .iter()
                .filter(|b| b.is_enabled() && b.gives_energy())
                .map(|b| b.id)
                .collect(),
            loads: project
                .blocks
                .iter()
                .filter(|b| b.is_enabled() && b.kind == BlockKind::Load)
                .map(|b| b.id)
                .collect(),
        }
    }

    /// Every block reachable from a source, skipping removed blocks and passing through
    /// bypassed ones.
    fn reachable(&self, removed: &HashSet<Uuid>, bypassed: &HashSet<Uuid>) -> HashSet<Uuid> {
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        for &s in &self.sources {
            if !removed.contains(&s) && seen.insert(s) {
                queue.push_back(s);
            }
        }
        while let Some(u) = queue.pop_front() {
            for &first in self.succ.get(&u).into_iter().flatten() {
                let mut frontier = vec![first];
                while let Some(v) = frontier.pop() {
                    if removed.contains(&v) {
                        continue;
                    }
                    if bypassed.contains(&v) {
                        if seen.insert(v) {
                            frontier.extend(self.succ.get(&v).into_iter().flatten());
                        }
                    } else if seen.insert(v) {
                        queue.push_back(v);
                    }
                }
            }
        }
        seen
    }

    /// A path from a source to `load`, as block ids including both ends.
    fn path(&self, load: Uuid, removed: &HashSet<Uuid>) -> Option<Vec<Uuid>> {
        if removed.contains(&load) {
            return None;
        }
        let mut parent: HashMap<Uuid, Uuid> = HashMap::new();
        let mut seen = HashSet::new();
        let mut queue = VecDeque::new();
        for &s in &self.sources {
            if !removed.contains(&s) && seen.insert(s) {
                queue.push_back(s);
            }
        }
        while let Some(u) = queue.pop_front() {
            if u == load {
                let mut path = vec![u];
                let mut at = u;
                while let Some(&p) = parent.get(&at) {
                    path.push(p);
                    at = p;
                }
                path.reverse();
                return Some(path);
            }
            for &v in self.succ.get(&u).into_iter().flatten() {
                if removed.contains(&v) {
                    continue;
                }
                if seen.insert(v) {
                    parent.insert(v, u);
                    queue.push_back(v);
                }
            }
        }
        None
    }
}

fn sorted(set: &[Uuid]) -> Vec<Uuid> {
    let mut out = set.to_vec();
    out.sort();
    out
}

#[allow(clippy::too_many_arguments)]
fn search(
    graph: &Graph,
    load: Uuid,
    max_size: usize,
    removed: &mut Vec<Uuid>,
    found: &mut Vec<Vec<Uuid>>,
    states: &mut HashSet<Vec<Uuid>>,
    work: &mut usize,
    truncated: &mut bool,
) {
    if found.len() >= MAX_CUT_SETS_PER_LOAD {
        *truncated = true;
        return;
    }
    let set: HashSet<Uuid> = removed.iter().copied().collect();
    if found.iter().any(|c| c.iter().all(|x| set.contains(x))) {
        return;
    }
    *work += 1;
    if *work > MAX_SEARCH_STATES {
        *truncated = true;
        return;
    }
    let Some(path) = graph.path(load, &set) else {
        let cut = sorted(removed);
        if !cut.is_empty() {
            found.retain(|c| !cut.iter().all(|x| c.contains(x)));
            found.push(cut);
        }
        return;
    };
    if removed.len() >= max_size {
        return;
    }
    for node in path {
        if node == load || removed.contains(&node) {
            continue;
        }
        removed.push(node);
        if states.insert(sorted(removed)) {
            search(
                graph, load, max_size, removed, found, states, work, truncated,
            );
        }
        removed.pop();
    }
}

/// The minimal cut sets up to `max_size` blocks, and whether the search was truncated.
pub fn minimal_cut_sets(project: &Project, max_size: usize) -> (Vec<CutSet>, bool) {
    let graph = Graph::new(project);
    let mut out = Vec::new();
    let mut truncated = false;
    let mut work = 0;
    for load in &graph.loads {
        let none = HashSet::new();
        if graph.path(*load, &none).is_none() {
            continue;
        }
        let mut found = Vec::new();
        let mut states = HashSet::new();
        let mut removed = Vec::new();
        search(
            &graph,
            *load,
            max_size,
            &mut removed,
            &mut found,
            &mut states,
            &mut work,
            &mut truncated,
        );
        out.extend(found.into_iter().map(|blocks| CutSet {
            load: *load,
            blocks,
        }));
    }
    (out, truncated)
}

/// One fault per block and mode, with the loads it cuts.
pub fn structural_faults(project: &Project, max_size: usize) -> StructuralFaults {
    let graph = Graph::new(project);
    let none = HashSet::new();
    let powered = graph.reachable(&none, &none);
    let base: Vec<Uuid> = graph
        .loads
        .iter()
        .copied()
        .filter(|l| powered.contains(l))
        .collect();

    let mut impacts = Vec::new();
    for block in project.blocks.iter().filter(|b| b.is_enabled()) {
        let lost = |after: &HashSet<Uuid>| -> Vec<Uuid> {
            base.iter()
                .copied()
                .filter(|l| !after.contains(l))
                .collect()
        };
        if block.kind != BlockKind::Load {
            let removed = HashSet::from([block.id]);
            let after = graph.reachable(&removed, &none);
            impacts.push(FaultImpact {
                block: block.id,
                mode: FaultMode::Open,
                lost_loads: lost(&after),
            });
        }
        if block.kind == BlockKind::Load {
            // A load shorted to the return draws the current; the graph alone says nothing
            // about the other loads, so the electrical run fills this in.
            impacts.push(FaultImpact {
                block: block.id,
                mode: FaultMode::Short,
                lost_loads: Vec::new(),
            });
        } else if can_short(block.kind) {
            let bypassed = HashSet::from([block.id]);
            let after = graph.reachable(&none, &bypassed);
            impacts.push(FaultImpact {
                block: block.id,
                mode: FaultMode::Short,
                lost_loads: lost(&after),
            });
        }
    }
    let (cut_sets, cuts_truncated) = minimal_cut_sets(project, max_size);
    StructuralFaults {
        cut_sets,
        impacts,
        truncated: cuts_truncated,
    }
}

#[cfg(test)]
mod tests {
    use voltaris_model::{Block, Op, PortRef, Pos, Wire};

    use super::*;

    fn add(project: &mut Project, kind: BlockKind, name: &str) -> Uuid {
        let block = Block::new(kind, name);
        let id = block.id;
        project
            .apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        id
    }

    fn wire(project: &mut Project, from: Uuid, to: Uuid) {
        project
            .apply(Op::Connect {
                wire: Wire {
                    id: Uuid::new_v4(),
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
            })
            .unwrap();
    }

    /// Two sources in parallel through one converter into a load.
    fn two_sources() -> (Project, Uuid, Uuid, Uuid, Uuid) {
        let mut p = Project::default();
        let a = add(&mut p, BlockKind::Source, "A");
        let b = add(&mut p, BlockKind::Source, "B");
        let conv = add(&mut p, BlockKind::Converter, "Conv");
        let load = add(&mut p, BlockKind::Load, "Load");
        wire(&mut p, a, conv);
        wire(&mut p, b, conv);
        wire(&mut p, conv, load);
        (p, a, b, conv, load)
    }

    fn cuts_of(faults: &StructuralFaults, load: Uuid) -> Vec<Vec<Uuid>> {
        faults
            .cut_sets
            .iter()
            .filter(|c| c.load == load)
            .map(|c| c.blocks.clone())
            .collect()
    }

    #[test]
    fn a_series_chain_has_a_single_point_at_every_block() {
        let mut p = Project::default();
        let src = add(&mut p, BlockKind::Source, "Src");
        let cable = add(&mut p, BlockKind::Cable, "Cable");
        let load = add(&mut p, BlockKind::Load, "Load");
        wire(&mut p, src, cable);
        wire(&mut p, cable, load);
        let (cuts, truncated) = minimal_cut_sets(&p, DEFAULT_MAX_CUT_SIZE);
        assert!(!truncated);
        let mut got: Vec<Vec<Uuid>> = cuts
            .iter()
            .filter(|c| c.load == load)
            .map(|c| c.blocks.clone())
            .collect();
        got.sort();
        let mut want = vec![vec![src], vec![cable]];
        want.sort();
        assert_eq!(got, want);
    }

    #[test]
    fn parallel_sources_need_both_to_fail_but_the_converter_alone_cuts() {
        let (p, a, b, conv, load) = two_sources();
        let faults = structural_faults(&p, DEFAULT_MAX_CUT_SIZE);
        let mut got = cuts_of(&faults, load);
        got.sort_by_key(|c| (c.len(), c.clone()));
        let mut pair = vec![a, b];
        pair.sort();
        let mut want = vec![vec![conv], pair];
        want.sort_by_key(|c| (c.len(), c.clone()));
        assert_eq!(got, want);
    }

    #[test]
    fn a_short_bypasses_a_series_element_and_an_open_cuts_it() {
        let mut p = Project::default();
        let src = add(&mut p, BlockKind::Source, "Src");
        let cable = add(&mut p, BlockKind::Cable, "Cable");
        let load = add(&mut p, BlockKind::Load, "Load");
        wire(&mut p, src, cable);
        wire(&mut p, cable, load);
        let faults = structural_faults(&p, DEFAULT_MAX_CUT_SIZE);
        let of = |block, mode| {
            faults
                .impacts
                .iter()
                .find(|i| i.block == block && i.mode == mode)
                .map(|i| i.lost_loads.clone())
                .unwrap()
        };
        assert_eq!(of(cable, FaultMode::Open), vec![load]);
        assert!(of(cable, FaultMode::Short).is_empty());
    }

    #[test]
    fn the_size_limit_keeps_the_small_cut_sets_only() {
        let (p, _, _, conv, load) = two_sources();
        let (cuts, _) = minimal_cut_sets(&p, 1);
        let got = cuts_of(
            &StructuralFaults {
                cut_sets: cuts,
                ..Default::default()
            },
            load,
        );
        assert_eq!(got, vec![vec![conv]]);
    }
}
