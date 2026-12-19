//! The Tauri shell: IPC commands that forward to [`voltaris_core::Core`], the event for sweep
//! progress, and the application window. No logic of its own.

mod mcp;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager as _, RunEvent, State};
use tauri_specta::{collect_commands, collect_events, Builder, Event};
use voltaris_analysis::Timeline;
use voltaris_core::{
    BugReport, Core, CoreError, DocUpdate, EngineComparison, EngineInfo, FaultReport, LibraryEntry,
    Result, ScenarioRow, TransientOutput,
};
use voltaris_engine::runs::{RunResult, Sweep};
use voltaris_engine::{EngineKind, TranConfig};
use voltaris_jobs::{Config, Manager, WorkerSpec};
use voltaris_model::{BlockKind, ComponentRef, LoadProfile, Op, Pos, Uuid};

type App<'a> = State<'a, Arc<Core>>;

/// A sweep batch changed (case started, finished, …); the frontend refetches the state.
#[derive(Clone, Serialize, Deserialize, Type, Event)]
struct RunsChanged {
    batch: Uuid,
}

/// Runs a blocking call of the core on a worker thread, off the UI thread.
async fn blocking<T: Send + 'static>(
    core: &Arc<Core>,
    call: impl FnOnce(&Core) -> Result<T> + Send + 'static,
) -> Result<T> {
    let core = Arc::clone(core);
    tauri::async_runtime::spawn_blocking(move || call(&core))
        .await
        .map_err(CoreError::internal)?
}

/// Health check for the IPC contract: returns a fixed greeting from the Rust core.
#[tauri::command]
#[specta::specta]
fn ping() -> String {
    format!("pong from voltaris-core {}", env!("CARGO_PKG_VERSION"))
}

/// The whole state; the frontend starts over from it.
#[tauri::command]
#[specta::specta]
fn get_state(app: App<'_>) -> Result<DocUpdate> {
    app.state()
}

/// What changed since the last update (after a `runs-changed` event).
#[tauri::command]
#[specta::specta]
fn get_changes(app: App<'_>) -> Result<DocUpdate> {
    app.changes()
}

#[tauri::command]
#[specta::specta]
fn apply_op(app: App<'_>, op: Op) -> Result<DocUpdate> {
    app.apply_op(op)
}

/// Renames a variable and every formula that uses it, as one undo step.
#[tauri::command]
#[specta::specta]
fn rename_variable(app: App<'_>, from: String, to: String) -> Result<DocUpdate> {
    app.rename_variable(&from, &to)
}

/// The op that puts `blocks` into a new group, and the group's id. The interface applies it.
#[tauri::command]
#[specta::specta]
fn plan_group(app: App<'_>, blocks: Vec<Uuid>, name: String) -> Result<(Op, Uuid)> {
    app.plan_group(&blocks, &name)
}

/// The op for a clone of a group and the new blocks.
#[tauri::command]
#[specta::specta]
fn plan_clone_group(app: App<'_>, group: Uuid) -> Result<voltaris_model::CloneOps> {
    app.plan_clone_group(group)
}

/// The op that takes a group apart.
#[tauri::command]
#[specta::specta]
fn plan_ungroup(app: App<'_>, group: Uuid) -> Result<Op> {
    app.plan_ungroup(group)
}

/// The op that splits a wire at a new junction block (see `Core::plan_split_wire`).
#[tauri::command]
#[specta::specta]
fn plan_split_wire(
    app: App<'_>,
    wire: Uuid,
    top_left: Pos,
    dragged: Option<voltaris_model::DraggedPort>,
) -> Result<Op> {
    app.plan_split_wire(wire, top_left, dragged)
}

/// The op that renames a group (an empty batch when the name stays).
#[tauri::command]
#[specta::specta]
fn plan_rename_group(app: App<'_>, group: Uuid, name: String) -> Result<Op> {
    app.plan_rename_group(group, &name)
}

/// The parameters (with units) and limits of the block kinds.
#[tauri::command]
#[specta::specta]
fn vocabulary() -> voltaris_model::Vocabulary {
    voltaris_model::vocabulary()
}

/// Where a new block or widget goes (see `Core::free_place`).
#[tauri::command]
#[specta::specta]
fn free_place(app: App<'_>, from: Option<Uuid>, x: Option<f64>, y: Option<f64>) -> Result<Pos> {
    app.free_place(from, x, y)
}

/// Adds a block of `kind` with default ports and parameters at `pos`.
#[tauri::command]
#[specta::specta]
fn add_block(app: App<'_>, kind: BlockKind, pos: Pos) -> Result<DocUpdate> {
    app.add_block(kind, pos)
}

