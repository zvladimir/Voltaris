//! The server as an agent meets it: real HTTP over a socket, on a core with the rover example.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};
use voltaris_core::Core;
use voltaris_jobs::{Config, Manager, WorkerSpec};
use voltaris_mcp::{serve, AccessMode, McpConfig, McpEvent, McpHandle};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

struct Rig {
    core: Arc<Core>,
    handle: McpHandle,
    changes: Arc<AtomicUsize>,
}

fn rig(mode: AccessMode) -> Rig {
    // No test here starts a sweep, so the worker program is never run.
    let core = Arc::new(Core::new(Manager::new(
        Config::new(WorkerSpec::new("unused")),
        |_| {},
    )));
    core.open_project(examples().join("rover.voltaris"))
        .unwrap();
    let changes = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&changes);
    let handle = serve(
        Arc::clone(&core),
        McpConfig {
            enabled: true,
            // 0: the system picks a free port, so tests can run side by side.
            port: 0,
            token: TOKEN.into(),
            mode,
            project_dir: Some(examples().display().to_string()),
        },
        move |event| {
            if event == McpEvent::DocChanged {
                seen.fetch_add(1, Ordering::Relaxed);
            }
        },
    )
    .unwrap();
    Rig {
        core,
        handle,
        changes,
    }
}

/// One HTTP request; the status and the body.
fn http(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        request.push_str(&format!("{k}: {v}\r\n"));
    }
    request.push_str("\r\n");
    request.push_str(body);
    stream.write_all(request.as_bytes()).unwrap();
    let mut text = String::new();
    stream.read_to_string(&mut text).unwrap();
    let status = text.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = text
        .split_once("\r\n\r\n")
        .map_or("", |(_, b)| b)
        .to_owned();
    (status, body)
}

impl Rig {
    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.handle.port())
    }

    fn rpc(&self, message: Value) -> (u16, Value) {
        let host = self.host();
        let auth = format!("Bearer {TOKEN}");
        let (status, body) = http(
            self.handle.port(),
            "POST",
            "/mcp",
            &[
                ("Host", &host),
                ("Authorization", &auth),
                ("Content-Type", "application/json"),
            ],
            &message.to_string(),
        );
        (status, serde_json::from_str(&body).unwrap_or(Value::Null))
    }

    /// Calls a tool; the parsed JSON it printed and whether it failed.
    fn tool(&self, name: &str, args: Value) -> (Value, bool) {
        let (status, answer) = self.rpc(json!({
            "jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": { "name": name, "arguments": args },
        }));
        assert_eq!(status, 200);
        let result = &answer["result"];
        let text = result["content"][0]["text"]
            .as_str()
            .expect("a text answer");
        (
            serde_json::from_str(text).unwrap(),
            result["isError"].as_bool().unwrap(),
        )
    }

    fn ok(&self, name: &str, args: Value) -> Value {
        let (value, failed) = self.tool(name, args);
        assert!(!failed, "{name} failed: {value}");
        value
    }
}

#[test]
fn the_door_is_locked_to_strangers() {
    let r = rig(AccessMode::Edit);
    let port = r.handle.port();
    let host = r.host();
    let good = format!("Bearer {TOKEN}");
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

    let status = |headers: &[(&str, &str)], method: &str, path: &str| {
        http(port, method, path, headers, body).0
    };
    assert_eq!(status(&[("Host", &host)], "POST", "/mcp"), 401, "no token");
    assert_eq!(
        status(
            &[("Host", &host), ("Authorization", "Bearer nope")],
            "POST",
            "/mcp"
        ),
        401,
        "wrong token"
    );
    assert_eq!(
        status(
            &[
                ("Host", &host),
                ("Authorization", &good),
                ("Origin", "https://evil.example")
            ],
            "POST",
            "/mcp"
        ),
        403,
        "a web page"
    );
    assert_eq!(
        status(
            &[("Host", "evil.example"), ("Authorization", &good)],
            "POST",
            "/mcp"
        ),
        403,
        "a rebinding page"
    );
    assert_eq!(
        status(&[("Host", &host), ("Authorization", &good)], "GET", "/mcp"),
        405
    );
    assert_eq!(
        status(
            &[("Host", &host), ("Authorization", &good)],
            "POST",
            "/other"
        ),
        404
    );
    assert_eq!(
        status(&[("Host", &host), ("Authorization", &good)], "POST", "/mcp"),
        200,
        "the right key opens"
    );
}

