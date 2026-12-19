//! What the core hands to the frontend and takes from it: the document state and its updates,
//! results of calculations, the library and engine lists.

use std::collections::BTreeMap;

use crate::CoreError;
use serde::Serialize;
use voltaris_analysis::{CutSet, FaultMode, Finding, Timeline, TranMetrics};
use voltaris_engine::runs::RunInfo;
use voltaris_engine::{DiagCode, Diagnostic, EngineKind, OpResult};
use voltaris_model::{BlockKind, Component, FormulaDiag, Project, ProjectPatch, Uuid};

/// What a block added with [`Core::insert_block`] is made from.
pub enum BlockSource {
    Kind(BlockKind),
    /// A component of the library or the project; the newest version when `version` is `None`.
    Component {
        id: String,
        version: Option<u32>,
    },
}

/// A block to add with [`Core::insert_block`].
pub struct InsertBlock {
    pub source: BlockSource,
    pub name: Option<String>,
    /// A given `x` and `y` are used as they are; without them the block is placed automatically.
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub connect_from: Option<Uuid>,
}

/// The result of [`Core::insert_block`].
pub struct Inserted {
    pub update: DocUpdate,
    /// The new block (in a group, the one in the group of `connect_from`).
    pub id: Uuid,
    /// Whether it was wired to `connect_from`.
    pub wired: bool,
}

pub type Result<T> = std::result::Result<T, CoreError>;

/// Everything the frontend needs to render the editor.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DocState {
    pub project: Project,
    pub can_undo: bool,
    pub can_redo: bool,
    pub path: Option<String>,
    pub dirty: bool,
    /// Last quick calculation (`.op` of the whole scheme); not saved to the file.
    pub result: Option<OpResult>,
    /// Weak points found in `result`.
    pub findings: Vec<Finding>,
    /// Scenario the calculations use (`None`: nominal values).
    pub active_scenario: Option<Uuid>,
    /// Computed values of parameters that have formulas, per block.
    pub formula_values: BTreeMap<Uuid, BTreeMap<String, f64>>,
    /// Computed value of every project variable (its number when it has no formula).
    pub variable_values: BTreeMap<String, f64>,
    /// Formulas that cannot be evaluated, for immediate feedback while editing.
    pub formula_errors: Vec<FormulaDiag>,
    /// The model changed after `result` was computed.
    pub result_stale: bool,
    /// Sweeps: loaded from the file first, then those of this session.
    pub runs: Vec<RunInfo>,
    /// Hash of the current model; runs with another hash are stale.
    pub model_hash: String,
    /// Horizon (s) that shows every profile in use once; `None` when no load has a profile.
    pub suggested_horizon: Option<f64>,
    /// Number of the update this state is (see [`DocUpdate`]).
    pub seq: u32,
}

/// What a command sends back: the whole state, or what changed since the previous update.
///
/// Updates are numbered. A patch applies to the state of update `base` and gives update `seq`;
/// a frontend that holds another state (an update went missing or came late) asks for the whole
/// state again ([`Core::state`]).
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum DocUpdate {
    Full(DocState),
    Patch(DocPatch),
}

