//! Simulates every project (a directory or files) in time with both engines and compares the
//! curves of the block voltages and currents:
//! `cargo run --release -p voltaris-bench --example tran_compare -- examples/rover.voltaris`.
//! `T_STOP` (default 5 ms) and `POINTS` (default 100) set the run; `RAMP=0` starts from the
//! steady state instead of from zero.

use std::time::Instant;

use voltaris_engine::{engine, EngineKind, RunControl, TranConfig};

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
    let var = |name: &str, default: f64| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let t_stop = var("T_STOP", 5e-3);
    let points = var("POINTS", 100.0);
    let ramp = var("RAMP", 1.0) != 0.0;
    let profiles = var("PROFILES", 0.0) != 0.0;
    let cfg = TranConfig {
        t_stop,
        t_step: t_stop / points,
        startup_ramp: ramp.then_some(t_stop / 10.0),
        use_profiles: profiles,
    };
    let control = RunControl::default();
    let (mut good, mut bad, mut skipped) = (0, 0, 0);
    let (mut t_ng, mut t_own) = (0.0, 0.0);
    for path in &files {
        let project = voltaris_project::load(path).expect("a project").project;
        let t = Instant::now();
        let ng = engine(EngineKind::Ngspice).tran(&project, &cfg, &control);
        t_ng += t.elapsed().as_secs_f64();
        if std::env::var_os("PROGRESS").is_some() {
            println!("{}: ngspice done in {:.2} s", path.display(), t_ng);
        }
        let t = Instant::now();
        let own = engine(EngineKind::Voltaris).tran(&project, &cfg, &control);
        let spent = t.elapsed().as_secs_f64();
        t_own += spent;
        if spent > 1.0 {
            println!("{}: ours took {spent:.1} s", path.display());
        }
        let file = path.file_name().unwrap().to_string_lossy();
        if ng.has_errors() || ng.points.is_empty() {
            skipped += 1;
            continue;
        }
        if own.has_errors() && std::env::var_os("PARTIAL").is_none()
            || own.points.len() != ng.points.len() && !own.has_errors()
        {
            bad += 1;
            println!(
                "{file}: ours failed or differs in length: {:?} ({} vs {} points)",
                own.diagnostics
                    .iter()
                    .map(|d| (d.code, d.detail.clone()))
                    .collect::<Vec<_>>(),
                own.points.len(),
                ng.points.len()
            );
            continue;
        }
        if let Ok(show) = std::env::var("SHOW") {
            for b in project.blocks.iter().filter(|b| b.name == show) {
                for (i, t) in ng.times.iter().enumerate() {
                    let (x, y) = (&ng.points[i].blocks[&b.id], &own.points[i].blocks[&b.id]);
                    if i % 5 == 0 {
                        println!(
                            "t={t:.2e} v_in {:?}/{:?} i_in {:?}/{:?}",
                            x.v_in, y.v_in, x.i_in, y.i_in
                        );
                    }
                }
            }
        }
        // Worst deviation of any curve, relative to the swing of that curve (and 1 % of the
        // largest value, so a flat curve does not blow up the ratio).
        let mut worst: (f64, String) = (0.0, String::new());
        for b in &project.blocks {
            for (what, get) in [
                (
                    "v_in",
                    (|r: &voltaris_engine::BlockResult| r.v_in) as fn(&_) -> Option<f64>,
                ),
                ("v_out", |r| r.v_out),
                ("i_in", |r| r.i_in),
                ("i_out", |r| r.i_out),
            ] {
                let series = |points: &[voltaris_engine::OpResult]| -> Vec<Option<f64>> {
                    points
                        .iter()
                        .map(|p| p.blocks.get(&b.id).and_then(get))
                        .collect()
                };
                let (x, y) = (series(&ng.points), series(&own.points));
                let values: Vec<f64> = x.iter().flatten().copied().collect();
                if values.is_empty() {
                    continue;
                }
                let hi = values.iter().cloned().fold(f64::MIN, f64::max);
                let lo = values.iter().cloned().fold(f64::MAX, f64::min);
                // A net below 0.1 V (or a current below 1 mA) is dead: only leaks set it.
                let floor = if what.starts_with('v') { 0.1 } else { 1e-3 };
                let scale = (hi - lo).max(0.01 * hi.abs().max(lo.abs())).max(floor);
                for (p, q) in x.iter().zip(&y) {
                    let d = match (p, q) {
                        (Some(p), Some(q)) => (p - q).abs() / scale,
                        (None, None) => 0.0,
                        _ => 1.0,
                    };
                    if d > worst.0 {
                        worst = (d, format!("{} {what}", b.name));
                    }
                }
            }
        }
        if worst.0 < 0.02 {
            good += 1;
        } else {
            bad += 1;
            println!(
                "{file}: worst deviation {:.1} % at {}",
                worst.0 * 100.0,
                worst.1
            );
        }
    }
    println!(
        "{good} match (within 2 % of each curve's swing), {bad} differ, {skipped} skipped (ngspice failed); ngspice {t_ng:.2} s, ours {t_own:.2} s"
    );
}
