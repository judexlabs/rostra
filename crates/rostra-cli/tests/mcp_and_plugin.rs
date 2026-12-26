//! Integration tests for the sandboxed 8-tool stdio MCP server and multi-harness plugin bundle.

use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

const EXPECTED_TOOLS: [&str; 8] = [
    "rostra_check",
    "rostra_fix",
    "rostra_inspect",
    "rostra_render_preview",
    "rostra_render_video",
    "rostra_export_model",
    "rostra_explain_rule",
    "rostra_list_rules",
];

fn temp_dir(label: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-mcp-{label}-{}-{seq}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("mkdir {}: {e}", dir.display()));
    dir
}

fn cleanup(dir: &Path) {
    if let Err(err) = fs::remove_dir_all(dir) {
        eprintln!("cleanup warning for {}: {err}", dir.display());
    }
}

struct McpClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
}

impl McpClient {
    fn spawn(workspace: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rostra"))
            .args(["mcp", "--workspace"])
            .arg(workspace)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("spawn rostra mcp: {e}"));
        let stdin = child
            .stdin
            .take()
            .unwrap_or_else(|| panic!("missing stdin pipe"));
        let stdout = BufReader::new(
            child
                .stdout
                .take()
                .unwrap_or_else(|| panic!("missing stdout pipe")),
        );
        Self {
            child,
            stdin,
            stdout,
            next_id: 1,
        }
    }

    fn send_notification(&mut self, method: &str, params: Option<Value>) {
        let mut msg = json!({ "jsonrpc": "2.0", "method": method });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let encoded = serde_json::to_string(&msg).unwrap_or_else(|e| panic!("serialize: {e}"));
        writeln!(self.stdin, "{encoded}")
            .and_then(|()| self.stdin.flush())
            .unwrap_or_else(|e| panic!("write notification: {e}"));
    }

    fn request(&mut self, method: &str, params: Option<Value>) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        let mut msg = json!({ "jsonrpc": "2.0", "id": id, "method": method });
        if let Some(p) = params {
            msg["params"] = p;
        }
        let encoded = serde_json::to_string(&msg).unwrap_or_else(|e| panic!("serialize: {e}"));
        writeln!(self.stdin, "{encoded}")
            .and_then(|()| self.stdin.flush())
            .unwrap_or_else(|e| panic!("write request: {e}"));

        let mut line = String::new();
        let bytes = self
            .stdout
            .read_line(&mut line)
            .unwrap_or_else(|e| panic!("read response for {method}: {e}"));
        assert!(bytes > 0, "unexpected EOF waiting for {method}");
        let resp: Value = serde_json::from_str(line.trim())
            .unwrap_or_else(|e| panic!("non-JSON stdout line for {method}: '{line}': {e}"));
        assert_eq!(resp["jsonrpc"], "2.0");
        assert_eq!(resp["id"], id);
        resp
    }

    fn call_tool(&mut self, name: &str, arguments: Value) -> (Value, bool) {
        let resp = self.request(
            "tools/call",
            Some(json!({ "name": name, "arguments": arguments })),
        );
        let result = &resp["result"];
        let is_error = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("missing text content for {name}: {resp}"));
        let payload: Value = serde_json::from_str(text)
            .unwrap_or_else(|e| panic!("tool {name} returned non-JSON text '{text}': {e}"));
        (payload, is_error)
    }

    fn close(mut self) {
        drop(self.stdin);
        let status = self
            .child
            .wait()
            .unwrap_or_else(|e| panic!("wait mcp: {e}"));
        assert_eq!(status.code(), Some(0), "rostra mcp exited with {status:?}");
    }
}

