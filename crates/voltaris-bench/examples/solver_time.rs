//! Time of the operating point on a synthetic project of N blocks with each engine:
//! `cargo run --release -p voltaris-bench --example solver_time -- 2000`.

use std::time::Instant;

use voltaris_engine::{engine, EngineKind, RunControl};

fn main() {
    let blocks: usize = std::env::args()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(2000);
    let project = voltaris_bench::synthetic(blocks).project;
    let control = RunControl::default();
    for kind in [EngineKind::Voltaris, EngineKind::Ngspice] {
        for run in 0..3 {
            let t = Instant::now();
            let r = engine(kind).op(&project, &control);
            println!(
                "{:?} run {run}: {:.1} ms, errors: {}, blocks: {}",
                kind,
                t.elapsed().as_secs_f64() * 1e3,
                r.has_errors(),
                r.blocks.len()
            );
        }
    }
}
