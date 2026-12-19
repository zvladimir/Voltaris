//! Benchmarks of the per-edit work of the core on synthetic projects of 100, 500 and 2000 blocks.
//!
//! `cargo bench -p voltaris-bench -- --save-baseline <name>` keeps the numbers;
//! `cargo bench -p voltaris-bench -- --baseline <name>` compares against them later.
//! `-- simulation` limits the run to the ngspice part, `-- own_engine` to our own solver, `-- edit` to the edits, and so on.

use std::hint::black_box;
use std::time::Duration;

use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion};
use voltaris_analysis::{analyze, AnalysisConfig};
use voltaris_bench::{synthetic, Synthetic};
use voltaris_core::{Core, DocUpdate};
use voltaris_engine::{netlist_text, run_op, run_op_own, Ngspice, RunControl};
use voltaris_jobs::{Config, Manager, WorkerSpec};
use voltaris_model::{resolve, Block, BlockKind, Op, Pos, Project, Uuid};

const SIZES: [usize; 3] = [100, 500, 2000];

/// A core with the project open, as the app has it. No sweep is started, so the worker program
/// is never run.
fn core_with(project: &Project) -> Core {
    let core = Core::new(Manager::new(Config::new(WorkerSpec::new("unused")), |_| {}));
    core.load(project.clone()).expect("the project loads");
    core
}

/// An update as the IPC layer sends it.
fn json(update: &DocUpdate) -> Vec<u8> {
    serde_json::to_vec(update).expect("serializes")
}

fn moved(p: &Project, id: Uuid) -> Pos {
    let at = p.layout[&id];
    Pos {
        x: at.x + 7.0,
        y: at.y + 3.0,
    }
}

fn edits(s: &Synthetic) -> Vec<(&'static str, Op)> {
    let p = &s.project;
    let mut in_group = Block::new(BlockKind::Load, "Extra load");
    in_group.id = Uuid::from_u128(u128::MAX);
    in_group.group = Some(s.cloned_group);
    vec![
        (
            "move_plain",
            Op::MoveBlock {
                id: s.plain_block,
                pos: moved(p, s.plain_block),
            },
        ),
        (
            "move_cloned",
            Op::MoveBlock {
                id: s.cloned_block,
                pos: moved(p, s.cloned_block),
            },
        ),
        (
            "drag_50",
            Op::Batch {
                ops: s
                    .selection
                    .iter()
                    .map(|id| Op::MoveBlock {
                        id: *id,
                        pos: moved(p, *id),
                    })
                    .collect(),
            },
        ),
        (
            "set_param",
            Op::SetParam {
                id: s.param_block,
                key: "power".into(),
                value: 2.5,
            },
        ),
        (
            "add_to_cloned_group",
            Op::AddBlock {
                block: in_group,
                pos: Pos { x: 0.0, y: -300.0 },
            },
        ),
    ]
}

fn per_edit_work(c: &mut Criterion) {
    let mut g = c.benchmark_group("state");
    for n in SIZES {
        let s = synthetic(n);
        let p = &s.project;
        let high_load = p.scenarios.iter().find(|x| x.name == "High load").unwrap();
        let core = core_with(p);
        eprintln!(
            "size {n}: {} blocks, {} wires, whole state as JSON {} KB (without a result)",
            p.blocks.len(),
            p.wires.len(),
            json(&core.state().unwrap()).len() / 1024
        );
        g.bench_with_input(BenchmarkId::new("clone", n), p, |b, p| {
            b.iter(|| black_box(p.clone()))
        });
        g.bench_with_input(BenchmarkId::new("resolve", n), p, |b, p| {
            b.iter(|| black_box(resolve(p).is_ok()))
        });
        g.bench_with_input(BenchmarkId::new("model_hash", n), p, |b, p| {
            b.iter(|| black_box(p.calc_fingerprint()))
        });
        g.bench_with_input(BenchmarkId::new("with_scenario", n), p, |b, p| {
            b.iter(|| black_box(p.with_scenario(high_load)))
        });
        g.bench_with_input(BenchmarkId::new("suggested_horizon", n), p, |b, p| {
            b.iter(|| black_box(p.suggested_horizon()))
        });
        g.bench_with_input(BenchmarkId::new("project_json", n), p, |b, p| {
            b.iter(|| black_box(serde_json::to_vec(p).unwrap().len()))
        });
        // The whole state, as sent on opening a project or when the frontend starts over.
        g.bench_function(BenchmarkId::new("doc_state_json", n), |b| {
            b.iter(|| black_box(json(&core.state().unwrap()).len()))
        });
        g.bench_with_input(BenchmarkId::new("netlist", n), p, |b, p| {
            b.iter(|| black_box(netlist_text(p).unwrap().len()))
        });
    }
    g.finish();
}

/// Every routine below hands the edited project back: dropping a big project takes about as long
/// as cloning it, and criterion drops what a routine returns outside of the measured time.
fn edit_ops(c: &mut Criterion) {
    let mut g = c.benchmark_group("edit");
    for n in SIZES {
        let s = synthetic(n);
        for (name, op) in edits(&s) {
            g.bench_function(BenchmarkId::new(name, n), |b| {
                b.iter_batched(
                    || (s.project.clone(), op.clone()),
                    |(mut p, op)| {
                        let inverse = p.apply_synced(op).unwrap();
                        (p, inverse)
                    },
                    BatchSize::LargeInput,
                )
            });
        }
    }
    g.finish();
}

