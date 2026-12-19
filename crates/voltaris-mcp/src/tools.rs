//! The tools an agent can call, and what each does on the [`Core`](voltaris_core::Core).
//!
//! Every tool has the least mode it needs ([`AccessMode`]); tools above the mode of the server are
//! neither listed nor callable. A tool that can change what the window shows ends with
//! [`McpEvent::DocChanged`].

use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};
use voltaris_core::{BlockSource, CoreError, DocState, InsertBlock};
use voltaris_engine::runs::{Sweep, SweepAxis};
use voltaris_engine::TranConfig;
use voltaris_model::{Op, PortDirection, Pos, Project, Uuid, Wire};

use crate::groups;
use crate::names::{self, annotate, name_map};
use crate::{AccessMode, McpEvent, Shared};

/// Most cases a sweep started by an agent may have.
const MAX_SWEEP_CASES: usize = 1_000;
/// Longest netlist text returned.
const MAX_TEXT: usize = 60_000;
/// Longest list of cases returned for a run.
const MAX_CASES_SHOWN: usize = 200;
/// A failed tool: the agent reads the text and tries again.
#[derive(Debug)]
pub struct ToolError {
    pub message: String,
}

impl ToolError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl From<voltaris_model::ModelError> for ToolError {
    fn from(e: voltaris_model::ModelError) -> Self {
        Self::new(e.to_string())
    }
}

impl From<CoreError> for ToolError {
    fn from(e: CoreError) -> Self {
        Self::new(e.to_string())
    }
}

type Out = Result<Value, ToolError>;

struct Tool {
    name: &'static str,
    description: &'static str,
    /// `(name, type, description)`; a type ending in `?` is optional.
    args: &'static [(&'static str, &'static str, &'static str)],
    mode: AccessMode,
    /// Whether the window has to read the state again afterwards.
    changes: bool,
    /// What the tool does: the table is the one place that knows a tool, so a name without a
    /// handler (or a handler without a name) cannot exist.
    run: Handler,
}

type Handler = fn(&Shared, &Args) -> Out;

use AccessMode::{Edit, ReadCalculate, ReadOnly};

const fn tool(
    name: &'static str,
    mode: AccessMode,
    changes: bool,
    description: &'static str,
    args: &'static [(&'static str, &'static str, &'static str)],
    run: Handler,
) -> Tool {
    Tool {
        name,
        description,
        args,
        mode,
        changes,
        run,
    }
}

