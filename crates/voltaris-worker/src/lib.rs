//! Worker process: runs a single calculation case (ngspice) and reports progress/result.
//!
//! Protocol: see `voltaris_jobs::protocol`. The worker stops when the manager closes its stdin
//! or dies, so it never outlives the application.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use voltaris_engine::{engine, RunControl};
use voltaris_jobs::protocol::{Message, Request};

const HEARTBEAT: Duration = Duration::from_millis(200);
/// After stdin closes the simulation is cancelled; if nothing has exited by then, exit anyway.
const EXIT_GRACE: Duration = Duration::from_millis(500);

fn send(message: &Message) {
    let Ok(line) = serde_json::to_string(message) else {
        return;
    };
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|()| out.flush());
}

/// Entry point of a worker process.
pub fn run() -> ExitCode {
    // A core dump can keep a crashed worker alive past the heartbeat timeout. It also
    // contains the project's data. Disable dumps for this worker and its subprocesses.
    #[cfg(unix)]
    {
        let limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: limit is a valid, initialized rlimit for the lifetime of this call.
        if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &limit) } != 0 {
            eprintln!(
                "could not disable core dumps: {}",
                io::Error::last_os_error()
            );
        }
    }
    let mut line = String::new();
    if io::stdin()
        .lock()
        .read_line(&mut line)
        .map_or(true, |n| n == 0)
    {
        return ExitCode::from(2);
    }
    let (project, kind) = match serde_json::from_str::<Request>(&line) {
        Ok(r) => (r.project, r.engine),
        Err(e) => {
            send(&Message::Error {
                message: format!("bad request: {e}"),
            });
            return ExitCode::from(2);
        }
    };

    let control = Arc::new(RunControl::default());

    // The manager keeps our stdin open while it wants the result; EOF means stop.
    {
        let control = Arc::clone(&control);
        thread::spawn(move || {
            let mut sink = String::new();
            let mut stdin = io::stdin().lock();
            while stdin.read_line(&mut sink).is_ok_and(|n| n > 0) {
                sink.clear();
            }
            control.cancel();
            thread::sleep(EXIT_GRACE);
            std::process::exit(0);
        });
    }

    // Heartbeat: only while the work is actually advancing, so a wedged worker goes quiet.
    {
        let control = Arc::clone(&control);
        thread::spawn(move || {
            let mut last = u64::MAX;
            loop {
                let now = control.ticks();
                if now != last {
                    send(&Message::Progress);
                    last = now;
                }
                thread::sleep(HEARTBEAT);
            }
        });
    }

    #[cfg(debug_assertions)]
    fault::maybe_inject(&project, &control);

    let result = engine(kind).op(&project, &control);
    send(&Message::Done { result });
    ExitCode::SUCCESS
}

/// Test hook (debug builds only): `VOLTARIS_WORKER_FAULT=<kind>@<param>=<value>` misbehaves when
/// some block has that parameter value. Kinds: `hang` (silent), `slow` (alive but never
/// finishing), `crash` (abort), `garbage` (unreadable output).
#[cfg(debug_assertions)]
mod fault {
    use super::*;
    use voltaris_model::Project;

    pub fn maybe_inject(project: &Project, control: &RunControl) {
        let Ok(spec) = std::env::var("VOLTARIS_WORKER_FAULT") else {
            return;
        };
        let Some((kind, cond)) = spec.split_once('@') else {
            return;
        };
        let Some((key, value)) = cond.split_once('=') else {
            return;
        };
        let Ok(value) = value.parse::<f64>() else {
            return;
        };
        let hit = project
            .blocks
            .iter()
            .any(|b| b.params.get(key).is_some_and(|v| *v == value));
        if !hit {
            return;
        }
        match kind {
            "hang" => loop {
                thread::sleep(Duration::from_secs(1));
            },
            "slow" => loop {
                control.pulse();
                thread::sleep(Duration::from_millis(50));
            },
            "crash" => {
                eprintln!("injected crash");
                std::process::abort();
            }
            "garbage" => {
                println!("this is not json");
                loop {
                    thread::sleep(Duration::from_secs(1));
                }
            }
            _ => {}
        }
    }
}
