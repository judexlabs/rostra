//! OpenPose `BODY_18` limb/joint palette and RGB8 rasterizer helpers.

use crate::pass_pose::{BODY_18_LIMBS, PoseFrameRecord};

/// Standard OpenPose limb RGB colors matching [`BODY_18_LIMBS`].
const LIMB_COLORS: [[u8; 3]; 17] = [
    [255, 0, 0],
    [255, 85, 0],
    [255, 170, 0],
    [255, 255, 0],
    [170, 255, 0],
    [85, 255, 0],
    [0, 255, 0],
    [0, 255, 85],
    [0, 255, 170],
    [0, 255, 255],
    [0, 170, 255],
    [0, 85, 255],
    [0, 0, 255],
    [85, 0, 255],
    [170, 0, 255],
    [255, 0, 255],
    [255, 0, 170],
];

const JOINT_COLORS: [[u8; 3]; 18] = [
    [255, 0, 0],
    [255, 85, 0],
    [255, 170, 0],
    [255, 255, 0],
    [170, 255, 0],
    [85, 255, 0],
    [0, 255, 0],
    [0, 255, 85],
    [0, 255, 170],
    [0, 255, 255],
    [0, 170, 255],
    [0, 85, 255],
    [0, 0, 255],
    [85, 0, 255],
    [170, 0, 255],
    [255, 0, 255],
    [255, 0, 170],
    [255, 0, 85],
];

/// Render standard OpenPose colored limbs and joints onto a black RGB8 canvas.
pub fn render_pose_image_rgb(pose: &PoseFrameRecord) -> Vec<u8> {
    let w = pose.width.max(1) as usize;
    let h = pose.height.max(1) as usize;
    let mut rgb = vec![0u8; w * h * 3];
    let scale = (pose.width.min(pose.height) as f32 / 360.0).clamp(1.0, 6.0);
    let limb_radius = (2.2 * scale).max(1.5);
    let joint_radius = (3.2 * scale).max(2.0);

    for actor in &pose.actors {
        for (limb_idx, &(a, b)) in BODY_18_LIMBS.iter().enumerate() {
            let (Some(ka), Some(kb)) = (actor.keypoints_2d.get(a), actor.keypoints_2d.get(b))
            else {
                continue;
            };
            if !ka.visible || !kb.visible {
                continue;
            }
            draw_thick_segment(
                &mut rgb,
                w,
                h,
                [ka.x, ka.y],
                [kb.x, kb.y],
                limb_radius,
                LIMB_COLORS[limb_idx],
            );
        }
        for (idx, kp) in actor.keypoints_2d.iter().enumerate() {
            if !kp.visible {
                continue;
            }
            draw_filled_circle(
                &mut rgb,
                w,
                h,
                [kp.x, kp.y],
                joint_radius,
                JOINT_COLORS[idx],
            );
        }
    }
    rgb
}

fn draw_thick_segment(
    rgb: &mut [u8],
    w: usize,
    h: usize,
    a: [f32; 2],
    b: [f32; 2],
    radius: f32,
    color: [u8; 3],
) {
    let min_x = (a[0].min(b[0]) - radius - 1.0).floor().max(0.0) as usize;
    let max_x = (a[0].max(b[0]) + radius + 1.0).ceil().min((w - 1) as f32) as usize;
    let min_y = (a[1].min(b[1]) - radius - 1.0).floor().max(0.0) as usize;
    let max_y = (a[1].max(b[1]) + radius + 1.0).ceil().min((h - 1) as f32) as usize;
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let ab_len_sq = abx * abx + aby * aby;
    let r_sq = radius * radius;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let t = if ab_len_sq > 1e-6 {
                (((px - a[0]) * abx + (py - a[1]) * aby) / ab_len_sq).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let dx = px - (a[0] + abx * t);
            let dy = py - (a[1] + aby * t);
            if dx * dx + dy * dy <= r_sq {
                let idx = (y * w + x) * 3;
                rgb[idx..idx + 3].copy_from_slice(&color);
            }
        }
    }
}

fn draw_filled_circle(
    rgb: &mut [u8],
    w: usize,
    h: usize,
    center: [f32; 2],
    radius: f32,
    color: [u8; 3],
) {
    let min_x = (center[0] - radius - 1.0).floor().max(0.0) as usize;
    let max_x = (center[0] + radius + 1.0).ceil().min((w - 1) as f32) as usize;
    let min_y = (center[1] - radius - 1.0).floor().max(0.0) as usize;
    let max_y = (center[1] + radius + 1.0).ceil().min((h - 1) as f32) as usize;
    let r_sq = radius * radius;

    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let dx = (x as f32 + 0.5) - center[0];
            let dy = (y as f32 + 0.5) - center[1];
            if dx * dx + dy * dy <= r_sq {
                let idx = (y * w + x) * 3;
                rgb[idx..idx + 3].copy_from_slice(&color);
            }
        }
    }
}
