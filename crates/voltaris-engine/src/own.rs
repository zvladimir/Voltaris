//! The calculation with our own solver (`voltaris-solver`): the default engine.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use voltaris_circuit::{build, BuildOptions, ProjectCircuit};
use voltaris_solver::{
    solve_continuation, solve_op, solve_tran, ContinuationOutcome, Options, SolveError, TranOptions,
};

use crate::collect::collect;
use crate::ngspice_run::RUN_TIMEOUT;
use crate::op_policy::{operating_point, Backend, Demand, Plain};
use crate::tran::{transient, Traced, TranBackend, TRAN_TIMEOUT};
use crate::{DiagCode, Diagnostic, OpResult, RunControl, Severity, TranConfig, TranResult};
use voltaris_model::Project;
use voltaris_ngspice::Row;

/// Runs `work` with a stop flag that goes up when `control` is cancelled or `limit` has passed
/// (a thread watches both), so that the solver, which has no process to kill, gives up at its next
/// iteration. Returns the result and whether the limit was what stopped it.
fn watched<T>(
    control: &RunControl,
    limit: Duration,
    work: impl FnOnce(&Arc<AtomicBool>) -> T,
) -> (T, bool) {
    let stop = Arc::new(AtomicBool::new(false));
    let done = AtomicBool::new(false);
    let timed_out = AtomicBool::new(false);
    let started = Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !done.load(Ordering::SeqCst) {
                if control.is_cancelled() {
                    stop.store(true, Ordering::SeqCst);
                    break;
                }
                if started.elapsed() > limit {
                    timed_out.store(true, Ordering::SeqCst);
                    stop.store(true, Ordering::SeqCst);
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let out = work(&stop);
        done.store(true, Ordering::SeqCst);
        (out, timed_out.load(Ordering::SeqCst))
    })
}

/// The diagnostic for a run that was stopped from outside.
fn interruption(timed_out: bool) -> Diagnostic {
    let code = if timed_out {
        DiagCode::SimulationTimeout
    } else {
        DiagCode::SimulationCancelled
    };
    Diagnostic::new(Severity::Error, code)
}

/// Like the plain `.op` of ngspice: one Newton run from the initial guess; it can be cancelled
/// and gives up after [`RUN_TIMEOUT`].
pub fn run_op(project: &Project, control: &RunControl) -> OpResult {
    let (mut result, timed_out) = watched(control, RUN_TIMEOUT, |stop| {
        let mut result = operating_point(project, &OwnBackend { control, stop });
        if stop.load(Ordering::SeqCst) {
            // Whatever the solver reported was cut short by the stop; the stop is reported below,
            // as a timeout or a cancel.
            result.diagnostics.retain(|d| {
                !matches!(
                    d.code,
                    DiagCode::SimulationFailed
                        | DiagCode::DemandBeyondSupply
                        | DiagCode::SimulationCancelled
                        | DiagCode::SimulationTimeout
                )
            });
            result.blocks.clear();
        }
        result
    });
    if result.diagnostics.iter().all(|d| {
        !matches!(
            d.code,
            DiagCode::SimulationCancelled | DiagCode::SimulationTimeout
        )
    }) && (timed_out || control.is_cancelled())
    {
        result.diagnostics.push(interruption(timed_out));
    }
    result
}

/// Our solver as the engine behind the operating-point policy.
struct OwnBackend<'a> {
    control: &'a RunControl,
    stop: &'a Arc<AtomicBool>,
}

impl OwnBackend<'_> {
    fn collected(
        project: &Project,
        circuit: &ProjectCircuit,
        values: &Row,
        base: &OpResult,
    ) -> OpResult {
        let mut result = base.clone();
        collect(project, circuit, values, &mut result);
        result
    }
}

/// What a failed solve is called in the results.
fn failure(e: &SolveError) -> Diagnostic {
    if matches!(e, SolveError::Cancelled) {
        return Diagnostic::new(Severity::Error, DiagCode::SimulationCancelled);
    }
    let mut d = Diagnostic::new(Severity::Error, DiagCode::SimulationFailed);
    d.detail = Some(e.to_string());
    d
}