#[test]
fn handshake_and_tool_list() {
    let r = rig(AccessMode::ReadCalculate);
    let (status, answer) = r.rpc(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } },
    }));
    assert_eq!(status, 200);
    assert_eq!(answer["result"]["serverInfo"]["name"], "voltaris");
    assert_eq!(answer["result"]["protocolVersion"], "2025-06-18");

    // A notification gets no answer body.
    let (status, _) = r.rpc(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
    assert_eq!(status, 202);

    let (_, answer) = r.rpc(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }));
    let names: Vec<&str> = answer["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"calculate"));
    assert!(
        !names.contains(&"set_param"),
        "edit tools are hidden below the Edit mode"
    );

    // Not an object, and arguments that are not an object, are errors.
    let (status, answer) = r.rpc(json!(5));
    assert_eq!(
        (status, answer["error"]["code"].clone()),
        (200, json!(-32600))
    );
    let (_, answer) = r.rpc(json!({
        "jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": { "name": "get_state", "arguments": "x" },
    }));
    assert_eq!(answer["error"]["code"], -32602);
    let (_, answer) = r.rpc(json!({ "jsonrpc": "2.0", "id": 3, "method": "nope" }));
    assert_eq!(answer["error"]["code"], -32601);
}

#[test]
fn reads_are_by_name_and_do_not_disturb_the_window() {
    let r = rig(AccessMode::ReadOnly);
    // What the window holds, to see that reading does not renumber its updates.
    let before = match r.core.state().unwrap() {
        voltaris_core::DocUpdate::Full(s) => s.seq,
        voltaris_core::DocUpdate::Patch(_) => unreachable!(),
    };
    let state = r.ok("get_state", json!({}));
    assert_eq!(state["name"], "Rover power tree");
    let blocks = state["blocks"].as_array().unwrap();
    assert!(blocks.iter().any(|b| b["name"] == "MCU"));
    assert!(state["wires"][0]["wire"].as_str().unwrap().contains(" -> "));
    let block = r.ok("get_block", json!({ "block": "mcu" }));
    assert_eq!(block["name"], "MCU");
    r.ok("list_library", json!({ "query": "constant" }));
    let after = r.core.snapshot().unwrap().seq;
    assert_eq!(before, after);
    assert_eq!(
        r.changes.load(Ordering::Relaxed),
        0,
        "reads do not signal a change"
    );

    // Anything above the mode is refused with the reason.
    let (value, failed) = r.tool("calculate", json!({}));
    assert!(failed);
    assert!(value["error"].as_str().unwrap().contains("not allowed"));
}

#[test]
fn calculate_gives_numbers_by_block_name() {
    let r = rig(AccessMode::ReadCalculate);
    let result = r.ok("calculate", json!({}));
    assert_eq!(result["calculated"], true);
    assert_eq!(result["stale"], false);
    let p_in = result["blocks"]["MCU"]["p_in"].as_f64().unwrap();
    assert!(
        (p_in - 0.3).abs() < 1e-3,
        "the MCU draws its 0.3 W, got {p_in}"
    );
    assert!(result["summary"]["p_loads"].as_f64().unwrap() > 0.0);
    assert_eq!(
        r.changes.load(Ordering::Relaxed),
        1,
        "the window is told to read the new result"
    );
}

#[test]
fn an_agent_edits_and_the_user_can_undo() {
    let r = rig(AccessMode::Edit);
    r.ok("calculate", json!({}));
    let before = r.ok("get_result", json!({}))["blocks"]["MCU"]["p_in"]
        .as_f64()
        .unwrap();

    r.ok(
        "set_param",
        json!({ "block": "MCU", "key": "power", "value": 0.9 }),
    );
    assert_eq!(
        r.ok("get_result", json!({}))["stale"],
        true,
        "an edit makes the result stale"
    );
    let after = r.ok("calculate", json!({}))["blocks"]["MCU"]["p_in"]
        .as_f64()
        .unwrap();
    assert!(after > before * 2.0, "{before} -> {after}");

    // The same undo stack as the window's.
    r.ok("undo", json!({}));
    let again = r.ok("calculate", json!({}))["blocks"]["MCU"]["p_in"]
        .as_f64()
        .unwrap();
    assert!((again - before).abs() < 1e-9);

    // A wrong request is an answer the agent can read, not a crash.
    let (value, failed) = r.tool(
        "set_param",
        json!({ "block": "Nothing", "key": "power", "value": 1 }),
    );
    assert!(failed);
    assert!(
        value["error"].as_str().unwrap().contains("MCU"),
        "the answer lists the blocks"
    );
    let (_, failed) = r.tool(
        "set_param",
        json!({ "block": "MCU", "key": "no_such", "value": 1 }),
    );
    assert!(failed);
}

