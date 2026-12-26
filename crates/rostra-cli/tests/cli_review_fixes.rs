use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rostra_cli::sandbox::WorkspaceSandbox;

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-cli-fix-{label}-{}-{seq}-{nanos}",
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

fn rostra_cmd() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rostra"))
}

fn find_entity<'a>(entities: &'a [serde_json::Value], id: &str) -> &'a serde_json::Value {
    entities
        .iter()
        .find(|e| e["entityId"] == id)
        .unwrap_or_else(|| panic!("missing entity '{id}' in inspect JSON: {entities:#?}"))
}

#[cfg(unix)]
#[test]
fn sandbox_canonicalizes_symlink_parent_for_nested_relative_escape() {
    let base = temp_dir("nested-symlink");
    let root = base.join("ws");
    let outside = base.join("outside");
    fs::create_dir_all(root.join("deep")).unwrap_or_else(|e| panic!("mkdir deep: {e}"));
    fs::create_dir_all(&outside).unwrap_or_else(|e| panic!("mkdir outside: {e}"));
    fs::write(outside.join("evil.txt"), "secret").unwrap_or_else(|e| panic!("write evil: {e}"));

    // `<root>/deep/to_root -> <root>` and `<root>/esc -> ../outside/evil.txt`.
    // Resolving `deep/to_root/esc` against uncanonicalized `deep/to_root` would wrongly map
    // to `<root>/deep/outside/evil.txt` instead of `<base>/outside/evil.txt`.
    std::os::unix::fs::symlink(&root, root.join("deep/to_root"))
        .unwrap_or_else(|e| panic!("symlink to_root: {e}"));
    std::os::unix::fs::symlink("../outside/evil.txt", root.join("esc"))
        .unwrap_or_else(|e| panic!("symlink esc: {e}"));
    std::os::unix::fs::symlink("../outside", root.join("esc_dir"))
        .unwrap_or_else(|e| panic!("symlink esc_dir: {e}"));

    let sandbox = WorkspaceSandbox::new(&root).unwrap_or_else(|e| panic!("sandbox: {e}"));
    assert!(
        sandbox
            .resolve_read(Path::new("deep/to_root/esc"))
            .is_err_and(|e| e.code() == "RST-SEC-001"),
        "resolve_read must reject deep/to_root/esc"
    );
    assert!(
        sandbox
            .resolve_write(Path::new("deep/to_root/esc"))
            .is_err_and(|e| e.code() == "RST-SEC-001"),
        "resolve_write must reject deep/to_root/esc"
    );
    assert!(
        sandbox
            .resolve_write(Path::new("deep/to_root/esc_dir/new_file.txt"))
            .is_err_and(|e| e.code() == "RST-SEC-001"),
        "resolve_write must reject ancestor symlink escape deep/to_root/esc_dir/new_file.txt"
    );

    cleanup(&base);
}

