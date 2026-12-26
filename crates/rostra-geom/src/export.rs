//! Pure-Rust `.glb`, binary `.stl`, and `.obj` exporters guarded by watertight validation.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::json;

use crate::manifold::validate_watertight_manifold;
use crate::mesh::{GeomError, TriMesh, unit_face_normal_f64};

const GLB_MAGIC: u32 = 0x4654_6C67;
const GLB_VERSION: u32 = 2;
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;

fn ensure_watertight(mesh: &TriMesh) -> Result<(), GeomError> {
    if mesh.positions.is_empty() || mesh.indices.is_empty() {
        return Err(GeomError::EmptyMesh);
    }
    let report = validate_watertight_manifold(mesh);
    if !report.is_watertight {
        return Err(GeomError::NonManifold {
            op_node_id: "export".to_owned(),
            report,
        });
    }
    Ok(())
}

pub(crate) fn write_bytes(out: &Path, bytes: &[u8]) -> Result<(), GeomError> {
    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| GeomError::Io {
            path: parent.display().to_string(),
            message: e.to_string(),
        })?;
    }
    fs::write(out, bytes).map_err(|e| GeomError::Io {
        path: out.display().to_string(),
        message: e.to_string(),
    })
}

pub(crate) fn pad_to_4(buf: &mut Vec<u8>, byte: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(byte);
    }
}

/// Frame a glTF JSON document and binary payload into a 4-byte-aligned GLB v2 byte buffer.
pub(crate) fn pack_glb_bytes(
    gltf: &serde_json::Value,
    bin_raw: &[u8],
) -> Result<Vec<u8>, GeomError> {
    let mut json_bytes =
        serde_json::to_vec(gltf).map_err(|e| GeomError::Serialization(e.to_string()))?;
    pad_to_4(&mut json_bytes, 0x20);
    let mut bin = bin_raw.to_vec();
    pad_to_4(&mut bin, 0x00);

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let total_u32 = u32::try_from(total_len)
        .map_err(|_| GeomError::Serialization("glb output exceeds 4 GiB".to_owned()))?;
    let json_len_u32 = u32::try_from(json_bytes.len())
        .map_err(|_| GeomError::Serialization("glb json chunk exceeds 4 GiB".to_owned()))?;
    let bin_len_u32 = u32::try_from(bin.len())
        .map_err(|_| GeomError::Serialization("glb bin chunk exceeds 4 GiB".to_owned()))?;

    let mut bytes = Vec::with_capacity(total_len);
    bytes.extend_from_slice(&GLB_MAGIC.to_le_bytes());
    bytes.extend_from_slice(&GLB_VERSION.to_le_bytes());
    bytes.extend_from_slice(&total_u32.to_le_bytes());
    bytes.extend_from_slice(&json_len_u32.to_le_bytes());
    bytes.extend_from_slice(&CHUNK_JSON.to_le_bytes());
    bytes.extend_from_slice(&json_bytes);
    bytes.extend_from_slice(&bin_len_u32.to_le_bytes());
    bytes.extend_from_slice(&CHUNK_BIN.to_le_bytes());
    bytes.extend_from_slice(&bin);
    Ok(bytes)
}

