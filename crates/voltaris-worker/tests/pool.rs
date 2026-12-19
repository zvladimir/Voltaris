//! End to end: the real worker binary driven by the job manager. Needs ngspice.
//! The fault cases use the worker's debug-only `VOLTARIS_WORKER_FAULT` hook.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use voltaris_engine::runs::{CaseErrorCode, CaseState, RunResult, Sweep, SweepAxis};
use voltaris_engine::EngineKind;
use voltaris_jobs::{Config, Event, Manager, WorkerSpec};
use voltaris_model::{Block, BlockKind, Op, PortRef, Pos, Project, Uuid, Wire};

/// The worker processes run ngspice; without it these tests have nothing to check.
fn no_ngspice() -> bool {
    let missing = voltaris_engine::Ngspice::locate().is_none();
    if missing {
        eprintln!("ngspice not found: test skipped");
    }
    missing
}

fn scheme() -> (Project, Uuid) {
    let mut p = Project::default();
    let mut src = Block::new(BlockKind::Source, "S");
    src.params.insert("voltage".into(), 12.0);
    src.params.insert("resistance".into(), 0.1);
    let mut load = Block::new(BlockKind::Load, "L");
    load.params.insert("power".into(), 10.0);
    let (s, l) = (src.id, load.id);
    let at = Pos { x: 0.0, y: 0.0 };
    p.apply(Op::AddBlock {
        block: src,
        pos: at,
    })
    .unwrap();
    p.apply(Op::AddBlock {
        block: load,
        pos: at,
    })
    .unwrap();
    p.apply(Op::Connect {
        wire: Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: s,
                port: "out".into(),
            },
            to: PortRef {
                block: l,
                port: "in".into(),
            },
        },
    })
    .unwrap();
    (p, s)
}

fn config(fault: Option<&str>) -> Config {
    let mut spec = WorkerSpec::new(env!("CARGO_BIN_EXE_voltaris-worker"));
    if let Some(f) = fault {
        spec.env.push(("VOLTARIS_WORKER_FAULT".into(), f.into()));
    }
    let mut c = Config::new(spec);
    c.workers = 4;
    c.pulse_timeout = Duration::from_millis(800);
    c.case_timeout = Duration::from_secs(3);
    c.max_retries = 1;
    c.kill_grace = Duration::from_millis(300);
    c
}

fn voltage_sweep(src: Uuid, from: f64, to: f64) -> Sweep {
    Sweep {
        axes: vec![SweepAxis {
            block: src,
            key: "voltage".into(),
            start: from,
            stop: to,
            step: 1.0,
        }],
    }
}

fn wait_finished(m: &Manager, id: Uuid, limit: Duration) -> RunResult {
    let start = Instant::now();
    loop {
        let run = m.run(id).expect("batch exists");
        if run.is_finished() {
            return run;
        }
        assert!(
            start.elapsed() < limit,
            "batch did not finish: {:?}",
            m.infos()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn sweep_runs_in_parallel_and_matches_the_analytic_solution() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let events = Arc::new(Mutex::new(0u32));
    let counter = Arc::clone(&events);
    let m = Manager::new(config(None), move |_: Event| *counter.lock().unwrap() += 1);
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 5.0, 24.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(60));
    assert_eq!(run.cases.len(), 20);
    for (case, v) in run.cases.iter().zip(5..=24) {
        assert_eq!(case.state, CaseState::Done, "{case:?}");
        assert_eq!(case.attempts, 1);
        // V = (E + sqrt(E^2 - 4 R P)) / 2 for a 10 W load behind 0.1 ohm, when feasible.
        let e = f64::from(v);
        let disc = e * e - 4.0 * 0.1 * 10.0;
        let result = case.result.as_ref().unwrap();
        let load = result
            .blocks
            .values()
            .find(|b| b.p_out.is_none() && b.v_in.is_some())
            .unwrap();
        if disc >= 0.0 {
            let vl = (e + disc.sqrt()) / 2.0;
            assert!((load.v_in.unwrap() - vl).abs() < 1e-3 * vl, "E={e}");
        }
    }
    assert!(*events.lock().unwrap() >= 20);
}

#[test]
fn a_hung_worker_times_out_without_affecting_other_cases() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    // The case with voltage 13 hangs silently; 12 and 14 are fine.
    let m = Manager::new(config(Some("hang@voltage=13")), |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 12.0, 14.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(30));
    let states: Vec<_> = run.cases.iter().map(|c| c.state).collect();
    assert_eq!(
        states,
        [CaseState::Done, CaseState::Timeout, CaseState::Done]
    );
    let hung = &run.cases[1];
    assert_eq!(hung.attempts, 2, "one automatic retry");
    assert!(
        hung.error
            .as_ref()
            .and_then(|e| e.detail.as_deref())
            .unwrap()
            .contains("heartbeat"),
        "{:?}",
        hung.error
    );
}

