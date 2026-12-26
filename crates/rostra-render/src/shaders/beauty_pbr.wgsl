const PI: f32 = 3.14159265359;

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    light_view_proj: mat4x4<f32>,
    depth_range: vec4<f32>,
    key_dir_and_type: vec4<f32>,
    fill_dir_and_tm: vec4<f32>,
    rim_dir_and_pad: vec4<f32>,
    key_color: vec4<f32>,
    fill_color: vec4<f32>,
    rim_color: vec4<f32>,
    ambient_color: vec4<f32>,
    outline_color: vec4<f32>,
    bg_color: vec4<f32>,
    camera_pos: vec4<f32>,
};

struct EntityUniforms {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    mask_color: vec4<f32>,
    base_color: vec4<f32>,
    pbr_params: vec4<f32>,
    morph_meta: vec4<f32>,
    morph_weights: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_samp: sampler_comparison;

@group(1) @binding(0) var<uniform> entity: EntityUniforms;
@group(1) @binding(1) var<storage, read> joint_mats: array<mat4x4<f32>>;
@group(1) @binding(2) var<storage, read> morph_pos_deltas: array<vec4<f32>>;
@group(1) @binding(3) var<storage, read> morph_nrm_deltas: array<vec4<f32>>;
@group(1) @binding(4) var base_tex: texture_2d<f32>;
@group(1) @binding(5) var base_samp: sampler;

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
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) light_clip: vec4<f32>,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

fn distribution_ggx(ndh: f32, roughness: f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let denom = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

fn geometry_schlick(ndv: f32, roughness: f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return ndv / max(ndv * (1.0 - k) + k, 1e-5);
}

fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    return f0 + (vec3<f32>(1.0) - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn fresnel_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
    let max_r = max(vec3<f32>(1.0 - roughness), f0);
    return f0 + (max_r - f0) * pow(clamp(1.0 - cos_theta, 0.0, 1.0), 5.0);
}

fn eval_light(
    n: vec3<f32>,
    v: vec3<f32>,
    l: vec3<f32>,
    radiance: vec3<f32>,
    albedo: vec3<f32>,
    metallic: f32,
    roughness: f32,
    f0: vec3<f32>,
) -> vec3<f32> {
    let hv = v + l;
    let h = normalize(select(n, hv, dot(hv, hv) > 1e-6));
    let ndl = max(dot(n, l), 0.0);
    let ndv = max(dot(n, v), 1e-4);
    let ndh = max(dot(n, h), 0.0);
    let hdv = max(dot(h, v), 0.0);
    let d = distribution_ggx(ndh, roughness);
    let g = geometry_schlick(ndv, roughness) * geometry_schlick(ndl, roughness);
    let f = fresnel_schlick(hdv, f0);
    let spec = (d * g * f) / max(4.0 * ndv * ndl, 1e-4);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - metallic);
    return (kd * albedo / PI + spec) * radiance * ndl;
}

fn studio_ibl(dir: vec3<f32>, roughness: f32) -> vec3<f32> {
    let up = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
    let sky = vec3<f32>(0.88, 0.92, 0.98);
    let horizon = vec3<f32>(0.55, 0.56, 0.59);
    let ground = vec3<f32>(0.24, 0.22, 0.21);
    let base = select(mix(ground, horizon, up * 2.0), mix(horizon, sky, (up - 0.5) * 2.0), up >= 0.5);
    // Crisp procedural overhead softbox strip that blurs cleanly with roughness.
    let softbox_dir = normalize(vec3<f32>(0.4, 0.85, 0.35));
    let lobe = pow(max(dot(dir, softbox_dir), 0.0), mix(48.0, 2.0, roughness));
    return base * 0.65 + vec3<f32>(1.35, 1.32, 1.26) * lobe * mix(1.0, 0.15, roughness);
}

