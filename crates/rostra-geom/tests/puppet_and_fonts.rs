use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rostra_geom::{FontRegistry, GeomError, ResolvedAssetBank, load_puppet_2d};
use rostra_ir::{BoundsProvider, Puppet2dAsset, Puppet2dJoint, TypographyAsset};

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-geom-test-{label}-{}-{nanos}",
        std::process::id()
    ));
    if let Err(err) = fs::create_dir_all(&dir) {
        panic!("create temp dir '{}': {err}", dir.display());
    }
    dir
}

fn remove_temp_dir(dir: &PathBuf) {
    if dir.exists()
        && let Err(err) = fs::remove_dir_all(dir)
    {
        eprintln!("cleanup warning for '{}': {err}", dir.display());
    }
}

const MITER_PUPPET_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 300" width="200" height="300">
  <g id="torso" data-part="torso">
    <rect x="60" y="120" width="80" height="140" rx="12" fill="#2563eb" stroke="#18181b" stroke-width="3"/>
  </g>
  <g data-part="head">
    <circle cx="100" cy="70" r="45" fill="#fde68a" stroke="#18181b" stroke-width="3"/>
    <g data-layer="mouth_neutral">
      <path d="M 85 88 L 115 88" stroke="#18181b" stroke-width="3" fill="none"/>
    </g>
    <g data-layer="mouth_happy">
      <path d="M 82 82 Q 100 102 118 82" stroke="#18181b" stroke-width="3" fill="none"/>
    </g>
  </g>
  <g id="arm_r" data-part="arm_r">
    <path d="M 140 140 L 185 180 L 175 190 L 135 152 Z" fill="#60a5fa"/>
  </g>
</svg>"##;

fn sample_puppet_spec() -> Puppet2dAsset {
    let mut variants = BTreeMap::new();
    variants.insert("neutral".to_owned(), vec!["mouth_neutral".to_owned()]);
    variants.insert("happy".to_owned(), vec!["mouth_happy".to_owned()]);

    Puppet2dAsset {
        id: "host_puppet".to_owned(),
        svg_path: None,
        inline_svg: Some(MITER_PUPPET_SVG.to_owned()),
        content_hash: None,
        width_px: Some(200.0),
        height_px: Some(300.0),
        joints: vec![
            Puppet2dJoint {
                name: "torso".to_owned(),
                parent: None,
                pivot: [100.0, 260.0],
                min_angle_deg: Some(-30.0),
                max_angle_deg: Some(30.0),
            },
            Puppet2dJoint {
                name: "head".to_owned(),
                parent: Some("torso".to_owned()),
                pivot: [100.0, 120.0],
                min_angle_deg: Some(-45.0),
                max_angle_deg: Some(45.0),
            },
            Puppet2dJoint {
                name: "arm_r".to_owned(),
                parent: Some("torso".to_owned()),
                pivot: [140.0, 140.0],
                min_angle_deg: Some(-120.0),
                max_angle_deg: Some(90.0),
            },
        ],
        variants,
        card_mode: true,
    }
}