/// What one edit costs the core end to end, as a command of the app: apply it, build the update
/// and write it as JSON. Apart from `edit_ops`, so that no core is alive while those run.
fn edit_roundtrips(c: &mut Criterion) {
    let mut g = c.benchmark_group("edit");
    for n in SIZES {
        let s = synthetic(n);
        // The edits go back and forth, so that every one changes something.
        let core = core_with(&s.project);
        let set_param = |value| Op::SetParam {
            id: s.param_block,
            key: "power".into(),
            value,
        };
        let at = s.project.layout[&s.plain_block];
        let move_to = |dx| Op::MoveBlock {
            id: s.plain_block,
            pos: Pos {
                x: at.x + dx,
                y: at.y,
            },
        };
        eprintln!(
            "size {n}: update after a parameter edit {} bytes, after a move {} bytes",
            json(&core.apply_op(set_param(2.0)).unwrap()).len(),
            json(&core.apply_op(move_to(5.0)).unwrap()).len(),
        );
        let mut flip = false;
        g.bench_function(BenchmarkId::new("set_param_roundtrip", n), |b| {
            b.iter(|| {
                flip = !flip;
                let update = core
                    .apply_op(set_param(if flip { 2.5 } else { 1.5 }))
                    .unwrap();
                black_box(json(&update).len())
            })
        });
        g.bench_function(BenchmarkId::new("move_roundtrip", n), |b| {
            b.iter(|| {
                flip = !flip;
                let update = core
                    .apply_op(move_to(if flip { 7.0 } else { 3.0 }))
                    .unwrap();
                black_box(json(&update).len())
            })
        });
    }
    g.finish();
}

fn simulation(c: &mut Criterion) {
    if Ngspice::locate().is_none() {
        eprintln!("ngspice not found: simulation benchmarks skipped");
        return;
    }
    let mut g = c.benchmark_group("simulation");
    g.sample_size(10).measurement_time(Duration::from_secs(20));
    // Smallest possible scheme: the cost of starting ngspice and reading its output.
    let tiny = {
        let mut p = Project::default();
        let src = Block::new(BlockKind::Source, "Source");
        let load = Block::new(BlockKind::Load, "Load");
        let wire = voltaris_model::Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: voltaris_model::PortRef {
                block: src.id,
                port: "out".into(),
            },
            to: voltaris_model::PortRef {
                block: load.id,
                port: "in".into(),
            },
        };
        let at = Pos { x: 0.0, y: 0.0 };
        p.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: src,
                    pos: at,
                },
                Op::AddBlock {
                    block: load,
                    pos: at,
                },
                Op::Connect { wire },
            ],
        })
        .unwrap();
        p
    };
    g.bench_function("op_tiny", |b| b.iter(|| black_box(run_op(&tiny))));
    for n in SIZES {
        let p = synthetic(n).project;
        let r = run_op(&p);
        assert!(!r.has_errors(), "size {n}: {:?}", r.diagnostics);
        let core = core_with(&p);
        let calculated = json(&core.calculate().unwrap()).len();
        eprintln!(
            "size {n}: .op took {:.0} ms in ngspice; update with the result {} KB, whole state {} KB",
            r.elapsed_ms,
            calculated / 1024,
            json(&core.state().unwrap()).len() / 1024
        );
        g.bench_with_input(BenchmarkId::new("op", n), &p, |b, p| {
            b.iter(|| black_box(run_op(p)))
        });
        let resolved = resolve(&p).unwrap().project;
        g.bench_with_input(BenchmarkId::new("analyze", n), &resolved, |b, p| {
            b.iter(|| black_box(analyze(p, &r, &AnalysisConfig::default())))
        });
    }
    g.finish();
}

/// The operating point with our own engine (needs nothing outside the application), and the whole
/// recalculation of the core with it, as the app does after an edit.
fn own_engine(c: &mut Criterion) {
    let mut g = c.benchmark_group("own_engine");
    g.sample_size(20).measurement_time(Duration::from_secs(10));
    let control = RunControl::default();
    for n in SIZES {
        let p = synthetic(n).project;
        let r = run_op_own(&p, &control);
        assert!(!r.has_errors(), "size {n}: {:?}", r.diagnostics);
        g.bench_with_input(BenchmarkId::new("op", n), &p, |b, p| {
            b.iter(|| black_box(run_op_own(p, &control)))
        });
        let core = core_with(&p);
        g.bench_function(BenchmarkId::new("recalculate_after_edit", n), |b| {
            let id = p.blocks[0].id;
            let mut value = 1.0;
            b.iter(|| {
                // A new parameter value is a new model: nothing comes from the cache.
                value += 1e-6;
                let key = p
                    .blocks
                    .iter()
                    .find_map(|b| b.params.keys().next().map(|k| (b.id, k.clone())))
                    .unwrap_or((id, "voltage".into()));
                core.apply_op(Op::SetParam {
                    id: key.0,
                    key: key.1,
                    value,
                })
                .unwrap();
                black_box(core.calculate().unwrap())
            })
        });
    }
    g.finish();
}

criterion_group!(
    benches,
    per_edit_work,
    edit_ops,
    edit_roundtrips,
    simulation,
    own_engine
);
criterion_main!(benches);
