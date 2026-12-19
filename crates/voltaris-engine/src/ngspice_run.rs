//! The operating point with ngspice: options ladder, demand sweep, results per block.

use std::time::Duration;

use voltaris_model::Project;
use voltaris_ngspice::{
    build as build_netlist, build_demand, parse_raw, Netlist, Ngspice, Row, RunControl, RunError,
    OPTION_LADDER, SWEEP_FILE,
};

use crate::collect::collect;
use crate::op_policy::{operating_point, Backend, Demand, Plain};
use crate::{formula_diagnostic, DiagCode, Diagnostic, OpResult, Severity};

/// How long one ngspice run may take before it is killed.
pub(crate) const RUN_TIMEOUT: Duration = Duration::from_secs(30);

/// The netlist exactly as it is sent to ngspice on the first attempt (formulas resolved).
/// Fails with the formula problems when the project cannot be resolved.
pub fn netlist_text(project: &Project) -> Result<String, Vec<Diagnostic>> {
    let resolved = voltaris_model::resolve(project)
        .map_err(|d| d.iter().map(formula_diagnostic).collect::<Vec<_>>())?;
    Ok(build_netlist(&resolved.project).render(OPTION_LADDER[0]))
}

/// Computes the static operating point of the whole project with ngspice.
pub fn run_op(project: &Project) -> OpResult {
    run_op_controlled(project, &RunControl::default())
}

/// Like [`run_op`], but can be cancelled and observed through `control`.
pub(crate) fn run_op_controlled(project: &Project, control: &RunControl) -> OpResult {
    match Ngspice::locate() {
        Some(ng) => run_op_inner(project, &ng, control),
        None => OpResult {
            diagnostics: vec![Diagnostic::new(
                Severity::Error,
                DiagCode::NgspiceUnavailable,
            )],
            ..OpResult::default()
        },
    }
}

#[cfg(test)]
pub fn run_op_with(project: &Project, ngspice: &Ngspice) -> OpResult {
    run_op_inner(project, ngspice, &RunControl::default())
}

fn run_op_inner(project: &Project, ngspice: &Ngspice, control: &RunControl) -> OpResult {
    operating_point(project, &NgspiceBackend { ngspice, control })
}

/// ngspice as the engine behind the operating-point policy.
struct NgspiceBackend<'a> {
    ngspice: &'a Ngspice,
    control: &'a RunControl,
}

impl Backend for NgspiceBackend<'_> {
    fn plain(&self, project: &Project, base: &OpResult) -> Plain {
        let netlist = build_netlist(project);
        let mut result = base.clone();
        match run_ladder(project, &netlist, self.ngspice, self.control, &mut result) {
            Ok(values) => Plain {
                result,
                outcome: Ok(netlist.circuit.plausible(&values)),
            },
            Err(d) => Plain {
                result,
                outcome: Err(d),
            },
        }
    }

    fn follow_demand(&self, project: &Project, base: &OpResult) -> Demand {
        let netlist = build_demand(project);
        let collected = |values: &Row| {
            let mut result = base.clone();
            collect(project, &netlist.circuit, values, &mut result);
            result
        };
        match follow_demand(&netlist, self.ngspice, self.control) {
            Swept::Met(values) => Demand::Met(collected(&values)),
            Swept::Short { reached, end } => Demand::Short {
                reached,
                end: end.map(|values| collected(&values)),
            },
            Swept::Stopped(code) => Demand::Stopped(code),
            Swept::Untraced => Demand::Untraced,
        }
    }
}

/// Where following the loads' demand from zero to full got.
enum Swept {
    /// The working operating point at full demand.
    Met(Row),
    /// The working operating point ends at `reached` of the demand; `end` is the point at full
    /// demand the sweep jumped to, if it got there.
    Short { reached: f64, end: Option<Row> },
    /// Timed out or cancelled: not tried again.
    Stopped(DiagCode),
    /// No usable sweep (ngspice failed from the start).
    Untraced,
}

