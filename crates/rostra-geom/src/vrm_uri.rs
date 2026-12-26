//! Sandbox-safe glTF 2.0 / GLB / VRM 1.0 URI resolution and in-memory asset decoding.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::mesh::GeomError;

const SEC_ERROR_CODE: &str = "RST-SEC-001";
const GLB_MAGIC: &[u8; 4] = b"glTF";
const GLB_JSON_CHUNK: u32 = 0x4E4F_534A;

/// Import a glTF/GLB document after validating every non-`data:` external URI with `resolve_uri`.
///
/// Embedded GLB chunks and `data:` URIs decode strictly in memory. External buffer and image URIs
/// are percent-decoded, scheme-checked, resolved through `resolve_uri`, and read strictly from the
/// canonicalized path returned by the resolver (zero direct filesystem reads inside `gltf`).
pub(crate) fn import_gltf_with_resolver<F>(
    path: &Path,
    mut resolve_uri: F,
) -> Result<
    (
        gltf::Document,
        Vec<gltf::buffer::Data>,
        Vec<gltf::image::Data>,
    ),
    GeomError,
>
where
    F: FnMut(&Path) -> Result<PathBuf, GeomError>,
{
    let raw = fs::read(path).map_err(|e| GeomError::Io {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    let parsed = gltf::Gltf::from_slice(&raw).map_err(|e| GeomError::GltfLoad {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;

    let has_any_uri = parsed
        .document
        .buffers()
        .any(|b| matches!(b.source(), gltf::buffer::Source::Uri(_)))
        || parsed
            .document
            .images()
            .any(|img| matches!(img.source(), gltf::image::Source::Uri { .. }));

    if !has_any_uri {
        let buffers = gltf::import_buffers(&parsed.document, None, parsed.blob).map_err(|e| {
            GeomError::GltfLoad {
                path: path.display().to_string(),
                message: e.to_string(),
            }
        })?;
        let images = gltf::import_images(&parsed.document, None, &buffers).map_err(|e| {
            GeomError::GltfLoad {
                path: path.display().to_string(),
                message: e.to_string(),
            }
        })?;
        return Ok((parsed.document, buffers, images));
    }

    let base = path.parent().unwrap_or_else(|| Path::new("."));
    let mut json = extract_json_root(&raw, path)?;
    let mut blob = parsed.blob;
    let mut all_buffers = Vec::new();

    for buf in parsed.document.buffers() {
        let bytes = match buf.source() {
            gltf::buffer::Source::Bin => blob.take().ok_or_else(|| GeomError::GltfLoad {
                path: path.display().to_string(),
                message: "missing GLB binary chunk".to_owned(),
            })?,
            gltf::buffer::Source::Uri(uri) if uri.starts_with("data:") => {
                decode_data_uri(uri, path)?
            }
            gltf::buffer::Source::Uri(uri) => {
                let resolved = resolve_external_uri(uri, base, &mut resolve_uri)?;
                fs::read(&resolved).map_err(|e| GeomError::Io {
                    path: resolved.display().to_string(),
                    message: e.to_string(),
                })?
            }
        };
        all_buffers.push(gltf::buffer::Data(bytes));
    }

    rewrite_uri_images(&mut json, &mut all_buffers, path, base, &mut resolve_uri)?;

    // Strip resolved/decoded `uri` strings from `buffers` so `gltf` never touches the filesystem.
    if let Some(bufs) = json.get_mut("buffers").and_then(Value::as_array_mut) {
        for buf in bufs {
            if let Some(obj) = buf.as_object_mut() {
                obj.remove("uri");
            }
        }
    }

    let root_bytes =
        serde_json::to_vec(&json).map_err(|e| GeomError::Serialization(e.to_string()))?;
    let root: gltf::json::Root =
        gltf::json::deserialize::from_slice(&root_bytes).map_err(|e| GeomError::GltfLoad {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    let doc = gltf::Document::from_json(root).map_err(|e| GeomError::GltfLoad {
        path: path.display().to_string(),
        message: e.to_string(),
    })?;
    let images =
        gltf::import_images(&doc, None, &all_buffers).map_err(|e| GeomError::GltfLoad {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
    Ok((doc, all_buffers, images))
}

fn rewrite_uri_images<F>(
    json: &mut Value,
    all_buffers: &mut Vec<gltf::buffer::Data>,
    doc_path: &Path,
    base: &Path,
    resolve_uri: &mut F,
) -> Result<(), GeomError>
where
    F: FnMut(&Path) -> Result<PathBuf, GeomError>,
{
    let img_count = json
        .get("images")
        .and_then(Value::as_array)
        .map_or(0, Vec::len);
    for idx in 0..img_count {
        let img_uri = json["images"][idx]
            .get("uri")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let Some(uri) = img_uri else {
            continue;
        };
        let (bytes, mime_hint) = if uri.starts_with("data:") {
            (decode_data_uri(&uri, doc_path)?, doc_path.to_path_buf())
        } else {
            let resolved = resolve_external_uri(&uri, base, resolve_uri)?;
            let data = fs::read(&resolved).map_err(|e| GeomError::Io {
                path: resolved.display().to_string(),
                message: e.to_string(),
            })?;
            (data, resolved)
        };
        let byte_len = bytes.len();
        let buf_idx = all_buffers.len();
        all_buffers.push(gltf::buffer::Data(bytes));

        if json.get("buffers").is_none() {
            json["buffers"] = json!([]);
        }
        if let Some(bufs) = json.get_mut("buffers").and_then(Value::as_array_mut) {
            bufs.push(json!({ "byteLength": byte_len }));
        }
        if json.get("bufferViews").is_none() {
            json["bufferViews"] = json!([]);
        }
        let view_idx = json
            .get("bufferViews")
            .and_then(Value::as_array)
            .map_or(0, Vec::len);
        if let Some(views) = json.get_mut("bufferViews").and_then(Value::as_array_mut) {
            views.push(json!({
                "buffer": buf_idx,
                "byteOffset": 0,
                "byteLength": byte_len,
            }));
        }
        let mime = infer_mime_type(&all_buffers[buf_idx].0, &mime_hint);
        if let Some(obj) = json["images"][idx].as_object_mut() {
            obj.remove("uri");
            obj.insert("bufferView".to_owned(), json!(view_idx));
            obj.entry("mimeType".to_owned())
                .or_insert_with(|| json!(mime));
        }
    }
    Ok(())
}

fn resolve_external_uri<F>(
    uri: &str,
    base: &Path,
    resolve_uri: &mut F,
) -> Result<PathBuf, GeomError>
where
    F: FnMut(&Path) -> Result<PathBuf, GeomError>,
{
    if uri.is_empty() || uri.contains('\0') || uri.contains('\\') || uri.contains(':') {
        return Err(sec_err(format!("disallowed external glTF URI '{uri}'")));
    }
    let decoded = percent_decode_uri(uri)?;
    if decoded.is_empty()
        || decoded.contains('\0')
        || decoded.contains('\\')
        || decoded.contains(':')
    {
        return Err(sec_err(format!("disallowed decoded glTF URI '{uri}'")));
    }
    resolve_uri(&base.join(&decoded))
}

fn percent_decode_uri(input: &str) -> Result<String, GeomError> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(sec_err(format!(
                    "malformed percent-encoding in URI '{input}'"
                )));
            }
            let hi = hex_nibble(bytes[i + 1])
                .ok_or_else(|| sec_err(format!("invalid hex escape in URI '{input}'")))?;
            let lo = hex_nibble(bytes[i + 2])
                .ok_or_else(|| sec_err(format!("invalid hex escape in URI '{input}'")))?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| sec_err(format!("non-UTF-8 glTF URI '{input}'")))
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn extract_json_root(raw: &[u8], path: &Path) -> Result<Value, GeomError> {
    let json_slice = if raw.starts_with(GLB_MAGIC) {
        if raw.len() < 20 {
            return Err(GeomError::GltfLoad {
                path: path.display().to_string(),
                message: "truncated GLB header".to_owned(),
            });
        }
        let chunk_len = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]) as usize;
        let chunk_type = u32::from_le_bytes([raw[16], raw[17], raw[18], raw[19]]);
        if chunk_type != GLB_JSON_CHUNK || raw.len() < 20 + chunk_len {
            return Err(GeomError::GltfLoad {
                path: path.display().to_string(),
                message: "invalid GLB JSON chunk".to_owned(),
            });
        }
        &raw[20..20 + chunk_len]
    } else {
        raw
    };
    serde_json::from_slice(json_slice).map_err(|e| GeomError::GltfLoad {
        path: path.display().to_string(),
        message: e.to_string(),
    })
}

fn infer_mime_type(bytes: &[u8], path: &Path) -> &'static str {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return "image/png";
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "image/jpeg";
    }
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        _ => "image/png",
    }
}

fn decode_data_uri(uri: &str, path: &Path) -> Result<Vec<u8>, GeomError> {
    let rest = uri.strip_prefix("data:").unwrap_or(uri);
    let Some((meta, payload)) = rest.split_once(',') else {
        return Err(GeomError::GltfLoad {
            path: path.display().to_string(),
            message: "malformed data URI".to_owned(),
        });
    };
    if meta.ends_with(";base64") {
        decode_base64(payload, path)
    } else {
        Ok(percent_decode_uri(payload)?.into_bytes())
    }
}

fn decode_base64(input: &str, path: &Path) -> Result<Vec<u8>, GeomError> {
    let filtered: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !filtered.len().is_multiple_of(4) {
        return Err(GeomError::GltfLoad {
            path: path.display().to_string(),
            message: "invalid base64 length in data URI".to_owned(),
        });
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((filtered.len() / 4) * 3);
    for chunk in filtered.as_chunks::<4>().0 {
        let (a, b) = (val(chunk[0]), val(chunk[1]));
        let (Some(a), Some(b)) = (a, b) else {
            return Err(GeomError::GltfLoad {
                path: path.display().to_string(),
                message: "invalid base64 byte in data URI".to_owned(),
            });
        };
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2]).ok_or_else(|| GeomError::GltfLoad {
                path: path.display().to_string(),
                message: "invalid base64 byte in data URI".to_owned(),
            })?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3]).ok_or_else(|| GeomError::GltfLoad {
                    path: path.display().to_string(),
                    message: "invalid base64 byte in data URI".to_owned(),
                })?;
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn sec_err(message: String) -> GeomError {
    GeomError::Security {
        code: SEC_ERROR_CODE,
        message,
    }
}
