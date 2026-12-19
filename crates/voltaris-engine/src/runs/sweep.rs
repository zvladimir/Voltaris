//! Parameter sweeps: axes expand into the cartesian product of their values, one case each.

use std::fmt;

use serde::{Deserialize, Serialize};
use voltaris_model::{ModelError, Project, Uuid};

/// Upper bound on cases in one sweep.
pub const MAX_CASES: usize = 10_000;

/// A block parameter swept from `start` to `stop` (inclusive) in steps of `step`.
/// With a nil `block` (all zeros) the axis is the project variable named `key`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct SweepAxis {
    pub block: Uuid,
    /// Parameter name, e.g. `voltage` of a source.
    pub key: String,
    pub start: f64,
    pub stop: f64,
    pub step: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Sweep {
    pub axes: Vec<SweepAxis>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SweepError {
    NoAxes,
    /// A timeline needs at least one load with a profile.
    NoProfiles,
    /// Axis index: non-finite numbers, `step <= 0` or `stop < start`.
    BadRange(usize),
    /// The same block parameter appears on two axes.
    DuplicateAxis(usize),
    TooManyCases,
    Model(ModelError),
}

impl fmt::Display for SweepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoAxes => f.write_str("a sweep needs at least one axis"),
            Self::NoProfiles => f.write_str("no load has a profile"),
            Self::BadRange(i) => {
                write!(f, "axis {}: need finite start <= stop and step > 0", i + 1)
            }
            Self::DuplicateAxis(i) => {
                write!(f, "axis {} repeats a parameter of another axis", i + 1)
            }
            Self::TooManyCases => write!(f, "a sweep may have at most {MAX_CASES} cases"),
            Self::Model(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for SweepError {}

impl SweepAxis {
    /// `start, start + step, …` up to `stop`; each value is computed from its index, so errors do not add up.
    pub fn values(&self) -> Result<Vec<f64>, usize> {
        let ok = [self.start, self.stop, self.step]
            .iter()
            .all(|x| x.is_finite())
            && self.step > 0.0
            && self.stop >= self.start;
        if !ok {
            return Err(0);
        }
        let count = ((self.stop - self.start) / self.step + 1e-9).floor() + 1.0;
        if count > MAX_CASES as f64 {
            return Err(MAX_CASES + 1);
        }
        Ok((0..count as usize)
            .map(|k| self.start + k as f64 * self.step)
            .collect())
    }
}

/// One planned case: the axis values and the project with them applied.
pub struct CasePlan {
    pub values: Vec<f64>,
    pub project: Project,
}

impl Sweep {
    /// The values of every axis, and the number of cases (the product). Checks what can be checked
    /// without a project: at least one axis, usable ranges, no axis repeated, not too many cases.
    fn axis_values(&self) -> Result<(Vec<Vec<f64>>, usize), SweepError> {
        if self.axes.is_empty() {
            return Err(SweepError::NoAxes);
        }
        let mut axis_values = Vec::new();
        let mut total = 1usize;
        for (i, axis) in self.axes.iter().enumerate() {
            if self.axes[..i]
                .iter()
                .any(|o| o.block == axis.block && o.key == axis.key)
            {
                return Err(SweepError::DuplicateAxis(i));
            }
            let values = axis.values().map_err(|n| {
                if n > MAX_CASES {
                    SweepError::TooManyCases
                } else {
                    SweepError::BadRange(i)
                }
            })?;
            total = total
                .checked_mul(values.len())
                .filter(|&t| t <= MAX_CASES)
                .ok_or(SweepError::TooManyCases)?;
            axis_values.push(values);
        }
        Ok((axis_values, total))
    }

    /// How many cases the sweep has, or why it is not acceptable. This is the one rule for the
    /// count: the tools of the agent and the sweep panel use it too.
    pub fn case_count(&self) -> Result<usize, SweepError> {
        self.axis_values().map(|(_, total)| total)
    }
}

/// Expands `sweep` over `project`. Axes are validated against the model.
pub fn expand(project: &Project, sweep: &Sweep) -> Result<Vec<CasePlan>, SweepError> {
    let (axis_values, total) = sweep.axis_values()?;

    let mut plans = Vec::with_capacity(total);
    // Mixed-radix counter over the axes; the first axis changes slowest.
    for n in 0..total {
        let mut rest = n;
        let mut values = vec![0.0; axis_values.len()];
        for (k, vals) in axis_values.iter().enumerate().rev() {
            values[k] = vals[rest % vals.len()];
            rest /= vals.len();
        }
        let mut case = project.clone();
        for (axis, &value) in sweep.axes.iter().zip(&values) {
            // A swept parameter loses its formula: the sweep value must take effect.
            if axis.block.is_nil() {
                case.override_variable(&axis.key, value)
            } else {
                case.override_param(axis.block, &axis.key, value)
            }
            .map_err(SweepError::Model)?;
        }
        plans.push(CasePlan {
            values,
            project: case,
        });
    }
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voltaris_model::{Block, BlockKind, Op, Pos};

    fn project() -> (Project, Uuid, Uuid) {
        let mut p = Project::default();
        let src = Block::new(BlockKind::Source, "S");
        let load = Block::new(BlockKind::Load, "L");
        let ids = (src.id, load.id);
        for b in [src, load] {
            p.apply(Op::AddBlock {
                block: b,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        }
        (p, ids.0, ids.1)
    }

    fn axis(block: Uuid, key: &str, start: f64, stop: f64, step: f64) -> SweepAxis {
        SweepAxis {
            block,
            key: key.into(),
            start,
            stop,
            step,
        }
    }

    #[test]
    fn values_include_both_ends_without_drift() {
        let v = axis(Uuid::nil(), "x", 5.0, 24.0, 1.0).values().unwrap();
        assert_eq!(v.len(), 20);
        assert_eq!((v[0], v[19]), (5.0, 24.0));
        let v = axis(Uuid::nil(), "x", 0.0, 1.0, 0.1).values().unwrap();
        assert_eq!(v.len(), 11);
        assert!((v[10] - 1.0).abs() < 1e-12);
        assert_eq!(
            axis(Uuid::nil(), "x", 3.0, 3.0, 1.0).values().unwrap(),
            [3.0]
        );
    }

    #[test]
    fn expands_to_the_cartesian_product_first_axis_slowest() {
        let (p, src, load) = project();
        let sweep = Sweep {
            axes: vec![
                axis(src, "voltage", 10.0, 12.0, 2.0),
                axis(load, "power", 1.0, 3.0, 1.0),
            ],
        };
        let plans = expand(&p, &sweep).unwrap();
        let values: Vec<_> = plans.iter().map(|c| c.values.clone()).collect();
        assert_eq!(
            values,
            [
                [10.0, 1.0],
                [10.0, 2.0],
                [10.0, 3.0],
                [12.0, 1.0],
                [12.0, 2.0],
                [12.0, 3.0]
            ]
        );
        let last = &plans[5].project;
        assert_eq!(last.block(src).unwrap().params["voltage"], 12.0);
        assert_eq!(last.block(load).unwrap().params["power"], 3.0);
        // The source project is untouched.
        assert_eq!(p.block(src).unwrap().params["voltage"], 12.0);
    }

    #[test]
    fn sweeps_variables_and_overrides_formulas() {
        let (mut p, src, _) = project();
        p.apply(Op::SetVariable {
            name: "vbat".into(),
            var: Some(voltaris_model::Variable {
                name: "vbat".into(),
                value: 12.0,
                unit: "V".into(),
                formula: Some("10 + 2".into()),
            }),
        })
        .unwrap();
        p.apply(Op::SetFormula {
            id: src,
            key: "voltage".into(),
            formula: Some("vbat".into()),
        })
        .unwrap();
        let by_var = Sweep {
            axes: vec![axis(Uuid::nil(), "vbat", 5.0, 6.0, 1.0)],
        };
        let plans = expand(&p, &by_var).unwrap();
        assert_eq!(plans.len(), 2);
        assert_eq!(plans[1].project.variables[0].value, 6.0);
        // The axis wins over the variable's own formula.
        assert_eq!(plans[1].project.variables[0].formula, None);
        assert!(!plans[1].project.block(src).unwrap().formulas.is_empty());
        // Sweeping the parameter itself replaces its formula.
        let by_param = Sweep {
            axes: vec![axis(src, "voltage", 20.0, 21.0, 1.0)],
        };
        let plans = expand(&p, &by_param).unwrap();
        let b = plans[0].project.block(src).unwrap();
        assert_eq!(b.params["voltage"], 20.0);
        assert!(b.formulas.is_empty());
        assert!(matches!(
            expand(
                &p,
                &Sweep {
                    axes: vec![axis(Uuid::nil(), "nope", 1.0, 2.0, 1.0)]
                }
            ),
            Err(SweepError::Model(_))
        ));
    }

    #[test]
    fn rejects_bad_sweeps() {
        let (p, src, _) = project();
        let one = |a| Sweep { axes: vec![a] };
        assert_eq!(
            expand(&p, &Sweep::default()).err(),
            Some(SweepError::NoAxes)
        );
        assert_eq!(
            expand(&p, &one(axis(src, "voltage", 5.0, 1.0, 1.0))).err(),
            Some(SweepError::BadRange(0))
        );
        assert_eq!(
            expand(&p, &one(axis(src, "voltage", 1.0, 5.0, 0.0))).err(),
            Some(SweepError::BadRange(0))
        );
        assert_eq!(
            expand(&p, &one(axis(src, "voltage", 0.0, 1e6, 1.0))).err(),
            Some(SweepError::TooManyCases)
        );
        assert!(matches!(
            expand(&p, &one(axis(src, "nope", 1.0, 2.0, 1.0))),
            Err(SweepError::Model(ModelError::UnknownParam(_)))
        ));
        let two = Sweep {
            axes: vec![
                axis(src, "voltage", 1.0, 2.0, 1.0),
                axis(src, "voltage", 1.0, 2.0, 1.0),
            ],
        };
        assert_eq!(expand(&p, &two).err(), Some(SweepError::DuplicateAxis(1)));
        // 101 x 101 > MAX_CASES
        let big = Sweep {
            axes: vec![
                axis(src, "voltage", 0.0, 100.0, 1.0),
                axis(src, "resistance", 0.0, 100.0, 1.0),
            ],
        };
        assert_eq!(expand(&p, &big).err(), Some(SweepError::TooManyCases));
    }
}
