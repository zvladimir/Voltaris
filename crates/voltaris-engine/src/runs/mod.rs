//! Runs of the calculation: parameter sweeps and the data of their cases and results. The job
//! manager (`voltaris-jobs`) executes them; saved projects and analyses only read them.

mod sweep;
mod types;

pub use sweep::{expand, CasePlan, Sweep, SweepAxis, SweepError, MAX_CASES};
pub use types::{CaseError, CaseErrorCode, CaseResult, CaseState, RunInfo, RunResult};
