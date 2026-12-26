//! Ten deterministic procedural humanoid action primitives and additive pose blending.

use std::f32::consts::TAU;

use glam::Quat;
use rostra_ir::{ActionClip, ActionPrimitive, euler_yxz_deg_to_quat};

use crate::humanoid::BonePoseMap;

fn set_deg(pose: &mut BonePoseMap, bone: &str, deg: [f32; 3]) {
    pose.insert(bone.to_owned(), euler_yxz_deg_to_quat(deg).normalize());
}

fn seed_phase(seed: u64) -> f32 {
    let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    ((mixed >> 52) as f32 / 4096.0) * TAU
}

/// Sample one of the 10 built-in procedural humanoid action primitives deterministically.
pub fn sample_action_primitive(
    action: &ActionPrimitive,
    frame: u32,
    fps: u32,
    seed: u64,
) -> BonePoseMap {
    let safe_fps = if fps == 0 { 30.0 } else { fps as f32 };
    let t = frame as f32 / safe_fps;
    let phi = seed_phase(seed);
    let mut pose = BonePoseMap::new();

    match action {
        ActionPrimitive::IdleBreath => {
            let breath = (t * TAU * 0.35 + phi).sin();
            let sway = (t * TAU * 0.18 + phi * 0.5).sin();
            set_deg(&mut pose, "spine", [breath * 1.4, sway * 1.0, 0.0]);
            set_deg(&mut pose, "chest", [breath * 2.2, 0.0, sway * 0.8]);
            set_deg(&mut pose, "shoulder_l", [0.0, 0.0, breath * 1.8]);
            set_deg(&mut pose, "shoulder_r", [0.0, 0.0, -breath * 1.8]);
            set_deg(&mut pose, "head", [-breath * 1.2, sway * 1.5, 0.0]);
        }
        ActionPrimitive::WalkCycle => {
            let cycle = t * TAU * 1.25 + phi;
            let stride = cycle.sin();
            let opp = -stride;
            let lift_l = (cycle + 0.4).sin().max(0.0);
            let lift_r = (cycle + 0.4 + std::f32::consts::PI).sin().max(0.0);

            set_deg(&mut pose, "hips", [2.0, stride * 6.0, stride * 2.5]);
            set_deg(&mut pose, "spine", [2.0, -stride * 4.0, -stride * 1.5]);
            set_deg(&mut pose, "chest", [1.5, -stride * 4.5, 0.0]);
            set_deg(&mut pose, "upper_leg_l", [stride * 28.0, 0.0, 0.0]);
            // Right-handed +Y up / +Z forward / +X left: +X bends downward leg backward (-Z).
            set_deg(&mut pose, "lower_leg_l", [lift_l * 34.0, 0.0, 0.0]);
            set_deg(
                &mut pose,
                "foot_l",
                [lift_l * 12.0 - stride * 8.0, 0.0, 0.0],
            );
            set_deg(&mut pose, "upper_leg_r", [opp * 28.0, 0.0, 0.0]);
            set_deg(&mut pose, "lower_leg_r", [lift_r * 34.0, 0.0, 0.0]);
            set_deg(&mut pose, "foot_r", [lift_r * 12.0 - opp * 8.0, 0.0, 0.0]);
            set_deg(&mut pose, "upper_arm_l", [opp * 22.0, 0.0, 10.0]);
            set_deg(
                &mut pose,
                "lower_arm_l",
                [-18.0 - opp.max(0.0) * 14.0, 0.0, 0.0],
            );
            set_deg(&mut pose, "upper_arm_r", [stride * 22.0, 0.0, -10.0]);
            set_deg(
                &mut pose,
                "lower_arm_r",
                [-18.0 - stride.max(0.0) * 14.0, 0.0, 0.0],
            );
        }
        ActionPrimitive::Wave => {
            let wave = (t * TAU * 2.4 + phi).sin();
            set_deg(&mut pose, "chest", [0.0, -6.0, 2.5]);
            set_deg(&mut pose, "head", [-3.0, 4.0, 4.0]);
            set_deg(&mut pose, "shoulder_r", [0.0, 0.0, -12.0]);
            set_deg(&mut pose, "upper_arm_r", [-18.0, 0.0, -78.0]);
            set_deg(&mut pose, "lower_arm_r", [-10.0, 0.0, -28.0 + wave * 24.0]);
            set_deg(&mut pose, "hand_r", [0.0, 0.0, wave * 18.0]);
        }
        ActionPrimitive::PointAt => {
            let steady = (t * TAU * 0.5 + phi).sin() * 1.5;
            // T-pose right arm extends along -X; Ry(+θ) swings -X forward toward +Z, Rz(-θ) levels it.
            set_deg(&mut pose, "chest", [2.0, 4.0, 0.0]);
            set_deg(&mut pose, "head", [-2.0, -4.0, 0.0]);
            set_deg(&mut pose, "shoulder_r", [0.0, 6.0, 0.0]);
            set_deg(&mut pose, "upper_arm_r", [0.0, 76.0 + steady, -16.0]);
            set_deg(&mut pose, "lower_arm_r", [0.0, 4.0, -6.0]);
            set_deg(&mut pose, "hand_r", [0.0, 0.0, 0.0]);
        }
        ActionPrimitive::Nod => {
            let nod = (t * TAU * 1.6 + phi).sin();
            set_deg(&mut pose, "neck", [nod * 8.0, 0.0, 0.0]);
            set_deg(&mut pose, "head", [nod * 16.0, 0.0, 0.0]);
        }
        ActionPrimitive::ShakeHead => {
            let shake = (t * TAU * 1.8 + phi).sin();
            set_deg(&mut pose, "neck", [0.0, shake * 10.0, 0.0]);
            set_deg(&mut pose, "head", [0.0, shake * 22.0, 0.0]);
        }
        ActionPrimitive::Sit => {
            let breath = (t * TAU * 0.3 + phi).sin();
            set_deg(&mut pose, "hips", [-4.0, 0.0, 0.0]);
            set_deg(&mut pose, "spine", [6.0 + breath * 1.0, 0.0, 0.0]);
            set_deg(&mut pose, "chest", [breath * 1.5, 0.0, 0.0]);
            set_deg(&mut pose, "upper_leg_l", [-86.0, 4.0, 0.0]);
            set_deg(&mut pose, "lower_leg_l", [86.0, 0.0, 0.0]);
            set_deg(&mut pose, "foot_l", [-2.0, 0.0, 0.0]);
            set_deg(&mut pose, "upper_leg_r", [-86.0, -4.0, 0.0]);
            set_deg(&mut pose, "lower_leg_r", [86.0, 0.0, 0.0]);
            set_deg(&mut pose, "foot_r", [-2.0, 0.0, 0.0]);
            set_deg(&mut pose, "upper_arm_l", [-18.0, 0.0, 12.0]);
            set_deg(&mut pose, "lower_arm_l", [-32.0, 0.0, 0.0]);
            set_deg(&mut pose, "upper_arm_r", [-18.0, 0.0, -12.0]);
            set_deg(&mut pose, "lower_arm_r", [-32.0, 0.0, 0.0]);
        }
        ActionPrimitive::TurnTo => {
            let turn = (t * TAU * 0.25 + phi).sin();
            set_deg(&mut pose, "hips", [0.0, turn * 18.0, 0.0]);
            set_deg(&mut pose, "spine", [0.0, turn * 12.0, 0.0]);
            set_deg(&mut pose, "chest", [0.0, turn * 14.0, 0.0]);
            set_deg(&mut pose, "neck", [0.0, turn * 8.0, 0.0]);
            set_deg(&mut pose, "head", [0.0, turn * 12.0, 0.0]);
        }
        ActionPrimitive::HoldProp => {
            let breath = (t * TAU * 0.35 + phi).sin();
            set_deg(&mut pose, "chest", [breath * 1.2, 0.0, 0.0]);
            set_deg(&mut pose, "upper_arm_r", [-38.0, -12.0, -14.0]);
            set_deg(&mut pose, "lower_arm_r", [-62.0, 10.0, 0.0]);
            set_deg(&mut pose, "hand_r", [-8.0, 0.0, 0.0]);
            set_deg(&mut pose, "upper_arm_l", [-10.0, 0.0, 10.0]);
            set_deg(&mut pose, "lower_arm_l", [-18.0, 0.0, 0.0]);
        }
        ActionPrimitive::PresentGesture => {
            let open = (t * TAU * 0.65 + phi).sin() * 0.5 + 0.5;
            set_deg(&mut pose, "chest", [3.0 + open * 3.0, 0.0, 0.0]);
            set_deg(&mut pose, "head", [-2.0 - open * 3.0, 0.0, 0.0]);
            set_deg(&mut pose, "shoulder_l", [0.0, 0.0, 6.0 * open]);
            set_deg(
                &mut pose,
                "upper_arm_l",
                [-32.0 - 14.0 * open, 18.0 * open, 24.0 + 18.0 * open],
            );
            set_deg(&mut pose, "lower_arm_l", [-34.0, 16.0 * open, 0.0]);
            set_deg(&mut pose, "hand_l", [-8.0, 10.0 * open, 0.0]);
            set_deg(&mut pose, "shoulder_r", [0.0, 0.0, -6.0 * open]);
            set_deg(
                &mut pose,
                "upper_arm_r",
                [-32.0 - 14.0 * open, -18.0 * open, -24.0 - 18.0 * open],
            );
            set_deg(&mut pose, "lower_arm_r", [-34.0, -16.0 * open, 0.0]);
            set_deg(&mut pose, "hand_r", [-8.0, -10.0 * open, 0.0]);
        }
    }
    pose
}