#[tauri::command]
#[specta::specta]
fn undo(app: App<'_>) -> Result<DocUpdate> {
    app.undo()
}

#[tauri::command]
#[specta::specta]
fn redo(app: App<'_>) -> Result<DocUpdate> {
    app.redo()
}

#[tauri::command]
#[specta::specta]
fn new_project(app: App<'_>) -> Result<DocUpdate> {
    app.new_project()
}

#[tauri::command]
#[specta::specta]
fn open_project(app: App<'_>, path: String) -> Result<(DocUpdate, Vec<String>)> {
    app.open_project(PathBuf::from(path))
}

/// Saves to `path`, or to the current file when `path` is `None`. Sweep results are saved as
/// they are right now: finished cases are included, unfinished ones keep their state.
#[tauri::command]
#[specta::specta]
fn save_project(app: App<'_>, path: Option<String>) -> Result<DocUpdate> {
    app.save_project(path.map(PathBuf::from))
}

/// Runs the static (`.op`) calculation of the current project in ngspice, in the active
/// scenario, and analyses the result. Editing stays possible meanwhile; if the model changed in
/// the meantime the result is marked stale.
#[tauri::command]
#[specta::specta]
async fn run_calculation(app: App<'_>) -> Result<DocUpdate> {
    blocking(&app, Core::calculate).await
}

/// The SPICE netlist of the current project (active scenario applied), as sent to ngspice.
#[tauri::command]
#[specta::specta]
fn get_netlist(app: App<'_>) -> Result<String> {
    app.netlist()
}

/// Minimal cut sets of every load and the effect of each block failing open or short.
#[tauri::command]
#[specta::specta]
async fn analyze_faults(app: App<'_>, max_cut_size: u32) -> Result<FaultReport> {
    blocking(&app, move |core| core.fault_analysis(max_cut_size as usize)).await
}

/// Calculates the nominal case and every scenario, for side-by-side comparison.
#[tauri::command]
#[specta::specta]
async fn compare_scenarios(app: App<'_>) -> Result<Vec<ScenarioRow>> {
    blocking(&app, Core::compare_scenarios).await
}

/// Selects the scenario that calculations and sweeps use (`None`: nominal values).
#[tauri::command]
#[specta::specta]
fn set_active_scenario(app: App<'_>, id: Option<Uuid>) -> Result<DocUpdate> {
    app.set_active_scenario(id)
}

/// Selects the calculation engine (a machine setting; the frontend sends it at start and on change).
#[tauri::command]
#[specta::specta]
fn set_engine(app: App<'_>, kind: EngineKind) -> Result<DocUpdate> {
    app.set_engine(kind)
}

/// The engines and whether each can calculate now.
#[tauri::command]
#[specta::specta]
fn list_engines(app: App<'_>) -> Vec<EngineInfo> {
    app.engines()
}

/// Calculates the project with both engines and lists the differences.
#[tauri::command]
#[specta::specta]
async fn compare_engines(app: App<'_>) -> Result<EngineComparison> {
    blocking(&app, |core| core.compare_engines()).await
}

/// Simulates the current project in time (`.tran`) in the active scenario; `cancel_transient`
/// stops it. A second run cancels the first.
#[tauri::command]
#[specta::specta]
async fn run_transient(app: App<'_>, config: TranConfig) -> Result<TransientOutput> {
    blocking(&app, move |core| core.run_transient(config)).await
}

/// Stops the running transient simulation.
#[tauri::command]
#[specta::specta]
fn cancel_transient(app: App<'_>) -> Result<()> {
    app.cancel_transient()
}

/// Built-in components and the project's own.
#[tauri::command]
#[specta::specta]
fn list_library(app: App<'_>) -> Result<Vec<LibraryEntry>> {
    app.library()
}

/// Adds a block made from a library component; with `connect_from`, also wires it to that block.
#[tauri::command]
#[specta::specta]
fn add_component(
    app: App<'_>,
    id: String,
    version: u32,
    pos: Pos,
    connect_from: Option<Uuid>,
) -> Result<DocUpdate> {
    app.add_component(ComponentRef { id, version }, pos, connect_from)
}

/// Saves a block's data as a component of the project (`names` needs an `en` entry).
#[tauri::command]
#[specta::specta]
fn save_component(
    app: App<'_>,
    block: Uuid,
    names: BTreeMap<String, String>,
    category: String,
) -> Result<DocUpdate> {
    app.save_component(block, names, category)
}