impl Backend for OwnBackend<'_> {
    fn interrupted(&self) -> bool {
        self.control.is_cancelled()
    }

    fn plain(&self, project: &Project, base: &OpResult) -> Plain {
        let circuit = build(project, &BuildOptions::default());
        // A quick try: when Newton wanders, following the demand is the better way.
        let quick = Options {
            max_iterations: 60,
            gmin_stepping: false,
            stop: Some(Arc::clone(self.stop)),
            ..Options::default()
        };
        let mut result = base.clone();
        result.attempts = 1;
        match solve_op(&circuit.circuit, &quick) {
            Ok(solution) => {
                collect(project, &circuit, &solution.values, &mut result);
                Plain {
                    result,
                    outcome: Ok(circuit.plausible(&solution.values)),
                }
            }
            Err(e) => Plain {
                result,
                outcome: Err(failure(&e)),
            },
        }
    }

    fn follow_demand(&self, project: &Project, base: &OpResult) -> Demand {
        let demand = build(
            project,
            &BuildOptions {
                demand: true,
                ..BuildOptions::default()
            },
        );
        let options = Options {
            stop: Some(Arc::clone(self.stop)),
            ..Options::default()
        };
        match solve_continuation(&demand.circuit, &options) {
            Ok(ContinuationOutcome::Reached(solution)) => {
                Demand::Met(Self::collected(project, &demand, &solution.values, base))
            }
            Ok(ContinuationOutcome::Turned { reached, end }) => Demand::Short {
                reached,
                end: end.map(|s| Self::collected(project, &demand, &s.values, base)),
            },
            Err(SolveError::Cancelled) => Demand::Stopped(DiagCode::SimulationCancelled),
            Err(e) => Demand::Failed(failure(&e)),
        }
    }
}

/// The transient analysis with our own solver: the same circuit as for ngspice, the sources
/// starting from zero when `startup_ramp` is set, otherwise from the steady state. It can be
/// cancelled and gives up after [`TRAN_TIMEOUT`]; the points computed so far are kept.
pub fn run_tran(project: &Project, cfg: &TranConfig, control: &RunControl) -> TranResult {
    let (mut result, timed_out) = watched(control, TRAN_TIMEOUT, |stop| {
        transient(project, cfg, &OwnTran { stop })
    });
    // A stop shows as "cancelled" from the solver; say which it was.
    let stopped = result.diagnostics.iter().position(|d| {
        d.code == DiagCode::SimulationFailed && d.detail.as_deref() == Some("cancelled")
    });
    if let Some(i) = stopped {
        result.diagnostics[i] = interruption(timed_out);
    }
    result
}

/// Our solver as the engine behind the transient policy.
struct OwnTran<'a> {
    stop: &'a Arc<AtomicBool>,
}

impl TranBackend for OwnTran<'_> {
    fn simulate(&self, project: &Project, cfg: &TranConfig) -> Traced {
        let circuit = build(
            project,
            &BuildOptions {
                demand: false,
                startup_ramp: cfg.startup_ramp,
                profiles: cfg.use_profiles.then_some(cfg.t_stop),
            },
        );
        let tran = TranOptions::new(cfg.t_stop, cfg.t_step, cfg.startup_ramp.is_some());
        let options = Options {
            stop: Some(Arc::clone(self.stop)),
            ..Options::default()
        };
        let mut out = Traced {
            times: Vec::new(),
            points: Vec::new(),
            error: None,
        };
        match solve_tran(&circuit.circuit, &tran, &options, &|| false) {
            Ok(solution) => {
                out.points = (0..solution.times.len())
                    .map(|i| {
                        let mut point = OpResult::default();
                        collect(
                            project,
                            &circuit,
                            &solution.row(i, &circuit.circuit.record),
                            &mut point,
                        );
                        point
                    })
                    .collect();
                out.times = solution.times;
                if let Some(why) = solution.stopped {
                    // The curves up to the failure are kept.
                    let mut d = Diagnostic::new(Severity::Error, DiagCode::SimulationFailed);
                    d.detail = Some(why.to_string());
                    out.error = Some(d);
                }
            }
            Err(SolveError::Cancelled) => {
                out.error = Some(Diagnostic::new(
                    Severity::Error,
                    DiagCode::SimulationCancelled,
                ));
            }
            Err(e) => {
                let mut d = Diagnostic::new(Severity::Error, DiagCode::SimulationFailed);
                d.detail = Some(e.to_string());
                out.error = Some(d);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_watchdog_stops_work_after_the_limit_and_says_so() {
        let control = RunControl::default();
        let (waited, timed_out) = watched(&control, Duration::from_millis(30), |stop| {
            let started = Instant::now();
            while !stop.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(2));
            }
            started.elapsed()
        });
        assert!(timed_out);
        assert!(waited < Duration::from_secs(2), "{waited:?}");
    }

    #[test]
    fn the_watchdog_stops_work_when_cancelled() {
        let control = RunControl::default();
        control.cancel();
        let (stopped, timed_out) = watched(&control, Duration::from_secs(60), |stop| {
            let started = Instant::now();
            while !stop.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(2));
            }
            stop.load(Ordering::SeqCst)
        });
        assert!(stopped && !timed_out);
    }
}
