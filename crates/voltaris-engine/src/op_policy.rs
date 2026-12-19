//! How an operating point is found, whatever runs the circuit.
//!
//! Most schemes have one plausible operating point, and a plain run from the initial guess finds
//! it: a clean result is taken as it is. Anything else (a load without supply, a current limit, a
//! net far below its guess, no result) is settled by following the demand of the loads from zero
//! to full. If the supplies cannot give the full demand, the healthier of the swept and the plain
//! result is shown, with the demand beyond supply reported.
//!
//! The policy lives here once. An engine only says how to do the two steps ([`Backend`]).

use std::borrow::Cow;
use std::time::Instant;

use voltaris_model::{Project, Uuid};

use crate::{check, formula_diagnostic, DiagCode, Diagnostic, OpResult, Severity};

/// A project made ready to calculate, or the diagnostics that say why it cannot be.
pub(crate) enum Prepared {
    /// Formulas resolved (every parameter is a plain number) and the checks passed.
    Ready(Box<Project>, Vec<Diagnostic>),
    /// Nothing to calculate: a formula or a check failed, or the project is empty.
    Done(Vec<Diagnostic>),
}

/// Resolves the formulas and checks the scheme; the first step of every calculation.
pub(crate) fn prepare(project: &Project) -> Prepared {
    let resolved = match voltaris_model::resolve(project) {
        Ok(r) => r.project,
        Err(diags) => return Prepared::Done(diags.iter().map(formula_diagnostic).collect()),
    };
    let diagnostics = check(&resolved);
    if diagnostics.iter().any(|d| d.severity == Severity::Error) || resolved.blocks.is_empty() {
        return Prepared::Done(diagnostics);
    }
    Prepared::Ready(Box::new(resolved), diagnostics)
}

/// The project as it is calculated: a block that no source reaches (a block before it is switched
/// off, or the way to it is cut) is switched off as well. It takes no part, its numbers are zero
/// and it shows as off, instead of the solver being asked about a net with nothing behind it.
/// Also returns the loads that were left out.
pub(crate) fn powered(project: &Project) -> (Cow<'_, Project>, Vec<Uuid>) {
    let (loads, others) = crate::check::unsupplied(project);
    if loads.is_empty() && others.is_empty() {
        return (Cow::Borrowed(project), Vec::new());
    }
    let mut p = project.clone();
    for b in p
        .blocks
        .iter_mut()
        .filter(|b| loads.contains(&b.id) || others.contains(&b.id))
    {
        b.enabled = false;
    }
    (Cow::Owned(p), loads)
}

/// Tells about the loads that were left out for want of a source (a warning, not an error).
pub(crate) fn tell_unsupplied(result: &mut OpResult, loads: Vec<Uuid>) {
    for id in loads {
        let known = |d: &Diagnostic| d.code == DiagCode::LoadNotSupplied && d.block == Some(id);
        if !result.diagnostics.iter().any(known) {
            result
                .diagnostics
                .push(Diagnostic::new(Severity::Warning, DiagCode::LoadNotSupplied).at(id));
        }
    }
}

/// The plain run from the initial guess.
pub(crate) struct Plain {
    /// What the run gave, read into per-block results (when it gave anything).
    pub result: OpResult,
    /// `Ok(plausible)` when the run found a point (plausible: no net far below its guess), or
    /// why it found none.
    pub outcome: Result<bool, Diagnostic>,
}

/// Where following the loads' demand from zero to full got.
pub(crate) enum Demand {
    /// The working operating point at full demand.
    Met(OpResult),
    /// The working operating point ends at `reached` of the demand; `end` is the point at full
    /// demand the sweep jumped to, if it got there.
    Short { reached: f64, end: Option<OpResult> },
    /// Timed out or cancelled: not tried again.
    Stopped(DiagCode),
    /// No usable sweep (the engine failed from the start).
    Untraced,
    /// The sweep failed for a reason worth telling.
    Failed(Diagnostic),
}

/// What an engine does for the policy. `base` holds the diagnostics found so far and the attempts
/// made; results are clones of it with the per-block results read in.
pub(crate) trait Backend {
    /// Whether the run was stopped before it began.
    fn interrupted(&self) -> bool {
        false
    }

    /// One run from the initial guess.
    fn plain(&self, project: &Project, base: &OpResult) -> Plain;

    /// The sweep of the demand from zero to full.
    fn follow_demand(&self, project: &Project, base: &OpResult) -> Demand;
}

/// How well a result supplies its loads, to compare two results of one scheme: fewer loads without
/// supply first, then more power delivered to the loads.
pub(crate) fn health(r: &OpResult) -> (std::cmp::Reverse<usize>, f64) {
    let unsupplied = r
        .diagnostics
        .iter()
        .filter(|d| d.code == DiagCode::LoadNotSupplied)
        .count();
    (std::cmp::Reverse(unsupplied), r.summary.p_loads)
}

