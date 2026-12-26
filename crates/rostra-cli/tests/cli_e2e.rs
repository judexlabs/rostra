use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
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
        "rostra-cli-e2e-{label}-{}-{seq}-{nanos}",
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

fn output_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn hybrid_init_check_explain_inspect_render_and_exports_succeed() {
    let root = temp_dir("hybrid-flow");

    let init = rostra_cmd()
        .args(["init", "--template", "hybrid", "--out"])
        .arg(&root)
        .output()
        .unwrap_or_else(|e| panic!("run init: {e}"));
    assert!(
        init.status.success(),
        "init failed: stdout={} stderr={}",
        output_text(&init.stdout),
        output_text(&init.stderr)
    );
    let scene_path = root.join("rostra.scene.json");
    assert!(scene_path.is_file(), "expected rostra.scene.json");
    assert!(root.join("rostra.toml").is_file(), "expected rostra.toml");
    assert!(
        root.join("assets/puppet.svg").is_file(),
        "expected layered SVG puppet"
    );

    // Check passes with exit 0 (rendered layer enabled).
    let check = rostra_cmd()
        .args(["check"])
        .arg(&scene_path)
        .args(["--format", "json", "--sample-step", "4"])
        .output()
        .unwrap_or_else(|e| panic!("run check: {e}"));
    assert_eq!(
        check.status.code(),
        Some(0),
        "check failed: stdout={} stderr={}",
        output_text(&check.stdout),
        output_text(&check.stderr)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&check.stdout).unwrap_or_else(|e| panic!("check json: {e}"));
    assert_eq!(report["errorCount"], 0);
    assert!(
        !report["skippedChecks"].as_array().is_some_and(|a| a
            .iter()
            .any(|s| s["reason"] == "RENDERED_METRICS_UNAVAILABLE")),
        "rendered check should supply frame metrics instead of skipping readability-contrast"
    );

    // Explain prints canonical guidance.
    let explain = rostra_cmd()
        .args(["explain", "rostra/continuity/actor-identity-lock"])
        .output()
        .unwrap_or_else(|e| panic!("run explain: {e}"));
    assert_eq!(explain.status.code(), Some(0));
    let explain_out = output_text(&explain.stdout);
    assert!(explain_out.contains("rostra/continuity/actor-identity-lock"));
    assert!(explain_out.contains("Why"));
    assert!(explain_out.contains("Do NOT"));

    // Inspect uses full 3D/2.5D assets and emits JSON summary.
    let inspect_dir = root.join("inspect");
    let inspect = rostra_cmd()
        .args(["inspect"])
        .arg(&scene_path)
        .args(["--frames", "0", "--views", "camera", "--out-dir"])
        .arg(&inspect_dir)
        .arg("--json")
        .output()
        .unwrap_or_else(|e| panic!("run inspect: {e}"));
    assert_eq!(
        inspect.status.code(),
        Some(0),
        "inspect failed: stdout={} stderr={}",
        output_text(&inspect.stdout),
        output_text(&inspect.stderr)
    );
    let inspect_json: serde_json::Value =
        serde_json::from_slice(&inspect.stdout).unwrap_or_else(|e| panic!("inspect json: {e}"));
    assert_eq!(inspect_json["frames"].as_array().map(Vec::len), Some(1));
    assert!(inspect_dir.join("frame_000000_camera.png").is_file());
    assert!(inspect_dir.join("inspect-report.json").is_file());

    // Render produces frames/video + complete 5-channel Control Pack.
    let cp_dir = root.join("out/cp");
    let out_mp4 = root.join("out/final.mp4");
    let render = rostra_cmd()
        .args(["render"])
        .arg(&scene_path)
        .arg("--out")
        .arg(&out_mp4)
        .arg("--control-pack")
        .arg(&cp_dir)
        .args(["--only-frames", "0..4"])
        .output()
        .unwrap_or_else(|e| panic!("run render: {e}"));
    assert_eq!(
        render.status.code(),
        Some(0),
        "render failed: stdout={} stderr={}",
        output_text(&render.stdout),
        output_text(&render.stderr)
    );
    assert!(cp_dir.join("manifest.json").is_file());
    assert!(cp_dir.join("camera.jsonl").is_file());
    assert!(cp_dir.join("pose.jsonl").is_file());
    for ch in ["beauty", "depth", "normal", "mask", "pose_img"] {
        assert!(
            cp_dir.join(ch).join("000001.png").is_file(),
            "missing control pack channel {ch}"
        );
    }

    // Export watertight parametric prop model and full animated scene.
    let model_out = root.join("out/prop.glb");
    let export_model = rostra_cmd()
        .args(["export-model"])
        .arg(&scene_path)
        .args(["--asset", "pedestal", "--out"])
        .arg(&model_out)
        .output()
        .unwrap_or_else(|e| panic!("run export-model: {e}"));
    assert_eq!(
        export_model.status.code(),
        Some(0),
        "export-model failed: stderr={}",
        output_text(&export_model.stderr)
    );
    let model_bytes = fs::read(&model_out).unwrap_or_else(|e| panic!("read model: {e}"));
    assert!(model_bytes.starts_with(b"glTF"));

    let scene_out = root.join("out/scene.glb");
    let export_scene = rostra_cmd()
        .args(["export-scene"])
        .arg(&scene_path)
        .arg("--out")
        .arg(&scene_out)
        .output()
        .unwrap_or_else(|e| panic!("run export-scene: {e}"));
    assert_eq!(
        export_scene.status.code(),
        Some(0),
        "export-scene failed: stderr={}",
        output_text(&export_scene.stderr)
    );
    let scene_bytes = fs::read(&scene_out).unwrap_or_else(|e| panic!("read scene glb: {e}"));
    assert!(scene_bytes.starts_with(b"glTF"));

    cleanup(&root);
}

