//! Rule: a fuse must be rated above what can reach it from the fuses directly below it.
//!
//! When several protected branches leave one fuse, each branch may carry its own rating before
//! its fuse opens. The upstream fuse sees their sum - but the branches can sit on other
//! voltages, behind converters. A 0.5 A fuse on a 5 V rail asks far less from a 12 V upstream
//! fuse than 0.5 A, so the ratings are compared as power: `I * V` of the branch, divided by the
//! upstream voltage and by the efficiency of the converters on the way.

use std::collections::{BTreeMap, VecDeque};

use voltaris_engine::OpResult;
use voltaris_model::{BlockKind, Project, Uuid};

use crate::{Finding, FindingCode, FindingSeverity};

fn voltage(result: &OpResult, id: Uuid) -> Option<f64> {
    result
        .blocks
        .get(&id)
        .and_then(|r| r.v_in.or(r.v_out))
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn efficiency(project: &Project, result: &OpResult, id: Uuid) -> f64 {
    result
        .blocks
        .get(&id)
        .and_then(|r| r.eta)
        .filter(|e| e.is_finite() && *e > 0.0 && *e <= 1.0)
        .or_else(|| {
            project
                .blocks
                .iter()
                .find(|b| b.id == id)
                .map(|b| b.param("efficiency"))
                .filter(|e| e.is_finite() && *e > 0.0 && *e <= 1.0)
        })
        .unwrap_or(1.0)
}

/// The current the fuses below `start` can ask from it, in amperes at its own voltage.
fn downstream_current(project: &Project, result: &OpResult, start: Uuid) -> f64 {
    let enabled = |id: Uuid| {
        project
            .blocks
            .iter()
            .find(|b| b.id == id)
            .is_some_and(|b| b.is_enabled())
    };
    if !enabled(start) {
        return 0.0;
    }
    let mut next: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for w in &project.wires {
        if enabled(w.from.block) && enabled(w.to.block) {
            next.entry(w.from.block).or_default().push(w.to.block);
        }
    }
    let v_up = voltage(result, start);
    // From the upstream fuse to a node: the factor from its power to the upstream current.
    let mut best: BTreeMap<Uuid, f64> = BTreeMap::from([(start, 1.0)]);
    let mut queue = VecDeque::from([(start, 1.0)]);
    let mut sum = 0.0;
    let mut steps = 0;
    while let Some((id, factor)) = queue.pop_front() {
        steps += 1;
        if steps > project.blocks.len() * 8 {
            // A loop with converters could keep raising the factor; the estimate is enough.
            break;
        }
        let block = project.blocks.iter().find(|b| b.id == id);
        let step = if block.is_some_and(|b| b.kind == BlockKind::Converter) {
            1.0 / efficiency(project, result, id)
        } else {
            1.0
        };
        for &to in next.get(&id).into_iter().flatten() {
            let branch = factor * step;
            let target = project.blocks.iter().find(|b| b.id == to);
            if target.is_some_and(|b| b.kind == BlockKind::Fuse) {
                let limit = target.and_then(|b| b.limits.get("i_in_max")).copied();
                if let Some(limit) = limit.filter(|l| *l > 0.0) {
                    // Power at the branch, back at the upstream voltage.
                    let v = voltage(result, to).or(v_up).unwrap_or(1.0);
                    sum += match v_up {
                        Some(v_up) => limit * v * branch / v_up,
                        None => limit,
                    };
                    // This fuse bounds the branch.
                    continue;
                }
            }
            if best.get(&to).is_none_or(|old| *old < branch) {
                best.insert(to, branch);
                queue.push_back((to, branch));
            }
        }
    }
    sum
}

pub fn check(project: &Project, result: &OpResult) -> Vec<Finding> {
    project
        .blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Fuse && b.is_enabled())
        .filter_map(|b| {
            let limit = *b.limits.get("i_in_max")?;
            if limit <= 0.0 {
                return None;
            }
            let sum = downstream_current(project, result, b.id);
            (sum > limit).then_some(Finding {
                severity: FindingSeverity::Warning,
                code: FindingCode::ProtectionCoordination,
                block: Some(b.id),
                key: None,
                values: vec![limit, sum],
            })
        })
        .collect()
}