/// Export a watertight mesh as a glTF 2.0 binary (`.glb`) without creating `out` on error.
pub fn export_glb(mesh: &TriMesh, out: &Path) -> Result<(), GeomError> {
    ensure_watertight(mesh)?;
    let (bmin, bmax) = mesh.bounds().ok_or(GeomError::EmptyMesh)?;

    let mut bin = Vec::new();
    let pos_offset = 0_usize;
    for p in &mesh.positions {
        for c in p {
            bin.extend_from_slice(&c.to_le_bytes());
        }
    }
    let pos_len = bin.len() - pos_offset;

    let norm_offset = bin.len();
    if mesh.normals.len() == mesh.positions.len() {
        for n in &mesh.normals {
            for c in n {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
    } else {
        for _ in 0..mesh.positions.len() {
            for c in [0.0_f32, 1.0, 0.0] {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
    }
    let norm_len = bin.len() - norm_offset;

    let uv_offset = bin.len();
    if mesh.uvs.len() == mesh.positions.len() {
        for uv in &mesh.uvs {
            for c in uv {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
    } else {
        for _ in 0..mesh.positions.len() {
            bin.extend_from_slice(&0.0_f32.to_le_bytes());
            bin.extend_from_slice(&0.0_f32.to_le_bytes());
        }
    }
    let uv_len = bin.len() - uv_offset;

    let idx_offset = bin.len();
    for idx in &mesh.indices {
        bin.extend_from_slice(&idx.to_le_bytes());
    }
    let idx_len = bin.len() - idx_offset;
    pad_to_4(&mut bin, 0x00);

    let gltf = json!({
        "asset": { "version": "2.0", "generator": "rostra-geom" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{
            "primitives": [{
                "attributes": { "POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2 },
                "indices": 3
            }]
        }],
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": [
            { "buffer": 0, "byteOffset": pos_offset, "byteLength": pos_len, "target": 34962 },
            { "buffer": 0, "byteOffset": norm_offset, "byteLength": norm_len, "target": 34962 },
            { "buffer": 0, "byteOffset": uv_offset, "byteLength": uv_len, "target": 34962 },
            { "buffer": 0, "byteOffset": idx_offset, "byteLength": idx_len, "target": 34963 }
        ],
        "accessors": [
            {
                "bufferView": 0,
                "componentType": 5126,
                "count": mesh.positions.len(),
                "type": "VEC3",
                "min": bmin,
                "max": bmax
            },
            {
                "bufferView": 1,
                "componentType": 5126,
                "count": mesh.positions.len(),
                "type": "VEC3"
            },
            {
                "bufferView": 2,
                "componentType": 5126,
                "count": mesh.positions.len(),
                "type": "VEC2"
            },
            {
                "bufferView": 3,
                "componentType": 5125,
                "count": mesh.indices.len(),
                "type": "SCALAR"
            }
        ]
    });

    let bytes = pack_glb_bytes(&gltf, &bin)?;
    write_bytes(out, &bytes)
}

/// Export a watertight mesh as binary STL (`84 + 50 * tri_count` bytes) without creating `out` on error.
pub fn export_stl_binary(mesh: &TriMesh, out: &Path) -> Result<(), GeomError> {
    ensure_watertight(mesh)?;
    let tri_count = mesh.triangle_count();
    let tri_u32 = u32::try_from(tri_count)
        .map_err(|_| GeomError::Serialization("stl triangle count exceeds u32::MAX".to_owned()))?;
    let mut bytes = Vec::with_capacity(84 + 50 * tri_count);
    let mut header = [0_u8; 80];
    let tag = b"rostra-geom binary STL";
    header[..tag.len()].copy_from_slice(tag);
    bytes.extend_from_slice(&header);
    bytes.extend_from_slice(&tri_u32.to_le_bytes());

    for chunk in mesh.indices.as_chunks::<3>().0 {
        let p0 = mesh.positions[chunk[0] as usize];
        let p1 = mesh.positions[chunk[1] as usize];
        let p2 = mesh.positions[chunk[2] as usize];
        let n = unit_face_normal_f64(
            [f64::from(p0[0]), f64::from(p0[1]), f64::from(p0[2])],
            [f64::from(p1[0]), f64::from(p1[1]), f64::from(p1[2])],
            [f64::from(p2[0]), f64::from(p2[1]), f64::from(p2[2])],
        )
        .map_or([0.0_f32, 0.0, 0.0], |(fnorm, _)| {
            [fnorm[0] as f32, fnorm[1] as f32, fnorm[2] as f32]
        });
        for v in [n, p0, p1, p2] {
            for c in v {
                bytes.extend_from_slice(&c.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0_u16.to_le_bytes());
    }
    write_bytes(out, &bytes)
}

/// Export a watertight mesh as Wavefront `.obj` text without creating `out` on error.
pub fn export_obj(mesh: &TriMesh, out: &Path) -> Result<(), GeomError> {
    ensure_watertight(mesh)?;
    let has_uv = mesh.uvs.len() == mesh.positions.len();
    let has_norm = mesh.normals.len() == mesh.positions.len();
    let mut text = String::from("# exported by rostra-geom\n");
    for p in &mesh.positions {
        writeln!(text, "v {} {} {}", p[0], p[1], p[2])
            .map_err(|e| GeomError::Serialization(e.to_string()))?;
    }
    if has_uv {
        for uv in &mesh.uvs {
            writeln!(text, "vt {} {}", uv[0], uv[1])
                .map_err(|e| GeomError::Serialization(e.to_string()))?;
        }
    }
    if has_norm {
        for n in &mesh.normals {
            writeln!(text, "vn {} {} {}", n[0], n[1], n[2])
                .map_err(|e| GeomError::Serialization(e.to_string()))?;
        }
    }
    for chunk in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [chunk[0] + 1, chunk[1] + 1, chunk[2] + 1];
        let write_res = match (has_uv, has_norm) {
            (true, true) => writeln!(text, "f {a}/{a}/{a} {b}/{b}/{b} {c}/{c}/{c}"),
            (true, false) => writeln!(text, "f {a}/{a} {b}/{b} {c}/{c}"),
            (false, true) => writeln!(text, "f {a}//{a} {b}//{b} {c}//{c}"),
            (false, false) => writeln!(text, "f {a} {b} {c}"),
        };
        write_res.map_err(|e| GeomError::Serialization(e.to_string()))?;
    }
    write_bytes(out, text.as_bytes())
}