/// Additively blend `overlay` rotations on top of `base` with clamped factor `weight` in `[0, 1]`.
pub fn blend_poses(base: &BonePoseMap, overlay: &BonePoseMap, weight: f32) -> BonePoseMap {
    let w = weight.clamp(0.0, 1.0);
    if w <= 0.0 {
        return base.clone();
    }
    let mut out = base.clone();
    for (bone, &ov_raw) in overlay {
        let mut ov = ov_raw.normalize();
        if ov.w < 0.0 {
            ov = -ov;
        }
        let delta = Quat::IDENTITY.slerp(ov, w);
        let entry = out.entry(bone.clone()).or_insert(Quat::IDENTITY);
        *entry = (entry.normalize() * delta).normalize();
    }
    out
}

fn action_primitive_tag(primitive: ActionPrimitive) -> u64 {
    match primitive {
        ActionPrimitive::IdleBreath => 0,
        ActionPrimitive::WalkCycle => 1,
        ActionPrimitive::Wave => 2,
        ActionPrimitive::PointAt => 3,
        ActionPrimitive::Nod => 4,
        ActionPrimitive::ShakeHead => 5,
        ActionPrimitive::Sit => 6,
        ActionPrimitive::TurnTo => 7,
        ActionPrimitive::HoldProp => 8,
        ActionPrimitive::PresentGesture => 9,
    }
}