/// A result of the plain run that needs no second look: a plausible point, every load supplied
/// and no current limit at work. Those are the marks of a scheme with several operating points,
/// where the plain run may have found a collapsed one.
fn clean(plain: &Plain) -> bool {
    matches!(plain.outcome, Ok(true))
        && !plain
            .result
            .diagnostics
            .iter()
            .any(|d| matches!(d.code, DiagCode::LoadNotSupplied | DiagCode::CurrentLimited))
}

/// The operating point of the whole project: blocks no source reaches are left out (and
/// reported), then the policy above runs with `backend`.
pub(crate) fn operating_point(project: &Project, backend: &dyn Backend) -> OpResult {
    let (live, loads) = powered(project);
    let mut result = solve(&live, backend);
    tell_unsupplied(&mut result, loads);
    result
}

fn solve(project: &Project, backend: &dyn Backend) -> OpResult {
    let start = Instant::now();
    let (project, diagnostics) = match prepare(project) {
        Prepared::Ready(p, d) => (*p, d),
        Prepared::Done(diagnostics) => {
            return OpResult {
                diagnostics,
                ..OpResult::default()
            }
        }
    };
    let mut result = OpResult {
        diagnostics,
        ..OpResult::default()
    };
    if backend.interrupted() {
        result.diagnostics.push(Diagnostic::new(
            Severity::Error,
            DiagCode::SimulationCancelled,
        ));
        return result;
    }
    let mut plain = backend.plain(&project, &result);
    if clean(&plain) {
        plain.result.elapsed_ms = start.elapsed().as_secs_f64() * 1e3;
        return plain.result;
    }
    // Timed out, cancelled or no way to run: not tried again.
    if let Err(d) = &plain.outcome {
        if d.code != DiagCode::SimulationFailed {
            plain.result.diagnostics.push(d.clone());
            plain.result.elapsed_ms = start.elapsed().as_secs_f64() * 1e3;
            return plain.result;
        }
    }
    result.attempts = plain.result.attempts + 1;
    let mut failure = None;
    let plain_failure = plain.outcome.err();
    match backend.follow_demand(&project, &result) {
        Demand::Met(met) => result = met,
        Demand::Short { reached, end } => {
            // Past the end of the working point the sweep lands wherever Newton takes it; the
            // plain run may have found a state closer to what the scheme does (a hot-swap that
            // has switched off, a current limit). Show the healthier of the two.
            let (mut best, left) = match (end, plain_failure) {
                (Some(swept), None) if health(&plain.result) > health(&swept) => {
                    (plain.result, None)
                }
                (Some(swept), _) => (swept, None),
                (None, left) => (plain.result, left),
            };
            // Name the block that holds the scheme back when it is at its current limit: the
            // message then points at the hot-swap instead of only giving a share.
            let mut d = Diagnostic::new(Severity::Error, DiagCode::DemandBeyondSupply)
                .numbers(&[("share", reached, "%")]);
            if let Some(id) = best
                .diagnostics
                .iter()
                .find(|x| x.code == DiagCode::CurrentLimited)
                .and_then(|x| x.block)
            {
                d = d.at(id);
            }
            best.diagnostics.push(d);
            best.attempts = result.attempts;
            result = best;
            failure = left;
        }
        Demand::Stopped(code) => failure = Some(Diagnostic::new(Severity::Error, code)),
        Demand::Failed(d) => failure = Some(d),
        // No sweep to go by: the plain result, such as it is.
        Demand::Untraced => {
            let attempts = result.attempts;
            result = plain.result;
            result.attempts = attempts;
            failure = plain_failure;
        }
    }
    result.diagnostics.extend(failure);
    result.elapsed_ms = start.elapsed().as_secs_f64() * 1e3;
    result
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;
    use voltaris_model::{Block, BlockKind, Op, Pos, Uuid};

    /// A backend that gives what it was told, to test the policy without any engine.
    struct Fake {
        plain: Cell<Option<Plain>>,
        demand: Cell<Option<Demand>>,
        sweeps: Cell<usize>,
    }

    impl Fake {
        fn new(plain: Plain, demand: Demand) -> Self {
            Self {
                plain: Cell::new(Some(plain)),
                demand: Cell::new(Some(demand)),
                sweeps: Cell::new(0),
            }
        }
    }

    impl Backend for Fake {
        fn plain(&self, _: &Project, base: &OpResult) -> Plain {
            let mut p = self.plain.take().unwrap();
            p.result.diagnostics.splice(0..0, base.diagnostics.clone());
            p.result.attempts = 1;
            p
        }
        fn follow_demand(&self, _: &Project, _: &OpResult) -> Demand {
            self.sweeps.set(self.sweeps.get() + 1);
            self.demand.take().unwrap()
        }
    }

    fn project() -> Project {
        use voltaris_model::{Document, PortDirection, PortRef, Wire};
        let mut doc = Document::default();
        let src = Block::new(BlockKind::Source, "S");
        let load = Block::new(BlockKind::Load, "L");
        let (s, l) = (src.id, load.id);
        let ports = |b: &Block, d| {
            b.ports
                .iter()
                .find(|p| p.direction == d)
                .unwrap()
                .name
                .clone()
        };
        let wire = Wire {
            id: Uuid::new_v4(),
            from: PortRef {
                block: s,
                port: ports(&src, PortDirection::Out),
            },
            to: PortRef {
                block: l,
                port: ports(&load, PortDirection::In),
            },
            bend: None,
        };
        let at = Pos { x: 0.0, y: 0.0 };
        doc.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: src,
                    pos: at,
                },
                Op::AddBlock {
                    block: load,
                    pos: at,
                },
                Op::Connect { wire },
            ],
        })
        .unwrap();
        doc.project().clone()
    }

    fn result(p_loads: f64) -> OpResult {
        let mut r = OpResult::default();
        r.summary.p_loads = p_loads;
        r
    }

    fn has(r: &OpResult, code: DiagCode) -> bool {
        r.diagnostics.iter().any(|d| d.code == code)
    }

    #[test]
    fn a_clean_plain_result_is_taken_without_following_the_demand() {
        let fake = Fake::new(
            Plain {
                result: result(10.0),
                outcome: Ok(true),
            },
            Demand::Untraced,
        );
        let r = operating_point(&project(), &fake);
        assert_eq!(fake.sweeps.get(), 0);
        assert_eq!(r.summary.p_loads, 10.0);
    }

    #[test]
    fn an_implausible_plain_result_is_settled_by_the_demand() {
        let fake = Fake::new(
            Plain {
                result: result(1.0),
                outcome: Ok(false),
            },
            Demand::Met(result(10.0)),
        );
        let r = operating_point(&project(), &fake);
        assert_eq!(fake.sweeps.get(), 1);
        assert_eq!(r.summary.p_loads, 10.0);
    }

    #[test]
    fn beyond_supply_the_healthier_result_is_shown_with_the_report() {
        for (plain_p, swept_p, want) in [(5.0, 2.0, 5.0), (2.0, 5.0, 5.0)] {
            let fake = Fake::new(
                Plain {
                    result: result(plain_p),
                    outcome: Ok(false),
                },
                Demand::Short {
                    reached: 0.6,
                    end: Some(result(swept_p)),
                },
            );
            let r = operating_point(&project(), &fake);
            assert_eq!(r.summary.p_loads, want);
            let d = r
                .diagnostics
                .iter()
                .find(|d| d.code == DiagCode::DemandBeyondSupply)
                .unwrap();
            assert_eq!(d.values, vec![0.6]);
        }
    }

    #[test]
    fn the_shortfall_points_at_the_block_at_its_current_limit() {
        let id = Uuid::new_v4();
        let mut limited = result(2.0);
        limited
            .diagnostics
            .push(Diagnostic::new(Severity::Warning, DiagCode::CurrentLimited).at(id));
        let fake = Fake::new(
            Plain {
                result: result(1.0),
                outcome: Ok(false),
            },
            Demand::Short {
                reached: 0.5,
                end: Some(limited),
            },
        );
        let r = operating_point(&project(), &fake);
        let short = r
            .diagnostics
            .iter()
            .find(|d| d.code == DiagCode::DemandBeyondSupply)
            .expect("the shortfall is reported");
        assert_eq!(short.block, Some(id));
    }

    #[test]
    fn a_stopped_plain_run_is_not_tried_again() {
        let fake = Fake::new(
            Plain {
                result: result(0.0),
                outcome: Err(Diagnostic::new(
                    Severity::Error,
                    DiagCode::SimulationTimeout,
                )),
            },
            Demand::Untraced,
        );
        let r = operating_point(&project(), &fake);
        assert_eq!(fake.sweeps.get(), 0);
        assert!(has(&r, DiagCode::SimulationTimeout));
    }

    #[test]
    fn with_no_sweep_the_plain_failure_is_reported() {
        let fake = Fake::new(
            Plain {
                result: result(0.0),
                outcome: Err(Diagnostic::new(Severity::Error, DiagCode::SimulationFailed)),
            },
            Demand::Untraced,
        );
        let r = operating_point(&project(), &fake);
        assert!(has(&r, DiagCode::SimulationFailed));
        assert_eq!(r.attempts, 2);
    }
}
