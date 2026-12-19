//! The MCP server inside Voltaris: an AI agent (Claude or another) edits and calculates the open
//! project through tools, on the same [`Core`] as the window, so the window shows what the agent
//! does and every edit can be undone.
//!
//! The protocol is the MCP "Streamable HTTP" transport in its simplest form: the client POSTs
//! JSON-RPC to `/mcp` and gets the answer as JSON. No streaming is needed because every tool
//! returns when it is done (long runs return an id and are polled). The server is blocking, like
//! the core. Everything it edits or calculates goes through [`Core`]; the model, engine and
//! analysis crates are used for their types only.
//!
//! Safety: the server listens on `127.0.0.1` only, checks the `Host` and `Origin` headers (a web
//! page must not reach it), and needs the token in `Authorization: Bearer`. What the agent may do
//! is set by [`AccessMode`]; files are read and written only inside the project folder.

mod groups;
mod http;
mod names;
mod rpc;
mod tools;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use voltaris_core::Core;

/// The port used when the user does not choose one.
pub const DEFAULT_PORT: u16 = 7424;

/// A client that sent a request this recently counts as connected.
const CONNECTED_FOR: Duration = Duration::from_secs(30);

/// What the agent may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum AccessMode {
    /// Read the project and its results.
    ReadOnly,
    /// Also calculate: operating point, transient, sweeps. The project is not changed.
    ReadCalculate,
    /// Also edit the project, open and save files.
    Edit,
}

/// The settings of the server, saved by the application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct McpConfig {
    /// The server is off by default.
    pub enabled: bool,
    pub port: u16,
    /// Secret the client sends as `Authorization: Bearer <token>`.
    pub token: String,
    pub mode: AccessMode,
    /// The folder `open_project` and `save_project` may use; without it they refuse.
    pub project_dir: Option<String>,
}

/// The lowest port the settings accept: below it a port needs special rights.
pub const MIN_PORT: u16 = 1024;

impl McpConfig {
    /// Checks what the settings of the user must satisfy (a port of their own, an existing
    /// folder). [`serve`] itself accepts any port, port 0 included, so that tests can ask the
    /// system for a free one.
    pub fn validate(&self) -> Result<(), McpError> {
        if self.port < MIN_PORT {
            return Err(McpError::BadPort);
        }
        if self
            .project_dir
            .as_ref()
            .is_some_and(|d| !std::path::Path::new(d).is_dir())
        {
            return Err(McpError::NoFolder);
        }
        Ok(())
    }
}

impl Default for McpConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            token: new_token(),
            mode: AccessMode::ReadCalculate,
            project_dir: None,
        }
    }
}

impl McpConfig {
    /// The command that connects Claude Code to this server.
    pub fn claude_command(&self) -> String {
        format!(
            "claude mcp add --transport http voltaris http://127.0.0.1:{}/mcp --header \"Authorization: Bearer {}\"",
            self.port, self.token
        )
    }
}

/// A new random token (48 hex digits).
pub fn new_token() -> String {
    let mut bytes = [0u8; 24];
    getrandom::fill(&mut bytes).expect("the system has no source of random numbers");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Something the application should react to.
#[derive(Debug, Clone, PartialEq)]
pub enum McpEvent {
    /// The agent changed the project (or opened another one): the window reads the state again.
    DocChanged,
    /// A client connected or went away.
    Connection { connected: bool },
    /// The agent asks the window to pan and zoom the canvas and log the frame times.
    Benchmark,
    /// The agent asks the canvas to show a part of the scheme: fit everything when all are `None`.
    View {
        zoom: Option<f64>,
        x: Option<f64>,
        y: Option<f64>,
        /// A block (name or id) to select, so that the inspector shows it.
        select: Option<String>,
        /// A dialog to open (`settings`, `export`) or `close`.
        show: Option<String>,
    },
}

/// Why the server did not start.
#[derive(Debug)]
pub enum McpError {
    /// The port is busy or cannot be used.
    Bind(String),
    /// The token is too short to protect anything.
    WeakToken,
    /// The port is one that needs special rights (see [`McpConfig::validate`]).
    BadPort,
    /// The project folder does not exist (see [`McpConfig::validate`]).
    NoFolder,
}

impl std::fmt::Display for McpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bind(e) => write!(f, "cannot listen on the port: {e}"),
            Self::WeakToken => f.write_str("the token is too short"),
            Self::BadPort => write!(f, "the port must be {MIN_PORT} or higher"),
            Self::NoFolder => f.write_str("the project folder does not exist"),
        }
    }
}