fn stable_clip_seed(base_seed: u64, clip: &ActionClip) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mix = |h: &mut u64, bytes: &[u8]| {
        for &b in bytes {
            *h ^= u64::from(b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    mix(&mut hash, &base_seed.to_le_bytes());
    mix(
        &mut hash,
        &action_primitive_tag(clip.primitive).to_le_bytes(),
    );
    mix(&mut hash, &clip.start_frame.to_le_bytes());
    mix(&mut hash, &clip.end_frame.to_le_bytes());
    if let Some(target) = clip.target_id.as_deref() {
        mix(&mut hash, &[1]);
        mix(&mut hash, target.as_bytes());
    } else {
        mix(&mut hash, &[0]);
    }
    hash
}

/// Evaluate and additively combine all active `ActionClip` entries at `local_frame`.
pub fn sample_action_clips(
    clips: &[ActionClip],
    local_frame: u32,
    fps: u32,
    seed: u64,
) -> BonePoseMap {
    let mut pose = BonePoseMap::new();
    for clip in clips {
        if local_frame < clip.start_frame || local_frame >= clip.end_frame {
            continue;
        }
        let elapsed = local_frame - clip.start_frame;
        let speed = if clip.speed.is_finite() && clip.speed >= 0.0 {
            clip.speed
        } else {
            1.0
        };
        let scaled_frame = (elapsed as f32 * speed).round() as u32;
        let clip_seed = stable_clip_seed(seed, clip);
        let sampled = sample_action_primitive(&clip.primitive, scaled_frame, fps, clip_seed);
        pose = blend_poses(&pose, &sampled, clip.weight);
    }
    pose
}
