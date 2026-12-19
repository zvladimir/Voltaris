//! The calculation engines. Both read the same model; the user picks one in the settings.

use serde::{Deserialize, Serialize};
use voltaris_model::Project;

use crate::ngspice_run::run_op_controlled;
use crate::{run_tran, Ngspice, OpResult, RunControl, TranConfig, TranResult};

/// Which engine calculates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum EngineKind {
    /// The engine of our own (`voltaris-solver`): needs nothing outside the application.
    #[default]
    Voltaris,
    /// ngspice in a separate process; optional.
    Ngspice,
}

impl EngineKind {
    /// The name stored in saved runs and shown next to results.
    pub fn name(self) -> &'static str {
        match self {
            Self::Voltaris => "voltaris",
            Self::Ngspice => "ngspice",
        }
    }
}

/// A calculation engine. Results carry the engine in their `engine` field.
pub trait Engine: Send + Sync {
    fn kind(&self) -> EngineKind;

    /// Whether the engine can calculate now (ngspice is found, our engine is built).
    fn available(&self) -> bool;

    /// Static operating point of the whole project.
    fn op(&self, project: &Project, control: &RunControl) -> OpResult;

    /// Simulation in time.
    fn tran(&self, project: &Project, config: &TranConfig, control: &RunControl) -> TranResult;
}

/// The engine of the given kind.
pub fn engine(kind: EngineKind) -> &'static dyn Engine {
    match kind {
        EngineKind::Voltaris => &VoltarisEngine,
        EngineKind::Ngspice => &NgspiceEngine,
    }
}

/// ngspice in a separate process.
struct NgspiceEngine;

impl Engine for NgspiceEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::Ngspice
    }

    fn available(&self) -> bool {
        Ngspice::locate().is_some()
    }

    fn op(&self, project: &Project, control: &RunControl) -> OpResult {
        let mut result = run_op_controlled(project, control);
        result.engine = Some(EngineKind::Ngspice);
        result
    }

    fn tran(&self, project: &Project, config: &TranConfig, control: &RunControl) -> TranResult {
        let mut result = run_tran(project, config, control);
        result.engine = Some(EngineKind::Ngspice);
        result
    }
}

/// Our own engine (`voltaris-solver`).
struct VoltarisEngine;

impl Engine for VoltarisEngine {
    fn kind(&self) -> EngineKind {
        EngineKind::Voltaris
    }

    fn available(&self) -> bool {
        true
    }

    fn op(&self, project: &Project, control: &RunControl) -> OpResult {
        let mut result = crate::own::run_op(project, control);
        result.engine = Some(EngineKind::Voltaris);
        result
    }

    fn tran(&self, project: &Project, config: &TranConfig, control: &RunControl) -> TranResult {
        let mut result = crate::own::run_tran(project, config, control);
        result.engine = Some(EngineKind::Voltaris);
        result
    }
}
