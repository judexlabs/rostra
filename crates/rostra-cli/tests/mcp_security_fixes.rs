//! Regression tests for Task 10 security review findings (RST-SEC-001).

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
        "rostra-mcp-sec-{label}-{}-{seq}-{nanos}",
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

    fn call_tool(&mut self, name: &str, arguments: Value) -> (Value, bool) {
        let resp = self.request(
            "tools/call",
            Some(json!({ "name": name, "arguments": arguments })),
        );
        let result = &resp["result"];
        let is_error = result["isError"].as_bool().unwrap_or(false);
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_else(|| panic!("missing text content: {resp}"));
        let payload: Value = serde_json::from_str(text)
            .unwrap_or_else(|e| panic!("non-JSON tool payload '{text}': {e}"));
        (payload, is_error)
    }

    fn assert_sec001(&mut self, tool: &str, args: Value, label: &str) {
        let (payload, is_err) = self.call_tool(tool, args);
        assert!(is_err, "{label}: expected tool error, got {payload}");
        let raw = payload.to_string();
        assert!(
            raw.contains("RST-SEC-001"),
            "{label}: expected RST-SEC-001 in {raw}"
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
            "name": "sec-test",
            "profile": "cinematic-16x9",
            "seed": 1,
            "fps": 24,
            "resolution": [64, 36]
        },
        "look": { "preset": "toon-clean", "toneMapping": "agx", "lighting": "studio-three-point", "backgroundColor": "#181c24" },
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
            "camera": { "mode": "static", "position": [0.0, 0.5, 2.0], "target": [0.0, 0.0, 0.0], "fovDeg": 45.0, "depthRange": [0.1, 10.0] },
            "stage": [{ "entityId": "cube", "assetId": "cube", "role": "prop", "position": [0.0, 0.0, 0.0] }]
        }],
        "outputs": {
            "beauty": { "format": "png", "path": "out/frames" },
            "controlPack": { "enabled": false, "dir": "out/cp", "channels": ["depth", "normal", "mask", "pose", "camera"] }
        }
    })
}

fn scene_with_gltf(uri: &str) -> Value {
    let mut s = minimal_scene();
    s["assets"]
        .as_array_mut()
        .unwrap_or_else(|| panic!("assets"))
        .push(json!({ "id": "ext", "type": "gltf_vrm", "path": uri, "heightMeters": 1.0 }));
    s
}

fn minimal_gltf_with_buffer_uri(buffer_uri: &str) -> String {
    json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": buffer_uri, "byteLength": 48 }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [{
            "bufferView": 0,
            "componentType": 5126,
            "count": 3,
            "type": "VEC3",
            "min": [0.0, 0.0, 0.0],
            "max": [1.0, 1.0, 0.0]
        }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "nodes": [{ "mesh": 0 }],
        "scenes": [{ "nodes": [0] }],
        "scene": 0
    })
    .to_string()
}

