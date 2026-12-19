//! The job manager: a queue of cases and a pool of slot threads, each supervising one worker
//! process at a time. The application never runs a simulation itself, so a hung or crashed
//! simulator costs one case, not the application.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use voltaris_engine::runs::{
    expand, CaseError, CaseErrorCode, CasePlan, CaseResult, CaseState, RunInfo, RunResult, Sweep,
    SweepError,
};
use voltaris_engine::{EngineKind, OpResult};
use voltaris_model::{Project, Uuid};

use crate::protocol::{Message, RequestRef};

/// How to start a worker process.
#[derive(Debug, Clone)]
pub struct WorkerSpec {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl WorkerSpec {
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            env: Vec::new(),
        }
    }

    /// The running executable in worker mode (`<exe> --worker`).
    pub fn current_exe() -> std::io::Result<Self> {
        let mut spec = Self::new(std::env::current_exe()?);
        spec.args.push("--worker".into());
        Ok(spec)
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub worker: WorkerSpec,
    /// Cases simulated in parallel.
    pub workers: usize,
    /// Wall-clock limit of one attempt.
    pub case_timeout: Duration,
    /// A worker that sends no heartbeat for this long is considered hung.
    pub pulse_timeout: Duration,
    /// Extra attempts after a hung one (so `max_retries + 1` launches at most).
    pub max_retries: u32,
    /// How long a worker gets to exit after its stdin is closed, before it is killed.
    pub kill_grace: Duration,
}

impl Config {
    pub fn new(worker: WorkerSpec) -> Self {
        Self {
            worker,
            workers: default_workers(),
            case_timeout: Duration::from_secs(120),
            pulse_timeout: Duration::from_secs(5),
            max_retries: 5,
            kill_grace: Duration::from_secs(1),
        }
    }
}

/// Logical cores minus one, at least one. (Memory is not taken into account yet.)
pub fn default_workers() -> usize {
    thread::available_parallelism()
        .map_or(1, |n| n.get())
        .saturating_sub(1)
        .max(1)
}

/// Something about a batch changed; ask for its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    BatchUpdated(Uuid),
}

struct Case {
    project: Arc<Project>,
    cancel: Arc<AtomicBool>,
    result: CaseResult,
}

struct Batch {
    engine: EngineKind,
    run: RunResult,
    cases: Vec<Case>,
}

impl Batch {
    fn snapshot(&self) -> RunResult {
        let mut run = self.run.clone();
        run.cases = self.cases.iter().map(|c| c.result.clone()).collect();
        run
    }
}

#[derive(Default)]
struct State {
    batches: Vec<Batch>,
    queue: VecDeque<(Uuid, usize)>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    config: Config,
    shutdown: AtomicBool,
    on_event: Box<dyn Fn(Event) + Send + Sync>,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // A panic in a slot thread must not take the whole manager down.
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit(&self, batch: Uuid) {
        (self.on_event)(Event::BatchUpdated(batch));
    }
}

pub struct Manager {
    shared: Arc<Shared>,
    slots: Mutex<Vec<JoinHandle<()>>>,
}

impl Manager {
    /// Starts the slot threads. `on_event` is called from them, never with internal locks held.
    pub fn new(config: Config, on_event: impl Fn(Event) + Send + Sync + 'static) -> Self {
        let shared = Arc::new(Shared {
            state: Mutex::new(State::default()),
            wake: Condvar::new(),
            shutdown: AtomicBool::new(false),
            on_event: Box::new(on_event),
            config,
        });
        let slots = (0..shared.config.workers.max(1))
            .map(|i| {
                let shared = Arc::clone(&shared);
                thread::Builder::new()
                    .name(format!("voltaris-slot-{i}"))
                    .spawn(move || slot_loop(&shared))
                    .expect("spawn slot thread")
            })
            .collect();
        Self {
            shared,
            slots: Mutex::new(slots),
        }
    }

    /// Queues one case per point of `sweep`. Returns the batch id.
    pub fn start_batch(
        &self,
        project: &Project,
        engine: EngineKind,
        sweep: Sweep,
        model_hash: String,
    ) -> Result<Uuid, SweepError> {
        let plans = expand(project, &sweep)?;
        Ok(self.start_plans(plans, engine, sweep, Vec::new(), model_hash))
    }