#[test]
fn a_slow_but_alive_worker_hits_the_case_timeout() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let mut cfg = config(Some("slow@voltage=13"));
    cfg.case_timeout = Duration::from_millis(600);
    cfg.max_retries = 0;
    let m = Manager::new(cfg, |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 13.0, 13.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(30));
    assert_eq!(run.cases[0].state, CaseState::Timeout);
    assert!(run.cases[0]
        .error
        .as_ref()
        .and_then(|e| e.detail.as_deref())
        .unwrap()
        .contains("no result after"));
}

#[test]
fn a_crashed_worker_fails_its_case_only_and_is_not_retried() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let m = Manager::new(config(Some("crash@voltage=13")), |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 12.0, 14.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(30));
    let states: Vec<_> = run.cases.iter().map(|c| c.state).collect();
    assert_eq!(
        states,
        [CaseState::Done, CaseState::Failed, CaseState::Done]
    );
    let crashed = &run.cases[1];
    assert_eq!(crashed.attempts, 1);
    assert!(
        crashed
            .error
            .as_ref()
            .and_then(|e| e.detail.as_deref())
            .unwrap()
            .contains("injected crash"),
        "{:?}",
        crashed.error
    );
}

#[test]
fn unreadable_worker_output_fails_the_case() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let m = Manager::new(config(Some("garbage@voltage=13")), |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 13.0, 13.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(30));
    assert_eq!(run.cases[0].state, CaseState::Failed);
    assert!(run.cases[0]
        .error
        .as_ref()
        .and_then(|e| e.detail.as_deref())
        .unwrap()
        .contains("unreadable"));
}

#[test]
fn a_missing_worker_binary_fails_cases_instead_of_panicking() {
    let (p, src) = scheme();
    let m = Manager::new(Config::new(WorkerSpec::new("/nonexistent/worker")), |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 12.0, 13.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(10));
    assert!(run.cases.iter().all(|c| c.state == CaseState::Failed));
    assert_eq!(
        run.cases[0].error.as_ref().map(|e| e.code),
        Some(CaseErrorCode::WorkerStart)
    );
}

#[test]
fn cancel_stops_running_and_queued_cases_but_keeps_finished_ones() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let mut cfg = config(Some("slow@voltage=15"));
    cfg.workers = 1; // strictly sequential: 12, 13, 14 finish, 15 runs "forever", the rest wait
    cfg.case_timeout = Duration::from_secs(60);
    let m = Manager::new(cfg, |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 12.0, 18.0),
            "h".into(),
        )
        .unwrap();
    let start = Instant::now();
    while m.run(id).unwrap().cases[3].state != CaseState::Running {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "case 4 never started"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    // Partial results are available while the batch is still running.
    let partial = m.run(id).unwrap();
    assert!(partial.cases[..3]
        .iter()
        .all(|c| c.state == CaseState::Done));
    assert!(!partial.is_finished());

    m.cancel_batch(id);
    let run = wait_finished(&m, id, Duration::from_secs(10));
    let states: Vec<_> = run.cases.iter().map(|c| c.state).collect();
    assert_eq!(&states[..3], [CaseState::Done; 3]);
    assert!(
        states[3..].iter().all(|s| *s == CaseState::Cancelled),
        "{states:?}"
    );
    assert!(run.cases[0].result.is_some());
}

