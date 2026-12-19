//! Runs the ngspice binary in batch mode and reads back the `print all` output.
//!
//! A separate process keeps a crashing or hanging simulator away from the application
//! (see the architecture notes of the project).

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, io, thread};

use crate::RunControl;

/// Names tried on `PATH` when `VOLTARIS_NGSPICE` is not set.
const BINARY_NAMES: &[&str] = &["ngspice", "ngspice_con"];

#[derive(Debug)]
pub enum RunError {
    Io(io::Error),
    Timeout,
    Cancelled,
    /// ngspice produced no usable result; `log` is the tail of its output.
    Failed {
        log: String,
    },
}

#[derive(Debug, Clone)]
pub struct Ngspice {
    path: PathBuf,
}

impl Ngspice {
    /// Finds ngspice: `VOLTARIS_NGSPICE`, then `ngspice` / `ngspice_con` on `PATH`.
    pub fn locate() -> Option<Self> {
        if let Some(p) = env::var_os("VOLTARIS_NGSPICE") {
            let path = PathBuf::from(p);
            return path.is_file().then_some(Self { path });
        }
        let dirs = env::split_paths(&env::var_os("PATH")?).collect::<Vec<_>>();
        for dir in dirs {
            for name in BINARY_NAMES {
                for ext in ["", ".exe"] {
                    let path = dir.join(format!("{name}{ext}"));
                    if path.is_file() {
                        return Some(Self { path });
                    }
                }
            }
        }
        None
    }

    pub fn with_path(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    /// Runs `netlist` (which must end with a `.control` block that prints vectors) and returns
    /// every `name = value` pair from the output, names lower-cased.
    pub fn run(&self, netlist: &str, timeout: Duration) -> Result<BTreeMap<String, f64>, RunError> {
        self.run_controlled(netlist, timeout, &RunControl::default())
    }

    pub fn run_controlled(
        &self,
        netlist: &str,
        timeout: Duration,
        control: &RunControl,
    ) -> Result<BTreeMap<String, f64>, RunError> {
        let dir = temp_dir()?;
        let result = self
            .exec_in(dir.path(), netlist, timeout, control)
            .and_then(|output| {
                let values = parse_print_all(&output);
                if values.is_empty() {
                    Err(RunError::Failed {
                        log: tail(&output, 12),
                    })
                } else {
                    Ok(values)
                }
            });
        result
    }

    /// Runs a netlist whose `.control` section writes `file` (for example with `wrdata`) and
    /// returns the text of that file.
    pub fn run_for_file(
        &self,
        netlist: &str,
        file: &str,
        timeout: Duration,
        control: &RunControl,
    ) -> Result<String, RunError> {
        let dir = temp_dir()?;
        let result = self
            .exec_in(dir.path(), netlist, timeout, control)
            .and_then(|output| match fs::read_to_string(dir.path().join(file)) {
                Ok(text) if !text.trim().is_empty() => Ok(text),
                _ => Err(RunError::Failed {
                    log: tail(&output, 12),
                }),
            });
        result
    }

    /// Starts ngspice in `dir`, waits for it (honouring cancel and timeout) and returns
    /// everything it printed.
    fn exec_in(
        &self,
        dir: &Path,
        netlist: &str,
        timeout: Duration,
        control: &RunControl,
    ) -> Result<String, RunError> {
        let file = dir.join("circuit.cir");
        fs::write(&file, netlist).map_err(RunError::Io)?;
        let mut child = Command::new(&self.path)
            .arg("-b")
            .arg(&file)
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(RunError::Io)?;

        // Drain both pipes on threads so a chatty simulator cannot block on a full pipe.
        let readers: Vec<_> = [
            child.stdout.take().map(spawn_reader),
            child.stderr.take().map(spawn_reader),
        ]
        .into_iter()
        .flatten()
        .collect();

        let start = Instant::now();
        loop {
            control.pulse();
            match child.try_wait().map_err(RunError::Io)? {
                Some(_) => break,
                None if control.is_cancelled() => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunError::Cancelled);
                }
                None if start.elapsed() > timeout => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(RunError::Timeout);
                }
                None => thread::sleep(Duration::from_millis(2)),
            }
        }
        let output: String = readers
            .into_iter()
            .map(|r| r.join().unwrap_or_default())
            .collect::<Vec<_>>()
            .join("\n");
        Ok(output)
    }
}

fn spawn_reader<R: Read + Send + 'static>(mut pipe: R) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// A fresh working directory; it is removed when dropped, also after a panic.
fn temp_dir() -> Result<tempfile::TempDir, RunError> {
    tempfile::Builder::new()
        .prefix("voltaris-ngspice-")
        .tempdir()
        .map_err(RunError::Io)
}

/// Lines of the form `name = 1.5e+00`.
pub(crate) fn parse_print_all(output: &str) -> BTreeMap<String, f64> {
    output
        .lines()
        .filter_map(|line| {
            let (name, value) = line.split_once(" = ")?;
            let name = name.trim();
            if name.is_empty() || name.contains(char::is_whitespace) {
                return None;
            }
            Some((name.to_lowercase(), value.trim().parse().ok()?))
        })
        .collect()
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_print_all_output() {
        let out =
            "Circuit: x\n\na = 1.200000e+01\nV1#branch = -8.39e-01\nNote: done = yes\nB = nan\n";
        let m = parse_print_all(out);
        assert_eq!(m["a"], 12.0);
        assert_eq!(m["v1#branch"], -0.839);
        assert!(!m.contains_key("note: done"));
    }
}