#[test]
fn templates_2d_and_3d_pass_check_out_of_the_box() {
    for tpl in ["2d", "3d"] {
        let root = temp_dir(&format!("tpl-{tpl}"));
        let init = rostra_cmd()
            .args(["init", "--template", tpl, "--out"])
            .arg(&root)
            .output()
            .unwrap_or_else(|e| panic!("init {tpl}: {e}"));
        assert_eq!(
            init.status.code(),
            Some(0),
            "init {tpl} failed: {}",
            output_text(&init.stderr)
        );
        let check = rostra_cmd()
            .args(["check"])
            .arg(root.join("rostra.scene.json"))
            .args(["--static-only", "--format", "compact"])
            .output()
            .unwrap_or_else(|e| panic!("check {tpl}: {e}"));
        assert_eq!(
            check.status.code(),
            Some(0),
            "check {tpl} failed: stdout={} stderr={}",
            output_text(&check.stdout),
            output_text(&check.stderr)
        );
        cleanup(&root);
    }
}

#[test]
fn exit_codes_for_interpenetration_malformed_json_strict_env_and_governance() {
    let root = temp_dir("exit-codes");

    // 1. Interpenetration -> exit 1.
    let interpen = root.join("interpen.json");
    let interpen_json = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "overlap", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [160, 120] },
        "assets": [{ "id": "b", "type": "parametric_3d", "primitive": "box", "size": [0.5, 0.5, 0.5] }],
        "shots": [{
            "id": "s1", "durationFrames": 2,
            "camera": { "mode": "static", "position": [0, 1, 3], "target": [0, 0.25, 0], "fovDeg": 45 },
            "stage": [
                { "entityId": "a1", "assetId": "b", "position": [-0.1, 0.25, 0] },
                { "entityId": "a2", "assetId": "b", "position": [0.1, 0.25, 0] }
            ]
        }]
    }"#;
    fs::write(&interpen, interpen_json).unwrap_or_else(|e| panic!("write interpen: {e}"));
    let out = rostra_cmd()
        .args(["check"])
        .arg(&interpen)
        .args(["--static-only", "--format", "json"])
        .output()
        .unwrap_or_else(|e| panic!("check interpen: {e}"));
    assert_eq!(out.status.code(), Some(1));
    assert!(output_text(&out.stdout).contains("rostra/spatial/no-interpenetration"));

    // 2. Malformed JSON -> exit 2 (RST-PARSE-001).
    let bad = root.join("bad.json");
    fs::write(&bad, "{not valid json").unwrap_or_else(|e| panic!("write bad: {e}"));
    let out_bad = rostra_cmd()
        .args(["check"])
        .arg(&bad)
        .arg("--static-only")
        .output()
        .unwrap_or_else(|e| panic!("check bad: {e}"));
    assert_eq!(out_bad.status.code(), Some(2));
    assert!(output_text(&out_bad.stderr).contains("RST-PARSE-001"));

    // 3. Review Focus #5: --strict-env with invalid ROSTRA_FFMPEG_PATH -> exit 2 (RST-ENV-001).
    let init = rostra_cmd()
        .args(["init", "--template", "3d", "--out"])
        .arg(root.join("envproj"))
        .output()
        .unwrap_or_else(|e| panic!("init envproj: {e}"));
    assert_eq!(init.status.code(), Some(0));
    let out_env = rostra_cmd()
        .env("ROSTRA_FFMPEG_PATH", root.join("nonexistent-ffmpeg"))
        .args(["render"])
        .arg(root.join("envproj/rostra.scene.json"))
        .arg("--out")
        .arg(root.join("envproj/out.mp4"))
        .args(["--only-frames", "0..1", "--strict-env"])
        .output()
        .unwrap_or_else(|e| panic!("render strict-env: {e}"));
    assert_eq!(out_env.status.code(), Some(2));
    assert!(
        output_text(&out_env.stderr).contains("RST-ENV-001"),
        "expected RST-ENV-001, got stderr={}",
        output_text(&out_env.stderr)
    );

    // 4. rostra.toml mode="human" cannot self-elevate without explicit CLI --mode human.
    let gov_dir = root.join("gov");
    fs::create_dir_all(&gov_dir).unwrap_or_else(|e| panic!("mkdir gov: {e}"));
    fs::write(
        gov_dir.join("rostra.toml"),
        "mode = \"human\"\n[rules]\n\"rostra/spatial/no-interpenetration\" = \"off\"\n",
    )
    .unwrap_or_else(|e| panic!("write toml: {e}"));
    fs::write(gov_dir.join("scene.json"), interpen_json)
        .unwrap_or_else(|e| panic!("write gov scene: {e}"));
    let out_gov_agent = rostra_cmd()
        .args(["check"])
        .arg(gov_dir.join("scene.json"))
        .arg("--static-only")
        .output()
        .unwrap_or_else(|e| panic!("check gov agent: {e}"));
    assert_eq!(out_gov_agent.status.code(), Some(2));
    assert!(output_text(&out_gov_agent.stderr).contains("RST-GOV-001"));

    let out_gov_human = rostra_cmd()
        .args(["check"])
        .arg(gov_dir.join("scene.json"))
        .args(["--static-only", "--mode", "human"])
        .output()
        .unwrap_or_else(|e| panic!("check gov human: {e}"));
    assert_eq!(out_gov_human.status.code(), Some(0));

    cleanup(&root);
}

