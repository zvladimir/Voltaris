//! Transient metrics: voltage dips and overshoot, settling time, peak (inrush) currents.

use serde::{Deserialize, Serialize};
use voltaris_model::Uuid;

use crate::{Quantity, Timeline};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct VoltageMetric {
    pub block: Uuid,
    /// `VIn` or `VOut`.
    pub quantity: Quantity,
    /// Value at the first and at the last point.
    pub start: f64,
    pub end: f64,
    pub min: f64,
    pub t_min: f64,
    pub max: f64,
    pub t_max: f64,
    /// How far the voltage fell below its start value (0 when it never did).
    pub drop: f64,
    /// How far it rose above its final value after its lowest point (0 when it never did).
    /// For a rail that starts up this is the classic overshoot.
    pub overshoot: f64,
    /// Time after which the voltage stays within 2 % (at least 1 mV) of its final value;
    /// `None` when it has not settled for at least two points before the end.
    pub settle: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CurrentMetric {
    pub block: Uuid,
    /// `IIn` or `IOut`.
    pub quantity: Quantity,
    /// Largest absolute value and when it happens.
    pub peak: f64,
    pub t_peak: f64,
    /// Value at the last point.
    pub end: f64,
    /// `peak / |end|`: how much larger the peak is than the final current (inrush factor).
    pub ratio: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TranMetrics {
    pub voltages: Vec<VoltageMetric>,
    pub currents: Vec<CurrentMetric>,
}

/// Fraction of the final value that counts as "settled".
const SETTLE_BAND: f64 = 0.02;
/// Smallest band, so that a rail settling at 0 V can still settle.
const SETTLE_MIN: f64 = 1e-3;

fn voltage(block: Uuid, quantity: Quantity, times: &[f64], v: &[f64]) -> Option<VoltageMetric> {
    let (start, end) = (*v.first()?, *v.last()?);
    let at = |pick: fn(f64, f64) -> bool| {
        let mut best = 0;
        for (i, x) in v.iter().enumerate() {
            if pick(*x, v[best]) {
                best = i;
            }
        }
        (v[best], times[best])
    };
    let (min, t_min) = at(|a, b| a < b);
    let (max, t_max) = at(|a, b| a > b);
    // Overshoot only counts after the lowest point; the level before a dip is not an overshoot.
    let i_min = v.iter().position(|x| *x == min).unwrap_or(0);
    let after_min = v[i_min..].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let band = (SETTLE_BAND * end.abs()).max(SETTLE_MIN);
    let settle = match v.iter().rposition(|x| (x - end).abs() > band) {
        None => Some(times[0]),
        Some(i) if i + 2 < v.len() => Some(times[i + 1]),
        Some(_) => None,
    };
    Some(VoltageMetric {
        block,
        quantity,
        start,
        end,
        min,
        t_min,
        max,
        t_max,
        drop: (start - min).max(0.0),
        overshoot: (after_min - end).max(0.0),
        settle,
    })
}

/// Metrics of every block voltage and current in a transient timeline.
pub fn metrics(tl: &Timeline) -> TranMetrics {
    let mut out = TranMetrics::default();
    for s in &tl.series {
        let Some(block) = s.block else { continue };
        match s.quantity {
            Quantity::VIn | Quantity::VOut => {
                out.voltages
                    .extend(voltage(block, s.quantity, &tl.times, &s.values));
            }
            Quantity::IIn | Quantity::IOut => {
                let Some(&end) = s.values.last() else {
                    continue;
                };
                let Some((i, peak)) = s
                    .values
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
                else {
                    continue;
                };
                out.currents.push(CurrentMetric {
                    block,
                    quantity: s.quantity,
                    peak: peak.abs(),
                    t_peak: tl.times[i],
                    end,
                    ratio: (end.abs() > 1e-9).then(|| peak.abs() / end.abs()),
                });
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Series;

    fn timeline(times: Vec<f64>, series: Vec<(Quantity, Vec<f64>)>, block: Uuid) -> Timeline {
        Timeline {
            times,
            series: series
                .into_iter()
                .map(|(quantity, values)| Series {
                    block: Some(block),
                    quantity,
                    values,
                })
                .collect(),
            energy: Vec::new(),
            peaks: Vec::new(),
            missing: 0,
        }
    }

    #[test]
    fn a_load_step_droop_and_its_recovery() {
        // 11.9 V, a step at 1 ms pulls it down to 11.0 V, then it recovers to 11.4 V.
        let times: Vec<f64> = (0..=40).map(|i| f64::from(i) * 50e-6).collect();
        let v: Vec<f64> = times
            .iter()
            .map(|&t| {
                if t < 1e-3 {
                    11.9
                } else {
                    11.4 - 0.4 * (-(t - 1e-3) / 200e-6f64).exp()
                }
            })
            .collect();
        let block = Uuid::new_v4();
        let m = metrics(&timeline(times.clone(), vec![(Quantity::VIn, v)], block));
        let d = &m.voltages[0];
        assert_eq!((d.start, d.max, d.t_max), (11.9, 11.9, 0.0));
        assert!((d.min - 11.0).abs() < 1e-9 && (d.t_min - 1e-3).abs() < 1e-12);
        assert!((d.drop - 0.9).abs() < 1e-9);
        assert_eq!(
            d.overshoot, 0.0,
            "recovering towards the end value is not an overshoot"
        );
        assert!(
            d.settle.is_some_and(|t| t > 1e-3 && t < 2e-3),
            "{:?}",
            d.settle
        );
    }

    #[test]
    fn settling_time_is_when_the_value_enters_the_band_for_good() {
        let times: Vec<f64> = (0..=10).map(f64::from).collect();
        // Ends at 10; enters the 2 % band (9.8 .. 10.2) at t = 6 and stays.
        let v = [0.0, 3.0, 6.0, 9.0, 9.5, 9.7, 9.9, 10.1, 9.95, 10.0, 10.0];
        let block = Uuid::new_v4();
        let m = metrics(&timeline(
            times.clone(),
            vec![(Quantity::VOut, v.to_vec())],
            block,
        ));
        assert_eq!(m.voltages[0].settle, Some(6.0));
        assert_eq!(
            m.voltages[0].drop, 0.0,
            "a rail that starts at 0 V never drops"
        );
        assert!((m.voltages[0].overshoot - 0.1).abs() < 1e-12);

        // Never settles: still outside the band at the last point's neighbour... and the end itself.
        let wobble = [0.0, 10.0, 0.0, 10.0, 0.0, 10.0, 0.0, 10.0, 0.0, 10.0, 5.0];
        let m = metrics(&timeline(
            times.clone(),
            vec![(Quantity::VOut, wobble.to_vec())],
            block,
        ));
        assert_eq!(m.voltages[0].settle, None);
        // Constant from the start: settled immediately.
        let m = metrics(&timeline(
            times,
            vec![(Quantity::VIn, vec![3.3; 11])],
            block,
        ));
        assert_eq!(m.voltages[0].settle, Some(0.0));
    }

    #[test]
    fn inrush_peak_and_its_ratio_to_the_final_current() {
        let times = vec![0.0, 1e-3, 2e-3, 3e-3];
        let block = Uuid::new_v4();
        let m = metrics(&timeline(
            times,
            vec![(Quantity::IIn, vec![0.0, -5.0, 1.0, 0.5])],
            block,
        ));
        let c = &m.currents[0];
        assert_eq!((c.peak, c.t_peak, c.end), (5.0, 1e-3, 0.5));
        assert_eq!(c.ratio, Some(10.0));
        let zero = metrics(&timeline(
            vec![0.0, 1.0],
            vec![(Quantity::IOut, vec![2.0, 0.0])],
            block,
        ));
        assert_eq!(
            zero.currents[0].ratio, None,
            "no ratio without a final current"
        );
    }

    #[test]
    fn system_series_and_powers_are_ignored() {
        let block = Uuid::new_v4();
        let mut tl = timeline(vec![0.0, 1.0], vec![(Quantity::PIn, vec![1.0, 2.0])], block);
        tl.series.push(Series {
            block: None,
            quantity: Quantity::PLoads,
            values: vec![1.0, 2.0],
        });
        assert_eq!(metrics(&tl), TranMetrics::default());
    }
}
