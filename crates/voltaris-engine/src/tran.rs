//! Transient analysis (`.tran`): the whole scheme simulated in time with capacitances,
//! inductances, start-up from zero and load profiles.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use voltaris_model::Project;

use voltaris_ngspice::{
    build_with, parse_tran, Netlist, Ngspice, RunControl, RunError, OPTION_LADDER, TRAN_FILE,
};

use crate::collect::collect;
use crate::op_policy::{powered, prepare, Prepared};
use crate::{DiagCode, Diagnostic, OpResult, Severity};

/// A transient run takes longer than an operating point.
pub const TRAN_TIMEOUT: Duration = Duration::from_secs(180);

/// Upper bound on recorded points.
pub const MAX_TRAN_POINTS: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TranConfig {
    /// End time, seconds.
    pub t_stop: f64,
    /// Distance between recorded points, seconds.
    pub t_step: f64,
    /// Switch the sources on at t = 0, rising linearly over this many seconds, with every
    /// capacitor and inductor starting empty. The loads come on once the sources are up (linearly
    /// between two and three times the ramp). `None`: start from the steady state.
    pub startup_ramp: Option<f64>,
    /// Loads follow their profiles (otherwise their parameters are constant).
    pub use_profiles: bool,
}

impl TranConfig {
    /// Number of recorded points, or `None` when the configuration is unusable.
    pub fn points(&self) -> Option<usize> {
        let ok = [self.t_stop, self.t_step]
            .iter()
            .all(|x| x.is_finite() && *x > 0.0)
            && self.t_step <= self.t_stop
            && self.startup_ramp.is_none_or(|r| r.is_finite() && r >= 0.0);
        if !ok {
            return None;
        }
        let n = (self.t_stop / self.t_step).round() as usize + 1;
        (n <= MAX_TRAN_POINTS).then_some(n)
    }
}

/// Result of a transient run: one operating point per recorded time.
#[derive(Debug, Clone, Default)]
pub struct TranResult {
    pub times: Vec<f64>,
    /// Block quantities at each time, the same shape as an `.op` result.
    pub points: Vec<OpResult>,
    pub diagnostics: Vec<Diagnostic>,
    pub elapsed_ms: f64,
    pub engine: Option<crate::EngineKind>,
}

impl TranResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

fn failed(code: DiagCode, detail: Option<String>) -> TranResult {
    let mut d = Diagnostic::new(Severity::Error, code);
    d.detail = detail;
    TranResult {
        diagnostics: vec![d],
        ..TranResult::default()
    }
}

/// Simulates `project` over `[0, t_stop]`. Formulas are resolved first; an unpowered input or an
/// invalid configuration is reported without starting ngspice.
pub fn run_tran(project: &Project, cfg: &TranConfig, control: &RunControl) -> TranResult {
    let Some(ng) = Ngspice::locate() else {
        return failed(DiagCode::NgspiceUnavailable, None);
    };
    run_tran_with(project, cfg, &ng, control)
}

/// What an engine gives back for a prepared project: the curves and, when it stopped early or
/// failed, why. Curves computed before a failure are kept.
pub(crate) struct Traced {
    pub times: Vec<f64>,
    pub points: Vec<OpResult>,
    pub error: Option<Diagnostic>,
}

/// What an engine does for the transient policy: simulate a project that is ready (formulas
/// resolved, checks passed, blocks without supply switched off).
pub(crate) trait TranBackend {
    fn simulate(&self, project: &Project, cfg: &TranConfig) -> Traced;
}

/// A transient run, whatever runs the circuit: the configuration is checked, blocks that no
/// source reaches are switched off, formulas are resolved and the scheme checked; then `backend`
/// simulates. The rules and the diagnostics live here once.
pub(crate) fn transient(
    project: &Project,
    cfg: &TranConfig,
    backend: &dyn TranBackend,
) -> TranResult {
    let start = Instant::now();
    if cfg.points().is_none() {
        return failed(DiagCode::TranConfigInvalid, None);
    }
    let (project, mut diagnostics) = match prepare(&powered(project).0) {
        Prepared::Ready(p, d) => (*p, d),
        Prepared::Done(diagnostics) => {
            return TranResult {
                diagnostics,
                ..TranResult::default()
            }
        }
    };
    let traced = backend.simulate(&project, cfg);
    diagnostics.extend(traced.error);
    TranResult {
        times: traced.times,
        points: traced.points,
        diagnostics,
        elapsed_ms: start.elapsed().as_secs_f64() * 1e3,
        engine: None,
    }
}

