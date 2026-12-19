//! Job manager: queue, worker process pool, watchdog, partial results.
//!
//! A *batch* is a parameter sweep; each point is a *case* simulated by its own worker process
//! (`voltaris-worker`), so a hung or crashing simulator affects only that case.

mod manager;
pub mod protocol;

pub use manager::{default_workers, Config, Event, Manager, WorkerSpec};
