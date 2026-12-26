use std::collections::BTreeSet;
use std::sync::OnceLock;

use jsonschema::Validator;
use serde_json::Value;

use crate::error::IrError;
use crate::scene::{SCHEMA_VERSION, SceneIr};

/// Embedded JSON Schema (Draft 2020-12) for `rostra.scene.json` v1.
pub const SCENE_SCHEMA_V1_JSON: &str = r#"{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "Rostra Scene IR v1",
  "type": "object",
  "required": ["schemaVersion", "project", "shots"],
  "properties": {
    "schemaVersion": { "const": "1.0" },
    "project": {
      "type": "object",
      "required": ["name"],
      "properties": {
        "name": { "type": "string", "minLength": 1 },
        "profile": {
          "enum": ["short-vertical", "cinematic-16x9", "product-showcase", "control-pack"]
        },
        "seed": { "type": "integer", "minimum": 0 },
        "fps": { "type": "integer", "minimum": 1, "maximum": 120 },
        "resolution": {
          "type": "array",
          "items": { "type": "integer", "minimum": 1 },
          "minItems": 2,
          "maxItems": 2
        },
        "pixelsPerUnit": { "type": "number", "exclusiveMinimum": 0 },
        "audioTrack": { "type": ["string", "null"] },
        "fontDirs": { "type": "array", "items": { "type": "string" } }
      }
    },
    "look": {
      "type": "object",
      "properties": {
        "preset": { "enum": ["toon-clean", "toon-editorial", "minimal-pbr"] },
        "toneMapping": { "enum": ["agx", "linear", "reinhard"] },
        "lighting": { "enum": ["studio-three-point", "soft-daylight", "rim-dramatic", "flat"] },
        "backgroundColor": { "type": ["string", "null"] },
        "outline": {
          "type": "object",
          "properties": {
            "enabled": { "type": "boolean" },
            "widthPx": { "type": "number", "minimum": 0 },
            "color": { "type": "string" }
          }
        }
      }
    },
    "assets": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["id", "type"],
        "properties": {
          "id": { "type": "string", "minLength": 1 },
          "type": {
            "enum": [
              "parametric_3d",
              "stylized_humanoid",
              "gltf_vrm",
              "puppet_2d",
              "vector_2d",
              "typography"
            ]
          }
        }
      }
    },
    "cast": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["actorId", "assetId", "heightMeters"],
        "properties": {
          "actorId": { "type": "string", "minLength": 1 },
          "assetId": { "type": "string", "minLength": 1 },
          "heightMeters": { "type": "number", "exclusiveMinimum": 0 },
          "maskColorHex": { "type": ["string", "null"] },
          "allowedCostumes": { "type": "array", "items": { "type": "string" } }
        }
      }
    },
    "constraints": {
      "type": "array",
      "items": {
        "type": "object",
        "required": ["type"],
        "properties": {
          "type": {
            "enum": [
              "on_ground",
              "on_top_of",
              "attach_to",
              "face_target",
              "frame_subject",
              "keep_clearance",
              "avoid_occlusion"
            ]
          }
        }
      }
    },
    "shots": {
      "type": "array",
      "minItems": 1,
      "items": {
        "type": "object",
        "required": ["id", "camera"],
        "properties": {
          "id": { "type": "string", "minLength": 1 },
          "durationFrames": { "type": "integer", "minimum": 1 },
          "audioCueStartMs": { "type": "integer", "minimum": 0 },
          "audioCueEndMs": { "type": "integer", "minimum": 1 },
          "scale": { "enum": ["ecu", "cu", "mcu", "ms", "ws"] },
          "primarySubject": { "type": ["string", "null"] },
          "allowAxisCross": { "type": "boolean" },
          "camera": {
            "type": "object",
            "properties": {
              "mode": {
                "enum": ["static", "dolly", "pan", "orbit", "arc", "auto_frame", "orthographic"]
              },
              "fovDeg": { "type": "number", "exclusiveMinimum": 0, "exclusiveMaximum": 180 }
            }
          },
          "stage": {
            "type": "array",
            "items": {
              "type": "object",
              "required": ["entityId"],
              "properties": {
                "entityId": { "type": "string", "minLength": 1 }
              }
            }
          }
        }
      }
    },
    "outputs": {
      "type": "object",
      "properties": {
        "beauty": {
          "type": "object",
          "properties": {
            "format": { "type": "string" },
            "path": { "type": "string" }
          }
        },
        "controlPack": {
          "type": "object",
          "properties": {
            "enabled": { "type": "boolean" },
            "dir": { "type": "string" },
            "channels": { "type": "array", "items": { "type": "string" } }
          }
        }
      }
    },
    "exemptPairs": {
      "type": "array",
      "items": {
        "type": "array",
        "items": { "type": "string" },
        "minItems": 2,
        "maxItems": 2
      }
    }
  }
}"#;