#[test]
fn inspect_composites_2d_reports_fractional_visibility_and_propagates_errors() {
    let root = temp_dir("inspect-vis");

    // 1. Hybrid template: floor excluded so lead has high visibilityRatio (> 0.9), sidekick > 0.0.
    let init = rostra_cmd()
        .args(["init", "--template", "hybrid", "--out"])
        .arg(&root)
        .output()
        .unwrap_or_else(|e| panic!("init hybrid: {e}"));
    assert_eq!(init.status.code(), Some(0));

    let hybrid_inspect = rostra_cmd()
        .args(["inspect"])
        .arg(root.join("rostra.scene.json"))
        .args(["--frames", "0", "--views", "camera", "--out-dir"])
        .arg(root.join("inspect_hybrid"))
        .arg("--json")
        .output()
        .unwrap_or_else(|e| panic!("inspect hybrid: {e}"));
    assert_eq!(
        hybrid_inspect.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&hybrid_inspect.stderr)
    );
    let hybrid_json: serde_json::Value = serde_json::from_slice(&hybrid_inspect.stdout)
        .unwrap_or_else(|e| panic!("hybrid json: {e}"));
    let h_entities = hybrid_json["frames"][0]["entities"]
        .as_array()
        .unwrap_or_else(|| panic!("entities array"));
    let lead_vis = find_entity(h_entities, "lead")["visibilityRatio"]
        .as_f64()
        .unwrap_or(0.0);
    let sidekick_vis = find_entity(h_entities, "sidekick")["visibilityRatio"]
        .as_f64()
        .unwrap_or(0.0);
    assert!(
        lead_vis > 0.9,
        "floor must be excluded from lead occlusion, got {lead_vis}"
    );
    assert!(
        sidekick_vis > 0.0,
        "expected sidekick 2.5D puppet visibility > 0.0, got {sidekick_vis}"
    );

    // 2. Pure-2D puppet (`cardMode: false`) + partial 3D occluder reports fractional visibility.
    let mixed_dir = root.join("mixed");
    fs::create_dir_all(&mixed_dir).unwrap_or_else(|e| panic!("mkdir mixed: {e}"));
    let mixed_scene = mixed_dir.join("scene.json");
    let mixed_json = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "inspect-2d-occ", "profile": "cinematic-16x9", "seed": 1, "fps": 24, "resolution": [320, 180] },
        "assets": [
            { "id": "box", "type": "parametric_3d", "primitive": "box", "size": [0.8, 0.8, 0.2] },
            { "id": "blocker", "type": "parametric_3d", "primitive": "box", "size": [0.35, 0.8, 0.2] },
            {
                "id": "p2d",
                "type": "puppet_2d",
                "widthPx": 100.0,
                "heightPx": 100.0,
                "cardMode": false,
                "inlineSvg": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><rect x='10' y='10' width='80' height='80' fill='#22c55e'/></svg>"
            }
        ],
        "shots": [{
            "id": "s1",
            "durationFrames": 2,
            "camera": { "mode": "static", "position": [0.0, 0.0, 4.0], "target": [0.0, 0.0, 0.0], "fovDeg": 45.0 },
            "stage": [
                { "entityId": "hero", "assetId": "box", "role": "hero", "position": [0.0, 0.0, 0.0] },
                { "entityId": "post", "assetId": "blocker", "role": "prop", "position": [0.22, 0.0, 0.5] },
                { "entityId": "sticker", "assetId": "p2d", "role": "prop", "position": [-0.95, 0.0, 0.0] }
            ]
        }]
    }"##;
    fs::write(&mixed_scene, mixed_json).unwrap_or_else(|e| panic!("write mixed: {e}"));
    let mixed_out = rostra_cmd()
        .args(["inspect"])
        .arg(&mixed_scene)
        .args(["--frames", "0", "--views", "camera", "--out-dir"])
        .arg(mixed_dir.join("out"))
        .arg("--json")
        .output()
        .unwrap_or_else(|e| panic!("inspect mixed: {e}"));
    assert_eq!(
        mixed_out.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&mixed_out.stderr)
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&mixed_out.stdout).unwrap_or_else(|e| panic!("mixed json: {e}"));
    let m_entities = parsed["frames"][0]["entities"]
        .as_array()
        .unwrap_or_else(|| panic!("m_entities"));
    let hero = find_entity(m_entities, "hero");
    let hero_vis = hero["visibilityRatio"].as_f64().unwrap_or(0.0);
    assert!(
        hero_vis > 0.1 && hero_vis < 0.95,
        "expected fractional occlusion for hero, got {hero_vis} (hero={hero})"
    );
    assert!(
        hero["occluders"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "post")),
        "expected 'post' listed in hero occluders: {hero}"
    );
    let sticker_vis = find_entity(m_entities, "sticker")["visibilityRatio"]
        .as_f64()
        .unwrap_or(0.0);
    assert!(
        sticker_vis > 0.5,
        "pure-2D puppet (cardMode=false) must be composited into mask and report visibility > 0.5, got {sticker_vis}"
    );

    // 3. Out-of-range frame index propagates error cleanly (exit 2).
    let oob = rostra_cmd()
        .args(["inspect"])
        .arg(&mixed_scene)
        .args(["--frames", "99", "--out-dir"])
        .arg(mixed_dir.join("oob"))
        .output()
        .unwrap_or_else(|e| panic!("inspect oob: {e}"));
    assert_eq!(oob.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&oob.stderr).contains("out of range"));

    cleanup(&root);
}