#[test]
fn dropping_the_manager_kills_running_workers() {
    if no_ngspice() {
        return;
    }
    let (p, src) = scheme();
    let mut cfg = config(Some("hang@voltage=13"));
    // Unique command line, so the check below sees only this test's workers.
    let tag = format!("--test-tag={}", Uuid::new_v4());
    cfg.worker.args.push(tag.clone());
    cfg.pulse_timeout = Duration::from_secs(60);
    cfg.case_timeout = Duration::from_secs(60);
    let m = Manager::new(cfg, |_| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Ngspice,
            voltage_sweep(src, 13.0, 13.0),
            "h".into(),
        )
        .unwrap();
    let start = Instant::now();
    while m.run(id).unwrap().cases[0].state != CaseState::Running {
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(10));
    }
    std::thread::sleep(Duration::from_millis(300)); // the worker process is up and "hanging"
    let before = Instant::now();
    drop(m);
    assert!(
        before.elapsed() < Duration::from_secs(5),
        "shutdown must not wait for the hang"
    );
    // No voltaris-worker process may be left behind.
    std::thread::sleep(Duration::from_millis(300));
    let left = std::process::Command::new("pgrep")
        .args(["-f", &tag])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    assert!(left.is_empty(), "orphan workers: {left}");
}

#[test]
fn a_timeline_runs_one_case_per_instant_with_the_profile_values() {
    if no_ngspice() {
        return;
    }
    use voltaris_model::{Interpolation, LoadProfile, ProfilePoint, ProfileQuantity, ProfileShape};
    let (mut p, _src) = scheme();
    let load = p
        .blocks
        .iter()
        .find(|b| b.kind == BlockKind::Load)
        .unwrap()
        .id;
    let profile = LoadProfile {
        id: Uuid::new_v4(),
        name: "step".into(),
        quantity: ProfileQuantity::Power,
        shape: ProfileShape::Table {
            points: vec![
                ProfilePoint { t: 0.0, value: 2.0 },
                ProfilePoint {
                    t: 1.0,
                    value: 10.0,
                },
            ],
            interpolation: Interpolation::Step,
        },
    };
    p.apply(Op::SetProfile {
        id: profile.id,
        profile: Some(profile.clone()),
    })
    .unwrap();
    p.apply(Op::SetBlockProfile {
        id: load,
        profile: Some(profile.id),
    })
    .unwrap();

    let m = Manager::new(config(None), |_| {});
    let id = m
        .start_timeline(&p, EngineKind::Ngspice, 2.0, 100, "h".into())
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(30));
    assert_eq!(run.times, [0.0, 1.0, 1.0, 2.0]);
    assert!(run.info().timeline);
    let powers: Vec<f64> = run
        .cases
        .iter()
        .map(|c| {
            assert_eq!(c.state, CaseState::Done, "{c:?}");
            c.result.as_ref().unwrap().blocks[&load].p_in.unwrap()
        })
        .collect();
    for (got, want) in powers.iter().zip([2.0, 2.0, 10.0, 10.0]) {
        assert!((got - want).abs() < 1e-3 * want, "{powers:?}");
    }
    // A project without profiles is refused.
    let (plain, _) = scheme();
    assert!(m
        .start_timeline(&plain, EngineKind::Ngspice, 2.0, 100, "h".into())
        .is_err());
}

#[test]
fn a_sweep_on_our_own_engine_runs_in_process_and_matches_the_analytic_solution() {
    let (p, src) = scheme();
    // The worker program does not exist: nothing may try to start it.
    let mut c = config(None);
    c.worker = WorkerSpec::new("/nonexistent/worker");
    let m = Manager::new(c, |_: Event| {});
    let id = m
        .start_batch(
            &p,
            EngineKind::Voltaris,
            voltage_sweep(src, 5.0, 24.0),
            "h".into(),
        )
        .unwrap();
    let run = wait_finished(&m, id, Duration::from_secs(20));
    assert_eq!(run.engine, "voltaris");
    assert_eq!(run.cases.len(), 20);
    for (case, v) in run.cases.iter().zip(5..=24) {
        let e = f64::from(v);
        let disc = e * e - 4.0 * 0.1 * 10.0;
        if disc < 0.0 {
            // Beyond what the source can give: the exact fold is reported.
            continue;
        }
        assert_eq!(case.state, CaseState::Done, "{case:?}");
        let result = case.result.as_ref().unwrap();
        let load = result
            .blocks
            .values()
            .find(|b| b.p_out.is_none() && b.v_in.is_some())
            .unwrap();
        let expected = (e + disc.sqrt()) / 2.0;
        assert!(
            (load.v_in.unwrap() - expected).abs() < 1e-4,
            "{v}: {load:?}"
        );
    }
}