#[test]
fn the_window_follows_when_the_agent_builds() {
    let r = rig(AccessMode::Edit);
    r.ok("new_project", json!({}));
    let library = r.ok("list_library", json!({ "query": "constant" }));
    let load = library["components"][0]["id"].as_str().unwrap().to_owned();
    let source = r.ok("list_library", json!({ "query": "source.ideal" }));
    let source = source["components"][0]["id"].as_str().unwrap().to_owned();

    r.ok("add_block", json!({ "component": source, "name": "Bat" }));
    let added = r.ok(
        "add_block",
        json!({ "component": load, "name": "Lamp", "connect_from": "Bat" }),
    );
    assert_eq!(added["name"], "Lamp");
    let state = r.ok("get_state", json!({}));
    assert_eq!(state["wires"].as_array().unwrap().len(), 1);

    // The same project, read by the window.
    let window = r.core.snapshot().unwrap();
    assert_eq!(window.project.blocks.len(), 2);
    assert!(window.dirty);

    let result = r.ok("calculate", json!({}));
    assert!(result["blocks"]["Lamp"]["p_in"].as_f64().unwrap() > 0.0);

    r.ok("disconnect", json!({ "from": "Bat", "to": "Lamp" }));
    assert_eq!(
        r.ok("get_state", json!({}))["wires"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    r.ok("connect", json!({ "from": "Bat", "to": "Lamp" }));
    assert_eq!(
        r.ok("get_state", json!({}))["wires"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    r.ok("remove_block", json!({ "block": "Lamp" }));
    assert_eq!(
        r.ok("get_state", json!({}))["blocks"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn files_stay_inside_the_project_folder() {
    let r = rig(AccessMode::Edit);
    let (value, failed) = r.tool("open_project", json!({ "path": "/etc/passwd" }));
    assert!(failed, "{value}");
    assert!(value["error"].as_str().unwrap().contains("outside"));
    let (_, failed) = r.tool("open_project", json!({ "path": "../Cargo.toml" }));
    assert!(failed, "a way out through .. is closed");
    let (_, failed) = r.tool("save_project", json!({ "path": "/tmp/stolen.voltaris" }));
    assert!(failed);

    let opened = r.ok("open_project", json!({ "path": "multichannel.voltaris" }));
    assert!(opened["blocks"].as_array().unwrap().len() > 1);
}

#[test]
fn files_are_refused_without_a_project_folder() {
    let core = Arc::new(Core::new(Manager::new(
        Config::new(WorkerSpec::new("unused")),
        |_| {},
    )));
    let handle = serve(
        core,
        McpConfig {
            enabled: true,
            port: 0,
            token: TOKEN.into(),
            mode: AccessMode::Edit,
            project_dir: None,
        },
        |_| {},
    )
    .unwrap();
    let host = format!("127.0.0.1:{}", handle.port());
    let auth = format!("Bearer {TOKEN}");
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": { "name": "open_project", "arguments": { "path": "x.voltaris" } } });
    let (_, text) = http(
        handle.port(),
        "POST",
        "/mcp",
        &[("Host", &host), ("Authorization", &auth)],
        &body.to_string(),
    );
    assert!(text.contains("project folder"), "{text}");
}

#[test]
fn a_weak_token_is_not_accepted_and_a_busy_port_is_reported() {
    let core = Arc::new(Core::new(Manager::new(
        Config::new(WorkerSpec::new("unused")),
        |_| {},
    )));
    let weak = McpConfig {
        token: "short".into(),
        port: 0,
        ..McpConfig::default()
    };
    assert!(serve(Arc::clone(&core), weak, |_| {}).is_err());

    let first = serve(
        Arc::clone(&core),
        McpConfig {
            port: 0,
            ..McpConfig::default()
        },
        |_| {},
    )
    .unwrap();
    let busy = McpConfig {
        port: first.port(),
        ..McpConfig::default()
    };
    assert!(serve(core, busy, |_| {}).is_err());
}

#[test]
fn stopping_closes_the_port() {
    let r = rig(AccessMode::ReadOnly);
    let port = r.handle.port();
    r.handle.stop();
    assert!(TcpStream::connect(("127.0.0.1", port)).is_err());
}

#[test]
fn new_settings_can_restart_the_server_on_the_same_port() {
    let r = rig(AccessMode::ReadOnly);
    let port = r.handle.port();
    let core = Arc::clone(&r.core);
    r.handle.stop();
    let again = serve(
        core,
        McpConfig {
            enabled: true,
            port,
            token: TOKEN.into(),
            mode: AccessMode::Edit,
            project_dir: None,
        },
        |_| {},
    )
    .expect("the port is free again as soon as stop returns");
    assert_eq!(again.port(), port);
}

#[test]
fn groups_and_clones_mirror_edits() {
    let r = rig(AccessMode::Edit);
    r.ok("new_project", json!({}));
    r.ok(
        "add_block",
        json!({ "component": "converter.buck-generic", "name": "Buck", "x": 0, "y": 0 }),
    );
    r.ok(
        "add_block",
        json!({ "component": "load.constant-power", "name": "Load", "x": 260, "y": 0 }),
    );
    r.ok("connect", json!({ "from": "Buck", "to": "Load" }));

    let made = r.ok(
        "create_group",
        json!({ "blocks": ["Buck", "Load"], "name": "Channel 1" }),
    );
    assert_eq!(made["blocks"], 2);
    // A block cannot be in two groups.
    let (value, failed) = r.tool(
        "create_group",
        json!({ "blocks": ["Buck"], "name": "Other" }),
    );
    assert!(
        failed
            && value["error"]
                .as_str()
                .unwrap()
                .contains("in a group already")
    );

    let clone = r.ok("clone_group", json!({ "group": "Channel 1" }));
    assert_eq!(clone["group"], "Channel 2");
    let names: Vec<&str> = clone["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(names.contains(&"Buck (Channel 2)") && names.contains(&"Load (Channel 2)"));

    let state = r.ok("get_state", json!({}));
    assert_eq!(state["blocks"].as_array().unwrap().len(), 4);
    assert_eq!(
        state["wires"].as_array().unwrap().len(),
        2,
        "the wire inside the group is copied"
    );
    assert_eq!(state["groups"].as_array().unwrap().len(), 2);
    assert_eq!(state["groups"][0]["clones_in_family"], 2);

    // A block added next to a member of the group is a member too and is mirrored: the name asked
    // for goes to the block in that group, not to a twin.
    r.ok(
        "add_block",
        json!({ "component": "passive.cable-generic", "name": "Cable", "connect_from": "Buck" }),
    );
    let state = r.ok("get_state", json!({}));
    let members = |g: &str| -> Vec<String> {
        state["groups"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == g)
            .map(|x| {
                x["blocks"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| n.as_str().unwrap().to_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    assert!(
        members("Channel 1").contains(&"Cable".to_owned()),
        "{:?}",
        members("Channel 1")
    );
    assert_eq!(members("Channel 2").len(), 3, "the twin is in the clone");
    r.ok("calculate", json!({}));
    // Parameters stay separate per clone.
    r.ok(
        "set_param",
        json!({ "block": "Load", "key": "power", "value": 7 }),
    );
    assert_eq!(
        r.ok("get_block", json!({ "block": "Load (Channel 2)" }))["params"]["power"],
        1.0
    );

    r.ok(
        "rename_group",
        json!({ "group": "Channel 2", "name": "Spare" }),
    );
    r.ok("ungroup", json!({ "group": "Spare" }));
    let state = r.ok("get_state", json!({}));
    assert_eq!(
        state["groups"].as_array().unwrap().len(),
        1,
        "the other clone stays"
    );
    assert_eq!(
        state["blocks"].as_array().unwrap().len(),
        6,
        "ungroup keeps the blocks"
    );
}

#[test]
fn add_block_is_one_step_and_refuses_what_cannot_be_added() {
    let r = rig(AccessMode::Edit);
    r.ok("new_project", json!({}));
    r.ok(
        "add_block",
        json!({ "component": "source.ideal", "name": "Bat" }),
    );

    // The kind path wires too, and says whether it did.
    let lamp = r.ok(
        "add_block",
        json!({ "kind": "Load", "name": "Lamp", "connect_from": "Bat" }),
    );
    assert_eq!(lamp["connected"], true);
    assert_eq!(
        r.ok("get_state", json!({}))["wires"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // A source has no input: the block is added, the wire is not.
    let second = r.ok(
        "add_block",
        json!({ "component": "source.ideal", "name": "Bat2", "connect_from": "Lamp" }),
    );
    assert_eq!(second["connected"], false);

    // A taken name, an unknown component, and no kind at all change nothing.
    let blocks = |r: &Rig| {
        r.ok("get_state", json!({}))["blocks"]
            .as_array()
            .unwrap()
            .len()
    };
    let before = blocks(&r);
    for args in [
        json!({ "kind": "Load", "name": "Lamp" }),
        json!({ "component": "no.such", "name": "X" }),
        json!({ "name": "X" }),
        json!({ "kind": "Nonsense" }),
    ] {
        let (value, failed) = r.tool("add_block", args.clone());
        assert!(failed, "{args}: {value}");
        assert!(value["error"].is_string());
    }
    assert_eq!(blocks(&r), before);

    // One undo takes the whole block back, name and wire included.
    r.ok("undo", json!({}));
    r.ok("undo", json!({}));
    let state = r.ok("get_state", json!({}));
    assert_eq!(state["blocks"].as_array().unwrap().len(), 1);
    assert_eq!(state["wires"].as_array().unwrap().len(), 0);
}

#[test]
fn a_sweep_is_checked_before_it_starts() {
    let r = rig(AccessMode::Edit);
    let axis = |key: &str, start: f64, stop: f64, step: f64| json!({ "block": "MCU", "key": key, "start": start, "stop": stop, "step": step });
    let bad = |axes: Value| {
        let (value, failed) = r.tool("start_sweep", json!({ "axes": axes }));
        assert!(failed, "{value}");
        value["error"].as_str().unwrap().to_owned()
    };
    assert!(bad(json!([])).contains("axes"));
    assert!(bad(json!([axis("power", 1.0, 0.0, 0.1)])).contains("axis 1"));
    assert!(bad(json!([axis("power", 0.0, 1.0, 0.0)])).contains("axis 1"));
    assert!(bad(json!([
        axis("power", 0.0, 1.0, 0.5),
        axis("power", 0.0, 1.0, 0.5)
    ]))
    .contains("repeats"));
    assert!(bad(json!([axis("power", 0.0, 100000.0, 1.0)])).contains("cases"));
    assert!(
        bad(json!([{ "block": "Nothing", "key": "power", "start": 0, "stop": 1, "step": 1 }]))
            .contains("MCU")
    );
    // Nothing was queued.
    assert_eq!(
        r.ok("list_runs", json!({}))["runs"]
            .as_array()
            .map_or(0, Vec::len),
        0
    );
}

#[test]
fn groups_can_be_renamed_and_taken_apart() {
    let r = rig(AccessMode::Edit);
    r.ok("new_project", json!({}));
    r.ok(
        "add_block",
        json!({ "kind": "Load", "name": "L", "x": 0, "y": 0 }),
    );
    r.ok("create_group", json!({ "blocks": ["L"], "name": "One" }));
    r.ok("rename_group", json!({ "group": "One", "name": "Two" }));
    let state = r.ok("get_state", json!({}));
    assert_eq!(state["groups"][0]["name"], "Two");
    let (value, failed) = r.tool("rename_group", json!({ "group": "Two", "name": "  " }));
    assert!(failed, "{value}");
    r.ok("ungroup", json!({ "group": "Two" }));
    let state = r.ok("get_state", json!({}));
    assert_eq!(state["groups"].as_array().unwrap().len(), 0);
    let (_, failed) = r.tool("ungroup", json!({ "group": "Two" }));
    assert!(failed, "the group is gone");
}

#[test]
fn raw_ops_diagnostics_and_the_netlist_are_there_for_the_agent() {
    let r = rig(AccessMode::Edit);
    r.ok(
        "apply_op",
        json!({ "op": { "SetVariable": { "name": "k", "var": { "name": "k", "value": 2.0, "unit": "" } } } }),
    );
    let state = r.ok("get_state", json!({}));
    assert!(state["variables"]
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["name"] == "k"));
    let (value, failed) = r.tool("apply_op", json!({ "op": { "NoSuchOp": {} } }));
    assert!(
        failed && value["error"].as_str().unwrap().contains("Op"),
        "{value}"
    );

    r.ok("calculate", json!({}));
    let diagnostics = r.ok("get_diagnostics", json!({}));
    assert!(
        diagnostics.is_object() || diagnostics.is_array(),
        "{diagnostics}"
    );
    let netlist = r.ok("get_netlist", json!({}));
    let text = netlist["netlist"]
        .as_str()
        .or_else(|| netlist.as_str())
        .unwrap_or("");
    assert!(text.contains("Voltaris netlist"), "{netlist}");
}

#[test]
fn the_settings_of_the_user_are_checked_before_the_server_starts() {
    use voltaris_mcp::McpError;
    let good = McpConfig {
        enabled: true,
        port: 7878,
        token: TOKEN.into(),
        mode: AccessMode::Edit,
        project_dir: Some(examples().display().to_string()),
    };
    assert!(good.validate().is_ok());
    let low = McpConfig {
        port: 80,
        ..good.clone()
    };
    assert!(matches!(low.validate(), Err(McpError::BadPort)));
    let missing = McpConfig {
        project_dir: Some("/no/such/folder/anywhere".into()),
        ..good
    };
    assert!(matches!(missing.validate(), Err(McpError::NoFolder)));
}
