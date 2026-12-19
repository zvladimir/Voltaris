//! Quasi-static timeline: a run with one operating point per instant becomes power, current and
//! voltage curves, the energy used by every block and the peaks.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use voltaris_engine::runs::{CaseState, RunResult};
use voltaris_engine::BlockResult;
use voltaris_model::{Quantity, Uuid};

/// A curve over the timeline instants. `block` is `None` for the whole system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Series {
    pub block: Option<Uuid>,
    pub quantity: Quantity,
    pub values: Vec<f64>,
}

/// Energy over the whole timeline, in joules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Energy {
    pub block: Option<Uuid>,
    /// `PIn` / `PLoss` for a block (energy it takes in, energy it wastes);
    /// `PSources` / `PLoads` / `PLoss` for the system.
    pub quantity: Quantity,
    pub joules: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Peak {
    pub block: Option<Uuid>,
    pub quantity: Quantity,
    /// Largest absolute value.
    pub value: f64,
    pub t: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Timeline {
    /// Seconds; equal neighbours mark an instantaneous change in the profiles.
    pub times: Vec<f64>,
    pub series: Vec<Series>,
    pub energy: Vec<Energy>,
    pub peaks: Vec<Peak>,
    /// Instants that did not finish or failed; they are left out of everything above.
    pub missing: u32,
}

/// Trapezoid integral of `values` over `times`.
pub fn integrate(times: &[f64], values: &[f64]) -> f64 {
    times
        .windows(2)
        .zip(values.windows(2))
        .map(|(t, v)| (t[1] - t[0]) * (v[0] + v[1]) / 2.0)
        .sum()
}

fn block_value(r: &BlockResult, q: Quantity) -> Option<f64> {
    match q {
        Quantity::VIn => r.v_in,
        Quantity::VOut => r.v_out,
        Quantity::IIn => r.i_in,
        Quantity::IOut => r.i_out,
        Quantity::PIn => r.p_in,
        Quantity::POut => r.p_out,
        Quantity::PLoss => r.p_loss,
        Quantity::PSources | Quantity::PLoads => None,
    }
}

const BLOCK_QUANTITIES: [Quantity; 7] = [
    Quantity::VIn,
    Quantity::VOut,
    Quantity::IIn,
    Quantity::IOut,
    Quantity::PIn,
    Quantity::POut,
    Quantity::PLoss,
];

/// Curves, energy and peaks of a timeline run; `None` if the run is not a timeline.
pub fn timeline(run: &RunResult) -> Option<Timeline> {
    if run.times.is_empty() || run.times.len() != run.cases.len() {
        return None;
    }
    // Only finished instants with a result take part.
    let usable: Vec<(f64, &voltaris_engine::OpResult)> = run
        .times
        .iter()
        .zip(&run.cases)
        .filter(|(_, c)| c.state == CaseState::Done)
        .filter_map(|(t, c)| c.result.as_ref().map(|r| (*t, r)))
        .collect();
    let missing = (run.cases.len() - usable.len()) as u32;
    Some(build(&usable, missing))
}

/// The curves of a transient simulation, in the same form as a quasi-static timeline.
pub fn transient_timeline(result: &voltaris_engine::TranResult) -> Timeline {
    let usable: Vec<(f64, &voltaris_engine::OpResult)> =
        result.times.iter().copied().zip(&result.points).collect();
    build(&usable, 0)
}

fn build(usable: &[(f64, &voltaris_engine::OpResult)], missing: u32) -> Timeline {
    let times: Vec<f64> = usable.iter().map(|(t, _)| *t).collect();

    let mut series = Vec::new();
    for (q, pick) in [
        (
            Quantity::PSources,
            (|r: &voltaris_engine::OpResult| r.summary.p_sources) as fn(&_) -> f64,
        ),
        (Quantity::PLoads, |r| r.summary.p_loads),
        (Quantity::PLoss, |r| r.summary.p_loss),
    ] {
        series.push(Series {
            block: None,
            quantity: q,
            values: usable.iter().map(|(_, r)| pick(r)).collect(),
        });
    }
    let blocks: BTreeSet<Uuid> = usable
        .iter()
        .flat_map(|(_, r)| r.blocks.keys().copied())
        .collect();
    for block in &blocks {
        for q in BLOCK_QUANTITIES {
            // A quantity a block does not have (a load has no output) is skipped entirely.
            let values: Option<Vec<f64>> = usable
                .iter()
                .map(|(_, r)| r.blocks.get(block).and_then(|b| block_value(b, q)))
                .collect();
            if let Some(values) = values {
                series.push(Series {
                    block: Some(*block),
                    quantity: q,
                    values,
                });
            }
        }
    }

    let energy = series
        .iter()
        .filter(|s| match s.block {
            None => true,
            Some(_) => matches!(s.quantity, Quantity::PIn | Quantity::PLoss),
        })
        .map(|s| Energy {
            block: s.block,
            quantity: s.quantity,
            joules: integrate(&times, &s.values),
        })
        .collect();

    let peaks = series
        .iter()
        .filter(|s| match s.block {
            None => matches!(s.quantity, Quantity::PSources | Quantity::PLoads),
            Some(_) => matches!(s.quantity, Quantity::IIn | Quantity::IOut | Quantity::PIn),
        })
        .filter_map(|s| {
            let (i, v) = s
                .values
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
            Some(Peak {
                block: s.block,
                quantity: s.quantity,
                value: v.abs(),
                t: times[i],
            })
        })
        .collect();

    Timeline {
        times,
        series,
        energy,
        peaks,
        missing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voltaris_engine::runs::{CaseResult, Sweep};
    use voltaris_engine::{OpResult, Summary};

    fn case(state: CaseState, result: Option<OpResult>, t: f64) -> CaseResult {
        CaseResult {
            values: vec![t],
            state,
            attempts: 1,
            error: None,
            result,
        }
    }

    fn point(load: Uuid, src: Uuid, p_load: f64, p_src: f64) -> OpResult {
        let mut r = OpResult {
            summary: Summary {
                p_sources: p_src,
                p_loads: p_load,
                p_loss: p_src - p_load,
                eta: Some(p_load / p_src),
            },
            ..OpResult::default()
        };
        r.blocks.insert(
            load,
            BlockResult {
                v_in: Some(5.0),
                i_in: Some(p_load / 5.0),
                p_in: Some(p_load),
                ..BlockResult::default()
            },
        );
        r.blocks.insert(
            src,
            BlockResult {
                v_out: Some(5.1),
                i_out: Some(p_src / 5.1),
                p_in: Some(p_src),
                p_out: Some(p_src * 0.98),
                p_loss: Some(p_src * 0.02),
                ..BlockResult::default()
            },
        );
        r
    }

    fn run(times: Vec<f64>, cases: Vec<CaseResult>) -> RunResult {
        RunResult {
            id: Uuid::new_v4(),
            created: 0.0,
            engine: "ngspice".into(),
            model_hash: String::new(),
            sweep: Sweep::default(),
            times,
            cases,
        }
    }

    #[test]
    fn energy_is_the_area_under_the_power_curve_and_jumps_add_no_width() {
        let (load, src) = (Uuid::new_v4(), Uuid::new_v4());
        // 2 W for 1 s, a jump, then 10 W for 1 s.
        let times = vec![0.0, 1.0, 1.0, 2.0];
        let watts = [2.0, 2.0, 10.0, 10.0];
        let cases = watts
            .iter()
            .zip(&times)
            .map(|(&p, &t)| case(CaseState::Done, Some(point(load, src, p, p * 1.1)), t))
            .collect();
        let tl = timeline(&run(times, cases)).unwrap();
        let energy = |block: Option<Uuid>, q| {
            tl.energy
                .iter()
                .find(|e| e.block == block && e.quantity == q)
                .unwrap()
                .joules
        };
        assert!((energy(None, Quantity::PLoads) - 12.0).abs() < 1e-12);
        assert!((energy(None, Quantity::PSources) - 13.2).abs() < 1e-12);
        assert!((energy(Some(load), Quantity::PIn) - 12.0).abs() < 1e-12);
        assert!((energy(Some(src), Quantity::PLoss) - 13.2 * 0.02).abs() < 1e-9);
        assert_eq!(tl.missing, 0);
    }

    #[test]
    fn peaks_report_the_largest_value_and_when() {
        let (load, src) = (Uuid::new_v4(), Uuid::new_v4());
        let times = vec![0.0, 1.0, 2.0];
        let cases = [1.0, 7.0, 3.0]
            .iter()
            .zip(&times)
            .map(|(&p, &t)| case(CaseState::Done, Some(point(load, src, p, p * 1.1)), t))
            .collect();
        let tl = timeline(&run(times, cases)).unwrap();
        let peak = |block, q| {
            tl.peaks
                .iter()
                .find(|p| p.block == block && p.quantity == q)
                .unwrap()
        };
        assert_eq!(
            (
                peak(None, Quantity::PLoads).value,
                peak(None, Quantity::PLoads).t
            ),
            (7.0, 1.0)
        );
        let i = peak(Some(load), Quantity::IIn);
        assert!((i.value - 7.0 / 5.0).abs() < 1e-12 && i.t == 1.0);
    }

    #[test]
    fn quantities_a_block_lacks_are_skipped_and_failed_instants_are_left_out() {
        let (load, src) = (Uuid::new_v4(), Uuid::new_v4());
        let times = vec![0.0, 1.0, 2.0];
        let cases = vec![
            case(CaseState::Done, Some(point(load, src, 1.0, 1.1)), 0.0),
            case(CaseState::Timeout, None, 1.0),
            case(CaseState::Done, Some(point(load, src, 3.0, 3.3)), 2.0),
        ];
        let tl = timeline(&run(times, cases)).unwrap();
        assert_eq!(tl.times, [0.0, 2.0]);
        assert_eq!(tl.missing, 1);
        let has = |b, q| {
            tl.series
                .iter()
                .any(|s| s.block == Some(b) && s.quantity == q)
        };
        assert!(
            has(load, Quantity::IIn) && !has(load, Quantity::IOut) && !has(load, Quantity::PLoss)
        );
        assert!(has(src, Quantity::PLoss));
        assert!(tl.series.iter().all(|s| s.values.len() == 2));
    }

    #[test]
    fn a_sweep_is_not_a_timeline() {
        assert!(timeline(&run(Vec::new(), Vec::new())).is_none());
    }

    #[test]
    fn integrate_is_trapezoidal() {
        assert_eq!(integrate(&[0.0, 2.0, 3.0], &[0.0, 4.0, 4.0]), 4.0 + 4.0);
        assert_eq!(integrate(&[0.0], &[5.0]), 0.0);
    }
}
