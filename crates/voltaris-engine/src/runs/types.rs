use crate::OpResult;
use serde::{Deserialize, Serialize};
use voltaris_model::Uuid;

use super::sweep::Sweep;

/// `Queued → Running → Done | Failed | Timeout | Cancelled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum CaseState {
    Queued,
    Running,
    Done,
    /// The worker crashed, the model could not be simulated, or the calculation reported errors.
    Failed,
    /// Hung or too slow, even after the allowed retries.
    Timeout,
    Cancelled,
}

impl CaseState {
    pub fn is_finished(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

/// Why a case failed or timed out: a code the window translates, plus the technical text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CaseError {
    pub code: CaseErrorCode,
    /// Text of the worker or the system; may be absent.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum CaseErrorCode {
    /// The worker process could not be started.
    WorkerStart,
    /// The pipes of the worker could not be taken.
    WorkerPipes,
    /// The request could not be encoded.
    Encode,
    /// The request could not be sent to the worker.
    Send,
    /// The worker stopped without an answer.
    WorkerFailed,
    /// The worker stopped answering: no heartbeat, or no result in time.
    Hung,
    /// The solver panicked.
    SolverPanicked,
    /// The project was replaced before the case could finish.
    Interrupted,
}

impl CaseError {
    pub fn new(code: CaseErrorCode) -> Self {
        Self { code, detail: None }
    }

    pub fn with(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

/// One point of a sweep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CaseResult {
    /// Value of each sweep axis, in axis order.
    pub values: Vec<f64>,
    pub state: CaseState,
    /// Worker launches so far (grows with automatic retries of hung cases).
    pub attempts: u32,
    /// Why the case failed or timed out.
    pub error: Option<CaseError>,
    /// Present when the worker delivered a result, also for `Failed` cases with diagnostics.
    pub result: Option<OpResult>,
}

/// A sweep and the outcome of its cases. Cases that finished are final even while others still run,
/// so this can be saved at any moment.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RunResult {
    pub id: Uuid,
    /// Seconds since the Unix epoch.
    pub created: f64,
    pub engine: String,
    /// Hash of the model the run was computed for; a different current hash marks the run stale.
    pub model_hash: String,
    pub sweep: Sweep,
    /// Instant of each case for a quasi-static timeline run (empty for a sweep).
    #[serde(default)]
    pub times: Vec<f64>,
    pub cases: Vec<CaseResult>,
}

/// Counters for a list of runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct RunInfo {
    pub id: Uuid,
    pub created: f64,
    /// The engine that calculated it (see `EngineKind::name`).
    pub engine: String,
    pub model_hash: String,
    /// Calculated for another model or by another engine than the current ones. Set by the
    /// session, which knows what is current; a run on its own is never stale.
    #[serde(default)]
    pub stale: bool,
    pub sweep: Sweep,
    /// True for a quasi-static timeline (cases are instants, not sweep points).
    pub timeline: bool,
    pub total: u32,
    pub queued: u32,
    pub running: u32,
    pub done: u32,
    pub failed: u32,
    pub timeout: u32,
    pub cancelled: u32,
}

impl RunResult {
    pub fn info(&self) -> RunInfo {
        let count = |s: CaseState| self.cases.iter().filter(|c| c.state == s).count() as u32;
        RunInfo {
            id: self.id,
            created: self.created,
            engine: self.engine.clone(),
            model_hash: self.model_hash.clone(),
            stale: false,
            sweep: self.sweep.clone(),
            timeline: !self.times.is_empty(),
            total: self.cases.len() as u32,
            queued: count(CaseState::Queued),
            running: count(CaseState::Running),
            done: count(CaseState::Done),
            failed: count(CaseState::Failed),
            timeout: count(CaseState::Timeout),
            cancelled: count(CaseState::Cancelled),
        }
    }

    pub fn is_finished(&self) -> bool {
        self.cases.iter().all(|c| c.state.is_finished())
    }
}