#[test]
fn miter_style_layered_svg_preserves_parts_joints_variants_and_bounds() {
    let spec = sample_puppet_spec();
    let mut scene = match load_puppet_2d(&spec, &std::env::temp_dir()) {
        Ok(s) => s,
        Err(err) => panic!("expected valid layered SVG puppet to load: {err}"),
    };

    assert!(
        scene
            .parts
            .iter()
            .any(|p| p.data_part.as_deref() == Some("head")),
        "expected data-part='head' even without id attribute: {:?}",
        scene.parts
    );
    assert!(
        scene
            .parts
            .iter()
            .any(|p| p.data_part.as_deref() == Some("torso") && p.id == "torso"),
        "expected id='torso' with data-part='torso'"
    );
    let mouth_happy = scene
        .parts
        .iter()
        .find(|p| p.data_layer.as_deref() == Some("mouth_happy"))
        .unwrap_or_else(|| panic!("missing data-layer='mouth_happy': {:?}", scene.parts));
    let mouth_neutral = scene
        .parts
        .iter()
        .find(|p| p.data_layer.as_deref() == Some("mouth_neutral"))
        .unwrap_or_else(|| panic!("missing data-layer='mouth_neutral': {:?}", scene.parts));
    assert!(!mouth_happy.paths.is_empty(), "mouth_happy must keep paths");
    assert!(
        !mouth_neutral.paths.is_empty(),
        "mouth_neutral must keep paths"
    );
    assert!(
        mouth_happy.parent_id.is_some() && mouth_happy.parent_id == mouth_neutral.parent_id,
        "mouth layers should share the head group parent"
    );

    let torso_part = scene
        .parts
        .iter()
        .find(|p| p.data_part.as_deref() == Some("torso"))
        .unwrap_or_else(|| panic!("missing torso part"));
    assert!(
        torso_part.paths.iter().any(|p| p.fill.is_some()),
        "torso path should carry fill primitive for rendering"
    );
    assert!(
        mouth_happy.paths.iter().any(|p| p.stroke.is_some()),
        "mouth_happy path should carry stroke primitive for rendering"
    );

    assert_eq!(scene.joints.len(), 3);
    let head_joint = scene
        .joints
        .iter()
        .find(|j| j.name == "head")
        .unwrap_or_else(|| panic!("missing head joint"));
    assert_eq!(head_joint.parent.as_deref(), Some("torso"));
    assert_eq!(head_joint.pivot, [100.0, 120.0]);
    assert_eq!(head_joint.min_angle_deg, Some(-45.0));
    assert_eq!(head_joint.max_angle_deg, Some(45.0));

    assert_eq!(
        scene.variants.get("happy"),
        Some(&vec!["mouth_happy".to_owned()])
    );
    assert_eq!(
        scene.variants.get("neutral"),
        Some(&vec!["mouth_neutral".to_owned()])
    );

    // Toggle variant visibility
    if let Err(err) = scene.apply_variant("happy") {
        panic!("apply_variant('happy') failed: {err}");
    }
    let happy_vis = scene
        .parts
        .iter()
        .find(|p| p.data_layer.as_deref() == Some("mouth_happy"))
        .map(|p| p.visible);
    let neutral_vis = scene
        .parts
        .iter()
        .find(|p| p.data_layer.as_deref() == Some("mouth_neutral"))
        .map(|p| p.visible);
    let head_vis = scene
        .parts
        .iter()
        .find(|p| p.data_part.as_deref() == Some("head"))
        .map(|p| p.visible);
    assert_eq!(happy_vis, Some(true));
    assert_eq!(neutral_vis, Some(false));
    assert_eq!(head_vis, Some(true));

    if let Err(err) = scene.apply_variant("neutral") {
        panic!("apply_variant('neutral') failed: {err}");
    }
    assert_eq!(
        scene
            .parts
            .iter()
            .find(|p| p.data_layer.as_deref() == Some("mouth_neutral"))
            .map(|p| p.visible),
        Some(true)
    );
    assert_eq!(
        scene
            .parts
            .iter()
            .find(|p| p.data_layer.as_deref() == Some("mouth_happy"))
            .map(|p| p.visible),
        Some(false)
    );
    assert!(matches!(
        scene.apply_variant("does_not_exist"),
        Err(GeomError::InvalidAsset { .. })
    ));

    // Verify bounds_px and parry2d colliders
    let [min_x, min_y, max_x, max_y] = scene.bounds_px;
    assert!(
        min_x <= 60.0 && max_x >= 180.0,
        "unexpected X bounds: {:?}",
        scene.bounds_px
    );
    assert!(
        min_y <= 30.0 && max_y >= 255.0,
        "unexpected Y bounds: {:?}",
        scene.bounds_px
    );
    assert!(!scene.colliders_2d.is_empty(), "expected parry2d colliders");
    let head_collider = scene
        .colliders_2d
        .iter()
        .find(|c| c.data_part.as_deref() == Some("head") || c.part_id.contains("head"))
        .unwrap_or_else(|| panic!("expected head 2d collider: {:?}", scene.colliders_2d));
    let aabb = head_collider.aabb();
    assert!(aabb.mins.x < 60.0 && aabb.maxs.x > 140.0);
    assert!(aabb.mins.y < 30.0 && aabb.maxs.y > 110.0);

    // Check ResolvedAssetBank integration
    let mut bank = ResolvedAssetBank::default();
    bank.puppets.insert("host_puppet".to_owned(), scene);
    assert!(bank.local_bounds("host_puppet").is_some());
}

