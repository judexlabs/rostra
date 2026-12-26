//! Round 2 security regression tests: cache symlink escapes and workspace-relative symlink checks.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-mcp-r2-{label}-{}-{seq}-{nanos}",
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
    fn spawn_with_cwd(cwd: &Path, workspace: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_rostra"))
            .current_dir(cwd)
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
        let mut cli = Self {
            child,
            stdin,
            stdout,
            next_id: 1,
        };
        let _ = cli.request(
            "initialize",
            Some(json!({ "protocolVersion": "2025-11-25" })),
        );
        cli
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
            .unwrap_or_else(|e| panic!("read response: {e}"));
        assert!(bytes > 0, "unexpected EOF waiting for {method}");
        serde_json::from_str(line.trim())
            .unwrap_or_else(|e| panic!("non-JSON response '{line}': {e}"))
    }

    fn assert_sec001(&mut self, tool: &str, args: Value, label: &str) {
        let resp = self.request(
            "tools/call",
            Some(json!({ "name": tool, "arguments": args })),
        );
        let result = &resp["result"];
        let is_err = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("missing text content for {label}: {resp}"));
        assert!(is_err, "{label}: expected tool error, got {text}");
        assert!(
            text.contains("RST-SEC-001"),
            "{label}: expected RST-SEC-001 in {text}"
        );
    }

    fn close(mut self) {
        drop(self.stdin);
        let status = self
            .child
            .wait()
            .unwrap_or_else(|e| panic!("wait mcp: {e}"));
        assert_eq!(status.code(), Some(0));
    }
}

fn minimal_scene() -> Value {
    json!({
        "schemaVersion": "1.0",
        "project": {
            "name": "r2-test",
            "profile": "cinematic-16x9",
            "seed": 1,
            "fps": 24,
            "resolution": [64, 36]
        },
        "look": {
            "preset": "toon-clean",
            "toneMapping": "agx",
            "lighting": "studio-three-point",
            "backgroundColor": "#181c24"
        },
        "assets": [
            { "id": "cube", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }
        ],
        "cast": [],
        "constraints": [],
        "shots": [{
            "id": "s1",
            "durationFrames": 2,
            "scale": "ms",
            "primarySubject": "cube",
            "camera": {
                "mode": "static",
                "position": [0.0, 0.5, 2.0],
                "target": [0.0, 0.0, 0.0],
                "fovDeg": 45.0,
                "depthRange": [0.1, 10.0]
            },
            "stage": [
                { "entityId": "cube", "assetId": "cube", "role": "prop", "position": [0.0, 0.0, 0.0] }
            ]
        }],
        "outputs": {
            "beauty": { "format": "png", "path": "out/frames" },
            "controlPack": {
                "enabled": false,
                "dir": "out/cp",
                "channels": ["depth", "normal", "mask", "pose", "camera"]
            }
        }
    })
}

#[cfg(unix)]
#[test]
fn cache_frames_symlink_escape_is_rejected_with_rst_sec_001() {
    let base = temp_dir("cache-symlink");
    let ws = base.join("ws");
    let outside = base.join("outside");
    let cache_dir = ws.join(".rostra/cache");
    fs::create_dir_all(&cache_dir).unwrap_or_else(|e| panic!("mkdir cache: {e}"));
    fs::create_dir_all(&outside).unwrap_or_else(|e| panic!("mkdir outside: {e}"));
    std::os::unix::fs::symlink(&outside, cache_dir.join("frames"))
        .unwrap_or_else(|e| panic!("symlink cache/frames: {e}"));

    let mut client = McpClient::spawn_with_cwd(&ws, &ws);
    client.assert_sec001(
        "rostra_render_video",
        json!({
            "scene": minimal_scene(),
            "outPath": "out/frames",
            "onlyFrames": "0..1",
            "cacheDir": ".rostra/cache"
        }),
        "cache/frames symlink escape",
    );
    let outside_entries: Vec<_> = fs::read_dir(&outside)
        .unwrap_or_else(|e| panic!("readdir outside: {e}"))
        .collect();
    assert!(
        outside_entries.is_empty(),
        "nothing must be written outside workspace: {outside_entries:?}"
    );

    client.close();
    cleanup(&base);
}

#[cfg(unix)]
#[test]
fn refuse_symlink_output_resolves_relative_to_workspace_not_cwd() {
    let base = temp_dir("cwd-mismatch");
    let other_cwd = base.join("other_cwd");
    let ws = base.join("ws");
    let out_dir = ws.join("out");
    fs::create_dir_all(&other_cwd).unwrap_or_else(|e| panic!("mkdir other_cwd: {e}"));
    fs::create_dir_all(&out_dir).unwrap_or_else(|e| panic!("mkdir out: {e}"));

    let sentinel = b"PROTECTED_OBJ_SENTINEL";
    let protected = ws.join("protected.obj");
    fs::write(&protected, sentinel).unwrap_or_else(|e| panic!("write protected.obj: {e}"));
    std::os::unix::fs::symlink(&protected, out_dir.join("model.obj"))
        .unwrap_or_else(|e| panic!("symlink out/model.obj: {e}"));

    // Spawn MCP with process CWD != `--workspace`.
    let mut client = McpClient::spawn_with_cwd(&other_cwd, &ws);
    client.assert_sec001(
        "rostra_export_model",
        json!({
            "scene": minimal_scene(),
            "assetId": "cube",
            "outPath": "out/model.obj"
        }),
        "in-workspace symlink with differing CWD",
    );
    assert_eq!(
        fs::read(&protected).unwrap_or_default(),
        sentinel,
        "protected.obj must stay untouched"
    );

    client.close();
    cleanup(&base);
}
