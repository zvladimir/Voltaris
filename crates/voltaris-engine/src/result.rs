//! What a calculation gives: results per block, the summary, diagnostics.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use voltaris_model::Uuid;

use crate::EngineKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Severity {
    Error,
    Warning,
}

/// Diagnostics carry codes and numbers, not text; the frontend translates them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum DiagCode {
    /// The project has no blocks.
    EmptyProject,
    /// A formula cannot be read (`port`: the parameter, `detail`: where).
    FormulaParse,
    /// A formula uses a name or reference that does not exist (`detail`: the name).
    FormulaUnknownName,
    /// A formula refers to a block name that several blocks share.
    FormulaAmbiguousBlock,
    /// Formulas depend on each other in a loop.
    FormulaCycle,
    /// A formula divides by zero, takes the root of a negative number, …
    FormulaDomain,
    /// A net with an IN port but no OUT port.
    NetWithoutSource,
    /// An OUT port whose net feeds nothing.
    UnusedOutput,
    /// An ideal source (no output resistance) shares a net with other sources.
    ParallelIdealSource,
    /// A series passive has a resistance of 0, which the solver replaces by a small minimum.
    ZeroResistance,
    /// Converter has a single efficiency curve, used for every input voltage.
    EfficiencySingleCurve,
    /// Converter works outside the Vin / Iout range of its efficiency data (`values`: vin, iout).
    EfficiencyOutOfRange,
    /// Converter has an output voltage that is not positive (`values`: vout).
    ConverterVoutNotPositive,
    /// A constant-power load sits below [`V_FLOOR`]: the supply cannot deliver the requested power
    /// (`values`: voltage, requested power, delivered power).
    LoadNotSupplied,
    /// A load has no power, current, resistance or capacitance: it draws nothing.
    LoadDoesNothing,
    /// A hot-swap block is at its current limit (`values`: current, limit).
    CurrentLimited,
    /// A connector pin carries more than its rating (`values`: current, limit, pin number).
    PinOvercurrent,
    /// A hot-swap block is below its undervoltage threshold (`values`: input, uvlo).
    HotSwapLockedOut,
    /// The supplies cannot give every load what it asks for. Raising the demand from zero, the
    /// scheme works up to `values[0]` of it (0 to 1, a lower bound); the results shown are where it
    /// ends up at full demand.
    DemandBeyondSupply,
    /// ngspice was not found.
    NgspiceUnavailable,
    /// The selected engine cannot calculate yet.
    EngineUnavailable,
    /// A custom block has no model, or its model does not read (`detail`: why).
    CustomModelInvalid,
    /// The simulation did not converge or ngspice failed (`detail`: its output).
    SimulationFailed,
    /// ngspice did not finish in time.
    SimulationTimeout,
    /// The calculation was cancelled.
    SimulationCancelled,
    /// The transient settings are unusable (time, step, ramp or too many points).
    TranConfigInvalid,
}

/// A number behind a diagnostic message: its value and the unit to show it in (`"V"`, `"A"`,
/// `"W"`, or `"%"` for a share).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DiagValue {
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: DiagCode,
    pub block: Option<Uuid>,
    pub port: Option<String>,
    /// The numbers in their old positional order (kept for readers that still expect the list).
    pub values: Vec<f64>,
    /// The same numbers by name, which is what the message texts use.
    #[serde(default)]
    pub params: BTreeMap<String, DiagValue>,
    pub detail: Option<String>,
}

impl Diagnostic {
    pub(crate) fn new(severity: Severity, code: DiagCode) -> Self {
        Self {
            severity,
            code,
            block: None,
            port: None,
            values: Vec::new(),
            params: BTreeMap::new(),
            detail: None,
        }
    }

    pub(crate) fn at(mut self, block: Uuid) -> Self {
        self.block = Some(block);
        self
    }

    /// Sets the numbers of the message by name, with their units; `values` gets the same numbers
    /// in the same order, so that the old positional readers keep working.
    pub(crate) fn numbers(mut self, numbers: &[(&str, f64, &str)]) -> Self {
        self.values = numbers.iter().map(|(_, value, _)| *value).collect();
        self.params = numbers
            .iter()
            .map(|(name, value, unit)| {
                (
                    (*name).to_owned(),
                    DiagValue {
                        value: *value,
                        unit: (*unit).to_owned(),
                    },
                )
            })
            .collect();
        self
    }
}

/// Operating point of one block. Powers are positive in the direction of energy flow.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct BlockResult {
    pub v_in: Option<f64>,
    pub v_out: Option<f64>,
    pub i_in: Option<f64>,
    pub i_out: Option<f64>,
    pub p_in: Option<f64>,
    pub p_out: Option<f64>,
    pub p_loss: Option<f64>,
    /// `p_out / p_in`; absent for loads and when `p_in` is not positive.
    pub eta: Option<f64>,
    /// The block is switched off: every current and power is zero.
    #[serde(default)]
    pub off: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Summary {
    /// Power drawn from all sources (including their internal losses).
    pub p_sources: f64,
    /// Power consumed by all loads.
    pub p_loads: f64,
    pub p_loss: f64,
    /// `p_loads / p_sources`.
    pub eta: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct OpResult {
    pub blocks: BTreeMap<Uuid, BlockResult>,
    pub summary: Summary,
    pub diagnostics: Vec<Diagnostic>,
    /// Number of ngspice runs it took (1 = first try).
    pub attempts: u32,
    pub elapsed_ms: f64,
    /// The engine that calculated this.
    #[serde(default)]
    pub engine: Option<EngineKind>,
}

impl OpResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }

    /// A run that could not reach ngspice, timed out, was cancelled or crashed says nothing about
    /// the model, so it must not be cached or kept as the answer for it.
    pub fn is_incidental(&self) -> bool {
        self.diagnostics.iter().any(|d| {
            matches!(
                d.code,
                DiagCode::NgspiceUnavailable
                    | DiagCode::EngineUnavailable
                    | DiagCode::SimulationFailed
                    | DiagCode::SimulationTimeout
                    | DiagCode::SimulationCancelled
            )
        })
    }
}

/// A formula problem as a diagnostic: `port` carries the parameter name.
pub fn formula_diagnostic(d: &voltaris_model::FormulaDiag) -> Diagnostic {
    use voltaris_model::FormulaCode;
    let code = match d.code {
        FormulaCode::Parse => DiagCode::FormulaParse,
        FormulaCode::UnknownName => DiagCode::FormulaUnknownName,
        FormulaCode::AmbiguousBlock => DiagCode::FormulaAmbiguousBlock,
        FormulaCode::Cycle => DiagCode::FormulaCycle,
        FormulaCode::Domain => DiagCode::FormulaDomain,
    };
    let mut out = Diagnostic::new(Severity::Error, code);
    if let Some(block) = d.block {
        out = out.at(block);
    }
    out.port = Some(d.key.clone());
    out.detail = d.detail.clone();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_fill_the_named_and_the_positional_values() {
        let d = Diagnostic::new(Severity::Warning, DiagCode::CurrentLimited)
            .numbers(&[("i", 1.5, "A"), ("limit", 2.0, "A")]);
        assert_eq!(d.values, vec![1.5, 2.0]);
        assert_eq!(
            d.params["i"],
            DiagValue {
                value: 1.5,
                unit: "A".into()
            }
        );
        assert_eq!(d.params["limit"].value, 2.0);
    }
}