fn sample_shadow_pcf(light_clip: vec4<f32>, bias: f32) -> f32 {
    let proj = light_clip.xyz / max(light_clip.w, 1e-5);
    let uv = vec2<f32>(proj.x * 0.5 + 0.5, 0.5 - proj.y * 0.5);
    let in_bounds = uv.x >= 0.0 && uv.x <= 1.0 && uv.y >= 0.0 && uv.y <= 1.0 && proj.z >= 0.0 && proj.z <= 1.0;
    let tex_size = vec2<f32>(textureDimensions(shadow_map));
    let texel = 1.0 / max(tex_size, vec2<f32>(1.0));
    var sum = 0.0;
    for (var y: i32 = -1; y <= 1; y = y + 1) {
        for (var x: i32 = -1; x <= 1; x = x + 1) {
            let off = vec2<f32>(f32(x), f32(y)) * texel;
            sum = sum + textureSampleCompare(shadow_map, shadow_samp, clamp(uv + off, vec2<f32>(0.0), vec2<f32>(1.0)), proj.z - bias);
        }
    }
    return select(1.0, sum / 9.0, in_bounds);
}

@vertex
fn vs_pbr(in: VertexIn) -> VertexOut {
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
            let skin =
                joint_mats[min(in.joints.x, max_j)] * nw.x +
                joint_mats[min(in.joints.y, max_j)] * nw.y +
                joint_mats[min(in.joints.z, max_j)] * nw.z +
                joint_mats[min(in.joints.w, max_j)] * nw.w;
            local_pos = skin * local_pos;
            local_nrm = mat3x3<f32>(skin[0].xyz, skin[1].xyz, skin[2].xyz) * nrm;
        }
    }
    let world_pos = entity.model * local_pos;
    var out: VertexOut;
    out.clip_pos = frame.view_proj * world_pos;
    out.world_pos = world_pos.xyz;
    out.world_normal = mat3x3<f32>(
        entity.normal_matrix[0].xyz,
        entity.normal_matrix[1].xyz,
        entity.normal_matrix[2].xyz
    ) * local_nrm;
    out.uv = in.uv;
    out.light_clip = frame.light_view_proj * world_pos;
    return out;
}

@fragment
fn fs_pbr(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let sampled = textureSample(base_tex, base_samp, in.uv);
    let albedo = entity.base_color.rgb * select(vec3<f32>(1.0), srgb_to_linear(sampled.rgb), entity.morph_meta.y > 0.5);
    let metallic = clamp(entity.pbr_params.x, 0.0, 1.0);
    let roughness = clamp(entity.pbr_params.y, 0.05, 1.0);

    let n_len = length(in.world_normal);
    var n = select(vec3<f32>(0.0, 1.0, 0.0), in.world_normal / max(n_len, 1e-5), n_len > 1e-5);
    if !front {
        n = -n;
    }
    let v = normalize(frame.camera_pos.xyz - in.world_pos);
    let key_l = normalize(frame.key_dir_and_type.xyz);
    let fill_l = normalize(frame.fill_dir_and_tm.xyz);
    let rim_l = normalize(frame.rim_dir_and_pad.xyz);

    let bias = max(0.004 * (1.0 - max(dot(n, key_l), 0.0)), 0.0012);
    let shadow = sample_shadow_pcf(in.light_clip, bias);

    let f0 = mix(vec3<f32>(0.04), albedo, metallic);
    var lo = eval_light(n, v, key_l, frame.key_color.rgb * frame.key_color.a * 2.2, albedo, metallic, roughness, f0) * shadow;
    lo = lo + eval_light(n, v, fill_l, frame.fill_color.rgb * frame.fill_color.a * 0.9, albedo, metallic, roughness, f0);
    lo = lo + eval_light(n, v, rim_l, frame.rim_color.rgb * frame.rim_color.a * 1.1, albedo, metallic, roughness, f0);

    let ndv = max(dot(n, v), 0.0);
    let f_env = fresnel_schlick_roughness(ndv, f0, roughness);
    let kd_env = (vec3<f32>(1.0) - f_env) * (1.0 - metallic);
    let refl = reflect(-v, n);
    let diff_ibl = studio_ibl(n, 0.92) * albedo * kd_env * 0.45;
    let spec_ibl = studio_ibl(refl, roughness) * f_env * 0.55;
    let color = max(lo + diff_ibl + spec_ibl, vec3<f32>(0.0));
    return vec4<f32>(color, 1.0);
}
