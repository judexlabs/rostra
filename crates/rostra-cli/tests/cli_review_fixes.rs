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
