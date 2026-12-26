struct FrameUniforms {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    depth_range: vec4<f32>,      // x=near, y=far, z=outline_enabled, w=outline_width_px
    key_dir_and_type: vec4<f32>, // xyz=to key light (world), w=preset (0=toon_clean,1=toon_ed,2=pbr)
    fill_dir_and_tm: vec4<f32>,  // xyz=to fill light, w=tone_map (0=agx,1=linear,2=reinhard)
    rim_dir_and_pad: vec4<f32>,  // xyz=to rim light, w=0
    key_color: vec4<f32>,        // rgb=linear color, a=intensity
    fill_color: vec4<f32>,       // rgb=linear color, a=intensity
    rim_color: vec4<f32>,        // rgb=linear color, a=intensity
    ambient_color: vec4<f32>,    // rgb=sky/hemisphere, a=ground_mix
    outline_color: vec4<f32>,    // rgb=srgb color bytes in [0,1], a=1
    bg_color: vec4<f32>,         // rgb=linear clear color, a=1
    camera_pos: vec4<f32>,       // xyz=world camera position, w=0
};

struct EntityUniforms {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    mask_color: vec4<f32>,
    base_color: vec4<f32>,
    pbr_params: vec4<f32>,          // x=metallic, y=roughness, z=morph_count, w=has_skin
    morph_meta: vec4<f32>,          // x=vertex_count, y=use_texture, z=0, w=0
    morph_weights: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;

@group(1) @binding(0) var<uniform> entity: EntityUniforms;
@group(1) @binding(1) var<storage, read> joint_mats: array<mat4x4<f32>>;
@group(1) @binding(2) var<storage, read> morph_pos_deltas: array<vec4<f32>>;
@group(1) @binding(3) var<storage, read> morph_nrm_deltas: array<vec4<f32>>;

struct VertexIn {
    @builtin(vertex_index) vertex_index: u32,
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) view_pos: vec3<f32>,
    @location(1) view_normal: vec3<f32>,
};

struct GBufferOut {
    @location(0) linear_depth: f32,
    @location(1) normal_enc: vec4<f32>,
    @location(2) mask_color: vec4<f32>,
};

struct SkinnedVertex {
    world_pos: vec4<f32>,
    world_normal: vec3<f32>,
};

fn eval_skinned(in: VertexIn) -> SkinnedVertex {
    var pos = in.position;
    var nrm = in.normal;

    let morph_count = min(u32(entity.pbr_params.z), 16u);
    let vert_count = u32(entity.morph_meta.x);
    let delta_len = arrayLength(&morph_pos_deltas);
    for (var t: u32 = 0u; t < morph_count; t = t + 1u) {
        let w = entity.morph_weights[t / 4u][t % 4u];
        if abs(w) > 1e-6 {
            let idx = t * vert_count + in.vertex_index;
            if idx < delta_len {
                pos = pos + morph_pos_deltas[idx].xyz * w;
                nrm = nrm + morph_nrm_deltas[idx].xyz * w;
            }
        }
    }

    var local_pos = vec4<f32>(pos, 1.0);
    var local_nrm = nrm;
    if entity.pbr_params.w > 0.5 {
        let w_sum = in.weights.x + in.weights.y + in.weights.z + in.weights.w;
        if w_sum > 1e-5 {
            let max_j = arrayLength(&joint_mats) - 1u;
            let nw = in.weights / w_sum;
            let m0 = joint_mats[min(in.joints.x, max_j)];
            let m1 = joint_mats[min(in.joints.y, max_j)];
            let m2 = joint_mats[min(in.joints.z, max_j)];
            let m3 = joint_mats[min(in.joints.w, max_j)];
            let skin = m0 * nw.x + m1 * nw.y + m2 * nw.z + m3 * nw.w;
            local_pos = skin * local_pos;
            local_nrm = mat3x3<f32>(skin[0].xyz, skin[1].xyz, skin[2].xyz) * nrm;
        }
    }

    var out: SkinnedVertex;
    out.world_pos = entity.model * local_pos;
    out.world_normal = mat3x3<f32>(
        entity.normal_matrix[0].xyz,
        entity.normal_matrix[1].xyz,
        entity.normal_matrix[2].xyz
    ) * local_nrm;
    return out;
}

@vertex
fn vs_gbuffer(in: VertexIn) -> VertexOut {
    let sv = eval_skinned(in);
    let view_pos = frame.view * sv.world_pos;
    let view_nrm = mat3x3<f32>(
        frame.view[0].xyz,
        frame.view[1].xyz,
        frame.view[2].xyz
    ) * sv.world_normal;
    var out: VertexOut;
    out.clip_pos = frame.view_proj * sv.world_pos;
    out.view_pos = view_pos.xyz;
    out.view_normal = view_nrm;
    return out;
}

@fragment
fn fs_gbuffer(in: VertexOut, @builtin(front_facing) front: bool) -> GBufferOut {
    let raw_len = length(in.view_normal);
    var n = vec3<f32>(0.0, 0.0, 1.0);
    if raw_len > 1e-5 {
        n = in.view_normal / raw_len;
    }
    if !front {
        n = -n;
    }
    var out: GBufferOut;
    out.linear_depth = max(-in.view_pos.z, 0.0001);
    out.normal_enc = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.mask_color = vec4<f32>(entity.mask_color.xyz, 1.0);
    return out;
}

@vertex
fn vs_shadow(in: VertexIn) -> @builtin(position) vec4<f32> {
    let sv = eval_skinned(in);
    return frame.light_view_proj * sv.world_pos;
}
