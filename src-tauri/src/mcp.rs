//! The MCP server in the application: its settings (a file in the config folder), starting and
//! stopping it, and the commands and events the settings dialog and the window use. The server
//! itself is `voltaris-mcp`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager as _, State};
use tauri_specta::Event;
use voltaris_core::Core;
use voltaris_mcp::{new_token, serve, McpConfig, McpError, McpEvent, McpHandle};

/// The agent changed the project: the window reads the state again.
#[derive(Clone, Serialize, Deserialize, Type, Event)]
pub struct McpDocChanged {}

/// The agent asks the canvas to measure its frame times.
#[derive(Clone, Serialize, Deserialize, Type, Event)]
pub struct McpBenchmark {}

/// The agent asks the canvas to show a part of the scheme (all `None`: fit everything).
#[derive(Clone, Serialize, Deserialize, Type, Event)]
pub struct McpView {
    pub zoom: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub select: Option<String>,
    pub show: Option<String>,
}

/// A client connected or went away (the indicator in the status bar).
#[derive(Clone, Serialize, Deserialize, Type, Event)]
pub struct McpConnection {
    pub connected: bool,
}

/// Why the server is not running although it is switched on.
#[derive(Clone, Copy, Serialize, Deserialize, Type, PartialEq, Eq, Debug)]
pub enum McpProblem {
    /// Another program uses the port.
    PortBusy,
    /// Ports below 1024 are not allowed.
    BadPort,
    /// The token is shorter than 16 characters.
    WeakToken,
    /// The project folder does not exist.
    NoFolder,
}

/// What the settings dialog shows.
#[derive(Clone, Serialize, Type)]
pub struct McpStatus {
    pub config: McpConfig,
    pub running: bool,
    pub connected: bool,
    pub problem: Option<McpProblem>,
    /// The command that connects Claude Code.
    pub command: String,
}

#[derive(Default)]
pub struct Mcp {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    config: Option<McpConfig>,
    handle: Option<McpHandle>,
    problem: Option<McpProblem>,
}

fn config_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("mcp.json"))
}

fn load(app: &AppHandle) -> McpConfig {
    config_file(app)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The file holds the token, so only the user may read it.
fn save(app: &AppHandle, config: &McpConfig) {
    let Some(file) = config_file(app) else { return };
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let Ok(text) = serde_json::to_string_pretty(config) else {
        return;
    };
    if std::fs::write(&file, text).is_ok() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600));
        }
    }
}

impl Mcp {
    fn status(&self) -> McpStatus {
        let inner = self.inner.lock().expect("the MCP lock");
        let config = inner.config.clone().unwrap_or_default();
        McpStatus {
            command: config.claude_command(),
            running: inner.handle.is_some(),
            connected: inner.handle.as_ref().is_some_and(McpHandle::connected),
            problem: inner.problem,
            config,
        }
    }

    /// Makes the server match `config`: stops the old one, starts a new one when switched on.
    fn apply(&self, app: &AppHandle, core: &Arc<Core>, config: McpConfig) -> McpStatus {
        let old = {
            let mut inner = self.inner.lock().expect("the MCP lock");
            inner.problem = None;
            inner.handle.take()
        };
        // Stopping waits for the port to close, so it happens outside the lock.
        if let Some(old) = old {
            old.stop();
        }
        let mut problem = None;
        let mut handle = None;
        if config.enabled {
            if let Err(e) = config.validate() {
                problem = Some(match e {
                    McpError::NoFolder => McpProblem::NoFolder,
                    McpError::WeakToken => McpProblem::WeakToken,
                    McpError::Bind(_) => McpProblem::PortBusy,
                    McpError::BadPort => McpProblem::BadPort,
                });
            } else {
                let app = app.clone();
                match serve(Arc::clone(core), config.clone(), move |event| match event {
                    McpEvent::DocChanged => {
                        let _ = McpDocChanged {}.emit(&app);
                    }
                    McpEvent::Connection { connected } => {
                        let _ = McpConnection { connected }.emit(&app);
                    }
                    McpEvent::View {
                        zoom,
                        x,
                        y,
                        select,
                        show,
                    } => {
                        let _ = McpView {
                            zoom,
                            x,
                            y,
                            select,
                            show,
                        }
                        .emit(&app);
                    }
                    McpEvent::Benchmark => {
                        let _ = McpBenchmark {}.emit(&app);
                    }
                }) {
                    Ok(h) => handle = Some(h),
                    Err(McpError::WeakToken) => problem = Some(McpProblem::WeakToken),
                    Err(McpError::Bind(_)) => problem = Some(McpProblem::PortBusy),
                    Err(McpError::BadPort | McpError::NoFolder) => unreachable!("checked above"),
                }
            }
        }
        {
            let mut inner = self.inner.lock().expect("the MCP lock");
            inner.config = Some(config);
            inner.handle = handle;
            inner.problem = problem;
        }
        self.status()
    }

    /// Stops the server when the application exits.
    pub fn stop(&self) {
        let old = self.inner.lock().expect("the MCP lock").handle.take();
        if let Some(old) = old {
            old.stop();
        }
    }
}

/// Starts the server if the saved settings switch it on. Called once at startup.
pub fn start(app: &AppHandle) {
    let core = Arc::clone(app.state::<Arc<Core>>().inner());
    let config = load(app);
    save(app, &config);
    app.state::<Mcp>().apply(app, &core, config);
}

#[tauri::command]
#[specta::specta]
pub fn get_mcp_status(mcp: State<'_, Mcp>) -> McpStatus {
    mcp.status()
}

/// Saves the settings and restarts the server to match them.
#[tauri::command]
#[specta::specta]
pub fn set_mcp_config(
    app: AppHandle,
    mcp: State<'_, Mcp>,
    core: State<'_, Arc<Core>>,
    config: McpConfig,
) -> McpStatus {
    save(&app, &config);
    mcp.apply(&app, core.inner(), config)
}

/// A new token; the old one stops working at once.
#[tauri::command]
#[specta::specta]
pub fn new_mcp_token(app: AppHandle, mcp: State<'_, Mcp>, core: State<'_, Arc<Core>>) -> McpStatus {
    let mut config = mcp.status().config;
    config.token = new_token();
    save(&app, &config);
    mcp.apply(&app, core.inner(), config)
}
