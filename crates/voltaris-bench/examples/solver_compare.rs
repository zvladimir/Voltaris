//! Calculates every project in a directory (or the given files) with both engines and lists
//! where they disagree: `cargo run --release -p voltaris-bench --example solver_compare -- dir/`.
//! Numbers agree when they differ by less than 1e-4 of the larger one (or 1e-6 absolutely), or are both below 20 mV.

use std::time::Instant;

use voltaris_engine::{engine, EngineKind, OpResult, RunControl};

fn agree(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        // Below 20 mV a net is dead (behind an off diode): only leak currents set it.
        (Some(a), Some(b)) if a.abs() < 0.02 && b.abs() < 0.02 => true,
        (Some(a), Some(b)) => (a - b).abs() <= 1e-6 + 1e-4 * a.abs().max(b.abs()),
        (None, None) => true,
        _ => false,
    }
}

fn codes(r: &OpResult) -> Vec<String> {
    let mut c: Vec<String> = r
        .diagnostics
        .iter()
        .map(|d| format!("{:?}", d.code))
        .collect();
    c.sort();
    c
}

fn main() {
    let mut files = Vec::new();
    for arg in std::env::args().skip(1) {
        let path = std::path::PathBuf::from(arg);
        if path.is_dir() {
            let mut inner: Vec<_> = std::fs::read_dir(&path)
                .expect("cannot read the directory")
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "voltaris"))
                .collect();
            inner.sort();
            files.extend(inner);
        } else {
            files.push(path);
        }
    }
    let control = RunControl::default();
    let (mut same, mut different, mut ours_failed) = (0, 0, 0);
    let (mut only_diagnostics, mut values_differ, mut past_fold) = (0, 0, 0);
    let (mut t_ng, mut t_own) = (0.0, 0.0);
    for path in &files {
        let project = voltaris_project::load(path).expect("a project").project;
        let t = Instant::now();
        let ng = engine(EngineKind::Ngspice).op(&project, &control);
        t_ng += t.elapsed().as_secs_f64();
        let t = Instant::now();
        let mut own = voltaris_engine::run_op_own(&project, &control);
        own.engine = Some(EngineKind::Voltaris);
        let spent = t.elapsed().as_secs_f64();
        t_own += spent;
        if spent > 0.1 {
            println!("{}: ours took {spent:.2} s", path.display());
        }
        let file = path.file_name().unwrap().to_string_lossy();
        let mut problems = Vec::new();
        if let Ok(name) = std::env::var("SHOWBLOCK") {
            for b in project.blocks.iter().filter(|b| b.name == name) {
                println!(
                    "  ngspice {:?}\n  ours    {:?}",
                    ng.blocks.get(&b.id),
                    own.blocks.get(&b.id)
                );
            }
        }
        if std::env::var_os("VERBOSE").is_some() {
            for (who, r) in [("ngspice", &ng), ("ours", &own)] {
                for d in &r.diagnostics {
                    println!(
                        "  {file} {who}: {:?} block={:?} values={:?} detail={:?}",
                        d.code,
                        d.block.map(|b| project
                            .blocks
                            .iter()
                            .find(|x| x.id == b)
                            .map(|x| x.name.clone())),
                        d.values,
                        d.detail
                    );
                }
            }
        }
        if own.has_errors() && !ng.has_errors() {
            ours_failed += 1;
            for d in own.diagnostics.iter().filter(|d| d.detail.is_some()) {
                problems.push(format!("ours: {:?}", d.detail));
            }
        }
        if codes(&ng) != codes(&own) {
            problems.push(format!("diagnostics {:?} vs {:?}", codes(&ng), codes(&own)));
        }
        for b in &project.blocks {
            let (Some(x), Some(y)) = (ng.blocks.get(&b.id), own.blocks.get(&b.id)) else {
                continue;
            };
            for (what, p, q) in [
                ("v_in", x.v_in, y.v_in),
                ("v_out", x.v_out, y.v_out),
                ("i_in", x.i_in, y.i_in),
                ("i_out", x.i_out, y.i_out),
            ] {
                if !agree(p, q) {
                    problems.push(format!("{} {what}: {p:?} vs {q:?}", b.name));
                }
            }
        }
        if problems.is_empty() {
            same += 1;
        } else {
            different += 1;
            if problems.iter().all(|p| p.starts_with("diagnostics")) {
                only_diagnostics += 1;
            } else if codes(&ng).contains(&"DemandBeyondSupply".to_owned())
                && codes(&own).contains(&"DemandBeyondSupply".to_owned())
            {
                // Both say the supply is short; the state past the fold is arbitrary.
                past_fold += 1;
            } else if !own.has_errors() || ng.has_errors() {
                values_differ += 1;
            }
            println!(
                "{file}: {} differences, first: {}",
                problems.len(),
                problems[0]
            );
        }
    }
    println!(
        "of the differences: {only_diagnostics} only in diagnostics (block numbers agree), {values_differ} in numbers, {past_fold} in the arbitrary state past the fold"
    );
    println!(
        "{same} agree, {different} differ ({ours_failed} where only ours failed); ngspice {:.2} s, ours {:.2} s",
        t_ng, t_own
    );
}