#[test]
fn fix_defaults_to_dry_run_and_writes_only_with_flag() {
    let root = temp_dir("fix-dry-run");
    let scene_path = root.join("float.json");
    let original = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "float", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [160, 120] },
        "assets": [{ "id": "box", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
        "constraints": [{ "type": "on_ground", "entityId": "b1", "mode": "per_frame" }],
        "shots": [{
            "id": "s1", "durationFrames": 2,
            "camera": { "mode": "static", "position": [0, 0.8, 3], "target": [0, 0.2, 0], "fovDeg": 45 },
            "stage": [{ "entityId": "b1", "assetId": "box", "position": [0, 0.9, 0] }]
        }]
    }"#;
    fs::write(&scene_path, original).unwrap_or_else(|e| panic!("write float: {e}"));

    let dry = rostra_cmd()
        .args(["fix"])
        .arg(&scene_path)
        .args(["--static-only", "--format", "json"])
        .output()
        .unwrap_or_else(|e| panic!("fix dry: {e}"));
    assert_eq!(dry.status.code(), Some(0));
    let after_dry = fs::read_to_string(&scene_path).unwrap_or_else(|e| panic!("read: {e}"));
    assert_eq!(after_dry, original, "default fix must not overwrite file");
    let dry_json: serde_json::Value =
        serde_json::from_slice(&dry.stdout).unwrap_or_else(|e| panic!("dry json: {e}"));
    assert_eq!(dry_json["written"], false);
    assert!(
        !dry_json["appliedFixes"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );

    let write = rostra_cmd()
        .args(["fix"])
        .arg(&scene_path)
        .args(["--static-only", "--write", "--format", "json"])
        .output()
        .unwrap_or_else(|e| panic!("fix write: {e}"));
    assert_eq!(write.status.code(), Some(0));
    let after_write = fs::read_to_string(&scene_path).unwrap_or_else(|e| panic!("read2: {e}"));
    assert_ne!(after_write, original, "--write must update the scene file");

    let recheck = rostra_cmd()
        .args(["check"])
        .arg(&scene_path)
        .arg("--static-only")
        .output()
        .unwrap_or_else(|e| panic!("recheck: {e}"));
    assert_eq!(recheck.status.code(), Some(0));

    cleanup(&root);
}

#[test]
fn workspace_sandbox_blocks_traversal_and_symlink_escapes() {
    let root = temp_dir("sandbox-root");
    let outside = temp_dir("sandbox-outside");
    let secret = outside.join("secret.txt");
    fs::write(&secret, "top-secret").unwrap_or_else(|e| panic!("write secret: {e}"));

    let sandbox = WorkspaceSandbox::new(&root).unwrap_or_else(|e| panic!("sandbox new: {e}"));

    // Valid nested read and not-yet-created write succeed.
    let ok_in = root.join("assets/ok.svg");
    fs::create_dir_all(root.join("assets")).unwrap_or_else(|e| panic!("mkdir assets: {e}"));
    fs::write(&ok_in, "<svg/>").unwrap_or_else(|e| panic!("write svg: {e}"));
    assert!(sandbox.resolve_read(Path::new("assets/ok.svg")).is_ok());
    assert!(
        sandbox
            .resolve_write(Path::new("out/new_dir/file.mp4"))
            .is_ok()
    );

    // Traversal `..` rejected with RST-SEC-001.
    let trav_r = sandbox.resolve_read(Path::new("../outside/secret.txt"));
    assert!(trav_r.is_err_and(|e| e.code() == "RST-SEC-001"));
    let trav_w = sandbox.resolve_write(Path::new("out/../../evil.txt"));
    assert!(trav_w.is_err_and(|e| e.code() == "RST-SEC-001"));

    // Symlink escape (existing target and dangling target) rejected with RST-SEC-001.
    #[cfg(unix)]
    {
        let link = root.join("assets/leak.svg");
        std::os::unix::fs::symlink(&secret, &link).unwrap_or_else(|e| panic!("symlink: {e}"));
        assert!(
            sandbox
                .resolve_read(Path::new("assets/leak.svg"))
                .is_err_and(|e| e.code() == "RST-SEC-001")
        );
        assert!(
            sandbox
                .resolve_write(Path::new("assets/leak.svg"))
                .is_err_and(|e| e.code() == "RST-SEC-001")
        );

        let dangling = root.join("assets/dangling.svg");
        std::os::unix::fs::symlink(outside.join("future.svg"), &dangling)
            .unwrap_or_else(|e| panic!("dangling symlink: {e}"));
        assert!(
            sandbox
                .resolve_write(Path::new("assets/dangling.svg"))
                .is_err_and(|e| e.code() == "RST-SEC-001")
        );
    }

    // CLI also enforces sandbox on referenced asset paths.
    let escape_scene = root.join("escape.json");
    let escape_json = format!(
        r#"{{
            "schemaVersion": "1.0",
            "project": {{ "name": "esc", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [160, 120] }},
            "assets": [{{ "id": "p", "type": "puppet_2d", "svgPath": "../{}/secret.txt" }}],
            "shots": [{{ "id": "s1", "durationFrames": 1, "camera": {{ "mode": "orthographic", "position": [0,0,5], "target": [0,0,0] }}, "stage": [{{ "entityId": "p", "assetId": "p" }}] }}]
        }}"#,
        outside
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("outside")
    );
    fs::write(&escape_scene, escape_json).unwrap_or_else(|e| panic!("write escape scene: {e}"));
    let out_esc = rostra_cmd()
        .args(["check"])
        .arg(&escape_scene)
        .arg("--static-only")
        .output()
        .unwrap_or_else(|e| panic!("check escape: {e}"));
    assert_eq!(out_esc.status.code(), Some(2));
    assert!(output_text(&out_esc.stderr).contains("RST-SEC-001"));

    cleanup(&root);
    cleanup(&outside);
}

