//! The calculation layer of the application: the results a calculation gives, the checks of a
//! scheme, the engines that calculate (our own solver and ngspice), and the reading of their
//! values into per-block results.
//!
//! [`engine`] picks an engine; [`check`] finds problems that need no simulator.

mod check;
mod collect;
mod engine;
mod ngspice_run;
mod op_policy;
mod own;
mod result;
pub mod runs;
mod tran;

pub use check::{check, unsupplied};
pub use engine::{engine, Engine, EngineKind};
pub use ngspice_run::{netlist_text, run_op};
pub use own::{run_op as run_op_own, run_tran as run_tran_own};
pub use result::*;
pub use tran::{run_tran, TranConfig, TranResult};
pub use voltaris_ngspice::{
    build as build_netlist, build_demand, Netlist, Ngspice, RunControl, RunError, OPTION_LADDER,
};

// Only the crate's own tests need these from here.
#[cfg(test)]
pub(crate) use ngspice_run::run_op_with;
#[cfg(test)]
pub(crate) use tran::run_tran_with;
#[cfg(test)]
pub(crate) use voltaris_circuit::R_MIN;

#[cfg(test)]
mod tests;