/// Queues a parameter sweep; every point is simulated in its own worker process.
#[tauri::command]
#[specta::specta]
fn start_sweep(app: App<'_>, sweep: Sweep) -> Result<(Uuid, DocUpdate)> {
    app.start_sweep(sweep)
}

/// Queues a quasi-static timeline of the active scenario: one calculation per instant of the
/// load profiles over `horizon` seconds (the suggested horizon when `None`).
#[tauri::command]
#[specta::specta]
fn start_timeline(app: App<'_>, horizon: Option<f64>) -> Result<(Uuid, DocUpdate)> {
    app.start_timeline(horizon)
}

/// Curves, energy and peaks of a timeline run (also while it is still running).
#[tauri::command]
#[specta::specta]
fn get_timeline(app: App<'_>, id: Uuid) -> Result<Timeline> {
    app.timeline(id)
}

/// The points of a profile over `[0, horizon]`, for drawing it while it is edited.
#[tauri::command]
#[specta::specta]
fn profile_waveform(profile: LoadProfile, horizon: f64) -> Result<Vec<(f64, f64)>> {
    voltaris_core::profile_waveform(&profile, horizon)
}

/// Cancels the unfinished cases of a sweep; finished ones keep their results.
#[tauri::command]
#[specta::specta]
fn cancel_run(app: App<'_>, id: Uuid) -> Result<DocUpdate> {
    app.cancel_run(id)
}

#[tauri::command]
#[specta::specta]
fn delete_run(app: App<'_>, id: Uuid) -> Result<DocUpdate> {
    app.delete_run(id)
}

/// Full results of one sweep, including cases that are still running.
#[tauri::command]
#[specta::specta]
fn get_run(app: App<'_>, id: Uuid) -> Result<RunResult> {
    app.run(id)
}

/// Where the interface writes its log of what the user did and what was slow: the file named by
/// `VOLTARIS_LOG`, else `voltaris-ui.log` in the working directory. Started empty with every run.
fn log_path() -> &'static std::path::Path {
    static PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let path = std::env::var_os("VOLTARIS_LOG")
            .map_or_else(|| "voltaris-ui.log".into(), std::path::PathBuf::from);
        let _ = std::fs::write(&path, "");
        eprintln!("interface log: {}", path.display());
        path
    })
}

/// Appends lines to the interface log (see [`log_path`]). Failures are ignored: a log must never
/// disturb the work.
#[tauri::command]
#[specta::specta]
async fn log_ui(lines: Vec<String>) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(log_path()) {
            for line in lines {
                let _ = writeln!(file, "{line}");
            }
        }
    })
    .await;
}

/// Keeps what is needed to understand a bug in the folder `bugs/<stamp>/` of the working
/// directory: a copy of the project, the tail of the interface log, a screenshot of the window
/// (a base64 PNG) and a line from the user. Nothing is sent anywhere. Returns the folder.
#[tauri::command]
#[specta::specta]
async fn capture_bug(
    app: App<'_>,
    stamp: String,
    note: String,
    screenshot: Option<String>,
) -> Result<String> {
    blocking(&app, move |core| {
        let log = std::fs::read_to_string(log_path()).unwrap_or_default();
        let dir = core.capture_bug(
            std::path::Path::new("bugs"),
            &BugReport {
                stamp: &stamp,
                note: &note,
                log: &log,
                screenshot: screenshot.as_deref(),
            },
        )?;
        Ok(dir.display().to_string())
    })
    .await
}

/// Writes an exported picture (base64 of the PNG or SVG bytes) to `path`, the file the user chose
/// in the save dialog. Only `.png` and `.svg` files are written.
#[tauri::command]
#[specta::specta]
async fn write_export(path: String, data: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || {
        voltaris_core::write_export(std::path::Path::new(&path), &data)
    })
    .await
    .map_err(CoreError::internal)?
}

fn ipc_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            ping,
            mcp::get_mcp_status,
            mcp::set_mcp_config,
            mcp::new_mcp_token,
            log_ui,
            capture_bug,
            write_export,
            get_state,
            get_changes,
            apply_op,
            rename_variable,
            plan_group,
            plan_clone_group,
            plan_ungroup,
            plan_split_wire,
            plan_rename_group,
            add_block,
            free_place,
            vocabulary,
            undo,
            redo,
            new_project,
            open_project,
            save_project,
            run_calculation,
            analyze_faults,
            compare_scenarios,
            get_netlist,
            set_active_scenario,
            set_engine,
            list_engines,
            compare_engines,
            list_library,
            add_component,
            save_component,
            start_sweep,
            start_timeline,
            get_timeline,
            profile_waveform,
            run_transient,
            cancel_transient,
            cancel_run,
            delete_run,
            get_run
        ])
        .events(collect_events![
            RunsChanged,
            mcp::McpDocChanged,
            mcp::McpConnection,
            mcp::McpBenchmark,
            mcp::McpView
        ])
}

