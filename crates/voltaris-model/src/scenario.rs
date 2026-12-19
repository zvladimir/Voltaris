//! Scenarios (corner values) and changes of copies outside the undo history.

use serde::{Deserialize, Serialize};

use crate::{is_valid_count, Block, BlockKind, ModelError, Project, Uuid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Pick {
    Min,
    Max,
}

/// In a scenario, a parameter takes the min or max of its range instead of its nominal value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ScenarioPick {
    pub block: Uuid,
    pub key: String,
    pub pick: Pick,
}

/// A set of corner choices; parameters not listed stay nominal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Scenario {
    pub id: Uuid,
    pub name: String,
    pub picks: Vec<ScenarioPick>,
    /// Profile each listed load follows in this scenario (`None`: no profile, constant values).
    #[serde(default)]
    pub profiles: Vec<ScenarioProfile>,
    /// Blocks this scenario switches on or off, whatever their `enabled` says in the scheme.
    #[serde(default)]
    pub switches: Vec<ScenarioSwitch>,
}

/// A block switched on or off in a scenario, or shorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ScenarioSwitch {
    pub block: Uuid,
    pub on: bool,
    /// The block is shorted instead: a load becomes a short to the return, a series element a
    /// bypass. It is on whatever `on` says.
    #[serde(default)]
    pub short: bool,
}

/// Resistance a shorted load gets: small, but not 0 (a load of 0 ohm draws nothing).
const SHORT_RESISTANCE: f64 = 1e-3;

/// Makes a block a short in a scenario copy. A source or a converter has no short of its own:
/// a short is put on its output, not in the block.
fn short(block: &mut Block) {
    let set = |b: &mut Block, key: &str, value: f64| {
        b.params.insert(key.to_owned(), value);
        b.formulas.remove(key);
    };
    match block.kind {
        BlockKind::Load => {
            set(block, "power", 0.0);
            set(block, "current", 0.0);
            set(block, "resistance", SHORT_RESISTANCE);
            // A profile would put the load's value back in a timeline.
            block.profile = None;
        }
        BlockKind::Cable | BlockKind::Fuse | BlockKind::Shunt | BlockKind::Connector => {
            set(block, "resistance", 0.0);
        }
        // The on-resistance is what is left of these; a hot-swap keeps its current limit.
        BlockKind::Oring | BlockKind::HotSwap => set(block, "ron", 0.0),
        BlockKind::Junction | BlockKind::Source | BlockKind::Converter | BlockKind::Custom => {}
    }
}

/// A load's profile in a scenario.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ScenarioProfile {
    pub block: Uuid,
    pub profile: Option<Uuid>,
}

impl Project {
    /// Sets a parameter outside of the undo history (for sweeps and scenarios working on a copy).
    /// Any formula of the parameter is dropped, so the number takes effect.
    pub fn override_param(&mut self, id: Uuid, key: &str, value: f64) -> Result<(), ModelError> {
        if !value.is_finite() {
            return Err(ModelError::InvalidValue);
        }
        if key == "count" && !is_valid_count(value) {
            return Err(ModelError::InvalidValue);
        }
        let block = self.block_mut(id)?;
        let slot = block
            .params
            .get_mut(key)
            .ok_or_else(|| ModelError::UnknownParam(key.into()))?;
        *slot = value;
        block.formulas.remove(key);
        Ok(())
    }

    /// Sets a variable of a copy (see [`Project::override_param`]).
    pub fn override_variable(&mut self, name: &str, value: f64) -> Result<(), ModelError> {
        if !value.is_finite() {
            return Err(ModelError::InvalidValue);
        }
        self.variables
            .iter_mut()
            .find(|v| v.name == name)
            .map(|v| {
                v.value = value;
                // A sweep axis must win over the variable's own formula.
                v.formula = None;
            })
            .ok_or_else(|| ModelError::UnknownParam(name.into()))
    }

    /// The project with the scenario's corner values applied. Picks of blocks or ranges that
    /// no longer exist are skipped.
    pub fn with_scenario(&self, scenario: &Scenario) -> Project {
        let mut out = self.clone();
        for pick in &scenario.picks {
            let Some(range) = self
                .blocks
                .iter()
                .find(|b| b.id == pick.block)
                .and_then(|b| b.ranges.get(&pick.key))
            else {
                continue;
            };
            let value = match pick.pick {
                Pick::Min => range.min,
                Pick::Max => range.max,
            };
            let _ = out.override_param(pick.block, &pick.key, value);
        }
        for sp in &scenario.profiles {
            if let Some(b) = out.blocks.iter_mut().find(|b| b.id == sp.block) {
                b.profile = sp.profile;
            }
        }
        for sw in &scenario.switches {
            if let Some(b) = out.blocks.iter_mut().find(|b| b.id == sw.block) {
                b.enabled = sw.on || sw.short;
                if sw.short {
                    short(b);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Document, Op, Pos};

    fn scenario(switches: Vec<ScenarioSwitch>) -> Scenario {
        Scenario {
            id: Uuid::new_v4(),
            name: "Short".into(),
            picks: Vec::new(),
            profiles: Vec::new(),
            switches,
        }
    }

    #[test]
    fn a_short_in_a_scenario_shorts_a_load_and_bypasses_a_series_element() {
        let mut doc = Document::default();
        let mut load = Block::new(BlockKind::Load, "L");
        load.params.insert("power".into(), 10.0);
        load.params.insert("resistance".into(), 100.0);
        let mut cable = Block::new(BlockKind::Cable, "C");
        cable.params.insert("resistance".into(), 0.5);
        let (l, c) = (load.id, cable.id);
        doc.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: load,
                    pos: Pos { x: 0.0, y: 0.0 },
                },
                Op::AddBlock {
                    block: cable,
                    pos: Pos { x: 0.0, y: 0.0 },
                },
            ],
        })
        .unwrap();
        let s = scenario(vec![
            ScenarioSwitch {
                block: l,
                on: false,
                short: true,
            },
            ScenarioSwitch {
                block: c,
                on: false,
                short: true,
            },
        ]);
        let eff = doc.project().with_scenario(&s);
        let load = eff.block(l).unwrap();
        assert!(load.enabled, "a short is on");
        assert_eq!(load.params["power"], 0.0);
        assert_eq!(load.params["resistance"], SHORT_RESISTANCE);
        assert_eq!(eff.block(c).unwrap().params["resistance"], 0.0);
        // The project keeps the nominal values.
        assert_eq!(doc.project().block(l).unwrap().params["power"], 10.0);
    }

    #[test]
    fn an_old_switch_without_a_short_still_reads() {
        let id = Uuid::new_v4();
        let sw: ScenarioSwitch =
            serde_json::from_str(&format!(r#"{{"block":"{id}","on":true}}"#)).unwrap();
        assert!(sw.on && !sw.short);
    }
}
