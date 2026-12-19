//! Weak-point analysis over calculation results.
//!
//! Every rule is a function in its own module that looks at the scheme and one operating point
//! and returns findings. A finding carries a code and numbers, not text; the frontend
//! translates it.

mod coordination;
mod faults;
mod limits;
mod losses;
mod metrics;
mod redundancy;
mod timeline;

pub use faults::{
    can_short, minimal_cut_sets, structural_faults, CutSet, FaultImpact, FaultMode,
    StructuralFaults, DEFAULT_MAX_CUT_SIZE,
};
pub use metrics::{metrics, CurrentMetric, TranMetrics, VoltageMetric};
pub use timeline::{integrate, timeline, transient_timeline, Energy, Peak, Series, Timeline};
pub use voltaris_model::Quantity;

use serde::{Deserialize, Serialize};
use voltaris_engine::OpResult;
use voltaris_model::{Project, Uuid};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum FindingSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum FindingCode {
    /// A value is beyond its limit (`key`: the limit; `values`: value, limit).
    LimitExceeded,
    /// Within the limit, but with less margin than wanted (`values`: value, limit, margin).
    LowMargin,
    /// Losing this block leaves loads without power (`values`: number of loads).
    SinglePointOfFailure,
    /// A converter wastes much of its input power (`values`: efficiency, loss in W).
    LowEfficiency,
    /// One block causes most of the system's losses (`values`: share, loss in W).
    DominantLoss,
    /// A fuse is rated below the sum of the fuses below it (`values`: its rating, their sum).
    ProtectionCoordination,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Finding {
    pub severity: FindingSeverity,
    pub code: FindingCode,
    pub block: Option<Uuid>,
    /// Which limit, for limit findings.
    pub key: Option<String>,
    pub values: Vec<f64>,
}

/// Thresholds of the rules.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalysisConfig {
    /// Warn when current, power or loss is within this fraction of its limit.
    pub margin_warn: f64,
    /// Same for voltage limits (tolerances are tighter).
    pub voltage_margin_warn: f64,
    /// A converter below this efficiency is flagged, if it also loses more than `min_loss`.
    pub eta_warn: f64,
    pub min_loss: f64,
    /// A block with more than this share of the total loss is flagged,
    pub dominant_share: f64,
    /// if the total loss is at least this much (W).
    pub dominant_min_total: f64,
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self {
            margin_warn: 0.2,
            voltage_margin_warn: 0.05,
            eta_warn: 0.7,
            min_loss: 0.05,
            dominant_share: 0.5,
            dominant_min_total: 0.5,
        }
    }
}

/// Runs all rules. `project` should be the one the result was computed for (scenario applied,
/// formulas resolved). Findings are sorted by severity, then by block.
pub fn analyze(project: &Project, result: &OpResult, cfg: &AnalysisConfig) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(limits::check(project, result, cfg));
    findings.extend(losses::check(project, result, cfg));
    findings.extend(redundancy::check(project));
    findings.extend(coordination::check(project, result));
    findings.sort_by_key(|f| (f.severity, f.block, f.key.clone()));
    findings
}

#[cfg(test)]
mod tests;
