//! Cancelling a run from another thread.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Lets another thread cancel a run and watch that it is making progress.
#[derive(Debug, Default)]
pub struct RunControl {
    cancel: AtomicBool,
    ticks: AtomicU64,
}

impl RunControl {
    /// Asks the running simulation to stop; ngspice is killed within a few milliseconds.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Records progress made outside the ngspice loop (also lets tests fake a slow-but-alive worker).
    pub fn pulse(&self) {
        self.ticks.fetch_add(1, Ordering::Relaxed);
    }

    /// Grows while the supervising loop is alive; a frozen value means the caller is stuck.
    pub fn ticks(&self) -> u64 {
        self.ticks.load(Ordering::Relaxed)
    }
}
