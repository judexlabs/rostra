//! JSON-RPC 2.0 protocol helpers and canonical 8-tool MCP schema definitions.

use std::io::Write;

use serde_json::{Value, json};

use crate::error::CliError;

pub const PROTOCOL_2024_11_05: &str = "2024-11-05";
pub const PROTOCOL_2025_03_26: &str = "2025-03-26";
pub const PROTOCOL_2025_11_25: &str = "2025-11-25";

pub const JSONRPC_PARSE_ERROR: i64 = -32700;
pub const JSONRPC_INVALID_REQUEST: i64 = -32600;
pub const JSONRPC_METHOD_NOT_FOUND: i64 = -32601;
pub const JSONRPC_INVALID_PARAMS: i64 = -32602;

/// Select a mutually supported MCP protocol version (defaulting to `2025-11-25`).
pub fn negotiate_protocol(requested: Option<&str>) -> &'static str {
    match requested {
        Some(PROTOCOL_2024_11_05) => PROTOCOL_2024_11_05,
        Some(PROTOCOL_2025_03_26) => PROTOCOL_2025_03_26,
        _ => PROTOCOL_2025_11_25,
    }
}

/// Write a single newline-delimited JSON-RPC frame and flush immediately.
pub fn write_json_line<W: Write>(writer: &mut W, value: &Value) -> Result<(), CliError> {
    let encoded = serde_json::to_string(value)?;
    writer
        .write_all(encoded.as_bytes())
        .and_then(|()| writer.write_all(b"\n"))
        .and_then(|()| writer.flush())
        .map_err(|e| CliError::io("<stdout>", e))
}

/// Construct a JSON-RPC 2.0 success response.
pub fn rpc_ok(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

/// Construct a JSON-RPC 2.0 error response.
pub fn rpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        },
    })
}

/// Wrap text payload into an MCP `tools/call` result envelope.
pub fn tool_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [{ "type": "text", "text": text }],
        "isError": is_error,
    })
}