const TOOLS: &[Tool] = &[
    tool("get_state", ReadOnly, false,
        "The open project in short: its blocks (kind, parameters, formulas, limits, ports), wires \"A.out -> B.in\", variables, scenarios, load profiles, sweeps, and whether the last calculation is current. Call it first.",
        &[], tool_get_state),
    tool("get_block", ReadOnly, false,
        "Everything about one block: parameters with their formulas and computed values, limits, ranges, efficiency curves, and its last result.",
        &[("block", "string", "Block name or id")], tool_get_block),
    tool("get_result", ReadOnly, false,
        "The last quick calculation (operating point): per block voltages, currents, power, losses, efficiency; the system summary; findings (overload, small margin, low efficiency, single point of failure); diagnostics. `stale` is true when the project changed after it; call calculate then.",
        &[], tool_get_result),
    tool("get_diagnostics", ReadOnly, false,
        "Problems only: findings of the analysis, formulas that cannot be evaluated, and errors of the last calculation.",
        &[], tool_get_diagnostics),
    tool("list_library", ReadOnly, false,
        "Components that add_block can make a block from (built-in and the project's own), with kind, category and default parameters.",
        &[("query", "string?", "Only components whose id, name or category contains this text")], tool_list_library),
    tool("ui_benchmark", ReadOnly, false,
        "Asks the window to pan and zoom the schematic at several zoom levels and measure the frame times (the result goes to voltaris-ui.log as `bench` lines: frames per second, 95th percentile and worst frame, blocks and wires in the DOM). Returns at once; the run takes a few seconds.",
        &[], tool_ui_benchmark),
    tool("ui_view", ReadOnly, false,
        "Sets what the schematic canvas shows, so that a screenshot of the window can be taken: with no arguments the whole scheme is fitted into the window; with `zoom` (1 is the normal size) and the canvas point `x`, `y` the view is centred on that point.",
        &[("zoom", "number?", "Zoom, 1 = normal size"),
          ("x", "number?", "Canvas x of the point in the middle"),
          ("y", "number?", "Canvas y of the point in the middle"),
          ("select", "string?", "Name or id of a block to select (the view stays as it is when only this is given)"),
          ("show", "string?", "A dialog to open: settings or export; close shuts it")], tool_ui_view),
    tool("get_netlist", ReadOnly, false,
        "The SPICE netlist of the project as the engine gets it (active scenario applied).",
        &[], tool_get_netlist),
    tool("list_runs", ReadOnly, false,
        "Sweeps and timelines of this project with their progress.",
        &[], tool_list_runs),
    tool("get_run", ReadOnly, false,
        "Results of a sweep: the swept values and the system summary of every case; or, for a timeline, the energy and the peaks. While it still runs, finished cases are shown.",
        &[("id", "string", "Run id from list_runs or start_sweep"),
          ("block", "string?", "Add this block's result to every case"),
          ("series", "boolean?", "Timeline only: add the curves (thinned to 60 points)")], get_run),
    tool("calculate", ReadCalculate, true,
        "Calculates the operating point of the project (active scenario) and returns what get_result returns. Needed after every edit.",
        &[], tool_calculate),
    tool("run_transient", ReadCalculate, true,
        "Simulates the project in time: voltage dips, overshoot, settling time and inrush per block. Blocks until done.",
        &[("t_stop", "number", "End time, seconds"),
          ("t_step", "number", "Distance between recorded points, seconds"),
          ("startup_ramp", "number?", "Switch the sources on at t=0 rising over this many seconds, everything empty at the start. Omit to start from the steady state"),
          ("use_profiles", "boolean?", "Loads follow their profiles (default false)"),
          ("series", "boolean?", "Also return the curves, thinned to 60 points")], run_transient),
    tool("compare_scenarios", ReadCalculate, false,
        "Calculates the nominal case and every scenario side by side: summary and findings of each.",
        &[], tool_compare_scenarios),
    tool("compare_engines", ReadCalculate, false,
        "Calculates with both engines (own solver and ngspice) and lists where block voltages and currents differ.",
        &[], tool_compare_engines),
    tool("set_scenario", ReadCalculate, true,
        "Chooses the scenario the calculations use (min / nominal / max and so on). Call calculate afterwards.",
        &[("scenario", "string?", "Scenario name; omit for the nominal values")], tool_set_scenario),
    tool("start_sweep", ReadCalculate, true,
        "Starts a parameter sweep in the background: every combination of the axes is one calculation. Returns the run id; poll get_run.",
        &[("axes", "array", "Objects {block, key, start, stop, step}: block name (or \"\" for a project variable named key), parameter name, range in SI units")], start_sweep),
    tool("start_timeline", ReadCalculate, true,
        "Starts a quasi-static timeline in the background: one calculation per instant of the load profiles. Returns the run id.",
        &[("horizon", "number?", "Seconds; default: long enough to show every profile once")], tool_start_timeline),
    tool("cancel_run", ReadCalculate, true,
        "Stops the unfinished cases of a sweep or timeline.",
        &[("id", "string", "Run id")], tool_cancel_run),
    tool("add_block", Edit, true,
        "Adds a block, from a library component (preferred; ports and parameters come ready) or by kind. With connect_from the new block is placed to its right and wired to its output.",
        &[("component", "string?", "Library component id from list_library"),
          ("kind", "string?", "Without a component: Source, Converter, Load, Cable, Fuse, Shunt, Connector, Oring, HotSwap, Custom or Junction"),
          ("name", "string?", "Name of the block (must be unique)"),
          ("x", "number?", "Canvas x; default: to the right of the others"),
          ("y", "number?", "Canvas y"),
          ("connect_from", "string?", "Block whose output feeds the new block")], add_block),
    tool("connect", Edit, true,
        "Wires an output port to an input port. \"Block\" alone is enough when the block has one such port; otherwise \"Block.port\".",
        &[("from", "string", "Output port"), ("to", "string", "Input port")], tool_connect),
    tool("disconnect", Edit, true,
        "Removes a wire, found by its two ports or by its id.",
        &[("from", "string?", "Output port"), ("to", "string?", "Input port"), ("wire", "string?", "Wire id from get_state")], tool_disconnect),
    tool("set_param", Edit, true,
        "Sets a numeric parameter of a block (SI units: V, A, W, Ohm, s). Parameter names are in get_block.",
        &[("block", "string", "Block name or id"), ("key", "string", "Parameter name"), ("value", "number", "New value")], tool_set_param),
    tool("set_formula", Edit, true,
        "Sets a formula for a parameter (it replaces the number; may use variables and `Block.parameter`; a block name with spaces or dashes goes in quotes: `\"Buck 5V\".vout`), or removes it. Renaming a block updates such references.",
        &[("block", "string", "Block name or id"), ("key", "string", "Parameter name"), ("formula", "string?", "Formula text; omit to remove")], tool_set_formula),
    tool("set_limit", Edit, true,
        "Sets or removes an operating limit that the analysis checks, e.g. i_out_max, p_in_max. A number clears a formula of that limit.",
        &[("block", "string", "Block name or id"), ("key", "string", "Limit name"), ("value", "number?", "Limit; omit to remove")], tool_set_limit),
    tool("set_limit_formula", Edit, true,
        "Sets a formula for an operating limit (it replaces the number; may use variables and block parameters, e.g. `rlim * 0.9`), or removes it.",
        &[("block", "string", "Block name or id"), ("key", "string", "Limit name"), ("formula", "string?", "Formula text; omit to remove")], tool_set_limit_formula),
    tool("rename", Edit, true,
        "Renames a block.",
        &[("block", "string", "Block name or id"), ("name", "string", "New name")], tool_rename),
    tool("set_enabled", Edit, true,
        "Switches a block on or off; an off block takes no part in the circuit.",
        &[("block", "string", "Block name or id"), ("enabled", "boolean", "On or off")], tool_set_enabled),
    tool("move_block", Edit, true,
        "Moves a block on the canvas.",
        &[("block", "string", "Block name or id"), ("x", "number", "Canvas x"), ("y", "number", "Canvas y")], tool_move_block),
    tool("remove_block", Edit, true,
        "Removes a block together with its wires.",
        &[("block", "string", "Block name or id")], tool_remove_block),
    tool("undo", Edit, true, "Undoes the last edit (the agent's or the user's).", &[], tool_undo),
    tool("redo", Edit, true, "Redoes the edit that was undone.", &[], tool_redo),
    tool("create_group", Edit, true,
        "Puts blocks into a new group (a part of the scheme that can be cloned). Blocks that are in a group already are refused.",
        &[("blocks", "array:string", "Names (or ids) of the blocks"),
          ("name", "string?", "Name of the group; default Group 1, Group 2, …")], tool_create_group),
    tool("clone_group", Edit, true,
        "Makes a clone of a group below its family: every block and every wire inside the group is copied, and later edits of the structure of one clone (add, remove, move a block, add or remove a wire inside the group) are repeated in the others. Parameters, names and the wires that leave the group stay separate. The clone is named like \"Channel 2\" and its blocks like \"Buck (Channel 2)\".",
        &[("group", "string", "Group name or id")], tool_clone_group),
    tool("ungroup", Edit, true,
        "Takes a group apart. Its blocks stay as they are; the other clones keep their link.",
        &[("group", "string", "Group name or id")], tool_ungroup),
    tool("rename_group", Edit, true,
        "Renames a group.",
        &[("group", "string", "Group name or id"), ("name", "string", "New name")], tool_rename_group),
    tool("apply_op", Edit, true,
        "Applies one raw edit of the model for what the other tools cannot do (curves, variables, scenarios, profiles, custom blocks, groups). `op` is the JSON of the Op enum, e.g. {\"SetVariable\":{\"name\":\"vbat\",\"var\":{\"name\":\"vbat\",\"value\":12,\"unit\":\"V\"}}}. Several edits: {\"Batch\":{\"ops\":[...]}} (one undo step).",
        &[("op", "object", "An Op")], tool_apply_op),
    tool("new_project", Edit, true,
        "Closes the project (unsaved changes are lost) and starts an empty one.",
        &[], tool_new_project),
    tool("open_project", Edit, true,
        "Opens a .voltaris file from the project folder set in the settings. Unsaved changes are lost.",
        &[("path", "string", "Path inside the project folder")], tool_open_project),
    tool("save_project", Edit, true,
        "Saves the project into the project folder; without a path, to its own file.",
        &[("path", "string?", "Path inside the project folder, ending in .voltaris")], tool_save_project),
];