/// A net at least this high (V) that loses this share of its voltage in one step of the sweep
/// left the working operating point. Along it, one step of 1/20 changes a voltage by at most
/// about 18 % even when the end of the working range is exactly at full demand; past that end
/// the only solutions left are far away (a collapsed net, a current limit).
const JUMP_FLOOR: f64 = 1.0;
const JUMP_DROP: f64 = 0.25;

/// Sweeps the demand of every load from zero to full (`netlist` from [`build_demand`]),
/// each point starting from the one before. With no load the operating point is unique, so the
/// sweep follows the working one, the one a real scheme reaches as its loads come up. A sudden
/// drop of a net means the working operating point ended there: the supplies cannot give the
/// full demand.
fn follow_demand(netlist: &Netlist, ngspice: &Ngspice, control: &RunControl) -> Swept {
    let text = match ngspice.run_for_file(
        &netlist.render_demand_sweep(),
        SWEEP_FILE,
        RUN_TIMEOUT,
        control,
    ) {
        Ok(text) => text,
        Err(RunError::Timeout) => return Swept::Stopped(DiagCode::SimulationTimeout),
        Err(RunError::Cancelled) => return Swept::Stopped(DiagCode::SimulationCancelled),
        Err(_) => return Swept::Untraced,
    };
    let Some((scale, rows)) = parse_raw(&text, "v-sweep") else {
        return Swept::Untraced;
    };
    let nets: Vec<&String> = netlist.circuit.nets.values().collect();
    for i in 1..rows.len() {
        let jumped = nets.iter().any(|net| {
            let (Some(&before), Some(&after)) = (rows[i - 1].get(*net), rows[i].get(*net)) else {
                return false;
            };
            before >= JUMP_FLOOR && after < (1.0 - JUMP_DROP) * before
        });
        if jumped {
            let complete = scale.last().is_some_and(|k| *k > 1.0 - 1e-9);
            return Swept::Short {
                reached: scale[i - 1],
                end: complete.then(|| rows[rows.len() - 1].clone()),
            };
        }
    }
    match scale.last() {
        Some(k) if *k > 1.0 - 1e-9 => Swept::Met(rows[rows.len() - 1].clone()),
        // The sweep stopped before full demand: Newton found nothing past that point.
        Some(k) => Swept::Short {
            reached: *k,
            end: None,
        },
        None => Swept::Untraced,
    }
}

/// Runs `netlist` with each set of options until one converges and collects the result. Returns
/// the values ngspice found, or why it found none.
fn run_ladder(
    project: &Project,
    netlist: &Netlist,
    ngspice: &Ngspice,
    control: &RunControl,
    result: &mut OpResult,
) -> Result<Row, Diagnostic> {
    let mut failure = None;
    for options in OPTION_LADDER {
        result.attempts += 1;
        match ngspice.run_controlled(&netlist.render(options), RUN_TIMEOUT, control) {
            Ok(values) => {
                collect(project, &netlist.circuit, &values, result);
                return Ok(values);
            }
            // A hung simulator is not retried with other options.
            Err(RunError::Timeout) => {
                failure = Some(Diagnostic::new(
                    Severity::Error,
                    DiagCode::SimulationTimeout,
                ));
                break;
            }
            Err(RunError::Cancelled) => {
                failure = Some(Diagnostic::new(
                    Severity::Error,
                    DiagCode::SimulationCancelled,
                ));
                break;
            }
            Err(RunError::Io(e)) => {
                let mut d = Diagnostic::new(Severity::Error, DiagCode::SimulationFailed);
                d.detail = Some(e.to_string());
                failure = Some(d);
                break;
            }
            Err(RunError::Failed { log }) => {
                let mut d = Diagnostic::new(Severity::Error, DiagCode::SimulationFailed);
                d.detail = Some(log);
                failure = Some(d);
            }
        }
    }
    Err(failure.expect("the option ladder is not empty"))
}
