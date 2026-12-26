//! Face-zone tagging and 12 standard expression/viseme Morph Target delta generation.

use std::collections::HashMap;

use crate::humanoid::HUMANOID_EXPRESSIONS;
use crate::mesh::MorphTargetDelta;

/// Semantic facial region used to deform stylized humanoid vertices for Morph Targets.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FaceZone {
    None,
    HeadFront,
    LeftEye,
    RightEye,
    LeftBrow,
    RightBrow,
    UpperLip,
    LowerLip,
    LeftCheek,
    RightCheek,
}

/// Build the 12 standard expression and lip-sync viseme Morph Targets scaled by `scale`.
///
/// `neutral` keeps zero delta (semantically exact rest face); the remaining 11 targets
/// emit distinct non-zero vertex position and normal deltas.
pub(crate) fn build_morph_targets(
    zones: &[FaceZone],
    scale: f32,
) -> (Vec<MorphTargetDelta>, HashMap<String, usize>) {
    let vcount = zones.len();
    let mut targets = Vec::with_capacity(HUMANOID_EXPRESSIONS.len());
    let mut map = HashMap::with_capacity(HUMANOID_EXPRESSIONS.len());

    for (idx, &name) in HUMANOID_EXPRESSIONS.iter().enumerate() {
        let mut pos_deltas = Vec::with_capacity(vcount);
        let mut norm_deltas = Vec::with_capacity(vcount);
        for &zone in zones {
            let (dp, dn) = expression_delta(name, zone);
            pos_deltas.push([dp[0] * scale, dp[1] * scale, dp[2] * scale]);
            norm_deltas.push(dn);
        }
        targets.push(MorphTargetDelta {
            name: name.to_owned(),
            position_deltas: pos_deltas,
            normal_deltas: norm_deltas,
        });
        map.insert(name.to_owned(), idx);
    }
    (targets, map)
}

fn expression_delta(expr: &str, zone: FaceZone) -> ([f32; 3], [f32; 3]) {
    match (expr, zone) {
        ("neutral", _) => ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
        ("happy", FaceZone::LeftCheek | FaceZone::RightCheek) => {
            ([0.0, 0.008, 0.006], [0.0, 0.1, 0.0])
        }
        ("happy", FaceZone::UpperLip) => ([0.0, 0.007, 0.004], [0.0, 0.15, 0.0]),
        ("happy", FaceZone::LowerLip) => ([0.0, 0.004, 0.003], [0.0, 0.1, 0.0]),
        ("happy", FaceZone::LeftEye | FaceZone::RightEye) => ([0.0, 0.003, 0.0], [0.0, 0.05, 0.0]),
        ("angry", FaceZone::LeftBrow) => ([-0.004, -0.009, 0.004], [-0.15, -0.1, 0.0]),
        ("angry", FaceZone::RightBrow) => ([0.004, -0.009, 0.004], [0.15, -0.1, 0.0]),
        ("angry", FaceZone::UpperLip) => ([0.0, -0.003, 0.005], [0.0, -0.1, 0.0]),
        ("sad", FaceZone::LeftBrow) => ([0.004, -0.006, 0.002], [0.12, -0.08, 0.0]),
        ("sad", FaceZone::RightBrow) => ([-0.004, -0.006, 0.002], [-0.12, -0.08, 0.0]),
        ("sad", FaceZone::LowerLip) => ([0.0, -0.008, 0.003], [0.0, -0.12, 0.0]),
        ("surprised", FaceZone::LeftBrow | FaceZone::RightBrow) => {
            ([0.0, 0.011, 0.003], [0.0, 0.15, 0.0])
        }
        ("surprised", FaceZone::LeftEye | FaceZone::RightEye) => {
            ([0.0, 0.004, 0.004], [0.0, 0.0, 0.1])
        }
        ("surprised", FaceZone::LowerLip) => ([0.0, -0.012, 0.005], [0.0, -0.2, 0.0]),
        ("blink", FaceZone::LeftEye | FaceZone::RightEye) => {
            ([0.0, -0.007, -0.002], [0.0, -0.2, 0.0])
        }
        ("blink", FaceZone::LeftBrow | FaceZone::RightBrow) => {
            ([0.0, -0.003, 0.0], [0.0, -0.05, 0.0])
        }
        ("aa", FaceZone::LowerLip) => ([0.0, -0.018, 0.006], [0.0, -0.25, 0.05]),
        ("aa", FaceZone::UpperLip) => ([0.0, 0.004, 0.005], [0.0, 0.08, 0.0]),
        ("ih", FaceZone::UpperLip) => ([0.0, 0.003, 0.006], [0.0, 0.05, 0.08]),
        ("ih", FaceZone::LowerLip) => ([0.0, -0.005, 0.005], [0.0, -0.08, 0.06]),
        ("ih", FaceZone::LeftCheek) => ([0.006, 0.001, 0.0], [0.1, 0.0, 0.0]),
        ("ih", FaceZone::RightCheek) => ([-0.006, 0.001, 0.0], [-0.1, 0.0, 0.0]),
        ("ou", FaceZone::UpperLip) => ([0.0, 0.002, 0.012], [0.0, 0.05, 0.2]),
        ("ou", FaceZone::LowerLip) => ([0.0, -0.006, 0.012], [0.0, -0.08, 0.2]),
        ("ee", FaceZone::UpperLip) => ([0.0, 0.006, 0.005], [0.0, 0.12, 0.04]),
        ("ee", FaceZone::LowerLip) => ([0.0, -0.006, 0.005], [0.0, -0.12, 0.04]),
        ("oh", FaceZone::UpperLip) => ([0.0, 0.005, 0.009], [0.0, 0.1, 0.14]),
        ("oh", FaceZone::LowerLip) => ([0.0, -0.013, 0.009], [0.0, -0.18, 0.14]),
        ("sil", FaceZone::UpperLip) => ([0.0, -0.002, 0.001], [0.0, -0.04, 0.0]),
        ("sil", FaceZone::LowerLip) => ([0.0, 0.002, 0.001], [0.0, 0.04, 0.0]),
        (_, FaceZone::HeadFront) if expr != "neutral" && expr != "blink" && expr != "sil" => {
            ([0.0, 0.0, 0.0005], [0.0, 0.0, 0.01])
        }
        _ => ([0.0, 0.0, 0.0], [0.0, 0.0, 0.0]),
    }
}