impl std::error::Error for McpError {}

/// What the handlers share.
pub(crate) struct Shared {
    pub core: Arc<Core>,
    pub config: McpConfig,
    pub project_dir: Option<PathBuf>,
    pub on_event: Box<dyn Fn(McpEvent) + Send + Sync>,
    /// Milliseconds since the Unix epoch of the last request (0: none yet).
    pub last_request: AtomicU64,
    pub connected: AtomicBool,
    pub stop: AtomicBool,
}

impl Shared {
    pub fn notify(&self, event: McpEvent) {
        (self.on_event)(event);
    }

    /// Records a request; reports a new connection.
    pub fn touch(&self) {
        self.last_request.store(now_ms(), Ordering::Relaxed);
        if !self.connected.swap(true, Ordering::Relaxed) {
            self.notify(McpEvent::Connection { connected: true });
        }
    }

    /// Reports that the client is gone when it was silent for too long.
    pub fn check_idle(&self) {
        let last = self.last_request.load(Ordering::Relaxed);
        let idle = now_ms().saturating_sub(last);
        if idle > CONNECTED_FOR.as_millis() as u64 && self.connected.swap(false, Ordering::Relaxed)
        {
            self.notify(McpEvent::Connection { connected: false });
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A running server. Dropping it stops the server.
pub struct McpHandle {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
    port: u16,
}

impl McpHandle {
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Has a client sent a request lately?
    pub fn connected(&self) -> bool {
        self.shared.connected.load(Ordering::Relaxed)
    }

    /// Stops the server and waits for it to close the port.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
            // The listener closes a moment after the loop ends. Wait for it, so that a server
            // started on the same port right away (new settings) can bind.
            let address = std::net::SocketAddr::from(([127, 0, 0, 1], self.port));
            for _ in 0..40 {
                if std::net::TcpStream::connect_timeout(&address, Duration::from_millis(50))
                    .is_err()
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        if self.shared.connected.swap(false, Ordering::Relaxed) {
            self.shared
                .notify(McpEvent::Connection { connected: false });
        }
    }
}

impl Drop for McpHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Starts the server on `127.0.0.1:<port>`. `on_event` is called from server threads.
pub fn serve(
    core: Arc<Core>,
    config: McpConfig,
    on_event: impl Fn(McpEvent) + Send + Sync + 'static,
) -> Result<McpHandle, McpError> {
    if config.token.len() < 16 {
        return Err(McpError::WeakToken);
    }
    let server = tiny_http::Server::http(("127.0.0.1", config.port))
        .map_err(|e| McpError::Bind(e.to_string()))?;
    let port = server
        .server_addr()
        .to_ip()
        .map_or(config.port, |addr| addr.port());
    let project_dir = config
        .project_dir
        .as_ref()
        .and_then(|d| std::fs::canonicalize(d).ok());
    let shared = Arc::new(Shared {
        core,
        config,
        project_dir,
        on_event: Box::new(on_event),
        last_request: AtomicU64::new(0),
        connected: AtomicBool::new(false),
        stop: AtomicBool::new(false),
    });
    let thread = {
        let shared = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("voltaris-mcp".into())
            .spawn(move || http::run(server, shared, port))
            .map_err(|e| McpError::Bind(e.to_string()))?
    };
    Ok(McpHandle {
        shared,
        thread: Some(thread),
        port,
    })
}