static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();

fn validator() -> Result<&'static Validator, IrError> {
    let compiled = VALIDATOR.get_or_init(|| {
        let schema_value: Value = serde_json::from_str(SCENE_SCHEMA_V1_JSON)
            .map_err(|err| format!("internal schema JSON error: {err}"))?;
        jsonschema::validator_for(&schema_value)
            .map_err(|err| format!("internal schema compile error: {err}"))
    });
    compiled.as_ref().map_err(|msg| IrError::parse(msg.clone()))
}

/// Validate a parsed JSON value against the embedded Scene IR v1 JSON Schema.
pub fn validate_scene_value(value: &Value) -> Result<(), IrError> {
    let version = value.get("schemaVersion").and_then(Value::as_str);
    if version != Some(SCHEMA_VERSION) {
        return Err(IrError::parse(format!(
            "unsupported schemaVersion {:?}; expected \"{}\"",
            version, SCHEMA_VERSION
        )));
    }
    let errors: Vec<String> = validator()?
        .iter_errors(value)
        .take(8)
        .map(|err| err.to_string())
        .collect();
    if !errors.is_empty() {
        return Err(IrError::parse(format!(
            "scene schema validation failed: {}",
            errors.join("; ")
        )));
    }
    Ok(())
}

/// Parse and validate a declarative `rostra.scene.json` string into [`SceneIr`].
pub fn parse_scene_json(input: &str) -> Result<SceneIr, IrError> {
    let value: Value = serde_json::from_str(input)
        .map_err(|err| IrError::parse(format!("malformed scene JSON: {err}")))?;
    validate_scene_value(&value)?;
    let scene: SceneIr = serde_json::from_value(value)
        .map_err(|err| IrError::parse(format!("invalid scene IR fields: {err}")))?;
    validate_semantics(&scene)?;
    Ok(scene)
}

fn validate_semantics(scene: &SceneIr) -> Result<(), IrError> {
    if scene.shots.is_empty() {
        return Err(IrError::parse("scene must contain at least one shot"));
    }
    if !scene.project.pixels_per_unit.is_finite() || scene.project.pixels_per_unit <= 0.0 {
        return Err(IrError::parse(
            "project.pixelsPerUnit must be finite and > 0",
        ));
    }
    let mut asset_ids = BTreeSet::new();
    for asset in &scene.assets {
        if !asset_ids.insert(asset.id()) {
            return Err(IrError::parse(format!(
                "duplicate asset id '{}'",
                asset.id()
            )));
        }
    }
    let mut actor_ids = BTreeSet::new();
    for member in &scene.cast {
        if !actor_ids.insert(member.actor_id.as_str()) {
            return Err(IrError::parse(format!(
                "duplicate cast actorId '{}'",
                member.actor_id
            )));
        }
    }
    let mut shot_ids = BTreeSet::new();
    for shot in &scene.shots {
        if !shot_ids.insert(shot.id.as_str()) {
            return Err(IrError::parse(format!("duplicate shot id '{}'", shot.id)));
        }
        let has_frames = shot.duration_frames.is_some_and(|d| d > 0);
        let has_cue = match (shot.audio_cue_start_ms, shot.audio_cue_end_ms) {
            (Some(s), Some(e)) => e > s,
            _ => false,
        };
        if !has_frames && !has_cue {
            return Err(IrError::parse(format!(
                "shot '{}' must define durationFrames > 0 or audioCueEndMs > audioCueStartMs",
                shot.id
            )));
        }
    }
    Ok(())
}