fn minimal_scene(prop_y: f64) -> Value {
    json!({
        "schemaVersion": "1.0",
        "project": { "name": "mcp-test", "profile": "cinematic-16x9", "seed": 7, "fps": 24, "resolution": [128, 72] },
        "look": { "preset": "toon-clean", "toneMapping": "agx", "lighting": "studio-three-point", "backgroundColor": "#181c24" },
        "assets": [
            { "id": "floor_box", "type": "parametric_3d", "primitive": "box", "size": [8.0, 0.2, 8.0] },
            { "id": "crate_box", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }
        ],
        "cast": [],
        "constraints": [{ "type": "on_ground", "entityId": "crate", "mode": "rest" }],
        "shots": [{
            "id": "shot_01", "durationFrames": 2, "scale": "ms", "primarySubject": "crate",
            "camera": { "mode": "static", "position": [0.0, 0.8, 2.4], "target": [0.0, 0.2, 0.0], "fovDeg": 42.0, "depthRange": [0.1, 12.0] },
            "stage": [
                { "entityId": "floor", "assetId": "floor_box", "role": "floor", "position": [0.0, -0.1, 0.0] },
                { "entityId": "crate", "assetId": "crate_box", "role": "prop", "position": [0.0, prop_y, 0.0] }
            ]
        }],
        "outputs": {
            "beauty": { "format": "png", "path": "out/frames" },
            "controlPack": { "enabled": false, "dir": "out/cp", "channels": ["depth", "normal", "mask", "pose", "camera"] }
        }
    })
}

