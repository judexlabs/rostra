use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use rostra_geom::{EMBEDDED_LATIN_FONT_BYTES, FontRegistry, load_puppet_2d};
use rostra_ir::Puppet2dAsset;

fn make_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "rostra-geom-fix-{label}-{}-{nanos}",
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

fn read_u16(buf: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([buf[off], buf[off + 1]])
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn write_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_be_bytes());
}

fn write_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_be_bytes());
}

fn find_table(sfnt: &[u8], tag: &[u8; 4]) -> Option<(usize, usize)> {
    let num_tables = read_u16(sfnt, 4) as usize;
    for i in 0..num_tables {
        let rec = 12 + i * 16;
        if &sfnt[rec..rec + 4] == tag {
            return Some((
                read_u32(sfnt, rec + 8) as usize,
                read_u32(sfnt, rec + 12) as usize,
            ));
        }
    }
    None
}

fn rename_inter_utf16(sfnt: &mut [u8], new_five_ascii: &[u8; 5]) {
    let old = [0x00, b'I', 0x00, b'n', 0x00, b't', 0x00, b'e', 0x00, b'r'];
    let repl = [
        0x00,
        new_five_ascii[0],
        0x00,
        new_five_ascii[1],
        0x00,
        new_five_ascii[2],
        0x00,
        new_five_ascii[3],
        0x00,
        new_five_ascii[4],
    ];
    let Some((name_off, name_len)) = find_table(sfnt, b"name") else {
        panic!("font missing name table");
    };
    let slice = &mut sfnt[name_off..name_off + name_len];
    let mut i = 0;
    while i + old.len() <= slice.len() {
        if slice[i..i + old.len()] == old {
            slice[i..i + old.len()].copy_from_slice(&repl);
            i += old.len();
        } else {
            i += 1;
        }
    }
}

/// Remove codepoint `target` from all format-4 cmap subtables (mutating only existing bytes).
fn strip_codepoint_cmap4(sfnt: &mut [u8], target: u16) {
    let Some((cmap_off, _)) = find_table(sfnt, b"cmap") else {
        panic!("font missing cmap table");
    };
    let num_sub = read_u16(sfnt, cmap_off + 2) as usize;
    let mut patched = 0usize;
    for i in 0..num_sub {
        let sub_off = cmap_off + read_u32(sfnt, cmap_off + 4 + i * 8 + 4) as usize;
        if read_u16(sfnt, sub_off) != 4 {
            continue;
        }
        let seg_count = (read_u16(sfnt, sub_off + 6) / 2) as usize;
        let end_off = sub_off + 14;
        let start_off = end_off + seg_count * 2 + 2;
        let delta_off = start_off + seg_count * 2;
        let range_off = delta_off + seg_count * 2;
        for s in 0..seg_count {
            let start = read_u16(sfnt, start_off + s * 2);
            let end = read_u16(sfnt, end_off + s * 2);
            if !(start..=end).contains(&target) {
                continue;
            }
            let ro = read_u16(sfnt, range_off + s * 2) as usize;
            if ro != 0 {
                let entry_off = range_off + s * 2 + ro + (target - start) as usize * 2;
                write_u16(sfnt, entry_off, 0);
                patched += 1;
            } else if start == end {
                let delta = (0u16).wrapping_sub(target);
                write_u16(sfnt, delta_off + s * 2, delta);
                patched += 1;
            }
        }
    }
    assert!(patched > 0, "expected to strip U+{target:04X} from cmap4");
}

/// Pack two standalone SFNT TTF buffers into a valid `ttcf` v1.0 TrueType Collection.
fn build_ttc(face0: &[u8], face1: &[u8]) -> Vec<u8> {
    let hdr_len = 12 + 4 * 2;
    let face0_off = hdr_len;
    let face1_off = hdr_len + face0.len();
    let mut out = vec![0u8; hdr_len + face0.len() + face1.len()];
    out[0..4].copy_from_slice(b"ttcf");
    write_u32(&mut out, 4, 0x0001_0000);
    write_u32(&mut out, 8, 2);
    write_u32(&mut out, 12, face0_off as u32);
    write_u32(&mut out, 16, face1_off as u32);
    out[face0_off..face0_off + face0.len()].copy_from_slice(face0);
    out[face1_off..face1_off + face1.len()].copy_from_slice(face1);

    for (base, src) in [(face0_off, face0), (face1_off, face1)] {
        let num_tables = read_u16(src, 4) as usize;
        for i in 0..num_tables {
            let rec = base + 12 + i * 16;
            let old_off = read_u32(src, 12 + i * 16 + 8) as usize;
            write_u32(&mut out, rec + 8, (base + old_off) as u32);
        }
    }
    out
}

