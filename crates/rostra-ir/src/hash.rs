use std::collections::{BTreeMap, BTreeSet};

use crate::timeline::EvaluatedFrame;

/// Environment and renderer context mixed into each frame's `BLAKE3` cache key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameHashContext {
    pub font_hashes: BTreeMap<String, String>,
    pub adapter_id: String,
    pub render_backend: String,
    pub engine_version: String,
}

fn hash_str(hasher: &mut blake3::Hasher, value: &str) {
    hasher.update(&(value.len() as u64).to_le_bytes());
    hasher.update(value.as_bytes());
}

fn hash_f32(hasher: &mut blake3::Hasher, value: f32) {
    let bits = if value == 0.0 {
        0.0f32.to_bits()
    } else {
        value.to_bits()
    };
    hasher.update(&bits.to_le_bytes());
}

fn hash_opt_str(hasher: &mut blake3::Hasher, value: Option<&str>) {
    match value {
        Some(s) => {
            hasher.update(&[1]);
            hash_str(hasher, s);
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

/// Compute a canonical 64-char hex `BLAKE3` digest for an evaluated frame and render context.
pub fn compute_frame_hash(frame: &EvaluatedFrame, ctx: &FrameHashContext) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"rostra-frame-v1\0");

    // Runtime context
    hash_str(&mut hasher, &ctx.engine_version);
    hash_str(&mut hasher, &ctx.render_backend);
    hash_str(&mut hasher, &ctx.adapter_id);
    hasher.update(&(ctx.font_hashes.len() as u64).to_le_bytes());
    for (font, digest) in &ctx.font_hashes {
        hash_str(&mut hasher, font);
        hash_str(&mut hasher, digest);
    }

    // Timing & framing header
    hasher.update(&frame.frame.to_le_bytes());
    hash_str(&mut hasher, &frame.shot_id);
    hasher.update(&frame.local_frame.to_le_bytes());
    hasher.update(&frame.fps.to_le_bytes());
    hasher.update(&frame.resolution[0].to_le_bytes());
    hasher.update(&frame.resolution[1].to_le_bytes());
    hash_f32(&mut hasher, frame.pixels_per_unit);
    hasher.update(&frame.noise_seed.to_le_bytes());

    // Look & lighting
    hash_str(&mut hasher, &format!("{:?}", frame.look.preset));
    hash_str(&mut hasher, &format!("{:?}", frame.look.tone_mapping));
    hash_str(&mut hasher, &format!("{:?}", frame.look.lighting));
    hash_opt_str(&mut hasher, frame.look.background_color.as_deref());
    hasher.update(&[u8::from(frame.look.outline.enabled)]);
    hash_f32(&mut hasher, frame.look.outline.width_px);
    hash_str(&mut hasher, &frame.look.outline.color);

    // Only hash assets referenced by this frame so local edits elsewhere preserve cache hits.
    let mut referenced_assets = BTreeSet::new();
    for entity in frame.entities.values() {
        referenced_assets.insert(entity.asset_id.as_str());
    }
    for cap in &frame.active_captions {
        if let Some(id) = &cap.asset_id {
            referenced_assets.insert(id.as_str());
        }
    }
    hasher.update(&(referenced_assets.len() as u64).to_le_bytes());
    for id in referenced_assets {
        hash_str(&mut hasher, id);
        hash_opt_str(&mut hasher, frame.asset_hashes.get(id).map(String::as_str));
    }

    // Mask palette colors resolved for this frame
    hasher.update(&(frame.mask_colors.len() as u64).to_le_bytes());
    for (id, color) in &frame.mask_colors {
        hash_str(&mut hasher, id);
        hash_str(&mut hasher, color);
    }

    // Entities (sorted by BTreeMap key)
    hasher.update(&(frame.entities.len() as u64).to_le_bytes());
    for (id, e) in &frame.entities {
        hash_str(&mut hasher, id);
        hash_str(&mut hasher, &e.asset_id);
        hash_opt_str(&mut hasher, e.actor_id.as_deref());
        hasher.update(&[e.visible as u8]);
        for v in e.position.to_array() {
            hash_f32(&mut hasher, v);
        }
        for v in e.rotation.to_array() {
            hash_f32(&mut hasher, v);
        }
        for v in e.scale.to_array() {
            hash_f32(&mut hasher, v);
        }
        hasher.update(&(e.bone_rotations.len() as u64).to_le_bytes());
        for (bone, q) in &e.bone_rotations {
            hash_str(&mut hasher, bone);
            for v in q.to_array() {
                hash_f32(&mut hasher, v);
            }
        }
        hasher.update(&(e.expressions.len() as u64).to_le_bytes());
        for (expr, w) in &e.expressions {
            hash_str(&mut hasher, expr);
            hash_f32(&mut hasher, *w);
        }
        hasher.update(&(e.variants.len() as u64).to_le_bytes());
        for (slot, val) in &e.variants {
            hash_str(&mut hasher, slot);
            hash_str(&mut hasher, val);
        }
    }

    // Camera
    hash_str(&mut hasher, &format!("{:?}", frame.camera.mode));
    for v in frame.camera.position.to_array() {
        hash_f32(&mut hasher, v);
    }
    for v in frame.camera.target.to_array() {
        hash_f32(&mut hasher, v);
    }
    for v in frame.camera.up.to_array() {
        hash_f32(&mut hasher, v);
    }
    hash_f32(&mut hasher, frame.camera.fov_deg);
    match frame.camera.ortho_height {
        Some(h) => {
            hasher.update(&[1]);
            hash_f32(&mut hasher, h);
        }
        None => {
            hasher.update(&[0]);
        }
    }
    hash_f32(&mut hasher, frame.camera.depth_range[0]);
    hash_f32(&mut hasher, frame.camera.depth_range[1]);

    // Visemes, captions, and active actions
    hasher.update(&(frame.active_visemes.len() as u64).to_le_bytes());
    for (ent, cues) in &frame.active_visemes {
        hash_str(&mut hasher, ent);
        hasher.update(&(cues.len() as u64).to_le_bytes());
        for (phoneme, w) in cues {
            hash_str(&mut hasher, phoneme);
            hash_f32(&mut hasher, *w);
        }
    }
    hasher.update(&(frame.active_captions.len() as u64).to_le_bytes());
    for cap in &frame.active_captions {
        hash_str(&mut hasher, &cap.text);
        hash_opt_str(&mut hasher, cap.asset_id.as_deref());
    }
    hasher.update(&(frame.active_actions.len() as u64).to_le_bytes());
    for (ent, clips) in &frame.active_actions {
        hash_str(&mut hasher, ent);
        hasher.update(&(clips.len() as u64).to_le_bytes());
        for clip in clips {
            hash_str(&mut hasher, &format!("{:?}", clip.primitive));
            hasher.update(&clip.start_frame.to_le_bytes());
            hasher.update(&clip.end_frame.to_le_bytes());
            hash_f32(&mut hasher, clip.weight);
            hash_opt_str(&mut hasher, clip.target_id.as_deref());
            hash_f32(&mut hasher, clip.speed);
        }
    }

    hasher.finalize().to_hex().to_string()
}