#[test]
fn mcp_handshake_lists_8_tools_and_handles_core_queries() {
    let ws = temp_dir("core");
    let mut client = McpClient::spawn(&ws);

    let init = client.request(
        "initialize",
        Some(json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": "test-client", "version": "0.1.0" }
        })),
    );
    assert_eq!(init["result"]["serverInfo"]["name"], "rostra");
    assert_eq!(
        init["result"]["serverInfo"]["version"],
        env!("CARGO_PKG_VERSION")
    );
    assert!(init["result"]["capabilities"]["tools"].is_object());

    // Notification must emit zero response; next ping response matches ping's id cleanly.
    client.send_notification("notifications/initialized", None);
    let ping = client.request("ping", Some(json!({})));
    assert!(ping["result"].is_object());

    let listed = client.request("tools/list", None);
    let tools = listed["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("tools array missing: {listed}"));
    let names: BTreeSet<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    let expected: BTreeSet<&str> = EXPECTED_TOOLS.into_iter().collect();
    assert_eq!(names, expected, "expected exact 8 MCP tools");

    let (check, check_err) = client.call_tool(
        "rostra_check",
        json!({ "scene": minimal_scene(0.2), "staticOnly": true }),
    );
    assert!(!check_err, "rostra_check failed: {check}");
    assert_eq!(check["errorCount"], 0, "unexpected errors: {check}");

    let (rules, rules_err) = client.call_tool(
        "rostra_list_rules",
        json!({ "category": "continuity", "profile": "product-showcase" }),
    );
    assert!(!rules_err, "rostra_list_rules failed: {rules}");
    let rule_arr = rules["rules"]
        .as_array()
        .unwrap_or_else(|| panic!("rules array"));
    assert_eq!(rule_arr.len(), 5, "expected 5 continuity rules: {rules}");
    let axis = rule_arr
        .iter()
        .find(|r| r["id"] == "rostra/continuity/axis-180-rule")
        .unwrap_or_else(|| panic!("missing axis-180-rule"));
    assert_eq!(axis["severity"], "off");

    let (explained, exp_err) = client.call_tool(
        "rostra_explain_rule",
        json!({ "ruleId": "rostra/continuity/actor-identity-lock" }),
    );
    assert!(!exp_err, "rostra_explain_rule failed: {explained}");
    assert!(explained["why"].as_str().is_some_and(|s| !s.is_empty()));
    assert!(
        explained["implementAndFix"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    assert!(explained["doNot"].as_str().is_some_and(|s| !s.is_empty()));

    let (_, unk_err) =
        client.call_tool("rostra_explain_rule", json!({ "ruleId": "rostra/no/such" }));
    assert!(unk_err, "unknown rule must return tool error");

    client.close();
    cleanup(&ws);
}

#[test]
fn mcp_fix_defaults_to_dry_run_and_render_export_tools_succeed() {
    let ws = temp_dir("tools");
    let scene_path = ws.join("rostra.scene.json");
    let original = serde_json::to_string_pretty(&minimal_scene(0.45))
        .unwrap_or_else(|e| panic!("encode scene: {e}"));
    fs::write(&scene_path, &original).unwrap_or_else(|e| panic!("write scene: {e}"));

    let mut client = McpClient::spawn(&ws);
    let _ = client.request(
        "initialize",
        Some(json!({ "protocolVersion": "2025-11-25" })),
    );

    // Default `write: false` must NOT touch the file on disk.
    let (dry, dry_err) = client.call_tool(
        "rostra_fix",
        json!({ "path": "rostra.scene.json", "staticOnly": true }),
    );
    assert!(!dry_err, "rostra_fix dry-run failed: {dry}");
    assert_eq!(dry["written"], false);
    assert_eq!(dry["dryRun"], true);
    assert!(
        dry["appliedFixes"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
    );
    assert_eq!(dry["afterReport"]["errorCount"], 0);
    assert!(dry["fixedScene"].is_object());
    assert_eq!(
        fs::read_to_string(&scene_path).unwrap_or_default(),
        original,
        "rostra_fix with default write=false must leave file untouched"
    );

    // Explicit `write: true` persists the deterministic fix.
    let (saved, save_err) = client.call_tool(
        "rostra_fix",
        json!({ "path": "rostra.scene.json", "write": true, "staticOnly": true }),
    );
    assert!(!save_err, "rostra_fix write failed: {saved}");
    assert_eq!(saved["written"], true);
    assert_ne!(
        fs::read_to_string(&scene_path).unwrap_or_default(),
        original
    );

    // Inspect, preview, render video, and export model inside workspace.
    let (insp, insp_err) = client.call_tool(
        "rostra_inspect",
        json!({ "path": "rostra.scene.json", "frames": [0], "views": "camera", "outDir": "out/inspect" }),
    );
    assert!(!insp_err, "rostra_inspect failed: {insp}");
    assert!(ws.join("out/inspect/frame_000000_camera.png").is_file());

    let (prev, prev_err) = client.call_tool(
        "rostra_render_preview",
        json!({ "path": "rostra.scene.json", "frame": 0, "width": 96, "height": 54, "outDir": "out/preview" }),
    );
    assert!(!prev_err, "rostra_render_preview failed: {prev}");
    for ch in ["beauty", "depth", "mask", "pose"] {
        let p = prev["paths"][ch].as_str().unwrap_or_default();
        assert!(
            Path::new(p).is_file(),
            "missing preview channel {ch} at '{p}'"
        );
    }

    let (rend, rend_err) = client.call_tool(
        "rostra_render_video",
        json!({ "path": "rostra.scene.json", "outPath": "out/frames", "onlyFrames": "0..1", "cacheDir": ".rostra/cache" }),
    );
    assert!(!rend_err, "rostra_render_video failed: {rend}");

    let (exp, exp_err) = client.call_tool(
        "rostra_export_model",
        json!({ "path": "rostra.scene.json", "assetId": "crate_box", "outPath": "out/crate.stl" }),
    );
    assert!(!exp_err, "rostra_export_model failed: {exp}");
    assert!(ws.join("out/crate.stl").is_file());

    client.close();
    cleanup(&ws);
}

#[test]
fn mcp_sandbox_rejects_traversal_and_symlinks_with_rst_sec_001() {
    let base = temp_dir("sandbox");
    let ws = base.join("ws");
    let outside = base.join("outside");
    fs::create_dir_all(&ws).unwrap_or_else(|e| panic!("mkdir ws: {e}"));
    fs::create_dir_all(&outside).unwrap_or_else(|e| panic!("mkdir outside: {e}"));
    fs::write(outside.join("secret.json"), "{}").unwrap_or_else(|e| panic!("write secret: {e}"));

    let scene_path = ws.join("rostra.scene.json");
    let scene_txt = serde_json::to_string_pretty(&minimal_scene(0.2))
        .unwrap_or_else(|e| panic!("encode scene: {e}"));
    fs::write(&scene_path, scene_txt).unwrap_or_else(|e| panic!("write scene: {e}"));

    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(outside.join("secret.json"), ws.join("link_escape.json"))
            .unwrap_or_else(|e| panic!("symlink file: {e}"));
        std::os::unix::fs::symlink(&outside, ws.join("dir_escape"))
            .unwrap_or_else(|e| panic!("symlink dir: {e}"));
    }

    let mut client = McpClient::spawn(&ws);
    let _ = client.request(
        "initialize",
        Some(json!({ "protocolVersion": "2025-11-25" })),
    );

    let assert_sec001 = |cli: &mut McpClient, tool: &str, args: Value, label: &str| {
        let (payload, is_err) = cli.call_tool(tool, args);
        assert!(is_err, "{label}: expected tool error, got {payload}");
        let raw = payload.to_string();
        assert!(
            raw.contains("RST-SEC-001"),
            "{label}: expected RST-SEC-001 in {raw}"
        );
    };

    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "path": "../../etc/passwd" }),
        "check traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "path": "/etc/passwd" }),
        "check absolute",
    );
    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "scene": minimal_scene(0.2), "configPath": "../../etc/passwd" }),
        "config traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_export_model",
        json!({ "path": "rostra.scene.json", "assetId": "crate_box", "outPath": "../../evil.glb" }),
        "export traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_inspect",
        json!({ "path": "rostra.scene.json", "outDir": "../../evil-inspect" }),
        "inspect traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_render_preview",
        json!({ "path": "rostra.scene.json", "outDir": "../../evil-preview" }),
        "preview traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_render_video",
        json!({ "path": "rostra.scene.json", "outPath": "../../evil.mp4" }),
        "render outPath traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_render_video",
        json!({ "path": "rostra.scene.json", "outPath": "ok.mp4", "controlPackDir": "../../evil-cp" }),
        "render cp traversal",
    );
    assert_sec001(
        &mut client,
        "rostra_render_video",
        json!({ "path": "rostra.scene.json", "outPath": "ok.mp4", "cacheDir": "../../evil-cache" }),
        "render cache traversal",
    );

    let mut bad_audio = minimal_scene(0.2);
    bad_audio["project"]["audioTrack"] = json!("../../etc/passwd");
    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "scene": bad_audio, "staticOnly": true }),
        "inline audioTrack traversal",
    );

    let mut bad_svg = minimal_scene(0.2);
    bad_svg["assets"]
        .as_array_mut()
        .unwrap_or_else(|| panic!("assets"))
        .push(json!({
            "id": "evil_svg",
            "type": "vector_2d",
            "svgPath": "../../etc/passwd"
        }));
    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "scene": bad_svg, "staticOnly": true }),
        "inline svgPath traversal",
    );

    let mut bad_font = minimal_scene(0.2);
    bad_font["assets"]
        .as_array_mut()
        .unwrap_or_else(|| panic!("assets"))
        .push(json!({
            "id": "evil_font",
            "type": "typography",
            "text": "hi",
            "fontPath": "../../etc/passwd"
        }));
    assert_sec001(
        &mut client,
        "rostra_check",
        json!({ "scene": bad_font, "staticOnly": true }),
        "inline fontPath traversal",
    );

    for (id, kind, field) in [
        ("evil_gltf", "gltf_vrm", "path"),
        ("evil_puppet", "puppet_2d", "svgPath"),
    ] {
        let mut s = minimal_scene(0.2);
        s["assets"]
            .as_array_mut()
            .unwrap_or_else(|| panic!("assets"))
            .push(json!({ "id": id, "type": kind, field: "../../etc/passwd" }));
        assert_sec001(
            &mut client,
            "rostra_check",
            json!({ "scene": s, "staticOnly": true }),
            &format!("inline {kind}.{field} traversal"),
        );
    }

    #[cfg(unix)]
    {
        assert_sec001(
            &mut client,
            "rostra_check",
            json!({ "path": "link_escape.json" }),
            "check symlink",
        );
        assert_sec001(
            &mut client,
            "rostra_export_model",
            json!({ "path": "rostra.scene.json", "assetId": "crate_box", "outPath": "dir_escape/evil.glb" }),
            "export symlink",
        );
    }

    client.close();
    cleanup(&base);
}