/// The tools the mode allows, as MCP describes them.
pub fn list(mode: AccessMode) -> Vec<Value> {
    TOOLS
        .iter()
        .filter(|t| t.mode <= mode)
        .map(|t| {
            let mut properties = Map::new();
            let mut required = Vec::new();
            for (name, ty, description) in t.args {
                let (ty, optional) = ty.strip_suffix('?').map_or((*ty, false), |s| (s, true));
                let (ty, items) = match ty.strip_prefix("array:") {
                    Some(inner) => ("array", Some(inner)),
                    None if ty == "array" => ("array", Some("object")),
                    None => (ty, None),
                };
                let mut property = json!({ "type": ty, "description": description });
                if let Some(inner) = items {
                    property["items"] = json!({ "type": inner });
                }
                properties.insert((*name).to_owned(), property);
                if !optional {
                    required.push(*name);
                }
            }
            json!({
                "name": t.name,
                "description": t.description,
                "inputSchema": {
                    "type": "object",
                    "properties": properties,
                    "required": required,
                },
                "annotations": {
                    "readOnlyHint": t.mode == ReadOnly,
                    "destructiveHint": t.mode == Edit,
                    "idempotentHint": false,
                    "openWorldHint": false,
                },
            })
        })
        .collect()
}

/// Runs a tool.
pub fn call(shared: &Shared, name: &str, args: &Value) -> Out {
    let tool = TOOLS
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| ToolError::new(format!("no tool named {name}")))?;
    if tool.mode > shared.config.mode {
        return Err(ToolError::new(format!(
            "{name} is not allowed: the server is in the {:?} mode, this needs {:?}. The user can change it in the settings.",
            shared.config.mode, tool.mode
        )));
    }
    let out = (tool.run)(shared, &Args(args));
    if tool.changes {
        shared.notify(McpEvent::DocChanged);
    }
    out
}

/// The arguments of a call, read with useful errors.
struct Args<'a>(&'a Value);

impl Args<'_> {
    fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key).filter(|v| !v.is_null())
    }

    fn str(&self, key: &str) -> Result<&str, ToolError> {
        self.get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| ToolError::new(format!("`{key}` is needed and must be text")))
    }

    fn opt_str(&self, key: &str) -> Result<Option<&str>, ToolError> {
        match self.get(key) {
            None => Ok(None),
            Some(v) => v
                .as_str()
                .map(Some)
                .ok_or_else(|| ToolError::new(format!("`{key}` must be text"))),
        }
    }

    fn f64(&self, key: &str) -> Result<f64, ToolError> {
        self.get(key)
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite())
            .ok_or_else(|| ToolError::new(format!("`{key}` is needed and must be a number")))
    }

    fn opt_f64(&self, key: &str) -> Result<Option<f64>, ToolError> {
        match self.get(key) {
            None => Ok(None),
            Some(_) => self.f64(key).map(Some),
        }
    }

    fn bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(default)
    }
}

fn tool_get_state(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    Ok(summary(&core.snapshot()?))
}

fn tool_get_block(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let doc = core.snapshot()?;
    let b = names::block(&doc.project, a.str("block")?)?;
    let mut v = serde_json::to_value(b).map_err(internal)?;
    v["computed"] = json!(doc.formula_values.get(&b.id));
    v["result"] = json!(doc.result.as_ref().and_then(|r| r.blocks.get(&b.id)));
    v["enabled"] = json!(b.is_enabled());
    annotate(&mut v, &name_map(&doc.project));
    Ok(v)
}

