//! Workspace-sandboxed stdio JSON-RPC 2.0 MCP server exposing the 8 Rostra tools (Spec §8.3).

pub mod protocol;
pub mod tools;
mod tools_media;
mod workspace;

use std::io::{BufRead, Write};
use std::path::Path;

use serde_json::{Map, Value, json};

use crate::error::{CliError, CliExit};
use crate::sandbox::WorkspaceSandbox;

use self::protocol::{
    JSONRPC_INVALID_PARAMS, JSONRPC_INVALID_REQUEST, JSONRPC_METHOD_NOT_FOUND, JSONRPC_PARSE_ERROR,
    negotiate_protocol, rpc_error, rpc_ok, tool_definitions, tool_result, write_json_line,
};

/// Run the stdio MCP server bound strictly to `workspace_root`.
///
/// Writes strictly JSON-RPC 2.0 frames to stdout; zero non-JSON diagnostics are emitted there.
pub fn run_stdio_mcp(workspace_root: &Path) -> Result<CliExit, CliError> {
    let sandbox = WorkspaceSandbox::new(workspace_root)?;
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    serve_mcp(&sandbox, stdin.lock(), stdout.lock())?;
    Ok(CliExit::Pass)
}

/// Serve newline-delimited JSON-RPC 2.0 MCP messages over arbitrary buffered streams.
pub fn serve_mcp<R: BufRead, W: Write>(
    sandbox: &WorkspaceSandbox,
    mut reader: R,
    mut writer: W,
) -> Result<(), CliError> {
    let mut line = String::new();
    loop {
        line.clear();
        let bytes = reader
            .read_line(&mut line)
            .map_err(|e| CliError::io("<stdin>", e))?;
        if bytes == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(response) = handle_line(sandbox, trimmed) {
            write_json_line(&mut writer, &response)?;
        }
    }
    Ok(())
}

fn handle_line(sandbox: &WorkspaceSandbox, raw: &str) -> Option<Value> {
    let parsed: Value = match serde_json::from_str(raw) {
        Ok(val) => val,
        Err(err) => {
            return Some(rpc_error(
                Value::Null,
                JSONRPC_PARSE_ERROR,
                format!("parse error: {err}"),
            ));
        }
    };

    let Some(obj) = parsed.as_object() else {
        return Some(rpc_error(
            Value::Null,
            JSONRPC_INVALID_REQUEST,
            "invalid request: expected JSON object",
        ));
    };

    let id = obj.get("id").cloned();
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return Some(rpc_error(
            id.unwrap_or(Value::Null),
            JSONRPC_INVALID_REQUEST,
            "invalid request: jsonrpc must be \"2.0\"",
        ));
    }

    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return Some(rpc_error(
            id.unwrap_or(Value::Null),
            JSONRPC_INVALID_REQUEST,
            "invalid request: method must be a string",
        ));
    };

    // Per JSON-RPC 2.0, notifications (including `notifications/initialized`) omit `id` and
    // must never receive a response frame.
    let req_id = id?;
    let params = obj.get("params");

    match method {
        "initialize" => Some(handle_initialize(req_id, params)),
        "ping" => Some(rpc_ok(req_id, json!({}))),
        "tools/list" => Some(rpc_ok(req_id, json!({ "tools": tool_definitions() }))),
        "tools/call" => Some(handle_tools_call(sandbox, req_id, params)),
        _ => Some(rpc_error(
            req_id,
            JSONRPC_METHOD_NOT_FOUND,
            format!("method not found: {method}"),
        )),
    }
}

fn handle_initialize(id: Value, params: Option<&Value>) -> Value {
    let requested = params
        .and_then(Value::as_object)
        .and_then(|map| map.get("protocolVersion"))
        .and_then(Value::as_str);
    let protocol_version = negotiate_protocol(requested);

    rpc_ok(
        id,
        json!({
            "protocolVersion": protocol_version,
            "capabilities": {
                "tools": {}
            },
            "serverInfo": {
                "name": "rostra",
                "version": env!("CARGO_PKG_VERSION"),
            }
        }),
    )
}

fn handle_tools_call(sandbox: &WorkspaceSandbox, id: Value, params: Option<&Value>) -> Value {
    let Some(param_obj) = params.and_then(Value::as_object) else {
        return rpc_error(
            id,
            JSONRPC_INVALID_PARAMS,
            "invalid params: expected object",
        );
    };
    let Some(name) = param_obj.get("name").and_then(Value::as_str) else {
        return rpc_error(
            id,
            JSONRPC_INVALID_PARAMS,
            "invalid params: name must be a string",
        );
    };
    let empty_args = Map::new();
    let args = match param_obj.get("arguments") {
        None | Some(Value::Null) => &empty_args,
        Some(Value::Object(map)) => map,
        Some(_) => {
            return rpc_error(
                id,
                JSONRPC_INVALID_PARAMS,
                "invalid params: arguments must be an object",
            );
        }
    };

    match tools::dispatch_tool(sandbox, name, args) {
        Ok(value) => match serde_json::to_string_pretty(&value) {
            Ok(text) => rpc_ok(id, tool_result(text, false)),
            Err(err) => {
                let msg = json!({ "error": format!("serialization error: {err}") }).to_string();
                rpc_ok(id, tool_result(msg, true))
            }
        },
        Err(err) => {
            let payload = match err.code {
                Some(code) => json!({ "code": code, "error": err.message }),
                None => json!({ "error": err.message }),
            };
            rpc_ok(id, tool_result(payload.to_string(), true))
        }
    }
}