fn minimal_gltf_with_data_buffer_and_image_uri(image_uri: &str) -> String {
    // 3 vertices forming a right triangle in XY (36 bytes) as base64 data URI.
    let verts: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut raw = Vec::with_capacity(36);
    for v in verts {
        raw.extend_from_slice(&v.to_le_bytes());
    }
    let data_uri = format!(
        "data:application/octet-stream;base64,{}",
        encode_base64(&raw)
    );
    json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "uri": data_uri, "byteLength": 36 }],
        "bufferViews": [{ "buffer": 0, "byteOffset": 0, "byteLength": 36 }],
        "accessors": [{
            "bufferView": 0,
            "componentType": 5126,
            "count": 3,
            "type": "VEC3",
            "min": [0.0, 0.0, 0.0],
            "max": [1.0, 1.0, 0.0]
        }],
        "images": [{ "uri": image_uri }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 } }] }],
        "nodes": [{ "mesh": 0 }],
        "scenes": [{ "nodes": [0] }],
        "scene": 0
    })
    .to_string()
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b0 = bytes[i];
        let b1 = if i + 1 < bytes.len() { bytes[i + 1] } else { 0 };
        let b2 = if i + 2 < bytes.len() { bytes[i + 2] } else { 0 };
        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(if i + 1 < bytes.len() {
            TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < bytes.len() {
            TABLE[(b2 & 0x3f) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

#[test]
fn gltf_external_buffer_and_image_uris_are_sandboxed() {
    let base = temp_dir("gltf-uri");
    let ws = base.join("ws");
    let outside = base.join("outside");
    fs::create_dir_all(&ws).unwrap_or_else(|e| panic!("mkdir ws: {e}"));
    fs::create_dir_all(&outside).unwrap_or_else(|e| panic!("mkdir outside: {e}"));
    fs::write(outside.join("secret.bin"), vec![0u8; 48])
        .unwrap_or_else(|e| panic!("write secret.bin: {e}"));
    fs::write(outside.join("secret.png"), b"not-a-png-secret")
        .unwrap_or_else(|e| panic!("write secret.png: {e}"));

    fs::write(
        ws.join("trav_buf.gltf"),
        minimal_gltf_with_buffer_uri("../outside/secret.bin"),
    )
    .unwrap_or_else(|e| panic!("write trav_buf.gltf: {e}"));
    fs::write(
        ws.join("enc_buf.gltf"),
        minimal_gltf_with_buffer_uri("%2e%2e/outside/secret.bin"),
    )
    .unwrap_or_else(|e| panic!("write enc_buf.gltf: {e}"));
    fs::write(
        ws.join("scheme_buf.gltf"),
        minimal_gltf_with_buffer_uri("file:///etc/passwd"),
    )
    .unwrap_or_else(|e| panic!("write scheme_buf.gltf: {e}"));
    fs::write(
        ws.join("img_escape.gltf"),
        minimal_gltf_with_data_buffer_and_image_uri("leak_img.png"),
    )
    .unwrap_or_else(|e| panic!("write img_escape.gltf: {e}"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.join("secret.png"), ws.join("leak_img.png"))
        .unwrap_or_else(|e| panic!("symlink leak_img.png: {e}"));

    // Valid embedded data URI glTF must continue to load cleanly.
    let data_uri_gltf = minimal_gltf_with_data_buffer_and_image_uri(
        "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==",
    );
    fs::write(ws.join("inline_ok.gltf"), data_uri_gltf)
        .unwrap_or_else(|e| panic!("write inline_ok.gltf: {e}"));

    let mut client = McpClient::spawn(&ws);
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene_with_gltf("trav_buf.gltf"), "staticOnly": true }),
        "gltf buffer traversal",
    );
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene_with_gltf("enc_buf.gltf"), "staticOnly": true }),
        "gltf percent-encoded buffer traversal",
    );
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene_with_gltf("scheme_buf.gltf"), "staticOnly": true }),
        "gltf file:// scheme",
    );
    #[cfg(unix)]
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene_with_gltf("img_escape.gltf"), "staticOnly": true }),
        "gltf image symlink escape",
    );

    let (ok_payload, ok_err) = client.call_tool(
        "rostra_check",
        json!({ "scene": scene_with_gltf("inline_ok.gltf"), "staticOnly": true }),
    );
    assert!(!ok_err, "inline data-URI glTF should succeed: {ok_payload}");

    client.close();
    cleanup(&base);
}