    /// Quasi-static timeline: one case per instant of `project.timeline(horizon)`, each with
    /// the profiled loads at their value at that instant (`values` of a case is `[t]`).
    pub fn start_timeline(
        &self,
        project: &Project,
        engine: EngineKind,
        horizon: f64,
        max_samples: usize,
        model_hash: String,
    ) -> Result<Uuid, SweepError> {
        let waves = project.waveforms(horizon).map_err(SweepError::Model)?;
        if waves.is_empty() {
            return Err(SweepError::NoProfiles);
        }
        let samples = project
            .timeline(horizon, max_samples)
            .map_err(SweepError::Model)?;
        let times = samples.iter().map(|s| s.t).collect();
        let plans = samples
            .iter()
            .map(|&s| CasePlan {
                values: vec![s.t],
                project: project.at_time(s, &waves),
            })
            .collect();
        Ok(self.start_plans(plans, engine, Sweep::default(), times, model_hash))
    }

    fn start_plans(
        &self,
        plans: Vec<CasePlan>,
        engine: EngineKind,
        sweep: Sweep,
        times: Vec<f64>,
        model_hash: String,
    ) -> Uuid {
        let id = Uuid::new_v4();
        let cases: Vec<Case> = plans
            .into_iter()
            .map(|plan| Case {
                project: Arc::new(plan.project),
                cancel: Arc::new(AtomicBool::new(false)),
                result: CaseResult {
                    values: plan.values,
                    state: CaseState::Queued,
                    attempts: 0,
                    error: None,
                    result: None,
                },
            })
            .collect();
        let created = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64());
        {
            let mut state = self.shared.lock();
            state.queue.extend((0..cases.len()).map(|i| (id, i)));
            state.batches.push(Batch {
                engine,
                run: RunResult {
                    id,
                    created,
                    engine: engine.name().into(),
                    model_hash,
                    sweep,
                    times,
                    cases: Vec::new(),
                },
                cases,
            });
        }
        self.shared.wake.notify_all();
        self.shared.emit(id);
        id
    }

    /// Cancels the queued and running cases of a batch; finished cases keep their results.
    pub fn cancel_batch(&self, id: Uuid) {
        {
            let mut state = self.shared.lock();
            cancel_in(&mut state, Some(id));
        }
        self.shared.emit(id);
    }

    /// Cancels every batch (the project was replaced).
    pub fn cancel_all(&self) {
        let ids: Vec<Uuid> = {
            let mut state = self.shared.lock();
            cancel_in(&mut state, None);
            state.batches.iter().map(|b| b.run.id).collect()
        };
        for id in ids {
            self.shared.emit(id);
        }
    }

    /// Cancels and forgets a batch.
    pub fn remove_batch(&self, id: Uuid) {
        let mut state = self.shared.lock();
        cancel_in(&mut state, Some(id));
        state.batches.retain(|b| b.run.id != id);
    }

    /// Forgets all batches after cancelling them.
    pub fn clear(&self) {
        let mut state = self.shared.lock();
        cancel_in(&mut state, None);
        state.batches.clear();
    }

    pub fn run(&self, id: Uuid) -> Option<RunResult> {
        let state = self.shared.lock();
        state
            .batches
            .iter()
            .find(|b| b.run.id == id)
            .map(Batch::snapshot)
    }

    /// Snapshots of all batches of this session, oldest first.
    pub fn runs(&self) -> Vec<RunResult> {
        self.shared
            .lock()
            .batches
            .iter()
            .map(Batch::snapshot)
            .collect()
    }

    pub fn infos(&self) -> Vec<RunInfo> {
        self.runs().iter().map(RunResult::info).collect()
    }

    /// Stops all workers and slot threads. Called on drop as well.
    pub fn shutdown(&self) {
        self.shared.shutdown.store(true, Ordering::SeqCst);
        self.shared.wake.notify_all();
        let slots = std::mem::take(&mut *self.slots.lock().unwrap_or_else(|e| e.into_inner()));
        for slot in slots {
            let _ = slot.join();
        }
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Marks queued cases cancelled and signals running ones; `None` means every batch.
fn cancel_in(state: &mut State, only: Option<Uuid>) {
    let State { batches, queue } = state;
    for batch in batches
        .iter_mut()
        .filter(|b| only.is_none_or(|id| b.run.id == id))
    {
        for case in &mut batch.cases {
            if case.result.state == CaseState::Queued {
                case.result.state = CaseState::Cancelled;
            }
            case.cancel.store(true, Ordering::SeqCst);
        }
    }
    queue.retain(|(b, _)| only.is_some_and(|id| *b != id));
}

fn slot_loop(shared: &Shared) {
    loop {
        // Take the next job.
        let (batch_id, index, project, cancel, engine) = {
            let mut state = shared.lock();
            loop {
                if shared.shutdown.load(Ordering::SeqCst) {
                    return;
                }
                if let Some((batch_id, index)) = state.queue.pop_front() {
                    let Some(batch) = state.batches.iter_mut().find(|b| b.run.id == batch_id)
                    else {
                        continue; // batch was removed
                    };
                    let engine = batch.engine;
                    let case = &mut batch.cases[index];
                    if case.result.state != CaseState::Queued {
                        continue;
                    }
                    case.result.state = CaseState::Running;
                    break (
                        batch_id,
                        index,
                        Arc::clone(&case.project),
                        Arc::clone(&case.cancel),
                        engine,
                    );
                }
                state = shared.wake.wait(state).unwrap_or_else(|e| e.into_inner());
            }
        };
        shared.emit(batch_id);

        let outcome = run_case(shared, &project, engine, &cancel, &|attempt| {
            update_case(shared, batch_id, index, |r| r.attempts = attempt);
        });

        update_case(shared, batch_id, index, |r| {
            r.state = outcome.state;
            r.attempts = outcome.attempts;
            r.error = outcome.error;
            r.result = outcome.result;
        });
    }
}

fn update_case(shared: &Shared, batch: Uuid, index: usize, f: impl FnOnce(&mut CaseResult)) {
    let found = {
        let mut state = shared.lock();
        match state.batches.iter_mut().find(|b| b.run.id == batch) {
            Some(b) => {
                f(&mut b.cases[index].result);
                true
            }
            None => false,
        }
    };
    if found {
        shared.emit(batch);
    }
}

struct Outcome {
    state: CaseState,
    attempts: u32,
    error: Option<CaseError>,
    result: Option<OpResult>,
}

enum Attempt {
    Done(OpResult),
    Failed(CaseError),
    Cancelled,
    /// Hung or too slow; worth another try.
    Hung(CaseError),
}

fn run_case(
    shared: &Shared,
    project: &Project,
    engine: EngineKind,
    cancel: &AtomicBool,
    on_attempt: &dyn Fn(u32),
) -> Outcome {
    let cfg = &shared.config;
    let stopped = || cancel.load(Ordering::SeqCst) || shared.shutdown.load(Ordering::SeqCst);
    case_outcome(cfg.max_retries, &stopped, on_attempt, &mut || {
        run_attempt(cfg, project, engine, &stopped)
    })
}

/// The retry policy of one case, apart from how an attempt is made: a hung attempt is tried
/// again up to `max_retries` times (then the case is a timeout), a failure or a result ends the
/// case, and a stop ends it before the next attempt.
fn case_outcome(
    max_retries: u32,
    stopped: &dyn Fn() -> bool,
    on_attempt: &dyn Fn(u32),
    attempt_once: &mut dyn FnMut() -> Attempt,
) -> Outcome {
    let mut outcome = Outcome {
        state: CaseState::Cancelled,
        attempts: 0,
        error: None,
        result: None,
    };
    for attempt in 1..=max_retries + 1 {
        if stopped() {
            outcome.state = CaseState::Cancelled;
            return outcome;
        }
        outcome.attempts = attempt;
        on_attempt(attempt);
        match attempt_once() {
            Attempt::Done(result) => {
                // The worker finished, but the calculation itself may have reported errors.
                outcome.state = if result.has_errors() {
                    CaseState::Failed
                } else {
                    CaseState::Done
                };
                outcome.result = Some(result);
                return outcome;
            }
            Attempt::Failed(message) => {
                outcome.state = CaseState::Failed;
                outcome.error = Some(message);
                return outcome;
            }
            Attempt::Cancelled => {
                outcome.state = CaseState::Cancelled;
                return outcome;
            }
            Attempt::Hung(message) => {
                outcome.state = CaseState::Timeout;
                outcome.error = Some(message);
            }
        }
    }
    outcome
}

fn run_in_process(project: &Project, engine: EngineKind, stopped: &dyn Fn() -> bool) -> Attempt {
    if stopped() {
        return Attempt::Cancelled;
    }
    let control = voltaris_engine::RunControl::default();
    let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        voltaris_engine::engine(engine).op(project, &control)
    }));
    match run {
        Ok(result) => Attempt::Done(result),
        Err(_) => Attempt::Failed(CaseError::new(CaseErrorCode::SolverPanicked)),
    }
}