fn tool_get_result(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    Ok(result_json(&core.snapshot()?))
}

fn tool_get_diagnostics(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    let doc = core.snapshot()?;
    let mut v = json!({
        "findings": doc.findings,
        "formula_errors": doc.formula_errors,
        "calculation": doc.result.as_ref().map(|r| &r.diagnostics),
        "stale": doc.result_stale,
    });
    annotate(&mut v, &name_map(&doc.project));
    Ok(v)
}

fn tool_list_library(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let query = a.opt_str("query")?.map(str::to_lowercase);
    let entries: Vec<Value> = core
        .library()?
        .into_iter()
        .filter(|e| {
            let c = &e.component;
            query.as_ref().is_none_or(|q| {
                c.id.to_lowercase().contains(q)
                    || c.category.to_lowercase().contains(q)
                    || c.name.values().any(|n| n.to_lowercase().contains(q))
            })
        })
        .map(|e| {
            let c = e.component;
            json!({
                "id": c.id,
                "version": c.version,
                // Agents read English: the name is a stable identifier, not interface text.
                "name": c.display_name("en"),
                "category": c.category,
                "kind": c.kind,
                "origin": e.origin,
                "params": c.params,
                "limits": c.limits,
                "limit_formulas": c.limit_formulas,
            })
        })
        .collect();
    Ok(json!({ "components": entries }))
}

fn tool_ui_benchmark(shared: &Shared, _a: &Args) -> Out {
    shared.notify(McpEvent::Benchmark);
    Ok(json!({ "ok": true, "hint": "read the `bench` lines of voltaris-ui.log in a few seconds" }))
}

fn tool_ui_view(shared: &Shared, a: &Args) -> Out {
    shared.notify(McpEvent::View {
        zoom: a.opt_f64("zoom")?,
        x: a.opt_f64("x")?,
        y: a.opt_f64("y")?,
        select: a.opt_str("select")?.map(str::to_owned),
        show: a.opt_str("show")?.map(str::to_owned),
    });
    Ok(json!({ "ok": true }))
}

fn tool_get_netlist(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    let mut text = core.netlist()?;
    if text.len() > MAX_TEXT {
        let mut end = MAX_TEXT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("\n* ... cut: the netlist is longer");
    }
    Ok(json!({ "netlist": text }))
}

fn tool_list_runs(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    let doc = core.snapshot()?;
    Ok(json!({ "runs": doc.runs, "model_hash": doc.model_hash }))
}

fn tool_calculate(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    core.calculate()?;
    Ok(result_json(&core.snapshot()?))
}

fn tool_compare_scenarios(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    let doc = core.snapshot()?;
    let rows = core.compare_scenarios()?;
    let rows: Vec<Value> = rows
        .into_iter()
        .map(|r| {
            let scenario = r.scenario.map_or("nominal".to_owned(), |id| {
                doc.project
                    .scenarios
                    .iter()
                    .find(|s| s.id == id)
                    .map_or(id.to_string(), |s| s.name.clone())
            });
            json!({
                "scenario": scenario,
                "summary": r.result.summary,
                "findings": r.findings,
                "diagnostics": r.result.diagnostics,
            })
        })
        .collect();
    let mut v = json!({ "rows": rows });
    annotate(&mut v, &name_map(&doc.project));
    Ok(v)
}

fn tool_compare_engines(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    let comparison = core.compare_engines()?;
    let mut v = serde_json::to_value(&comparison).map_err(internal)?;
    annotate(&mut v, &name_map(&core.snapshot()?.project));
    Ok(v)
}

fn tool_set_scenario(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let id = match a.opt_str("scenario")? {
        None => None,
        Some(n) => Some(core.with_project(|p| {
            p.scenarios
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case(n))
                .map(|s| s.id)
                .ok_or_else(|| {
                    let all: Vec<&str> = p.scenarios.iter().map(|s| s.name.as_str()).collect();
                    ToolError::new(format!(
                        "no scenario \"{n}\"; scenarios: {}",
                        all.join(", ")
                    ))
                })
        })??),
    };
    core.set_active_scenario(id)?;
    Ok(json!({ "ok": true, "result_stale": true }))
}

fn tool_start_timeline(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let (id, _) = core.start_timeline(a.opt_f64("horizon")?)?;
    new_run(&core.snapshot()?, id)
}

fn tool_cancel_run(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    core.cancel_run(parse_id(a.str("id")?)?)?;
    Ok(json!({ "ok": true }))
}

fn tool_connect(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let (from, to) = core.with_project(|p| {
        Ok::<_, ToolError>((
            names::port(p, a.str("from")?, PortDirection::Out)?,
            names::port(p, a.str("to")?, PortDirection::In)?,
        ))
    })??;
    let wire = Wire {
        id: Uuid::new_v4(),
        from,
        to,
        bend: None,
    };
    let id = wire.id;
    core.apply_op(Op::Connect { wire })?;
    Ok(json!({ "ok": true, "wire": id }))
}

fn tool_disconnect(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let id = if let Some(w) = a.opt_str("wire")? {
        parse_id(w)?
    } else {
        core.with_project(|p| {
            let from = names::port(p, a.str("from")?, PortDirection::Out)?;
            let to = names::port(p, a.str("to")?, PortDirection::In)?;
            p.wires
                .iter()
                .find(|w| w.from == from && w.to == to)
                .map(|w| w.id)
                .ok_or_else(|| ToolError::new("no wire joins these ports"))
        })??
    };
    core.apply_op(Op::Disconnect { id })?;
    Ok(json!({ "ok": true }))
}

