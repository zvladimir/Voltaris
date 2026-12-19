//! JSON-RPC 2.0 as MCP uses it: `initialize`, `ping`, `tools/list` and `tools/call`.

use serde_json::{json, Value};

use crate::{tools, Shared};

/// Versions of the protocol this server speaks, newest first.
const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;

const INSTRUCTIONS: &str = "Voltaris is a power-tree editor: sources, converters, cables and loads joined by wires; \
the calculation gives voltages, currents, power and losses, and the analysis gives findings (overload, small margin, \
low efficiency). Start with get_state. Blocks are named; use the name (or the id) wherever a block is asked for, and \
\"Block.port\" for a port. Values are in SI units (V, A, W, Ohm, s). After editing, call calculate to see the new \
numbers. Edits can be undone with undo, and the window shows them at once.";

/// Answers one HTTP body: a request, a notification or a batch. `None`: nothing to send back.
pub fn handle(shared: &Shared, body: &str) -> Option<String> {
    let parsed: Value = match serde_json::from_str(body) {
        Ok(v) => v,
        Err(_) => return Some(error(Value::Null, PARSE_ERROR, "invalid JSON").to_string()),
    };
    match parsed {
        Value::Array(items) if !items.is_empty() => {
            let answers: Vec<Value> = items.iter().filter_map(|m| one(shared, m)).collect();
            (!answers.is_empty()).then(|| Value::Array(answers).to_string())
        }
        Value::Array(_) => Some(error(Value::Null, INVALID_REQUEST, "empty batch").to_string()),
        message => one(shared, &message).map(|a| a.to_string()),
    }
}

fn one(shared: &Shared, message: &Value) -> Option<Value> {
    // A request is an object; anything else (a number, a text) is an invalid request, not a
    // notification to swallow.
    if !message.is_object() {
        return Some(error(
            Value::Null,
            INVALID_REQUEST,
            "a request is an object",
        ));
    }
    let id = message.get("id").cloned();
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        // A response to a request we never made, or garbage.
        return id.map(|id| error(id, INVALID_REQUEST, "no method"));
    };
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    // No id: a notification, which gets no answer.
    let id = id?;
    Some(match dispatch(shared, method, &params) {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, text)) => error(id, code, &text),
    })
}

fn dispatch(shared: &Shared, method: &str, params: &Value) -> Result<Value, (i64, String)> {
    match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str);
            let version = VERSIONS
                .iter()
                .find(|v| Some(**v) == asked)
                .unwrap_or(&VERSIONS[0]);
            Ok(json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "voltaris", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools::list(shared.config.mode) })),
        "tools/call" => {
            let name = params
                .get("name")
                .and_then(Value::as_str)
                .ok_or((INVALID_PARAMS, "tools/call needs a name".to_owned()))?;
            let args = match params.get("arguments") {
                None | Some(Value::Null) => json!({}),
                Some(a) if a.is_object() => a.clone(),
                Some(_) => return Err((INVALID_PARAMS, "arguments must be an object".to_owned())),
            };
            Ok(match tools::call(shared, name, &args) {
                Ok(value) => text_result(&value, false),
                // A failed tool is a result for the agent to read, not a protocol error.
                Err(e) => text_result(&json!({ "error": e.message }), true),
            })
        }
        other => Err((METHOD_NOT_FOUND, format!("unknown method {other}"))),
    }
}

fn text_result(value: &Value, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": value.to_string() }],
        "isError": is_error,
    })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}