/// Changes of the editor state. Small fields come every time; the project as a patch, the
/// calculation and the formula values only when they changed.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct DocPatch {
    pub base: u32,
    pub seq: u32,
    pub project: ProjectPatch,
    pub can_undo: bool,
    pub can_redo: bool,
    pub path: Option<String>,
    pub dirty: bool,
    pub active_scenario: Option<Uuid>,
    pub result_stale: bool,
    pub runs: Vec<RunInfo>,
    pub model_hash: String,
    pub suggested_horizon: Option<f64>,
    /// The quick calculation, when it changed.
    pub result: Option<CalcResult>,
    /// Formula values and errors, when they changed.
    pub formulas: Option<Formulas>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CalcResult {
    pub result: Option<OpResult>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Formulas {
    pub values: BTreeMap<Uuid, BTreeMap<String, f64>>,
    pub variable_values: BTreeMap<String, f64>,
    pub errors: Vec<FormulaDiag>,
}

/// A patch that does not follow the state it was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutOfStep;

impl DocState {
    /// Applies an update the way the frontend does (`ui/src/docUpdate.ts`): a whole state
    /// replaces this one, a patch must follow it.
    pub fn apply(&mut self, update: DocUpdate) -> std::result::Result<(), OutOfStep> {
        let patch = match update {
            DocUpdate::Full(state) => {
                *self = state;
                return Ok(());
            }
            DocUpdate::Patch(patch) if patch.base == self.seq => patch,
            DocUpdate::Patch(_) => return Err(OutOfStep),
        };
        patch.project.apply_to(&mut self.project);
        self.can_undo = patch.can_undo;
        self.can_redo = patch.can_redo;
        self.path = patch.path;
        self.dirty = patch.dirty;
        self.active_scenario = patch.active_scenario;
        self.result_stale = patch.result_stale;
        self.runs = patch.runs;
        self.model_hash = patch.model_hash;
        self.suggested_horizon = patch.suggested_horizon;
        if let Some(r) = patch.result {
            self.result = r.result;
            self.findings = r.findings;
        }
        if let Some(f) = patch.formulas {
            self.formula_values = f.values;
            self.variable_values = f.variable_values;
            self.formula_errors = f.errors;
        }
        self.seq = patch.seq;
        Ok(())
    }
}

/// One row of the scenario comparison.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct ScenarioRow {
    /// `None`: the nominal case.
    pub scenario: Option<Uuid>,
    pub result: OpResult,
    pub findings: Vec<Finding>,
}

/// Result of a transient simulation.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct TransientOutput {
    /// Curves, energy and peaks over time.
    pub timeline: Timeline,
    /// Dips, overshoot, settling time and inrush.
    pub metrics: TranMetrics,
    /// Problems found (also set when the simulation did not run).
    pub diagnostics: Vec<Diagnostic>,
    pub elapsed_ms: f64,
    /// The hash of the model it was computed for (`DocState::model_hash` at that moment): when
    /// the state reports another one, this result is out of date.
    pub model_hash: String,
}

/// Where a library component comes from.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Origin {
    Builtin,
    /// Stored in the project file.
    Project,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct LibraryEntry {
    pub component: Component,
    pub origin: Origin,
}

/// An engine and whether it can calculate now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EngineInfo {
    pub kind: EngineKind,
    pub available: bool,
}

/// A quantity of a block on which the two engines disagree.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EngineDifference {
    pub block: Uuid,
    pub name: String,
    /// `v_in`, `v_out`, `i_in` or `i_out`.
    pub quantity: String,
    pub ngspice: Option<f64>,
    pub voltaris: Option<f64>,
}

/// The current project calculated by both engines, side by side.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct EngineComparison {
    /// Blocks that both engines gave a result for.
    pub blocks: u32,
    /// The largest disagreements first, at most [`MAX_DIFFERENCES`].
    pub differences: Vec<EngineDifference>,
    pub ngspice_codes: Vec<DiagCode>,
    pub voltaris_codes: Vec<DiagCode>,
    pub ngspice_ms: f64,
    pub voltaris_ms: f64,
}

/// One injected fault: what the graph says and, when it was calculated, what the solver found.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FaultCase {
    pub block: Uuid,
    pub mode: FaultMode,
    /// Loads powered before the fault and cut by it in the graph.
    pub lost_loads: Vec<Uuid>,
    /// Whether the faulted scheme was calculated.
    pub calculated: bool,
    /// Loads that lose power in the calculated result (they can differ from the graph's list).
    pub electrical_lost_loads: Vec<Uuid>,
    /// Fuses that opened because their current limit was exceeded.
    pub tripped: Vec<Uuid>,
    /// Limits newly exceeded because of the fault (not already exceeded in the base result).
    pub new_findings: Vec<Finding>,
}

/// Minimal cut sets and injected faults of the current project.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FaultReport {
    /// The smallest sets of blocks whose failure cuts each load, up to the size asked for.
    pub cut_sets: Vec<CutSet>,
    pub faults: Vec<FaultCase>,
    /// A limit of the search or of the number of calculated faults was hit.
    pub truncated: bool,
    pub elapsed_ms: f64,
}