#[test]
fn collinear_path_and_container_colliders_match_bounds_px_center() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 300" width="200" height="300">
  <g data-part="mouth_group">
    <g data-layer="mouth_neutral">
      <path d="M 85 88 L 115 88" stroke="#18181b" stroke-width="3" fill="none"/>
    </g>
  </g>
</svg>"##;
    let spec = Puppet2dAsset {
        id: "collinear".to_owned(),
        svg_path: None,
        inline_svg: Some(svg.to_owned()),
        content_hash: None,
        width_px: Some(200.0),
        height_px: Some(300.0),
        joints: Vec::new(),
        variants: BTreeMap::new(),
        card_mode: false,
    };
    let scene = match load_puppet_2d(&spec, &std::env::temp_dir()) {
        Ok(s) => s,
        Err(err) => panic!("load puppet failed: {err}"),
    };

    for key in ["mouth_neutral", "mouth_group"] {
        let collider = scene
            .colliders_2d
            .iter()
            .find(|c| c.data_layer.as_deref() == Some(key) || c.data_part.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("missing collider for {key}: {:?}", scene.colliders_2d));
        let local_aabb = collider.shape.compute_local_aabb();
        let shape_cx = (local_aabb.mins.x + local_aabb.maxs.x) * 0.5;
        let shape_cy = (local_aabb.mins.y + local_aabb.maxs.y) * 0.5;
        let expected_cx = (collider.bounds_px[0] + collider.bounds_px[2]) * 0.5;
        let expected_cy = (collider.bounds_px[1] + collider.bounds_px[3]) * 0.5;
        assert!(
            (shape_cx - expected_cx).abs() < 1e-3 && (shape_cy - expected_cy).abs() < 1e-3,
            "{key} shape center ({shape_cx}, {shape_cy}) != bounds_px center ({expected_cx}, {expected_cy})"
        );
        assert!(
            local_aabb.mins.x <= collider.bounds_px[0] + 1e-3
                && local_aabb.maxs.x >= collider.bounds_px[2] - 1e-3
                && local_aabb.mins.y <= collider.bounds_px[1] + 1e-3
                && local_aabb.maxs.y >= collider.bounds_px[3] - 1e-3,
            "{key} local aabb {local_aabb:?} does not enclose bounds_px {:?}",
            collider.bounds_px
        );
    }
}

#[test]
fn parent_variant_toggle_propagates_to_nested_descendants_and_restores() {
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200" width="200" height="200">
  <g data-layer="mouth_open">
    <path d="M 70 100 L 130 100 L 100 140 Z" fill="#7f1d1d"/>
    <path d="M 80 102 L 120 102" stroke="#ffffff" stroke-width="2" visibility="hidden"/>
    <g data-part="tongue">
      <path d="M 86 122 L 114 122 L 100 138 Z" fill="#f43f5e"/>
      <g data-layer="tongue_tip">
        <circle cx="100" cy="134" r="4" fill="#fda4af"/>
      </g>
    </g>
  </g>
  <g data-layer="mouth_closed">
    <path d="M 75 110 L 125 110" stroke="#18181b" stroke-width="3" fill="none"/>
  </g>
</svg>"##;
    let mut variants = BTreeMap::new();
    variants.insert("open".to_owned(), vec!["mouth_open".to_owned()]);
    variants.insert("closed".to_owned(), vec!["mouth_closed".to_owned()]);
    let spec = Puppet2dAsset {
        id: "nested_mouth".to_owned(),
        svg_path: None,
        inline_svg: Some(svg.to_owned()),
        content_hash: None,
        width_px: Some(200.0),
        height_px: Some(200.0),
        joints: Vec::new(),
        variants,
        card_mode: false,
    };
    let mut scene = match load_puppet_2d(&spec, &std::env::temp_dir()) {
        Ok(s) => s,
        Err(err) => panic!("load puppet failed: {err}"),
    };

    if let Err(err) = scene.apply_variant("closed") {
        panic!("apply_variant('closed') failed: {err}");
    }
    for key in ["mouth_open", "tongue", "tongue_tip"] {
        let part = scene
            .parts
            .iter()
            .find(|p| p.id == key)
            .unwrap_or_else(|| panic!("missing part {key}"));
        assert!(!part.visible, "{key} must be hidden when parent is off");
        assert!(
            part.paths.iter().all(|p| !p.visible),
            "{key} paths must be hidden when parent is off"
        );
    }
    let closed = scene
        .parts
        .iter()
        .find(|p| p.id == "mouth_closed")
        .unwrap_or_else(|| panic!("missing mouth_closed"));
    assert!(closed.visible);
    assert!(closed.paths.iter().all(|p| p.visible));

    if let Err(err) = scene.apply_variant("open") {
        panic!("apply_variant('open') failed: {err}");
    }
    for key in ["tongue", "tongue_tip"] {
        let part = scene
            .parts
            .iter()
            .find(|p| p.id == key)
            .unwrap_or_else(|| panic!("missing part {key}"));
        assert!(part.visible, "{key} must be restored when parent is on");
        assert!(
            part.paths.iter().all(|p| p.visible),
            "{key} authored-visible paths must be restored when parent is on"
        );
    }
    let open = scene
        .parts
        .iter()
        .find(|p| p.id == "mouth_open")
        .unwrap_or_else(|| panic!("missing mouth_open"));
    assert!(open.visible);
    assert!(open.paths[0].visible);
    assert!(
        !open.paths[1].visible,
        "visibility='hidden' authored path must remain hidden after restore"
    );
}

