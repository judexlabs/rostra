//! Watertight smooth ellipsoid builder and stylized humanoid body-part assembly.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use glam::Vec3;
use rostra_ir::StylizedHumanoidAsset;

use crate::humanoid_morphs::FaceZone;
use crate::mesh::GeomError;

#[derive(Debug, Clone, Copy)]
pub(crate) enum PaletteSlot {
    Skin = 0,
    Hair = 1,
    Primary = 2,
    Secondary = 3,
    Accent = 4,
    Eye = 5,
    Mouth = 6,
    Cheek = 7,
}

impl PaletteSlot {
    fn uv(self) -> [f32; 2] {
        [(self as u8 as f32 + 0.5) / 8.0, 0.5]
    }
}

pub(crate) struct PartBuilder {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub zones: Vec<FaceZone>,
}

impl PartBuilder {
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
            joints: Vec::new(),
            weights: Vec::new(),
            zones: Vec::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_ellipsoid(
        &mut self,
        center: [f32; 3],
        radii: [f32; 3],
        rings: usize,
        sectors: usize,
        primary_bone: u16,
        secondary_bone: Option<(u16, f32)>,
        zone: FaceZone,
        slot: PaletteSlot,
    ) -> Result<(), GeomError> {
        let base = u32::try_from(self.positions.len()).map_err(|_| GeomError::InvalidAsset {
            id: "stylized_humanoid".to_owned(),
            reason: "vertex count overflow".to_owned(),
        })?;
        let [cx, cy, cz] = center;
        let [rx, ry, rz] = radii;
        let swatch_uv = slot.uv();
        let (j, w) = match secondary_bone {
            Some((sb, sw)) => {
                let sw_c = sw.clamp(0.0, 0.5);
                ([primary_bone, sb, 0, 0], [1.0 - sw_c, sw_c, 0.0, 0.0])
            }
            None => ([primary_bone, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
        };

        let mut push_vert = |p: [f32; 3], n: [f32; 3], _uv: [f32; 2], vzone: FaceZone| {
            self.positions.push(p);
            self.normals.push(n);
            self.uvs.push(swatch_uv);
            self.joints.push(j);
            self.weights.push(w);
            self.zones.push(vzone);
        };

        push_vert(
            [cx, cy - ry, cz],
            [0.0, -1.0, 0.0],
            [0.5, 0.0],
            FaceZone::None,
        );
        for r in 1..rings {
            let v = r as f32 / rings as f32;
            let theta = -FRAC_PI_2 + v * PI;
            let ct = theta.cos();
            let st = theta.sin();
            for s in 0..sectors {
                let u = s as f32 / sectors as f32;
                let phi = u * TAU;
                let (sp, cp) = phi.sin_cos();
                let p = [cx + rx * ct * sp, cy + ry * st, cz + rz * ct * cp];
                let n = Vec3::new(ct * sp / rx, st / ry, ct * cp / rz)
                    .normalize_or_zero()
                    .to_array();
                let vzone = if zone == FaceZone::HeadFront {
                    if cp > 0.35 && st.abs() < 0.72 {
                        FaceZone::HeadFront
                    } else {
                        FaceZone::None
                    }
                } else {
                    zone
                };
                push_vert(p, n, [u, v], vzone);
            }
        }
        let north = base + 1 + ((rings - 1) * sectors) as u32;
        push_vert(
            [cx, cy + ry, cz],
            [0.0, 1.0, 0.0],
            [0.5, 1.0],
            FaceZone::None,
        );

        let sec = sectors as u32;
        let ring_start = |ri: usize| base + 1 + (ri * sectors) as u32;
        for s in 0..sec {
            let sn = (s + 1) % sec;
            self.indices
                .extend_from_slice(&[base, ring_start(0) + sn, ring_start(0) + s]);
        }
        for ri in 0..(rings - 2) {
            let r0 = ring_start(ri);
            let r1 = ring_start(ri + 1);
            for s in 0..sec {
                let sn = (s + 1) % sec;
                self.indices.extend_from_slice(&[
                    r0 + s,
                    r0 + sn,
                    r1 + sn,
                    r0 + s,
                    r1 + sn,
                    r1 + s,
                ]);
            }
        }
        let last = ring_start(rings - 2);
        for s in 0..sec {
            let sn = (s + 1) % sec;
            self.indices
                .extend_from_slice(&[last + s, last + sn, north]);
        }
        Ok(())
    }
}

pub(crate) fn populate_body_parts(
    pb: &mut PartBuilder,
    spec: &StylizedHumanoidAsset,
    bind: &[[f32; 3]],
    head_ratio: f32,
    width_mul: f32,
) -> Result<(), GeomError> {
    let head_ry = head_ratio * 0.48;
    let head_rx = head_ry * 0.92;
    let head_rz = head_ry * 0.90;
    let head_cy = bind[4][1] + head_ry * 0.88;

    struct TorsoPart {
        center: [f32; 3],
        radii: [f32; 3],
        rings: usize,
        sectors: usize,
        bone: u16,
        secondary: Option<(u16, f32)>,
        zone: FaceZone,
        slot: PaletteSlot,
    }
    let torso = [
        TorsoPart {
            center: bind[0],
            radii: [0.105 * width_mul, 0.075, 0.08 * width_mul],
            rings: 8,
            sectors: 12,
            bone: 0,
            secondary: None,
            zone: FaceZone::None,
            slot: PaletteSlot::Secondary,
        },
        TorsoPart {
            center: bind[1],
            radii: [0.095 * width_mul, 0.085, 0.072 * width_mul],
            rings: 8,
            sectors: 12,
            bone: 1,
            secondary: Some((0, 0.25)),
            zone: FaceZone::None,
            slot: PaletteSlot::Primary,
        },
        TorsoPart {
            center: bind[2],
            radii: [0.118 * width_mul, 0.092, 0.085 * width_mul],
            rings: 8,
            sectors: 14,
            bone: 2,
            secondary: Some((1, 0.2)),
            zone: FaceZone::None,
            slot: PaletteSlot::Primary,
        },
        TorsoPart {
            center: bind[3],
            radii: [0.042, 0.055, 0.042],
            rings: 6,
            sectors: 10,
            bone: 3,
            secondary: Some((2, 0.25)),
            zone: FaceZone::None,
            slot: PaletteSlot::Skin,
        },
        TorsoPart {
            center: [0.0, head_cy, 0.0],
            radii: [head_rx, head_ry, head_rz],
            rings: 12,
            sectors: 16,
            bone: 4,
            secondary: None,
            zone: FaceZone::HeadFront,
            slot: PaletteSlot::Skin,
        },
    ];
    for p in torso {
        pb.add_ellipsoid(
            p.center,
            p.radii,
            p.rings,
            p.sectors,
            p.bone,
            p.secondary,
            p.zone,
            p.slot,
        )?;
    }

    let hair_h = match spec.hair_preset.as_deref().unwrap_or("short") {
        "bob" => head_ry * 0.95,
        "bun" => head_ry * 0.78,
        "spiky" => head_ry * 0.88,
        _ => head_ry * 0.72,
    };
    pb.add_ellipsoid(
        [0.0, head_cy + head_ry * 0.34, -head_rz * 0.14],
        [head_rx * 1.07, hair_h, head_rz * 1.05],
        8,
        12,
        4,
        None,
        FaceZone::None,
        PaletteSlot::Hair,
    )?;

    let fs = match spec.face_style.as_deref().unwrap_or("minimal") {
        "cute" => 1.2,
        "sharp" => 0.9,
        _ => 1.0,
    };
    let fz = head_rz * 0.96;
    let ey = head_cy + head_ry * 0.08;
    let ex = head_rx * 0.36;
    type FacePartSpec = ([f32; 3], [f32; 3], usize, FaceZone, PaletteSlot);
    let face_parts: [FacePartSpec; 8] = [
        (
            [ex, ey, fz],
            [0.015 * fs, 0.019 * fs, 0.012],
            6,
            FaceZone::LeftEye,
            PaletteSlot::Eye,
        ),
        (
            [-ex, ey, fz],
            [0.015 * fs, 0.019 * fs, 0.012],
            6,
            FaceZone::RightEye,
            PaletteSlot::Eye,
        ),
        (
            [ex, ey + 0.030, fz],
            [0.022, 0.008, 0.009],
            5,
            FaceZone::LeftBrow,
            PaletteSlot::Eye,
        ),
        (
            [-ex, ey + 0.030, fz],
            [0.022, 0.008, 0.009],
            5,
            FaceZone::RightBrow,
            PaletteSlot::Eye,
        ),
        (
            [0.0, head_cy - head_ry * 0.25, fz * 1.01],
            [0.028, 0.009, 0.010],
            5,
            FaceZone::UpperLip,
            PaletteSlot::Mouth,
        ),
        (
            [0.0, head_cy - head_ry * 0.37, fz * 1.00],
            [0.024, 0.009, 0.010],
            5,
            FaceZone::LowerLip,
            PaletteSlot::Mouth,
        ),
        (
            [ex * 1.25, head_cy - head_ry * 0.14, fz * 0.88],
            [0.020, 0.014, 0.012],
            5,
            FaceZone::LeftCheek,
            PaletteSlot::Cheek,
        ),
        (
            [-ex * 1.25, head_cy - head_ry * 0.14, fz * 0.88],
            [0.020, 0.014, 0.012],
            5,
            FaceZone::RightCheek,
            PaletteSlot::Cheek,
        ),
    ];
    for (c, r, rings, z, slot) in face_parts {
        pb.add_ellipsoid(c, r, rings, 8, 4, None, z, slot)?;
    }

    if spec
        .accessories
        .iter()
        .any(|a| a.eq_ignore_ascii_case("glasses"))
    {
        pb.add_ellipsoid(
            [ex, ey, fz + 0.018],
            [0.028, 0.022, 0.008],
            5,
            8,
            4,
            None,
            FaceZone::None,
            PaletteSlot::Accent,
        )?;
        pb.add_ellipsoid(
            [-ex, ey, fz + 0.018],
            [0.028, 0.022, 0.008],
            5,
            8,
            4,
            None,
            FaceZone::None,
            PaletteSlot::Accent,
        )?;
    }

    let long_sleeve = matches!(
        spec.outfit_preset.as_deref().unwrap_or("casual"),
        "jacket" | "formal"
    );
    let lower_arm_slot = if long_sleeve {
        PaletteSlot::Primary
    } else {
        PaletteSlot::Skin
    };

    for (sign, b) in [(1.0_f32, 5_u16), (-1.0_f32, 9_u16)] {
        let i = usize::from(b);
        let hand = [
            bind[i + 3][0] + sign * 0.018,
            bind[i + 3][1],
            bind[i + 3][2],
        ];
        pb.add_ellipsoid(
            bind[i],
            [0.055 * width_mul, 0.042, 0.045],
            6,
            10,
            b,
            Some((2, 0.25)),
            FaceZone::None,
            PaletteSlot::Primary,
        )?;
        pb.add_ellipsoid(
            bind[i + 1],
            [0.078, 0.036 * width_mul, 0.036],
            6,
            10,
            b + 1,
            Some((b, 0.2)),
            FaceZone::None,
            PaletteSlot::Primary,
        )?;
        pb.add_ellipsoid(
            bind[i + 2],
            [0.072, 0.030 * width_mul, 0.030],
            6,
            10,
            b + 2,
            Some((b + 1, 0.2)),
            FaceZone::None,
            lower_arm_slot,
        )?;
        pb.add_ellipsoid(
            hand,
            [0.036, 0.024, 0.030],
            6,
            10,
            b + 3,
            None,
            FaceZone::None,
            PaletteSlot::Skin,
        )?;
    }

    for b in [13_u16, 16_u16] {
        let i = usize::from(b);
        pb.add_ellipsoid(
            bind[i],
            [0.048 * width_mul, 0.115, 0.050 * width_mul],
            8,
            10,
            b,
            Some((0, 0.2)),
            FaceZone::None,
            PaletteSlot::Secondary,
        )?;
        pb.add_ellipsoid(
            bind[i + 1],
            [0.039 * width_mul, 0.110, 0.040 * width_mul],
            8,
            10,
            b + 1,
            Some((b, 0.2)),
            FaceZone::None,
            PaletteSlot::Secondary,
        )?;
        pb.add_ellipsoid(
            bind[i + 2],
            [0.046, 0.032, 0.076],
            6,
            10,
            b + 2,
            Some((b + 1, 0.15)),
            FaceZone::None,
            PaletteSlot::Accent,
        )?;
    }
    Ok(())
}
