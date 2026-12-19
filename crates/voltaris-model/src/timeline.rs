//! Load profiles in time: the instants and values of a quasi-static timeline.

use crate::{Block, BlockKind, LoadProfile, ModelError, Project, Uuid, Waveform};

impl Project {
    /// The profile of a load, if it has one that exists.
    pub fn profile_of(&self, block: &Block) -> Option<&LoadProfile> {
        let id = block.profile?;
        (block.kind == BlockKind::Load)
            .then(|| self.profiles.iter().find(|p| p.id == id))
            .flatten()
    }

    /// A horizon that shows every profile in use once: the longest natural one.
    pub fn suggested_horizon(&self) -> Option<f64> {
        self.blocks
            .iter()
            .filter_map(|b| self.profile_of(b))
            .map(LoadProfile::natural_horizon)
            .reduce(f64::max)
    }

    /// Instants of a quasi-static timeline over `[0, horizon]`: every point where a profile
    /// changes, both sides of every jump, plus an even grid when some profile has slopes.
    pub fn timeline(
        &self,
        horizon: f64,
        max_samples: usize,
    ) -> Result<Vec<TimelineSample>, ModelError> {
        let waves = self.waveforms(horizon)?;
        let mut samples: Vec<TimelineSample> = Vec::new();
        let mut slopes = false;
        for (_, w) in &waves {
            slopes |= w.has_slopes();
            let jumps = w.jumps();
            for &(t, _) in &w.points {
                if jumps.contains(&t) {
                    samples.push(TimelineSample { t, after: false });
                }
                samples.push(TimelineSample { t, after: true });
            }
        }
        samples.push(TimelineSample {
            t: 0.0,
            after: true,
        });
        samples.push(TimelineSample {
            t: horizon,
            after: true,
        });
        if slopes {
            const GRID: usize = 100;
            samples.extend((0..=GRID).map(|i| TimelineSample {
                t: horizon * i as f64 / GRID as f64,
                after: true,
            }));
        }
        samples.sort_by(|a, b| a.t.total_cmp(&b.t).then(a.after.cmp(&b.after)));
        samples.dedup();
        if samples.len() > max_samples {
            return Err(ModelError::BadProfile);
        }
        Ok(samples)
    }

    /// Waveform of every profiled load over `[0, horizon]`.
    pub fn waveforms(&self, horizon: f64) -> Result<Vec<(Uuid, Waveform)>, ModelError> {
        self.blocks
            .iter()
            .filter_map(|b| self.profile_of(b).map(|p| (b, p)))
            .map(|(b, p)| Ok((b.id, p.waveform(horizon)?)))
            .collect()
    }

    /// The project as it is at an instant: each profiled load has the profile's value in the
    /// parameter the profile drives (formulas of that parameter are dropped).
    pub fn at_time(&self, sample: TimelineSample, waves: &[(Uuid, Waveform)]) -> Project {
        let mut out = self.clone();
        for (id, w) in waves {
            let Some(p) = self.block(*id).ok().and_then(|b| self.profile_of(b)) else {
                continue;
            };
            let _ = out.override_param(*id, p.quantity.param(), w.at(sample.t, sample.after));
        }
        out
    }
}

/// One instant of a timeline. `after` picks the value after a jump at that instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineSample {
    pub t: f64,
    pub after: bool,
}