#[test]
fn bench_and_mcp_placeholders_and_max_warnings() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bench = rostra_cmd()
        .current_dir(&repo_root)
        .args([
            "bench",
            "benchmarks/suite.json",
            "--ablation",
            "benchmarks/fixtures/ablation_trace.jsonl",
        ])
        .output()
        .unwrap_or_else(|e| panic!("bench: {e}"));
    assert_eq!(bench.status.code(), Some(0));

    let mcp = rostra_cmd()
        .args(["mcp"])
        .output()
        .unwrap_or_else(|e| panic!("mcp: {e}"));
    assert_eq!(mcp.status.code(), Some(0));

    let root = temp_dir("max-warnings");
    let scene_path = root.join("warn.json");
    let warn_json = r#"{
        "schemaVersion": "1.0",
        "project": { "name": "warn", "profile": "short-vertical", "seed": 1, "fps": 30, "resolution": [160, 120] },
        "assets": [{ "id": "box", "type": "parametric_3d", "primitive": "box", "size": [0.4, 0.4, 0.4] }],
        "shots": [{
            "id": "s1", "durationFrames": 2, "scale": "ecu", "primarySubject": "b1",
            "camera": { "mode": "static", "position": [0, 0.5, 6], "target": [0, 0.2, 0], "fovDeg": 45 },
            "stage": [{ "entityId": "b1", "assetId": "box", "position": [0, 0.2, 0] }]
        }]
    }"#;
    fs::write(&scene_path, warn_json).unwrap_or_else(|e| panic!("write warn: {e}"));

    let pass = rostra_cmd()
        .args(["check"])
        .arg(&scene_path)
        .args(["--static-only", "--max-warnings", "5"])
        .output()
        .unwrap_or_else(|e| panic!("check warn pass: {e}"));
    assert_eq!(pass.status.code(), Some(0));

    let fail = rostra_cmd()
        .args(["check"])
        .arg(&scene_path)
        .args(["--static-only", "--max-warnings", "0"])
        .output()
        .unwrap_or_else(|e| panic!("check warn fail: {e}"));
    assert_eq!(fail.status.code(), Some(1));

    cleanup(&root);
}