#[test]
fn pure_2d_vector_occlusion_reports_fractional_visibility_and_occluder() {
    let root = temp_dir("pure-2d-occ");
    let scene_path = root.join("scene.json");
    let raw = r##"{
        "schemaVersion": "1.0",
        "project": { "name": "vec2d-occ", "profile": "cinematic-16x9", "seed": 1, "fps": 24, "resolution": [320, 180] },
        "assets": [
            {
                "id": "card_bg",
                "type": "vector_2d",
                "widthPx": 100.0,
                "heightPx": 100.0,
                "cardMode": false,
                "inlineSvg": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 100 100'><rect x='0' y='0' width='100' height='100' fill='#22c55e'/></svg>"
            },
            {
                "id": "card_fg",
                "type": "vector_2d",
                "widthPx": 60.0,
                "heightPx": 100.0,
                "cardMode": false,
                "inlineSvg": "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 60 100'><rect x='0' y='0' width='60' height='100' fill='#e04f3e'/></svg>"
            }
        ],
        "constraints": [
            { "type": "avoid_occlusion", "subjectId": "alpha_card", "minVisibility": 0.75 }
        ],
        "shots": [{
            "id": "s1",
            "durationFrames": 1,
            "camera": { "mode": "static", "position": [0.0, 0.0, 8.0], "target": [0.0, 0.0, 0.0], "fovDeg": 45.0 },
            "stage": [
                { "entityId": "alpha_card", "assetId": "card_bg", "role": "hero", "position": [0.0, 0.0, 0.0] },
                { "entityId": "zeta_cover", "assetId": "card_fg", "role": "prop", "position": [0.6, 0.0, 0.0] }
            ]
        }]
    }"##;
    fs::write(&scene_path, raw).unwrap_or_else(|e| panic!("write scene: {e}"));

    let inspect = rostra_cmd()
        .args(["inspect"])
        .arg(&scene_path)
        .args(["--frames", "0", "--views", "camera", "--out-dir"])
        .arg(root.join("out"))
        .arg("--json")
        .output()
        .unwrap_or_else(|e| panic!("inspect vec2d: {e}"));
    assert_eq!(
        inspect.status.code(),
        Some(0),
        "stderr={}",
        String::from_utf8_lossy(&inspect.stderr)
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&inspect.stdout).unwrap_or_else(|e| panic!("inspect json: {e}"));
    let entities = parsed["frames"][0]["entities"]
        .as_array()
        .unwrap_or_else(|| panic!("entities"));
    let alpha = find_entity(entities, "alpha_card");
    let vis = alpha["visibilityRatio"].as_f64().unwrap_or(0.0);
    assert!(
        vis > 0.1 && vis < 0.95,
        "expected fractional visibility for partially covered pure-2D vector_2d, got {vis} (alpha={alpha})"
    );
    assert!(
        alpha["occluders"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "zeta_cover")),
        "expected 'zeta_cover' in alpha_card occluders: {alpha}"
    );

    // `rostra check` uses the same screen-space boxes and flags subject-visibility via instance-mask.
    let check = rostra_cmd()
        .args(["check"])
        .arg(&scene_path)
        .args(["--format", "json"])
        .output()
        .unwrap_or_else(|e| panic!("check vec2d: {e}"));
    assert_eq!(check.status.code(), Some(1));
    let report: serde_json::Value =
        serde_json::from_slice(&check.stdout).unwrap_or_else(|e| panic!("check json: {e}"));
    assert!(
        report["diagnostics"]
            .as_array()
            .is_some_and(|ds| ds.iter().any(|d| {
                d["ruleId"] == "rostra/frame/subject-visibility"
                    && d["evidence"]["method"] == "instance-mask"
                    && d["entities"]
                        .as_array()
                        .is_some_and(|e| e.iter().any(|v| v == "zeta_cover"))
            })),
        "expected instance-mask subject-visibility naming zeta_cover: {report:#?}"
    );

    cleanup(&root);
}

fn write_minimal_wav(path: &Path) {
    let mut wav = Vec::with_capacity(46);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&38u32.to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&8_000u32.to_le_bytes()); // sample rate
    wav.extend_from_slice(&16_000u32.to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&2u32.to_le_bytes());
    wav.extend_from_slice(&[0u8, 0u8]);
    fs::write(path, wav).unwrap_or_else(|e| panic!("write wav {}: {e}", path.display()));
}