fn run_attempt(
    cfg: &Config,
    project: &Project,
    engine: EngineKind,
    stopped: &dyn Fn() -> bool,
) -> Attempt {
    // Our own engine is a library call: no process to start, a case takes milliseconds, and the
    // slot threads already run cases side by side.
    if engine == EngineKind::Voltaris {
        return run_in_process(project, engine, stopped);
    }
    let mut command = Command::new(&cfg.worker.program);
    command
        .args(&cfg.worker.args)
        .envs(cfg.worker.env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Own process group, so the whole tree (worker and its ngspice) can be killed at once.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);

    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => {
            return Attempt::Failed(CaseError::new(CaseErrorCode::WorkerStart).with(e.to_string()))
        }
    };
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        kill_tree(&mut child);
        return Attempt::Failed(CaseError::new(CaseErrorCode::WorkerPipes));
    };

    let request = match serde_json::to_string(&RequestRef { project, engine }) {
        Ok(r) => r,
        Err(e) => {
            kill_tree(&mut child);
            return Attempt::Failed(CaseError::new(CaseErrorCode::Encode).with(e.to_string()));
        }
    };
    if let Err(e) = writeln!(stdin, "{request}").and_then(|()| stdin.flush()) {
        kill_tree(&mut child);
        return Attempt::Failed(CaseError::new(CaseErrorCode::Send).with(e.to_string()));
    }

    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let message = serde_json::from_str::<Message>(&line).unwrap_or(Message::Error {
                message: format!("unreadable worker output: {}", truncate(&line, 200)),
            });
            if tx.send(message).is_err() {
                break;
            }
        }
    });
    let stderr_log = Arc::new(Mutex::new(String::new()));
    let stderr_thread = {
        let log = Arc::clone(&stderr_log);
        thread::spawn(move || {
            let mut buf = Vec::new();
            // Enough for a diagnostic; the rest is dropped.
            let _ = stderr.take(64 * 1024).read_to_end(&mut buf);
            *log.lock().unwrap_or_else(|e| e.into_inner()) =
                String::from_utf8_lossy(&buf).into_owned();
        })
    };

    let started = Instant::now();
    let mut pulse = Instant::now();
    loop {
        if stopped() {
            drop(stdin); // EOF tells the worker to stop its simulation and exit
            reap(&mut child, cfg.kill_grace);
            return Attempt::Cancelled;
        }
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(Message::Progress) => pulse = Instant::now(),
            Ok(Message::Done { result }) => {
                drop(stdin);
                reap(&mut child, cfg.kill_grace);
                return Attempt::Done(result);
            }
            Ok(Message::Error { message }) => {
                drop(stdin);
                reap(&mut child, cfg.kill_grace);
                return Attempt::Failed(CaseError::new(CaseErrorCode::WorkerFailed).with(message));
            }
            Err(RecvTimeoutError::Timeout) => {
                let reason = if started.elapsed() > cfg.case_timeout {
                    Some(format!(
                        "no result after {:.0} s",
                        cfg.case_timeout.as_secs_f64()
                    ))
                } else if pulse.elapsed() > cfg.pulse_timeout {
                    Some(format!(
                        "no heartbeat for {:.0} s",
                        cfg.pulse_timeout.as_secs_f64()
                    ))
                } else {
                    None
                };
                if let Some(reason) = reason {
                    kill_tree(&mut child);
                    return Attempt::Hung(CaseError::new(CaseErrorCode::Hung).with(reason));
                }
            }
            // Output closed before a result: the worker died.
            Err(RecvTimeoutError::Disconnected) => {
                let status = child.wait();
                let _ = stderr_thread.join();
                let log = stderr_log.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let how = match status {
                    Ok(s) => format!("worker exited without a result ({s})"),
                    Err(e) => format!("worker lost: {e}"),
                };
                let log = log.trim();
                return Attempt::Failed(CaseError::new(CaseErrorCode::WorkerFailed).with(
                    if log.is_empty() {
                        how
                    } else {
                        format!("{how}: {}", truncate(log, 1000))
                    },
                ));
            }
        }
    }
}