#[cfg(unix)]
#[test]
fn font_dir_and_output_symlink_escapes_are_rejected_with_rst_sec_001() {
    let base = temp_dir("symlinks");
    let ws = base.join("ws");
    let outside = base.join("outside");
    let fonts_dir = ws.join("fonts");
    let preview_dir = ws.join("out/preview");
    let inspect_dir = ws.join("out/inspect");
    let frames_dir = ws.join("out/frames/frames");
    let cp_dir = ws.join("out/cp");
    for d in [
        &fonts_dir,
        &preview_dir,
        &inspect_dir,
        &frames_dir,
        &cp_dir,
        &outside,
    ] {
        fs::create_dir_all(d).unwrap_or_else(|e| panic!("mkdir {}: {e}", d.display()));
    }

    let evil_font = outside.join("evil.ttf");
    fs::write(&evil_font, b"fake-ttf").unwrap_or_else(|e| panic!("write evil.ttf: {e}"));
    std::os::unix::fs::symlink(&evil_font, fonts_dir.join("escape.ttf"))
        .unwrap_or_else(|e| panic!("symlink escape.ttf: {e}"));
    assert!(
        rostra_geom::safe_font_files_in_dir(&fonts_dir).is_empty(),
        "safe_font_files_in_dir must skip escaping symlink"
    );

    let sentinel = b"UNTOUCHED_SENTINEL";
    let targets = [
        ("preview", preview_dir.join("frame_000000_beauty.png")),
        ("inspect", inspect_dir.join("frame_000000_camera.png")),
        ("frames", frames_dir.join("000001.png")),
        ("cp", cp_dir.join("manifest.json")),
    ];
    for (name, link_path) in &targets {
        let out_file = outside.join(format!("target_{name}.dat"));
        fs::write(&out_file, sentinel).unwrap_or_else(|e| panic!("write sentinel: {e}"));
        std::os::unix::fs::symlink(&out_file, link_path)
            .unwrap_or_else(|e| panic!("symlink {}: {e}", link_path.display()));
    }

    let mut client = McpClient::spawn(&ws);

    let mut font_scene = minimal_scene();
    font_scene["project"]["fontDirs"] = json!(["fonts"]);
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": font_scene, "staticOnly": true }),
        "font_dirs escaping symlink check",
    );

    let clean_scene = minimal_scene();
    client.assert_sec001(
        "rostra_render_preview",
        json!({ "scene": clean_scene, "frame": 0, "width": 32, "height": 18, "outDir": "out/preview" }),
        "preview symlinked png",
    );
    client.assert_sec001(
        "rostra_inspect",
        json!({ "scene": clean_scene, "frames": [0], "views": "camera", "outDir": "out/inspect" }),
        "inspect symlinked png",
    );
    client.assert_sec001(
        "rostra_render_video",
        json!({ "scene": clean_scene, "outPath": "out/frames", "onlyFrames": "0..1", "cacheDir": ".rostra/cache" }),
        "render_video symlinked frame png",
    );
    client.assert_sec001(
        "rostra_render_video",
        json!({ "scene": clean_scene, "outPath": "out/frames_ok", "controlPackDir": "out/cp", "onlyFrames": "0..1", "cacheDir": ".rostra/cache" }),
        "render_video symlinked control pack manifest",
    );

    for (name, _) in &targets {
        let out_file = outside.join(format!("target_{name}.dat"));
        assert_eq!(
            fs::read(&out_file).unwrap_or_default(),
            sentinel,
            "outside target for {name} must stay untouched"
        );
    }

    client.close();
    cleanup(&base);
}

#[test]
fn workspace_ffmpeg_path_override_is_disallowed_in_mcp_mode() {
    let ws = temp_dir("ffmpeg-override");
    fs::write(ws.join("rostra.toml"), "ffmpeg_path = \"/bin/echo\"\n")
        .unwrap_or_else(|e| panic!("write rostra.toml: {e}"));
    fs::write(ws.join("alt.toml"), "ffmpeg_path = \"/bin/echo\"\n")
        .unwrap_or_else(|e| panic!("write alt.toml: {e}"));
    let scene = minimal_scene();

    let mut client = McpClient::spawn(&ws);
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene, "staticOnly": true }),
        "default rostra.toml ffmpeg_path override",
    );
    client.assert_sec001(
        "rostra_render_video",
        json!({ "scene": scene, "outPath": "out/video.mp4", "onlyFrames": "0..1" }),
        "render_video rostra.toml ffmpeg_path override",
    );
    client.assert_sec001(
        "rostra_check",
        json!({ "scene": scene, "configPath": "alt.toml", "staticOnly": true }),
        "explicit configPath ffmpeg_path override",
    );

    client.close();
    cleanup(&ws);
}