#[test]
fn load_puppet_2d_from_file_validates_hash_and_svg_errors() {
    let dir = make_temp_dir("puppet-file");
    let svg_path = dir.join("character.svg");
    let svg_with_text = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 80">
  <g data-part="badge">
    <rect x="4" y="4" width="112" height="72" rx="8" fill="#18181b"/>
    <text x="24" y="48" font-size="20" fill="#fafafa">Hi</text>
  </g>
</svg>"##;
    if let Err(err) = fs::write(&svg_path, svg_with_text) {
        panic!("write svg: {err}");
    }
    let expected_hash = blake3::hash(svg_with_text.as_bytes()).to_hex().to_string();

    let spec = Puppet2dAsset {
        id: "badge_puppet".to_owned(),
        svg_path: Some("character.svg".to_owned()),
        inline_svg: None,
        content_hash: Some(expected_hash.clone()),
        width_px: None,
        height_px: None,
        joints: Vec::new(),
        variants: BTreeMap::new(),
        card_mode: false,
    };
    let scene = match load_puppet_2d(&spec, &dir) {
        Ok(s) => s,
        Err(err) => panic!("expected file puppet to load: {err}"),
    };
    assert_eq!(scene.source_svg_blake3, expected_hash);
    assert!(
        scene
            .parts
            .iter()
            .any(|p| p.data_part.as_deref() == Some("badge"))
    );

    let mut bad_hash = spec;
    bad_hash.content_hash = Some("0".repeat(64));
    assert!(matches!(
        load_puppet_2d(&bad_hash, &dir),
        Err(GeomError::InvalidAsset { .. })
    ));

    let empty_spec = Puppet2dAsset {
        id: "empty".to_owned(),
        svg_path: None,
        inline_svg: None,
        content_hash: None,
        width_px: None,
        height_px: None,
        joints: Vec::new(),
        variants: BTreeMap::new(),
        card_mode: false,
    };
    assert!(matches!(
        load_puppet_2d(&empty_spec, &dir),
        Err(GeomError::InvalidAsset { .. })
    ));

    let broken_spec = Puppet2dAsset {
        id: "broken".to_owned(),
        svg_path: None,
        inline_svg: Some("<svg><g>".to_owned()),
        content_hash: None,
        width_px: None,
        height_px: None,
        joints: Vec::new(),
        variants: BTreeMap::new(),
        card_mode: false,
    };
    assert!(matches!(
        load_puppet_2d(&broken_spec, &dir),
        Err(GeomError::InvalidAsset { .. })
    ));

    remove_temp_dir(&dir);
}

#[test]
fn explicit_user_font_hashes_deterministically_into_font_blake3() {
    let dir = make_temp_dir("explicit-font");
    let font_path = dir.join("Inter-User.ttf");
    let font_bytes = rostra_geom::EMBEDDED_LATIN_FONT_BYTES;
    assert!(
        font_bytes.len() < 300 * 1024,
        "embedded font must be < 300KB, got {} bytes",
        font_bytes.len()
    );
    if let Err(err) = fs::write(&font_path, font_bytes) {
        panic!("write font: {err}");
    }
    let expected_blake3 = blake3::hash(font_bytes).to_hex().to_string();

    let registry = FontRegistry::new(&[]);
    let r1 = match registry.resolve_text("Hello Rostra 2026!", None, Some(&font_path), true) {
        Ok(r) => r,
        Err(err) => panic!("expected explicit font resolution to succeed: {err}"),
    };
    let r2 = match registry.resolve_text("Hello Rostra 2026!", None, Some(&font_path), true) {
        Ok(r) => r,
        Err(err) => panic!("expected deterministic second resolution: {err}"),
    };
    assert_eq!(r1, r2);
    assert_eq!(r1.font_blake3, expected_blake3);
    assert!(!r1.fell_back_to_os);
    assert_eq!(r1.missing_glyphs, 0);
    assert_eq!(r1.resolved_family, "Inter");

    let missing_path = dir.join("missing.ttf");
    assert!(matches!(
        registry.resolve_text("Hello", None, Some(&missing_path), true),
        Err(GeomError::EnvFont {
            code: "RST-ENV-003",
            ..
        })
    ));

    remove_temp_dir(&dir);
}

#[test]
fn latin_text_without_user_font_uses_embedded_latin_font() {
    let registry = FontRegistry::new(&[]);
    let report = match registry.resolve_text("Hello, world! Café — 2026", None, None, true) {
        Ok(r) => r,
        Err(err) => panic!("expected embedded Latin font to cover Latin text: {err}"),
    };
    assert_eq!(report.resolved_family, "Inter");
    assert!(!report.fell_back_to_os);
    assert_eq!(report.missing_glyphs, 0);
    assert_eq!(
        report.font_blake3,
        blake3::hash(rostra_geom::EMBEDDED_LATIN_FONT_BYTES)
            .to_hex()
            .to_string()
    );
}