/// Waits for a worker to exit on its own, then kills what is left.
fn reap(child: &mut Child, grace: Duration) {
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        if matches!(child.try_wait(), Ok(Some(_))) {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    kill_tree(child);
}

/// Kills the worker and everything it started (its ngspice).
fn kill_tree(child: &mut Child) {
    let pid = child.id().to_string();
    #[cfg(unix)]
    let _ = Command::new("kill")
        .args(["-s", "KILL", "--", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    #[cfg(windows)]
    let _ = Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = child.kill();
    let _ = child.wait();
}

fn truncate(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &text[..i]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use voltaris_engine::{DiagCode, Diagnostic, Severity};

    use super::*;

    /// Runs the retry policy with a script of attempts; returns the outcome and how many ran.
    fn run(max_retries: u32, script: Vec<Attempt>, stopped: &dyn Fn() -> bool) -> (Outcome, usize) {
        let script = RefCell::new(script.into_iter());
        let ran = Cell::new(0);
        let outcome = case_outcome(max_retries, stopped, &|_| {}, &mut || {
            ran.set(ran.get() + 1);
            script
                .borrow_mut()
                .next()
                .expect("no attempt left in the script")
        });
        (outcome, ran.get())
    }

    fn hung() -> Attempt {
        Attempt::Hung(CaseError::new(CaseErrorCode::Hung).with("no heartbeat"))
    }

    #[test]
    fn a_hung_attempt_is_tried_again_and_a_result_after_it_counts() {
        let (o, ran) = run(2, vec![hung(), Attempt::Done(OpResult::default())], &|| {
            false
        });
        assert_eq!((o.state, o.attempts, ran), (CaseState::Done, 2, 2));
        assert!(o.result.is_some());
    }

    #[test]
    fn a_case_that_keeps_hanging_ends_as_a_timeout_after_every_retry() {
        let (o, ran) = run(2, vec![hung(), hung(), hung()], &|| false);
        assert_eq!((o.state, o.attempts, ran), (CaseState::Timeout, 3, 3));
        assert_eq!(
            o.error,
            Some(CaseError::new(CaseErrorCode::Hung).with("no heartbeat"))
        );
    }

    #[test]
    fn a_failure_is_not_retried() {
        let (o, ran) = run(
            2,
            vec![Attempt::Failed(
                CaseError::new(CaseErrorCode::WorkerFailed).with("died"),
            )],
            &|| false,
        );
        assert_eq!((o.state, ran), (CaseState::Failed, 1));
        assert_eq!(
            o.error,
            Some(CaseError::new(CaseErrorCode::WorkerFailed).with("died"))
        );
    }

    #[test]
    fn a_result_that_reports_errors_is_a_failed_case_with_its_result_kept() {
        let mut result = OpResult::default();
        result.diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: DiagCode::SimulationFailed,
            block: None,
            port: None,
            values: Vec::new(),
            params: Default::default(),
            detail: None,
        });
        let (o, _) = run(0, vec![Attempt::Done(result)], &|| false);
        assert_eq!(o.state, CaseState::Failed);
        assert!(o.result.is_some());
    }

    #[test]
    fn a_stop_ends_the_case_before_the_next_attempt() {
        let calls = Cell::new(0);
        // The stop comes after the first attempt.
        let stopped = || {
            calls.set(calls.get() + 1);
            calls.get() > 1
        };
        let (o, ran) = run(5, vec![hung(), hung()], &stopped);
        assert_eq!((o.state, ran), (CaseState::Cancelled, 1));

        let (o, ran) = run(5, vec![], &|| true);
        assert_eq!((o.state, o.attempts, ran), (CaseState::Cancelled, 0, 0));
    }
}