fn call_mcp_check_strict_env(
    workspace: &Path,
    scene_rel: &str,
    missing_ffmpeg: &Path,
) -> serde_json::Value {
    let mut child = rostra_cmd()
        .args(["mcp", "--workspace"])
        .arg(workspace)
        .env("ROSTRA_FFMPEG_PATH", missing_ffmpeg)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("spawn rostra mcp: {e}"));
    let mut stdin = child
        .stdin
        .take()
        .unwrap_or_else(|| panic!("missing stdin"));
    let mut stdout = BufReader::new(
        child
            .stdout
            .take()
            .unwrap_or_else(|| panic!("missing stdout")),
    );
    let reqs = [
        serde_json::json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": { "name": "test", "version": "1.0" } }
        }),
        serde_json::json!({
            "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "rostra_check", "arguments": { "path": scene_rel, "staticOnly": true, "strictEnv": true } }
        }),
    ];
    let mut last_resp = serde_json::Value::Null;
    for req in reqs {
        writeln!(stdin, "{req}")
            .and_then(|()| stdin.flush())
            .unwrap_or_else(|e| panic!("mcp write: {e}"));
        let mut line = String::new();
        let n = stdout
            .read_line(&mut line)
            .unwrap_or_else(|e| panic!("mcp read: {e}"));
        assert!(n > 0, "unexpected EOF from rostra mcp");
        last_resp =
            serde_json::from_str(line.trim()).unwrap_or_else(|e| panic!("mcp json: {e}: {line}"));
    }
    drop(stdin);
    let status = child.wait().unwrap_or_else(|e| panic!("wait mcp: {e}"));
    assert_eq!(status.code(), Some(0));
    last_resp
}

#[test]
fn strict_env_exempts_empty_and_wav_audio_but_rejects_mp3() {
    let root = temp_dir("strict-env-audio");
    let missing_ffmpeg = root.join("no-such-ffmpeg");
    write_minimal_wav(&root.join("tone.wav"));
    write_minimal_wav(&root.join("TONE.WAV"));
    fs::write(root.join("track.mp3"), b"ID3").unwrap_or_else(|e| panic!("write mp3: {e}"));

    for (label, audio_val, expect_pass) in [
        ("empty", "", true),
        ("wav", "tone.wav", true),
        ("wav_upper", "TONE.WAV", true),
        ("mp3", "track.mp3", false),
    ] {
        let scene_name = format!("scene_{label}.json");
        let scene_path = root.join(&scene_name);
        let scene = serde_json::json!({
            "schemaVersion": "1.0",
            "project": {
                "name": format!("audio-{label}"),
                "profile": "cinematic-16x9",
                "seed": 1,
                "fps": 24,
                "resolution": [160, 90],
                "audioTrack": audio_val
            },
            "assets": [{ "id": "cube", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
            "shots": [{
                "id": "s1",
                "durationFrames": 2,
                "camera": { "mode": "static", "position": [0.0, 0.2, 3.0], "target": [0.0, 0.2, 0.0], "fovDeg": 45.0 },
                "stage": [{ "entityId": "c1", "assetId": "cube", "position": [0.0, 0.2, 0.0] }]
            }]
        });
        fs::write(
            &scene_path,
            serde_json::to_string_pretty(&scene).unwrap_or_default(),
        )
        .unwrap_or_else(|e| panic!("write {scene_name}: {e}"));

        let cli = rostra_cmd()
            .args(["check"])
            .arg(&scene_path)
            .args(["--static-only", "--strict-env", "--format", "json"])
            .env("ROSTRA_FFMPEG_PATH", &missing_ffmpeg)
            .output()
            .unwrap_or_else(|e| panic!("cli check {label}: {e}"));
        let mcp = call_mcp_check_strict_env(&root, &scene_name, &missing_ffmpeg);
        let is_err = mcp["result"]["isError"].as_bool().unwrap_or(false);
        let mcp_text = mcp["result"]["content"][0]["text"].as_str().unwrap_or("");
        if expect_pass {
            assert_eq!(
                cli.status.code(),
                Some(0),
                "CLI {label} stderr={}",
                String::from_utf8_lossy(&cli.stderr)
            );
            assert!(!is_err, "MCP {label} unexpected error: {mcp}");
        } else {
            let cli_stderr = String::from_utf8_lossy(&cli.stderr);
            assert_ne!(
                cli.status.code(),
                Some(0),
                "CLI {label} must fail with --strict-env"
            );
            assert!(
                cli_stderr.contains("RST-ENV-001"),
                "CLI {label} expected RST-ENV-001, got: {cli_stderr}"
            );
            assert!(is_err, "MCP {label} must return isError=true: {mcp}");
            assert!(
                mcp_text.contains("RST-ENV-001"),
                "MCP {label} expected RST-ENV-001, got: {mcp_text}"
            );
        }
    }

    cleanup(&root);
}