#[test]
fn cjk_text_without_user_font_falls_back_or_reports_missing_and_fails_strict_env() {
    let registry = FontRegistry::new(&[]);
    let normal = match registry.resolve_text("你好世界", None, None, false) {
        Ok(r) => r,
        Err(err) => panic!("normal mode must not fail closed for CJK fallback: {err}"),
    };
    assert!(
        normal.fell_back_to_os || normal.missing_glyphs > 0,
        "expected OS fallback or missing glyphs for CJK without user font: {normal:?}"
    );
    assert!(matches!(
        registry.resolve_text("你好世界", None, None, true),
        Err(GeomError::EnvFont {
            code: "RST-ENV-003",
            ..
        })
    ));

    // Minimal environment with OS fallback disabled must deterministically report missing glyphs.
    let minimal = FontRegistry::with_options(&[], false);
    let min_report = match minimal.resolve_text("你好世界", None, None, false) {
        Ok(r) => r,
        Err(err) => panic!("minimal normal mode must succeed with missing count: {err}"),
    };
    assert!(!min_report.fell_back_to_os);
    assert_eq!(min_report.missing_glyphs, 4);
    assert!(matches!(
        minimal.resolve_text("你好世界", None, None, true),
        Err(GeomError::EnvFont {
            code: "RST-ENV-003",
            ..
        })
    ));
}

#[test]
fn font_dirs_and_typography_helper_and_unknown_family_strict_env() {
    let dir = make_temp_dir("font-dirs");
    let font_path = dir.join("Inter-Regular.ttf");
    if let Err(err) = fs::write(&font_path, rostra_geom::EMBEDDED_LATIN_FONT_BYTES) {
        panic!("write font: {err}");
    }
    let expected_blake3 = blake3::hash(rostra_geom::EMBEDDED_LATIN_FONT_BYTES)
        .to_hex()
        .to_string();

    let registry = FontRegistry::new(std::slice::from_ref(&dir));
    let report = match registry.resolve_text("Rostra Studio", Some("Inter"), None, true) {
        Ok(r) => r,
        Err(err) => panic!("expected font_dirs match: {err}"),
    };
    assert_eq!(report.resolved_family, "Inter");
    assert_eq!(report.font_blake3, expected_blake3);
    assert!(!report.fell_back_to_os);
    assert_eq!(report.missing_glyphs, 0);

    let typo = TypographyAsset {
        id: "title".to_owned(),
        text: "Title".to_owned(),
        font_family: Some("Inter".to_owned()),
        font_path: None,
        font_size_px: Some(48.0),
        color: None,
        backing_color: None,
        card_mode: false,
        content_hash: None,
    };
    let typo_report = match registry.resolve_typography(&typo, &dir, true) {
        Ok(r) => r,
        Err(err) => panic!("expected typography resolution: {err}"),
    };
    assert_eq!(typo_report.resolved_family, "Inter");

    assert!(matches!(
        registry.resolve_text("Hello", Some("NonExistentFontXYZ"), None, true),
        Err(GeomError::EnvFont {
            code: "RST-ENV-003",
            ..
        })
    ));

    remove_temp_dir(&dir);
}

#[test]
fn puppet_2d_apply_slot_variants_toggles_only_selected_layer_per_slot() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120" width="120" height="120">
  <g id="body" data-part="body"><rect x="20" y="20" width="80" height="80" fill="#334155"/></g>
  <g id="mouth_a" data-layer="mouth_a"><rect x="40" y="70" width="40" height="8" fill="#ef4444"/></g>
  <g id="mouth_b" data-layer="mouth_b"><rect x="40" y="70" width="40" height="8" fill="#2563eb"/></g>
</svg>"##;
    let spec = Puppet2dAsset {
        id: "slot_puppet".to_owned(),
        svg_path: None,
        inline_svg: Some(svg.to_owned()),
        content_hash: None,
        width_px: Some(120.0),
        height_px: Some(120.0),
        joints: Vec::new(),
        variants: BTreeMap::from([(
            "mouth".to_owned(),
            vec!["mouth_a".to_owned(), "mouth_b".to_owned()],
        )]),
        card_mode: false,
    };
    let mut scene = load_puppet_2d(&spec, &std::env::temp_dir())
        .unwrap_or_else(|e| panic!("failed to load slot puppet: {e}"));
    scene
        .apply_slot_variants(&BTreeMap::from([(
            "mouth".to_owned(),
            "mouth_b".to_owned(),
        )]))
        .unwrap_or_else(|e| panic!("apply_slot_variants failed: {e}"));

    let visible_of = |layer: &str| {
        scene
            .parts
            .iter()
            .find(|p| p.id == layer || p.data_layer.as_deref() == Some(layer))
            .map(|p| p.visible)
    };
    assert_eq!(visible_of("body"), Some(true));
    assert_eq!(visible_of("mouth_a"), Some(false));
    assert_eq!(visible_of("mouth_b"), Some(true));
}
