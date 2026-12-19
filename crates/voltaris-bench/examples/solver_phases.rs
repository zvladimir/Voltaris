//! Where the time of the operating point goes on a synthetic project: `... -- 2000`.

use std::time::Instant;

use voltaris_circuit::{build, BuildOptions};
use voltaris_solver::{solve_op, Options};

fn main() {
    let blocks: usize = std::env::args()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(2000);
    let project = voltaris_bench::synthetic(blocks).project;
    for _ in 0..3 {
        let t = Instant::now();
        let resolved = voltaris_model::resolve(&project).unwrap().project;
        let t_resolve = t.elapsed();
        let t = Instant::now();
        let diagnostics = voltaris_engine::check(&resolved);
        let t_check = t.elapsed();
        let t = Instant::now();
        let circuit = build(&resolved, &BuildOptions::default());
        let t_build = t.elapsed();
        let t = Instant::now();
        let solution = solve_op(&circuit.circuit, &Options::default()).unwrap();
        let t_solve = t.elapsed();
        println!(
            "resolve {:.1} ms, check {:.1} ms, build {:.1} ms, solve {:.1} ms ({} iterations, {} elements), {} diagnostics",
            t_resolve.as_secs_f64() * 1e3,
            t_check.as_secs_f64() * 1e3,
            t_build.as_secs_f64() * 1e3,
            t_solve.as_secs_f64() * 1e3,
            solution.iterations,
            circuit.circuit.elements.len(),
            diagnostics.len()
        );
    }
}
