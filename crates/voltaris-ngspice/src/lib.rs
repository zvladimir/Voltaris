//! ngspice as a backend: the netlist of a project as text, the ngspice process, and the reading
//! of what it writes. It knows nothing of the results the application shows (`voltaris-engine`).

mod control;
mod netlist;
mod process;
mod rawdata;

pub use control::RunControl;
pub use netlist::{
    build, build_demand, build_with, probe, Netlist, DEMAND_STEPS, OPTION_LADDER, SWEEP_FILE,
    TRAN_FILE,
};
pub use process::{Ngspice, RunError};
pub use rawdata::{parse_raw, parse_tran, Row};
