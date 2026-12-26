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

struct CardUniforms {
    model: mat4x4<f32>,
    normal_matrix: mat4x4<f32>,
    mask_color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;

@group(1) @binding(0) var<uniform> card: CardUniforms;
@group(1) @binding(1) var card_tex: texture_2d<f32>;
@group(1) @binding(2) var card_samp: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertexOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) view_pos: vec3<f32>,
    @location(1) view_normal: vec3<f32>,
    @location(2) world_normal: vec3<f32>,
    @location(3) uv: vec2<f32>,
};

struct GBufferOut {
    @location(0) linear_depth: f32,
    @location(1) normal_enc: vec4<f32>,
    @location(2) mask_color: vec4<f32>,
};

struct ShadowOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@vertex
fn vs_card(in: VertexIn) -> VertexOut {
    let world_pos = card.model * vec4<f32>(in.position, 1.0);
    let view_pos = frame.view * world_pos;
    let world_n = mat3x3<f32>(
        card.normal_matrix[0].xyz,
        card.normal_matrix[1].xyz,
        card.normal_matrix[2].xyz
    ) * in.normal;
    let view_n = mat3x3<f32>(
        frame.view[0].xyz,
        frame.view[1].xyz,
        frame.view[2].xyz
    ) * world_n;
    var out: VertexOut;
    out.clip_pos = frame.view_proj * world_pos;
    out.view_pos = view_pos.xyz;
    out.view_normal = view_n;
    out.world_normal = world_n;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_card_gbuffer(in: VertexOut, @builtin(front_facing) front: bool) -> GBufferOut {
    let tex = textureSample(card_tex, card_samp, in.uv);
    if tex.a < 0.5 {
        discard;
    }
    let n_len = length(in.view_normal);
    var n = select(vec3<f32>(0.0, 0.0, 1.0), in.view_normal / max(n_len, 1e-5), n_len > 1e-5);
    if !front {
        n = -n;
    }
    var out: GBufferOut;
    out.linear_depth = max(-in.view_pos.z, 0.0001);
    out.normal_enc = vec4<f32>(n * 0.5 + vec3<f32>(0.5), 1.0);
    out.mask_color = vec4<f32>(card.mask_color.xyz, 1.0);
    return out;
}

@fragment
fn fs_card_beauty(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let tex = textureSample(card_tex, card_samp, in.uv);
    if tex.a < 0.5 {
        discard;
    }
    let straight = clamp(tex.rgb / max(tex.a, 0.0001), vec3<f32>(0.0), vec3<f32>(1.0));
    let albedo = srgb_to_linear(straight);
    let n_len = length(in.world_normal);
    var n = select(vec3<f32>(0.0, 0.0, 1.0), in.world_normal / max(n_len, 1e-5), n_len > 1e-5);
    if !front {
        n = -n;
    }
    let key_l = normalize(frame.key_dir_and_type.xyz);
    let wrap = clamp(dot(n, key_l) * 0.25 + 0.85, 0.68, 1.08);
    return vec4<f32>(albedo * wrap, 1.0);
}

@vertex
fn vs_card_shadow(in: VertexIn) -> ShadowOut {
    let world_pos = card.model * vec4<f32>(in.position, 1.0);
    var out: ShadowOut;
    out.clip_pos = frame.light_view_proj * world_pos;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_card_shadow(in: ShadowOut) {
    let tex = textureSample(card_tex, card_samp, in.uv);
    if tex.a < 0.5 {
        discard;
    }
}