/// Where the generated TypeScript bindings go; independent of the working directory.
#[cfg(any(debug_assertions, test))]
const BINDINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../ui/src/bindings.ts");

/// Set once the window exists; the job manager reports through it.
static HANDLE: OnceLock<AppHandle> = OnceLock::new();

/// The window must never scale as a whole. On Linux the pinch of a touchpad reaches WebKitGTK as
/// a GTK event and WebKitGTK zooms the page; so the pinch is caught here, before WebKit sees it,
/// and its ratio is handed to the interface (`__voltarisPinch` in `zoom.ts`), which zooms the
/// schematic or the chart under the fingers. As a second line the zoom level of the page is put
/// back to 1 whenever something changes it. (On other systems the interface stops the Ctrl +
/// wheel events that stand for the pinch.)
#[cfg(target_os = "linux")]
fn keep_page_zoom(app: &tauri::App) {
    use gtk::glib::Propagation;
    use gtk::prelude::*;
    use webkit2gtk::WebViewExt;

    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let page = window.clone();
    let _ = window.with_webview(move |webview| {
        let view = webview.inner();
        view.connect_zoom_level_notify(|view| {
            if (view.zoom_level() - 1.0).abs() > 1e-6 {
                view.set_zoom_level(1.0);
            }
        });
        // The scale of a pinch counts from the start of the gesture; the page wants the change
        // since the last event.
        let last = std::cell::Cell::new(1.0_f64);
        view.connect_event(move |_, event| {
            let Some(pinch) = event.downcast_ref::<gtk::gdk::EventTouchpadPinch>() else {
                return Propagation::Proceed;
            };
            let phase = pinch.as_ref().phase;
            // GDK_TOUCHPAD_GESTURE_PHASE_BEGIN = 0, UPDATE = 1, END = 2, CANCEL = 3
            if phase == 0 {
                last.set(1.0);
            } else if phase == 1 {
                let scale = pinch.scale();
                let ratio = scale / last.replace(scale);
                if ratio.is_finite() && ratio > 0.0 && (ratio - 1.0).abs() > 1e-9 {
                    let (x, y) = pinch.position();
                    let _ = page.eval(format!(
                        "window.__voltarisPinch && window.__voltarisPinch({x}, {y}, {ratio})"
                    ));
                }
            }
            Propagation::Stop
        });
    });
}

#[cfg(not(target_os = "linux"))]
fn keep_page_zoom(_app: &tauri::App) {}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = ipc_builder();

    // Start the interface log with what the build is.
    {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new().append(true).open(log_path()) {
            let _ = writeln!(
                file,
                "0ms start version={} build={}",
                env!("CARGO_PKG_VERSION"),
                if cfg!(debug_assertions) {
                    "debug"
                } else {
                    "release"
                }
            );
        }
    }

    // TypeScript bindings are regenerated on every debug run.
    #[cfg(debug_assertions)]
    builder
        .export(specta_typescript::Typescript::default(), BINDINGS)
        .expect("failed to export TypeScript bindings");

    let worker = WorkerSpec::current_exe().expect("cannot locate the executable for workers");
    let jobs = Manager::new(Config::new(worker), |event| {
        let voltaris_jobs::Event::BatchUpdated(batch) = event;
        if let Some(handle) = HANDLE.get() {
            let _ = RunsChanged { batch }.emit(handle);
        }
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Arc::new(Core::new(jobs)))
        .manage(mcp::Mcp::default())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app);
            let _ = HANDLE.set(app.handle().clone());
            keep_page_zoom(app);
            mcp::start(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Voltaris")
        .run(|app, event| {
            // Workers must not outlive the application.
            if let RunEvent::Exit = event {
                app.state::<mcp::Mcp>().stop();
                app.state::<Arc<Core>>().shutdown();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_answers() {
        assert!(ping().starts_with("pong"));
    }

    /// Regenerates the TS bindings without launching the app: `cargo test export_bindings`.
    #[test]
    fn export_bindings() {
        ipc_builder()
            .export(specta_typescript::Typescript::default(), BINDINGS)
            .expect("export bindings");
    }
}
