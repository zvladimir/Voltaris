//! Load profiles: how a load's power or current changes in time.
//!
//! Every shape is turned into one canonical form, a [`Waveform`]: a list of `(time, value)`
//! points joined by straight lines. A jump is two points with the same time. That one form is
//! used for plotting, for the quasi-static timeline, for integrating energy and for the
//! piecewise-linear source of a transient simulation.

use serde::{Deserialize, Serialize};

use crate::{ModelError, Uuid};

/// What the profile value is: it replaces the `power` or the `current` parameter of the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ProfileQuantity {
    Power,
    Current,
}

impl ProfileQuantity {
    /// Parameter of a load block that the profile drives.
    pub fn param(self) -> &'static str {
        match self {
            Self::Power => "power",
            Self::Current => "current",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Interpolation {
    /// The value holds until the next point.
    Step,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProfilePoint {
    /// Seconds from the start.
    pub t: f64,
    pub value: f64,
}

/// A named level of a state profile (`sleep`, `active`, `peak`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ProfileState {
    pub name: String,
    pub value: f64,
}

/// The machine stays `duration` seconds in `state` (an index into `states`), then moves on.
/// (`u32`, not `usize`: the type is exported to the frontend.)
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct StateStep {
    pub state: u32,
    pub duration: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ProfileShape {
    Constant {
        value: f64,
    },
    Table {
        points: Vec<ProfilePoint>,
        interpolation: Interpolation,
    },
    /// `high` for the first `duty` of every `period`, else `low`; `low` until `delay`.
    Periodic {
        period: f64,
        duty: f64,
        low: f64,
        high: f64,
        delay: f64,
    },
    /// States with transitions: a sequence of (state, duration), optionally repeated.
    States {
        states: Vec<ProfileState>,
        sequence: Vec<StateStep>,
        repeat: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LoadProfile {
    pub id: Uuid,
    pub name: String,
    pub quantity: ProfileQuantity,
    pub shape: ProfileShape,
}

/// Upper bound on points of one waveform (a periodic profile over a long horizon).
pub const MAX_WAVEFORM_POINTS: usize = 200_000;

/// `(time, value)` points, sorted by time; equal times mark a jump.
#[derive(Debug, Clone, PartialEq)]
pub struct Waveform {
    pub points: Vec<(f64, f64)>,
}

impl Waveform {
    /// Value at `t`. At a jump `after` picks the value after it, otherwise the one before.
    /// Outside the points the first / last value holds.
    pub fn at(&self, t: f64, after: bool) -> f64 {
        let pts = &self.points;
        let (Some(first), Some(last)) = (pts.first(), pts.last()) else {
            return 0.0;
        };
        let hi = pts.partition_point(|p| if after { p.0 <= t } else { p.0 < t });
        if hi == 0 {
            return first.1;
        }
        if hi == pts.len() {
            return last.1;
        }
        let (a, b) = (pts[hi - 1], pts[hi]);
        if b.0 == a.0 {
            return if after { b.1 } else { a.1 };
        }
        a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)
    }

    /// Times where the waveform jumps (two points at one time with different values).
    pub fn jumps(&self) -> Vec<f64> {
        let mut out: Vec<f64> = self
            .points
            .windows(2)
            .filter(|w| w[0].0 == w[1].0 && w[0].1 != w[1].1)
            .map(|w| w[0].0)
            .collect();
        out.dedup();
        out
    }

    /// Whether any part rises or falls gradually (needs sampling between the points).
    pub fn has_slopes(&self) -> bool {
        self.points
            .windows(2)
            .any(|w| w[0].0 != w[1].0 && w[0].1 != w[1].1)
    }

    /// Integral over `[0, end]` (trapezoids; exact for these shapes).
    pub fn integral(&self, end: f64) -> f64 {
        let mut sum = 0.0;
        let mut prev: Option<(f64, f64)> = None;
        for &p in &self.points {
            if p.0 > end {
                let a = prev.unwrap_or(p);
                sum += (end - a.0).max(0.0) * (a.1 + self.at(end, false)) / 2.0;
                return sum;
            }
            if let Some(a) = prev {
                sum += (p.0 - a.0) * (a.1 + p.1) / 2.0;
            }
            prev = Some(p);
        }
        // Past the last point the last value holds.
        if let Some(a) = prev {
            sum += (end - a.0).max(0.0) * a.1;
        }
        sum
    }
}

fn finite_nonneg(x: f64) -> bool {
    x.is_finite() && x >= 0.0
}

impl LoadProfile {
    /// Checks the shape: finite non-negative values, increasing times, positive durations.
    pub fn validate(&self) -> Result<(), ModelError> {
        let ok = match &self.shape {
            ProfileShape::Constant { value } => finite_nonneg(*value),
            ProfileShape::Table { points, .. } => {
                !points.is_empty()
                    && points
                        .iter()
                        .all(|p| finite_nonneg(p.t) && finite_nonneg(p.value))
                    && points.windows(2).all(|w| w[0].t < w[1].t)
            }
            ProfileShape::Periodic {
                period,
                duty,
                low,
                high,
                delay,
            } => {
                period.is_finite()
                    && *period > 0.0
                    && (0.0..=1.0).contains(duty)
                    && finite_nonneg(*low)
                    && finite_nonneg(*high)
                    && finite_nonneg(*delay)
            }
            ProfileShape::States {
                states, sequence, ..
            } => {
                !states.is_empty()
                    && !sequence.is_empty()
                    && states.iter().all(|s| finite_nonneg(s.value))
                    && sequence.iter().all(|s| {
                        (s.state as usize) < states.len()
                            && s.duration.is_finite()
                            && s.duration > 0.0
                    })
            }
        };
        if ok {
            Ok(())
        } else {
            Err(ModelError::BadProfile)
        }
    }

    /// The waveform from 0 to `horizon` seconds.
    pub fn waveform(&self, horizon: f64) -> Result<Waveform, ModelError> {
        self.validate()?;
        if !(horizon.is_finite() && horizon > 0.0) {
            return Err(ModelError::BadProfile);
        }
        let mut pts: Vec<(f64, f64)> = Vec::new();
        let too_long = |n: usize| n > MAX_WAVEFORM_POINTS;
        match &self.shape {
            ProfileShape::Constant { value } => pts = vec![(0.0, *value), (horizon, *value)],
            ProfileShape::Table {
                points,
                interpolation,
            } => {
                let mut p = points.clone();
                if p[0].t > 0.0 {
                    p.insert(
                        0,
                        ProfilePoint {
                            t: 0.0,
                            value: p[0].value,
                        },
                    );
                }
                for (i, point) in p.iter().enumerate() {
                    if point.t > horizon {
                        // Cut at the horizon with the value the shape has there.
                        let v = match interpolation {
                            Interpolation::Step => p[i - 1].value,
                            Interpolation::Linear => {
                                let a = p[i - 1];
                                a.value
                                    + (point.value - a.value) * (horizon - a.t) / (point.t - a.t)
                            }
                        };
                        pts.push((horizon, v));
                        break;
                    }
                    if *interpolation == Interpolation::Step {
                        if let Some(prev) = pts.last().copied() {
                            pts.push((point.t, prev.1));
                        }
                    }
                    pts.push((point.t, point.value));
                }
                if pts.last().is_some_and(|l| l.0 < horizon) {
                    let v = pts.last().map_or(0.0, |l| l.1);
                    pts.push((horizon, v));
                }
            }
            ProfileShape::Periodic {
                period,
                duty,
                low,
                high,
                delay,
            } => {
                pts.push((0.0, *low));
                let mut start = *delay;
                while start < horizon {
                    let end = (start + duty * period).min(horizon);
                    pts.push((start, *low));
                    pts.push((start, *high));
                    pts.push((end, *high));
                    pts.push((end, *low));
                    start += period;
                    if too_long(pts.len()) {
                        return Err(ModelError::BadProfile);
                    }
                }
                pts.push((horizon, *low));
            }
            ProfileShape::States {
                states,
                sequence,
                repeat,
            } => {
                let mut t = 0.0;
                'outer: loop {
                    for step in sequence {
                        let v = states[step.state as usize].value;
                        pts.push((t, v));
                        t += step.duration;
                        pts.push((t.min(horizon), v));
                        if t >= horizon {
                            break 'outer;
                        }
                        if too_long(pts.len()) {
                            return Err(ModelError::BadProfile);
                        }
                    }
                    if !*repeat {
                        break;
                    }
                }
                if pts.last().is_some_and(|l| l.0 < horizon) {
                    let v = pts.last().map_or(0.0, |l| l.1);
                    pts.push((horizon, v));
                }
            }
        }
        // Keep time non-decreasing and drop points that add nothing.
        pts.dedup();
        Ok(Waveform { points: pts })
    }

    /// A horizon that shows the profile once (or ten periods of a repeating one).
    pub fn natural_horizon(&self) -> f64 {
        let h = match &self.shape {
            ProfileShape::Constant { .. } => 1.0,
            ProfileShape::Table { points, .. } => points.last().map_or(1.0, |p| p.t),
            ProfileShape::Periodic { period, delay, .. } => delay + 10.0 * period,
            ProfileShape::States {
                sequence, repeat, ..
            } => {
                let one: f64 = sequence.iter().map(|s| s.duration).sum();
                if *repeat {
                    3.0 * one
                } else {
                    one
                }
            }
        };
        if h > 0.0 {
            h
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(shape: ProfileShape) -> LoadProfile {
        LoadProfile {
            id: Uuid::new_v4(),
            name: "p".into(),
            quantity: ProfileQuantity::Power,
            shape,
        }
    }

    fn pt(t: f64, value: f64) -> ProfilePoint {
        ProfilePoint { t, value }
    }

    #[test]
    fn constant() {
        let w = profile(ProfileShape::Constant { value: 2.0 })
            .waveform(10.0)
            .unwrap();
        assert_eq!(w.points, [(0.0, 2.0), (10.0, 2.0)]);
        assert_eq!(w.at(5.0, true), 2.0);
        assert_eq!(w.integral(10.0), 20.0);
        assert!(!w.has_slopes() && w.jumps().is_empty());
    }

    #[test]
    fn linear_table_interpolates_and_holds_outside() {
        let p = profile(ProfileShape::Table {
            points: vec![pt(1.0, 0.0), pt(3.0, 4.0)],
            interpolation: Interpolation::Linear,
        });
        let w = p.waveform(5.0).unwrap();
        assert_eq!(
            w.at(0.0, true),
            0.0,
            "holds the first value before the table"
        );
        assert_eq!(w.at(2.0, true), 2.0);
        assert_eq!(w.at(4.0, true), 4.0, "holds the last value after it");
        assert!(w.has_slopes());
        // 0 for 1 s, ramp to 4 over 2 s (area 4), then 4 for 2 s (area 8)
        assert!((w.integral(5.0) - 12.0).abs() < 1e-12);
        // Cut by a shorter horizon at the interpolated value.
        let cut = p.waveform(2.0).unwrap();
        assert_eq!(cut.points.last(), Some(&(2.0, 2.0)));
    }

    #[test]
    fn step_table_makes_jumps() {
        let p = profile(ProfileShape::Table {
            points: vec![pt(0.0, 1.0), pt(2.0, 5.0), pt(3.0, 2.0)],
            interpolation: Interpolation::Step,
        });
        let w = p.waveform(4.0).unwrap();
        assert_eq!(w.jumps(), [2.0, 3.0]);
        assert_eq!((w.at(2.0, false), w.at(2.0, true)), (1.0, 5.0));
        assert_eq!(w.at(2.5, true), 5.0);
        assert_eq!(w.at(3.5, false), 2.0);
        assert!(!w.has_slopes());
        assert!((w.integral(4.0) - (2.0 + 5.0 + 2.0)).abs() < 1e-12);
    }

    #[test]
    fn periodic_pulses() {
        let p = profile(ProfileShape::Periodic {
            period: 1.0,
            duty: 0.25,
            low: 0.1,
            high: 2.0,
            delay: 0.5,
        });
        let w = p.waveform(3.0).unwrap();
        assert_eq!(w.at(0.2, true), 0.1, "low before the delay");
        assert_eq!(w.at(0.6, true), 2.0);
        assert_eq!(w.at(0.8, true), 0.1);
        assert_eq!(w.at(1.6, true), 2.0);
        assert_eq!(w.at(2.6, true), 2.0);
        // three pulses of 0.25 s at 2.0 plus the rest at 0.1
        let expected = 3.0 * 0.25 * 2.0 + (3.0 - 0.75) * 0.1;
        assert!(
            (w.integral(3.0) - expected).abs() < 1e-12,
            "{}",
            w.integral(3.0)
        );
    }

    #[test]
    fn states_follow_the_sequence_and_repeat() {
        let shape = |repeat| ProfileShape::States {
            states: vec![
                ProfileState {
                    name: "sleep".into(),
                    value: 0.01,
                },
                ProfileState {
                    name: "active".into(),
                    value: 1.0,
                },
            ],
            sequence: vec![
                StateStep {
                    state: 0,
                    duration: 2.0,
                },
                StateStep {
                    state: 1,
                    duration: 1.0,
                },
            ],
            repeat,
        };
        let w = profile(shape(true)).waveform(7.0).unwrap();
        assert_eq!(
            (
                w.at(1.0, true),
                w.at(2.5, true),
                w.at(4.0, true),
                w.at(5.5, true)
            ),
            (0.01, 1.0, 0.01, 1.0)
        );
        let once = profile(shape(false)).waveform(7.0).unwrap();
        assert_eq!(once.at(6.0, true), 1.0, "the last state holds");
        assert!((w.integral(6.0) - 2.0 * (2.0 * 0.01 + 1.0)).abs() < 1e-12);
    }

    #[test]
    fn invalid_profiles_are_rejected() {
        let bad = [
            ProfileShape::Constant { value: -1.0 },
            ProfileShape::Constant { value: f64::NAN },
            ProfileShape::Table {
                points: vec![],
                interpolation: Interpolation::Step,
            },
            ProfileShape::Table {
                points: vec![pt(1.0, 1.0), pt(1.0, 2.0)],
                interpolation: Interpolation::Linear,
            },
            ProfileShape::Periodic {
                period: 0.0,
                duty: 0.5,
                low: 0.0,
                high: 1.0,
                delay: 0.0,
            },
            ProfileShape::Periodic {
                period: 1.0,
                duty: 1.5,
                low: 0.0,
                high: 1.0,
                delay: 0.0,
            },
            ProfileShape::States {
                states: vec![ProfileState {
                    name: "a".into(),
                    value: 1.0,
                }],
                sequence: vec![StateStep {
                    state: 3,
                    duration: 1.0,
                }],
                repeat: false,
            },
            ProfileShape::States {
                states: vec![ProfileState {
                    name: "a".into(),
                    value: 1.0,
                }],
                sequence: vec![StateStep {
                    state: 0,
                    duration: 0.0,
                }],
                repeat: false,
            },
        ];
        for shape in bad {
            assert_eq!(
                profile(shape.clone()).validate(),
                Err(ModelError::BadProfile),
                "{shape:?}"
            );
        }
        assert!(profile(ProfileShape::Constant { value: 1.0 })
            .waveform(0.0)
            .is_err());
    }

    #[test]
    fn a_huge_number_of_periods_is_refused() {
        let p = profile(ProfileShape::Periodic {
            period: 1e-6,
            duty: 0.5,
            low: 0.0,
            high: 1.0,
            delay: 0.0,
        });
        assert!(p.waveform(10.0).is_err());
        assert!(p.waveform(0.01).is_ok());
    }

    #[test]
    fn natural_horizons() {
        assert_eq!(
            profile(ProfileShape::Constant { value: 1.0 }).natural_horizon(),
            1.0
        );
        let t = profile(ProfileShape::Table {
            points: vec![pt(0.0, 1.0), pt(8.0, 2.0)],
            interpolation: Interpolation::Linear,
        });
        assert_eq!(t.natural_horizon(), 8.0);
    }
}