#[test]
fn multi_face_ttc_selects_requested_face_instead_of_face_zero() {
    let mut face0 = EMBEDDED_LATIN_FONT_BYTES.to_vec();
    rename_inter_utf16(&mut face0, b"Alpha");
    // U+00E9 ('é') or U+2014 ('—') — strip whichever standalone format-4 entry exists.
    // Check U+2014 ('—') first using Inter-Regular.ttf layout.
    strip_codepoint_cmap4(&mut face0, 0x2014);

    let mut face1 = EMBEDDED_LATIN_FONT_BYTES.to_vec();
    rename_inter_utf16(&mut face1, b"BetaX");

    let ttc_bytes = build_ttc(&face0, &face1);
    let expected_hash = blake3::hash(&ttc_bytes).to_hex().to_string();
    let dir = make_temp_dir("ttc");
    let ttc_path = dir.join("multi.ttc");
    if let Err(err) = fs::write(&ttc_path, &ttc_bytes) {
        panic!("write ttc: {err}");
    }

    let minimal = FontRegistry::with_options(&[], false);
    let r0 = match minimal.resolve_text("Hi — ok", Some("Alpha"), Some(&ttc_path), false) {
        Ok(r) => r,
        Err(err) => panic!("resolve face 0 in minimal env failed: {err}"),
    };
    assert_eq!(r0.resolved_family, "Alpha");
    assert!(!r0.fell_back_to_os);
    assert_eq!(r0.missing_glyphs, 1);

    let registry = FontRegistry::new(&[]);
    let r0_os = match registry.resolve_text("Hi — ok", Some("Alpha"), Some(&ttc_path), false) {
        Ok(r) => r,
        Err(err) => panic!("resolve face 0 with OS fallback failed: {err}"),
    };
    assert!(r0_os.fell_back_to_os || r0_os.missing_glyphs == 1);
    assert!(matches!(
        registry.resolve_text("Hi — ok", Some("Alpha"), Some(&ttc_path), true),
        Err(rostra_geom::GeomError::EnvFont {
            code: "RST-ENV-003",
            ..
        })
    ));

    let r1 = match registry.resolve_text("Hi — ok", Some("BetaX"), Some(&ttc_path), true) {
        Ok(r) => r,
        Err(err) => {
            panic!("expected face 1 ('BetaX') to resolve cleanly without missing '—': {err}")
        }
    };
    assert_eq!(r1.resolved_family, "BetaX");
    assert_eq!(r1.font_blake3, expected_hash);
    assert!(!r1.fell_back_to_os);
    assert_eq!(r1.missing_glyphs, 0);

    let dir_registry = FontRegistry::new(std::slice::from_ref(&dir));
    let rd = match dir_registry.resolve_text("Hi — ok", Some("BetaX"), None, true) {
        Ok(r) => r,
        Err(err) => panic!("expected font_dirs ttc face 1 to resolve cleanly: {err}"),
    };
    assert_eq!(rd.resolved_family, "BetaX");
    assert_eq!(rd.font_blake3, expected_hash);
    assert!(!rd.fell_back_to_os);
    assert_eq!(rd.missing_glyphs, 0);

    remove_temp_dir(&dir);
}
