//! JSON lines between the manager and a worker process.
//!
//! Manager → worker: one [`Request`] line on stdin; stdin then stays open. When the manager
//! closes it (cancel) or dies, the worker stops its simulation and exits.
//! Worker → manager: [`Message`] lines on stdout.

use serde::{Deserialize, Serialize};
use voltaris_engine::{EngineKind, OpResult};
use voltaris_model::Project;

#[derive(Serialize)]
pub struct RequestRef<'a> {
    pub project: &'a Project,
    pub engine: EngineKind,
}

#[derive(Deserialize)]
pub struct Request {
    pub project: Project,
    #[serde(default)]
    pub engine: EngineKind,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Message {
    /// Heartbeat: the worker is alive and making progress.
    Progress,
    Done {
        result: OpResult,
    },
    Error {
        message: String,
    },
}