fn tool_set_param(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::SetParam {
            id: b,
            key: a.str("key")?.to_owned(),
            value: a.f64("value")?,
        })
    })
}

fn tool_set_formula(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::SetFormula {
            id: b,
            key: a.str("key")?.to_owned(),
            formula: a.opt_str("formula")?.map(str::to_owned),
        })
    })
}

fn tool_set_limit(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::SetLimit {
            id: b,
            key: a.str("key")?.to_owned(),
            value: a.opt_f64("value")?,
        })
    })
}

fn tool_set_limit_formula(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::SetLimitFormula {
            id: b,
            key: a.str("key")?.to_owned(),
            formula: a.opt_str("formula")?.map(str::to_owned),
        })
    })
}

fn tool_rename(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::Rename {
            id: b,
            name: a.str("name")?.to_owned(),
        })
    })
}

fn tool_set_enabled(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::SetEnabled {
            id: b,
            enabled: a
                .get("enabled")
                .and_then(Value::as_bool)
                .ok_or_else(|| ToolError::new("`enabled` is needed and must be true or false"))?,
        })
    })
}

fn tool_move_block(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, a| {
        Ok(Op::MoveBlock {
            id: b,
            pos: Pos {
                x: a.f64("x")?,
                y: a.f64("y")?,
            },
        })
    })
}

fn tool_remove_block(shared: &Shared, a: &Args) -> Out {
    edit(shared, a, |b, _| Ok(Op::RemoveBlock { id: b }))
}

fn tool_undo(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    core.undo()?;
    Ok(json!({ "ok": true, "can_undo": core.history()?.0 }))
}

fn tool_redo(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    core.redo()?;
    Ok(json!({ "ok": true, "can_redo": core.history()?.1 }))
}