/// Canonical definitions for the exact 8 tools exposed by `rostra mcp` (Spec §8.3).
pub fn tool_definitions() -> Value {
    let readonly = json!({
        "readOnlyHint": true,
        "destructiveHint": false,
        "idempotentHint": true,
    });
    let mutating = json!({
        "readOnlyHint": false,
        "destructiveHint": false,
        "idempotentHint": true,
    });
    let path_prop = json!({
        "type": "string",
        "description": "Path to rostra.scene.json inside the bound workspace root (mutually exclusive with scene).",
    });
    let scene_prop = json!({
        "description": "Inline Scene IR JSON object or JSON string (mutually exclusive with path).",
    });
    let profile_prop = json!({
        "type": "string",
        "enum": ["short-vertical", "cinematic-16x9", "product-showcase", "control-pack"],
        "description": "Optional profile override.",
    });
    let config_prop = json!({
        "type": "string",
        "description": "Optional path to rostra.toml inside the bound workspace root.",
    });
    let mode_prop = json!({
        "type": "string",
        "enum": ["agent", "human"],
        "default": "agent",
        "description": "Governance mode (defaults to \"agent\").",
    });
    let bool_default_false = |desc: &str| {
        json!({
            "type": "boolean",
            "default": false,
            "description": desc,
        })
    };

    json!([
        {
            "name": "rostra_check",
            "description": "Run the 18 deterministic geometry, spatial, framing, and continuity gates on a scene file or inline Scene IR JSON.",
            "annotations": readonly,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "profile": profile_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "staticOnly": bool_default_false("Skip rendered-layer visibility and contrast sampling."),
                    "sampleStep": { "type": "integer", "minimum": 1, "default": 1, "description": "Sample every Nth frame for rendered metrics." },
                    "strictGpu": bool_default_false("Fail with RST-ENV-002 when no hardware GPU adapter is available."),
                    "strictEnv": bool_default_false("Fail with RST-ENV-001/RST-ENV-003 when strict environment checks fail.")
                }
            }
        },
        {
            "name": "rostra_fix",
            "description": "Apply conservative deterministic fixes for the 4 autofixable rules. Defaults strictly to write=false (preview only).",
            "annotations": mutating,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "profile": profile_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "write": bool_default_false("Overwrite the scene file on disk only when explicitly true."),
                    "staticOnly": bool_default_false("Skip rendered-layer sampling during re-check."),
                    "strictGpu": bool_default_false("Fail with RST-ENV-002 when no hardware GPU adapter is available."),
                    "strictEnv": bool_default_false("Fail with RST-ENV-001/RST-ENV-003 when strict environment checks fail.")
                }
            }
        },
        {
            "name": "rostra_inspect",
            "description": "Render keyframe camera or 4view snapshots and return entity world bounds, visibility ratios, occluders, camera, and pose records.",
            "annotations": readonly,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "frames": {
                        "type": "array",
                        "items": { "type": "integer", "minimum": 0 },
                        "default": [0],
                        "description": "Integer frame indices to inspect."
                    },
                    "views": {
                        "type": "string",
                        "enum": ["4view", "camera"],
                        "default": "4view",
                        "description": "Snapshot view mode (\"4view\" or \"camera\")."
                    },
                    "outDir": { "type": "string", "description": "Output directory inside workspace (default .rostra/inspect)." },
                    "strictGpu": bool_default_false("Fail with RST-ENV-002 when no hardware GPU adapter is available.")
                }
            }
        },
        {
            "name": "rostra_render_preview",
            "description": "Render a single low-resolution preview frame and return PNG paths for beauty, depth, mask, and pose channels.",
            "annotations": readonly,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "frame": { "type": "integer", "minimum": 0, "default": 0, "description": "Zero-based global frame index." },
                    "width": { "type": "integer", "minimum": 1, "maximum": 4096, "description": "Optional preview width in pixels." },
                    "height": { "type": "integer", "minimum": 1, "maximum": 4096, "description": "Optional preview height in pixels." },
                    "outDir": { "type": "string", "description": "Output directory inside workspace (default .rostra/preview)." },
                    "strictGpu": bool_default_false("Fail with RST-ENV-002 when no hardware GPU adapter is available."),
                    "strictEnv": bool_default_false("Fail with RST-ENV-003 when strict font checks fail.")
                }
            }
        },
        {
            "name": "rostra_render_video",
            "description": "Render beauty video or PNG sequence and optional 5-channel Control Pack with BLAKE3 incremental frame caching.",
            "annotations": mutating,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["outPath"],
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "outPath": { "type": "string", "description": "Output video file or frame directory inside workspace." },
                    "controlPackDir": { "type": "string", "description": "Optional Control Pack output directory inside workspace." },
                    "cacheDir": { "type": "string", "description": "Optional BLAKE3 cache directory inside workspace." },
                    "onlyFrames": { "type": "string", "description": "Optional frame slice (\"a..b\", \"a..=b\", or \"a\")." },
                    "noCache": bool_default_false("Bypass the BLAKE3 incremental frame cache."),
                    "strictEnv": bool_default_false("Fail with RST-ENV-001/RST-ENV-003 when ffmpeg or strict fonts fail."),
                    "strictGpu": bool_default_false("Fail with RST-ENV-002 when no hardware GPU adapter is available.")
                }
            }
        },
        {
            "name": "rostra_export_model",
            "description": "Validate watertight manifoldness and export a 3D asset as .glb, .stl, or .obj inside the workspace.",
            "annotations": mutating,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["assetId", "outPath"],
                "properties": {
                    "path": path_prop,
                    "scene": scene_prop,
                    "configPath": config_prop,
                    "mode": mode_prop,
                    "assetId": { "type": "string", "description": "Declared 3D asset ID to export." },
                    "outPath": { "type": "string", "description": "Destination .glb, .stl, or .obj path inside workspace." }
                }
            }
        },
        {
            "name": "rostra_explain_rule",
            "description": "Return canonical Why, Implement & Fix, and Do NOT metadata for one deterministic Rostra rule ID.",
            "annotations": readonly,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "required": ["ruleId"],
                "properties": {
                    "ruleId": { "type": "string", "description": "Canonical rule ID (e.g. rostra/continuity/actor-identity-lock)." }
                }
            }
        },
        {
            "name": "rostra_list_rules",
            "description": "List deterministic Rostra rules filtered optionally by profile, category, or layer.",
            "annotations": readonly,
            "inputSchema": {
                "type": "object",
                "additionalProperties": false,
                "properties": {
                    "profile": profile_prop,
                    "category": {
                        "type": "string",
                        "enum": ["geom", "spatial", "frame", "continuity"],
                        "description": "Optional rule category filter."
                    },
                    "layer": {
                        "type": "string",
                        "enum": ["static", "sim", "camera", "rendered", "timeline"],
                        "description": "Optional evaluation layer filter."
                    }
                }
            }
        }
    ])
}
