//! Opens a project in the core and calculates it, printing the time of each step:
//! `cargo run --release -p voltaris-bench --example open_calc -- examples/server-hall.voltaris`.

use std::time::Instant;

use voltaris_core::Core;
use voltaris_jobs::{Config, Manager, WorkerSpec};

fn main() {
    let path = std::env::args().nth(1).expect("a project file");
    let core = Core::new(Manager::new(Config::new(WorkerSpec::new("unused")), |_| {}));
    let t = Instant::now();
    core.open_project(path.into()).expect("opens");
    println!("open: {:?}", t.elapsed());
    // The transient the UI would start: the suggested horizon, 500 points, profiles on.
    let project = voltaris_project::load(std::path::Path::new(&std::env::args().nth(1).unwrap()))
        .expect("opens")
        .project;
    let horizon = project.suggested_horizon().unwrap_or(0.01);
    println!("suggested horizon: {horizon} s");
    for ramp in [None, Some(horizon / 100.0)] {
        let cfg = voltaris_engine::TranConfig {
            t_stop: horizon,
            t_step: horizon / 500.0,
            startup_ramp: ramp,
            use_profiles: true,
        };
        let t = Instant::now();
        let r =
            voltaris_engine::run_tran_own(&project, &cfg, &voltaris_engine::RunControl::default());
        println!(
            "transient (ramp {ramp:?}): {:?}, {} points, diagnostics {:?}",
            t.elapsed(),
            r.points.len(),
            r.diagnostics
                .iter()
                .map(|d| (d.code, d.detail.clone()))
                .collect::<Vec<_>>()
        );
    }
    for run in 0..3 {
        let t = Instant::now();
        let update = core.calculate().expect("calculates");
        println!(
            "calculate {run}: {:?} ({} bytes)",
            t.elapsed(),
            serde_json::to_vec(&update).map_or(0, |v| v.len())
        );
    }
}