fn tool_create_group(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let list = a
        .get("blocks")
        .and_then(Value::as_array)
        .ok_or_else(|| ToolError::new("`blocks` must be a list of block names"))?;
    let (op, id, ids) = core.with_project(|p| {
        let mut ids = Vec::new();
        for item in list {
            let text = item
                .as_str()
                .ok_or_else(|| ToolError::new("every block must be given as text"))?;
            let id = names::block(p, text)?.id;
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let (op, id) = voltaris_model::group_blocks(p, &ids, a.opt_str("name")?.unwrap_or(""))?;
        Ok::<_, ToolError>((op, id, ids))
    })??;
    core.apply_op(op)?;
    let name = core
        .with_project(|p| p.groups.iter().find(|g| g.id == id).map(|g| g.name.clone()))?
        .unwrap_or_default();
    Ok(json!({ "ok": true, "group": name, "id": id, "blocks": ids.len() }))
}

fn tool_clone_group(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let clone = core.with_project(|p| {
        let source = groups::group(p, a.str("group")?)?;
        Ok::<_, ToolError>(voltaris_model::clone_group(p, source.id)?)
    })??;
    core.apply_op(clone.op)?;
    let blocks: Vec<&str> = clone.blocks.iter().map(|b| b.name.as_str()).collect();
    Ok(json!({ "ok": true, "group": clone.name, "blocks": blocks }))
}

fn tool_ungroup(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let op = core.with_project(|p| {
        let g = groups::group(p, a.str("group")?)?;
        Ok::<_, ToolError>(voltaris_model::ungroup(p, g.id)?)
    })??;
    core.apply_op(op)?;
    Ok(json!({ "ok": true }))
}

fn tool_rename_group(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let op = core.with_project(|p| {
        let g = groups::group(p, a.str("group")?)?;
        Ok::<_, ToolError>(voltaris_model::rename_group(p, g.id, a.str("name")?)?)
    })??;
    if let Some(op) = op {
        core.apply_op(op)?;
    }
    Ok(json!({ "ok": true }))
}

fn tool_apply_op(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let op: Op = serde_json::from_value(a.get("op").cloned().unwrap_or(Value::Null))
        .map_err(|e| ToolError::new(format!("`op` is not an Op: {e}")))?;
    core.apply_op(op)?;
    Ok(json!({ "ok": true }))
}

fn tool_new_project(shared: &Shared, _a: &Args) -> Out {
    let core = &shared.core;
    core.new_project()?;
    Ok(json!({ "ok": true }))
}

fn tool_open_project(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let path = inside(shared, a.str("path")?, true)?;
    let (_, dropped) = core.open_project(path)?;
    let mut out = summary(&core.snapshot()?);
    if !dropped.is_empty() {
        out["dropped_models"] = json!(dropped);
    }
    Ok(out)
}

fn tool_save_project(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let path = match a.opt_str("path")? {
        Some(p) => Some(inside(shared, p, false)?),
        None => {
            // Its own file: it must be inside the folder too.
            let own = core
                .path()?
                .ok_or_else(|| ToolError::new("the project has no file yet; give a path"))?;
            inside(shared, &own, false)?;
            None
        }
    };
    core.save_project(path)?;
    Ok(json!({ "ok": true, "path": core.path()? }))
}

fn internal(e: impl std::fmt::Display) -> ToolError {
    ToolError::new(format!("internal error: {e}"))
}

fn parse_id(text: &str) -> Result<Uuid, ToolError> {
    Uuid::parse_str(text.trim()).map_err(|_| ToolError::new(format!("\"{text}\" is not an id")))
}

/// A one-block edit: finds the block, builds the op, applies it.
fn edit(shared: &Shared, a: &Args, op: impl FnOnce(Uuid, &Args) -> Result<Op, ToolError>) -> Out {
    let name = a.str("block")?;
    let id = shared
        .core
        .with_project(|p| names::block(p, name).map(|b| b.id))??;
    shared.core.apply_op(op(id, a)?)?;
    Ok(json!({ "ok": true }))
}

/// The project in short.
fn summary(doc: &DocState) -> Value {
    let p = &doc.project;
    let blocks: Vec<Value> = p
        .blocks
        .iter()
        .map(|b| {
            let mut params = serde_json::to_value(&b.params).unwrap_or(Value::Null);
            // A parameter with a formula shows the computed value.
            if let (Some(map), Some(computed)) = (params.as_object_mut(), doc.formula_values.get(&b.id)) {
                for (k, v) in computed {
                    map.insert(k.clone(), json!(v));
                }
            }
            let mut v = json!({
                "name": b.name,
                "id": b.id,
                "kind": b.kind,
                "enabled": b.is_enabled(),
                "ports": b.ports.iter().map(|q| format!("{} ({:?})", q.name, q.direction)).collect::<Vec<_>>(),
                "params": params,
            });
            let map = v.as_object_mut().expect("an object");
            if !b.formulas.is_empty() {
                map.insert("formulas".into(), json!(b.formulas));
            }
            if !b.limits.is_empty() {
                map.insert("limits".into(), json!(b.limits));
            }
            if !b.limit_formulas.is_empty() {
                map.insert("limit_formulas".into(), json!(b.limit_formulas));
            }
            if let Some(c) = &b.component {
                map.insert("component".into(), json!(c.id));
            }
            if let Some(profile) = b.profile.and_then(|id| p.profiles.iter().find(|x| x.id == id)) {
                map.insert("profile".into(), json!(profile.name));
            }
            if let Some(g) = b.group.and_then(|id| p.groups.iter().find(|x| x.id == id)) {
                map.insert("group".into(), json!(g.name));
            }
            if let Some(pos) = p.layout.get(&b.id) {
                map.insert("pos".into(), json!([pos.x, pos.y]));
            }
            v
        })
        .collect();
    let wires: Vec<Value> = p
        .wires
        .iter()
        .map(|w| {
            json!({
                "id": w.id,
                "wire": format!("{} -> {}", names::port_text(p, &w.from), names::port_text(p, &w.to)),
            })
        })
        .collect();
    json!({
        "name": p.name,
        "path": doc.path,
        "unsaved_changes": doc.dirty,
        "can_undo": doc.can_undo,
        "can_redo": doc.can_redo,
        "blocks": blocks,
        "wires": wires,
        "variables": p.variables,
        "variable_values": doc.variable_values,
        "groups": groups_json(p),
        "scenarios": scenarios_json(p),
        "widgets": widgets_json(p),
        "active_scenario": doc.active_scenario.and_then(|id| p.scenarios.iter().find(|s| s.id == id)).map(|s| &s.name),
        "profiles": p.profiles.iter().map(|x| &x.name).collect::<Vec<_>>(),
        "runs": doc.runs.len(),
        "has_result": doc.result.is_some(),
        "result_stale": doc.result_stale,
        "findings": doc.findings.len(),
        "formula_errors": doc.formula_errors.len(),
    })
}

/// Groups with their members; groups of one family are clones of each other.
fn groups_json(p: &Project) -> Vec<Value> {
    p.groups
        .iter()
        .map(|g| {
            json!({
                "id": g.id,
                "name": g.name,
                "family": g.family,
                "clones_in_family": p.groups.iter().filter(|o| o.family == g.family).count(),
                "blocks": p.blocks.iter().filter(|b| b.group == Some(g.id)).map(|b| &b.name).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Scenarios with their ids and choices, blocks by name.
fn scenarios_json(p: &Project) -> Vec<Value> {
    let name = |id: &Uuid| {
        p.block(*id)
            .map_or_else(|_| id.to_string(), |b| b.name.clone())
    };
    p.scenarios
        .iter()
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "picks": s.picks.iter().map(|x| json!({ "block": name(&x.block), "key": x.key, "pick": x.pick })).collect::<Vec<_>>(),
                "switches": s.switches.iter().map(|x| json!({ "block": name(&x.block), "on": x.on })).collect::<Vec<_>>(),
            })
        })
        .collect()
}

/// Charts, tables and text fields of the canvas, blocks by name.
fn widgets_json(p: &Project) -> Vec<Value> {
    let name = |id: &Uuid| {
        p.block(*id)
            .map_or_else(|_| id.to_string(), |b| b.name.clone())
    };
    let at = |id: &Uuid| p.layout.get(id).map(|q| [q.x, q.y]);
    let mut out = Vec::new();
    for c in &p.charts {
        out.push(json!({
            "kind": "chart", "id": c.id, "title": c.title, "source": c.source, "unit": c.unit,
            "series": c.series.iter().map(|s| json!({ "block": s.block.as_ref().map_or("system".to_owned(), name), "quantity": s.quantity })).collect::<Vec<_>>(),
            "size": [c.width, c.height], "pos": at(&c.id),
        }));
    }
    for t in &p.tables {
        out.push(json!({
            "kind": "table", "id": t.id, "title": t.title,
            "blocks": t.blocks.iter().map(name).collect::<Vec<_>>(),
            "system_row": t.system, "columns": t.columns,
            "size": [t.width, t.height], "pos": at(&t.id),
        }));
    }
    for t in &p.texts {
        out.push(json!({
            "kind": "text", "id": t.id, "text": t.text.chars().take(120).collect::<String>(),
            "size": [t.width, t.height], "pos": at(&t.id),
        }));
    }
    for g in &p.pages {
        out.push(json!({
            "kind": "page", "id": g.id, "title": g.title,
            "size": [g.width, g.height], "pos": at(&g.id),
        }));
    }
    out
}

fn result_json(doc: &DocState) -> Value {
    let Some(result) = &doc.result else {
        return json!({ "calculated": false, "hint": "call calculate" });
    };
    let mut v = json!({
        "calculated": true,
        "stale": doc.result_stale,
        "engine": result.engine,
        "summary": result.summary,
        "blocks": result.blocks,
        "findings": doc.findings,
        "diagnostics": result.diagnostics,
    });
    annotate(&mut v, &name_map(&doc.project));
    v
}

fn new_run(doc: &DocState, id: Uuid) -> Out {
    let run = doc.runs.iter().find(|r| r.id == id);
    Ok(match run {
        Some(r) => {
            json!({ "ok": true, "id": r.id, "cases": r.total, "hint": "poll get_run with this id" })
        }
        None => json!({ "ok": true, "hint": "see list_runs" }),
    })
}

/// A list thinned to at most `n` values, keeping the first and the last.
fn thin<T: Copy>(values: &[T], n: usize) -> Vec<T> {
    if values.len() <= n || n < 2 {
        return values.to_vec();
    }
    (0..n)
        .map(|i| values[i * (values.len() - 1) / (n - 1)])
        .collect()
}

fn run_transient(shared: &Shared, a: &Args) -> Out {
    let config = TranConfig {
        t_stop: a.f64("t_stop")?,
        t_step: a.f64("t_step")?,
        startup_ramp: a.opt_f64("startup_ramp")?,
        use_profiles: a.bool("use_profiles", false),
    };
    if config.points().is_none() {
        return Err(ToolError::new(
            "t_stop and t_step must be positive, t_step <= t_stop, and not too many points",
        ));
    }
    let out = shared.core.run_transient(config)?;
    let doc = shared.core.snapshot()?;
    let timeline = &out.timeline;
    let mut v = json!({
        "elapsed_ms": out.elapsed_ms,
        "diagnostics": out.diagnostics,
        "metrics": out.metrics,
        "energy": timeline.energy,
        "peaks": timeline.peaks,
        "points": timeline.times.len(),
    });
    if a.bool("series", false) {
        let series: Vec<Value> = timeline
            .series
            .iter()
            .map(|s| json!({ "block": s.block, "quantity": s.quantity, "values": thin(&s.values, 60) }))
            .collect();
        v["times"] = json!(thin(&timeline.times, 60));
        v["series"] = json!(series);
    }
    annotate(&mut v, &name_map(&doc.project));
    Ok(v)
}

fn start_sweep(shared: &Shared, a: &Args) -> Out {
    let doc = shared.core.snapshot()?;
    let axes = a
        .get("axes")
        .and_then(Value::as_array)
        .filter(|x| !x.is_empty())
        .ok_or_else(|| ToolError::new("`axes` must be a list with at least one axis"))?;
    let mut sweep = Sweep::default();
    for axis in axes {
        let axis = Args(axis);
        let block = match axis.opt_str("block")? {
            None | Some("") => Uuid::nil(),
            Some(b) => names::block(&doc.project, b)?.id,
        };
        sweep.axes.push(SweepAxis {
            block,
            key: axis.str("key")?.to_owned(),
            start: axis.f64("start")?,
            stop: axis.f64("stop")?,
            step: axis.f64("step")?,
        });
    }
    // The count is the engine's rule; the agent gets a smaller cap than the window does.
    let cases = sweep
        .case_count()
        .map_err(|e| ToolError::new(e.to_string()))?;
    if cases > MAX_SWEEP_CASES {
        return Err(ToolError::new(format!(
            "the sweep would have more than {MAX_SWEEP_CASES} cases; use fewer points"
        )));
    }
    let (id, _) = shared.core.start_sweep(sweep)?;
    new_run(&shared.core.snapshot()?, id)
}

fn get_run(shared: &Shared, a: &Args) -> Out {
    let id = parse_id(a.str("id")?)?;
    let run = shared.core.run(id)?;
    let doc = shared.core.snapshot()?;
    let names = name_map(&doc.project);
    let block = match a.opt_str("block")? {
        Some(b) => Some(names::block(&doc.project, b)?.id),
        None => None,
    };
    let mut v = if run.times.is_empty() {
        let axes: Vec<Value> = run
            .sweep
            .axes
            .iter()
            .map(|x| {
                let name = names.get(&x.block.to_string()).cloned().unwrap_or_default();
                json!({ "block": name, "key": x.key, "start": x.start, "stop": x.stop, "step": x.step })
            })
            .collect();
        let cases: Vec<Value> = run
            .cases
            .iter()
            .take(MAX_CASES_SHOWN)
            .map(|c| {
                let mut case = json!({
                    "values": c.values,
                    "state": c.state,
                    "error": c.error,
                    "summary": c.result.as_ref().map(|r| &r.summary),
                });
                if let (Some(id), Some(r)) = (block, &c.result) {
                    case["block_result"] = json!(r.blocks.get(&id));
                }
                case
            })
            .collect();
        json!({ "id": run.id, "engine": run.engine, "axes": axes, "cases": cases,
                "shown": cases_len(&run.cases), "total": run.cases.len() })
    } else {
        let t = shared.core.timeline(id)?;
        let mut v = json!({ "id": run.id, "timeline": true, "instants": run.times.len(),
                            "missing": t.missing, "energy": t.energy, "peaks": t.peaks });
        if a.bool("series", false) {
            v["times"] = json!(thin(&t.times, 60));
            v["series"] = json!(t
                .series
                .iter()
                .map(|s| json!({ "block": s.block, "quantity": s.quantity, "values": thin(&s.values, 60) }))
                .collect::<Vec<_>>());
        }
        v
    };
    v["progress"] = json!(doc.runs.iter().find(|r| r.id == id));
    annotate(&mut v, &names);
    Ok(v)
}

fn cases_len<T>(cases: &[T]) -> usize {
    cases.len().min(MAX_CASES_SHOWN)
}

fn add_block(shared: &Shared, a: &Args) -> Out {
    let core = &shared.core;
    let connect_from = match a.opt_str("connect_from")? {
        Some(f) => Some(core.with_project(|p| names::block(p, f).map(|b| b.id))??),
        None => None,
    };
    let source = match (a.opt_str("component")?, a.opt_str("kind")?) {
        (Some(component), _) => {
            if !core.library()?.iter().any(|e| e.component.id == component) {
                return Err(ToolError::new(format!(
                    "no component \"{component}\"; see list_library"
                )));
            }
            BlockSource::Component {
                id: component.to_owned(),
                version: None,
            }
        }
        (None, Some(kind)) => BlockSource::Kind(
            serde_json::from_value(Value::String(kind.to_owned()))
                .map_err(|_| ToolError::new(format!("\"{kind}\" is not a kind of block")))?,
        ),
        (None, None) => return Err(ToolError::new("give a `component` or a `kind`")),
    };
    let added = core.insert_block(InsertBlock {
        source,
        name: a.opt_str("name")?.map(str::to_owned),
        x: a.opt_f64("x")?,
        y: a.opt_f64("y")?,
        connect_from,
    })?;
    let mut out = core.with_project(|p| {
        let b = p.block(added.id).map_err(internal)?;
        Ok::<_, ToolError>(json!({ "ok": true, "name": b.name, "id": b.id,
               "ports": b.ports.iter().map(|q| format!("{} ({:?})", q.name, q.direction)).collect::<Vec<_>>(),
               "params": b.params }))
    })??;
    if connect_from.is_some() {
        out["connected"] = json!(added.wired);
    }
    Ok(out)
}

/// A path the agent gave, checked to be inside the project folder.
fn inside(shared: &Shared, text: &str, must_exist: bool) -> Result<PathBuf, ToolError> {
    let dir = shared.project_dir.as_deref().ok_or_else(|| {
        ToolError::new(
            "files are not allowed: the user has not set the project folder in the settings",
        )
    })?;
    let path = Path::new(text);
    let path = if path.is_absolute() {
        path.to_path_buf()
    } else {
        dir.join(path)
    };
    let checked = if must_exist {
        std::fs::canonicalize(&path)
            .map_err(|_| ToolError::new(format!("no file {}", path.display())))?
    } else {
        // The file may not exist yet: its folder must, and must be inside.
        let name = path
            .file_name()
            .ok_or_else(|| ToolError::new("the path has no file name"))?;
        let parent = path.parent().unwrap_or(dir);
        std::fs::canonicalize(parent)
            .map_err(|_| ToolError::new(format!("no folder {}", parent.display())))?
            .join(name)
    };
    if !checked.starts_with(dir) {
        return Err(ToolError::new(format!(
            "the path is outside the project folder {}",
            dir.display()
        )));
    }
    if checked.extension().and_then(|e| e.to_str()) != Some("voltaris") {
        return Err(ToolError::new("a project file ends in .voltaris"));
    }
    Ok(checked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_block_names_every_block_kind() {
        let add = TOOLS.iter().find(|t| t.name == "add_block").unwrap();
        let kinds = add.args.iter().find(|a| a.0 == "kind").unwrap().2;
        for kind in voltaris_model::BlockKind::ALL {
            assert!(
                kinds.contains(&format!("{kind:?}")),
                "{kind:?} is missing: {kinds}"
            );
        }
    }

    #[test]
    fn thinning_keeps_the_ends() {
        let v: Vec<i32> = (0..1000).collect();
        let t = thin(&v, 60);
        assert_eq!(t.len(), 60);
        assert_eq!((t[0], t[59]), (0, 999));
        assert_eq!(thin(&v[..10], 60).len(), 10);
    }

    #[test]
    fn modes_filter_the_list() {
        let names = |m| -> Vec<String> {
            list(m)
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_owned())
                .collect()
        };
        let read = names(ReadOnly);
        assert!(read.contains(&"get_state".to_owned()));
        assert!(!read.contains(&"calculate".to_owned()));
        let calc = names(ReadCalculate);
        assert!(calc.contains(&"calculate".to_owned()));
        assert!(!calc.contains(&"set_param".to_owned()));
        assert!(names(Edit).contains(&"set_param".to_owned()));
    }

    #[test]
    fn required_arguments_are_listed() {
        let tools = list(Edit);
        let set_param = tools.iter().find(|t| t["name"] == "set_param").unwrap();
        assert_eq!(
            set_param["inputSchema"]["required"],
            json!(["block", "key", "value"])
        );
    }
}