/// ngspice as the engine behind the transient policy.
struct NgspiceTran<'a> {
    ngspice: &'a Ngspice,
    control: &'a RunControl,
}

impl TranBackend for NgspiceTran<'_> {
    fn simulate(&self, project: &Project, cfg: &TranConfig) -> Traced {
        let netlist: Netlist = build_with(
            project,
            cfg.startup_ramp,
            cfg.use_profiles.then_some(cfg.t_stop),
        );
        let mut out = Traced {
            times: Vec::new(),
            points: Vec::new(),
            error: None,
        };
        for options in OPTION_LADDER {
            let text = self.ngspice.run_for_file(
                &netlist.render_tran(cfg.t_step, cfg.t_stop, cfg.startup_ramp.is_some(), options),
                TRAN_FILE,
                TRAN_TIMEOUT,
                self.control,
            );
            let error = |code: DiagCode, detail: Option<String>| {
                let mut d = Diagnostic::new(Severity::Error, code);
                d.detail = detail;
                Some(d)
            };
            match text {
                Ok(text) => {
                    out.error = None;
                    match parse_tran(&text) {
                        Some((times, rows)) => {
                            out.points = rows
                                .iter()
                                .map(|values| {
                                    let mut point = OpResult::default();
                                    collect(project, &netlist.circuit, values, &mut point);
                                    point
                                })
                                .collect();
                            out.times = times;
                        }
                        None => {
                            out.error = error(
                                DiagCode::SimulationFailed,
                                Some("unreadable transient output".into()),
                            );
                        }
                    }
                    break;
                }
                Err(RunError::Cancelled) => {
                    out.error = error(DiagCode::SimulationCancelled, None);
                    break;
                }
                Err(RunError::Timeout) => {
                    out.error = error(DiagCode::SimulationTimeout, None);
                    break;
                }
                Err(RunError::Io(e)) => {
                    out.error = error(DiagCode::SimulationFailed, Some(e.to_string()));
                    break;
                }
                Err(RunError::Failed { log }) => {
                    out.error = error(DiagCode::SimulationFailed, Some(log));
                }
            }
        }
        out
    }
}

pub(crate) fn run_tran_with(
    project: &Project,
    cfg: &TranConfig,
    ngspice: &Ngspice,
    control: &RunControl,
) -> TranResult {
    transient(project, cfg, &NgspiceTran { ngspice, control })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_points_and_limits() {
        let cfg = |t_stop, t_step| TranConfig {
            t_stop,
            t_step,
            startup_ramp: None,
            use_profiles: false,
        };
        assert_eq!(cfg(1.0, 0.1).points(), Some(11));
        assert_eq!(cfg(1.0, 1.0).points(), Some(2));
        assert_eq!(cfg(1.0, 0.0).points(), None);
        assert_eq!(cfg(1.0, 2.0).points(), None);
        assert_eq!(cfg(f64::NAN, 0.1).points(), None);
        assert_eq!(cfg(1.0, 1.0 / 10_000.0).points(), None, "too many points");
        let bad_ramp = TranConfig {
            startup_ramp: Some(-1.0),
            ..cfg(1.0, 0.1)
        };
        assert_eq!(bad_ramp.points(), None);
    }

    /// A backend that records whether it was asked and answers with a fixed error.
    struct Fake(std::cell::Cell<bool>);

    impl TranBackend for Fake {
        fn simulate(&self, _: &Project, _: &TranConfig) -> Traced {
            self.0.set(true);
            Traced {
                times: vec![0.0],
                points: vec![OpResult::default()],
                error: Some(Diagnostic::new(
                    Severity::Error,
                    DiagCode::SimulationTimeout,
                )),
            }
        }
    }

    #[test]
    fn the_policy_stops_before_the_engine_on_a_bad_config_or_an_empty_project() {
        let cfg = TranConfig {
            t_stop: 1.0,
            t_step: 0.1,
            startup_ramp: None,
            use_profiles: false,
        };
        let backend = Fake(std::cell::Cell::new(false));
        let project = Project::default();
        let bad = TranConfig {
            t_step: 0.0,
            ..cfg.clone()
        };
        let r = transient(&project, &bad, &backend);
        assert_eq!(r.diagnostics[0].code, DiagCode::TranConfigInvalid);
        assert!(
            !backend.0.get(),
            "an invalid configuration never reaches the engine"
        );

        // An empty project has nothing to calculate: also no engine.
        let r = transient(&project, &cfg, &backend);
        assert!(!backend.0.get());
        assert!(r.times.is_empty());
    }
}
