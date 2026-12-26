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

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var beauty_hdr: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_2d<f32>;
@group(0) @binding(3) var normal_tex: texture_2d<f32>;
@group(0) @binding(4) var mask_tex: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
    let x = f32((idx & 1u) << 2u) - 1.0;
    let y = f32((idx & 2u) << 1u) - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn load_clamped_i(tex: texture_2d<f32>, p: vec2<i32>, dims: vec2<i32>) -> vec4<f32> {
    let cp = clamp(p, vec2<i32>(0), dims - vec2<i32>(1));
    return textureLoad(tex, cp, 0);
}

fn linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let cl = max(c, vec3<f32>(0.0));
    let low = cl * 12.92;
    let high = 1.055 * pow(cl, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055);
    return clamp(select(high, low, cl <= vec3<f32>(0.0031308)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn agx_default_contrast_approx(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2
        - 40.14 * x4 * x
        + 31.96 * x4
        - 6.868 * x2 * x
        + 0.4298 * x2
        + 0.1191 * x
        - 0.00232;
}

fn agx_tonemap(color: vec3<f32>) -> vec3<f32> {
    let agx_mat = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104),
    );
    let agx_inv = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116),
    );
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    var val = agx_mat * max(color, vec3<f32>(0.0));
    val = clamp(log2(max(val, vec3<f32>(1e-6))), vec3<f32>(min_ev), vec3<f32>(max_ev));
    val = (val - vec3<f32>(min_ev)) / (max_ev - min_ev);
    val = agx_default_contrast_approx(val);
    val = agx_inv * val;
    return clamp(pow(max(val, vec3<f32>(0.0)), vec3<f32>(2.2)), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn tone_map(c: vec3<f32>, mode: f32) -> vec3<f32> {
    if mode > 1.5 {
        return c / (vec3<f32>(1.0) + max(c, vec3<f32>(0.0)));
    }
    if mode > 0.5 {
        return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    return agx_tonemap(c);
}

fn compute_edge(coord: vec2<i32>, dims: vec2<i32>, radius: i32) -> f32 {
    let center_d = load_clamped_i(depth_tex, coord, dims).r;
    let center_m = load_clamped_i(mask_tex, coord, dims).rgb;

    var gx_d = 0.0;
    var gy_d = 0.0;
    var gx_n = vec3<f32>(0.0);
    var gy_n = vec3<f32>(0.0);
    var mask_diff = 0.0;

    let kx = array<f32, 9>(-1.0, 0.0, 1.0, -2.0, 0.0, 2.0, -1.0, 0.0, 1.0);
    let ky = array<f32, 9>(-1.0, -2.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0);
    let far = max(frame.depth_range.y, 1.0);
    var k: i32 = 0;
    for (var dy: i32 = -1; dy <= 1; dy = dy + 1) {
        for (var dx: i32 = -1; dx <= 1; dx = dx + 1) {
            let p = coord + vec2<i32>(dx * radius, dy * radius);
            let raw_d = load_clamped_i(depth_tex, p, dims).r;
            let d = select(far, raw_d, raw_d > 0.0);
            let n = load_clamped_i(normal_tex, p, dims).rgb * 2.0 - vec3<f32>(1.0);
            let m = load_clamped_i(mask_tex, p, dims).rgb;

            let wx = kx[k];
            let wy = ky[k];
            gx_d = gx_d + d * wx;
            gy_d = gy_d + d * wy;
            gx_n = gx_n + n * wx;
            gy_n = gy_n + n * wy;
            if length(m - center_m) > 0.01 {
                mask_diff = 1.0;
            }
            k = k + 1;
        }
    }

    let d_ref = max(select(far, center_d, center_d > 0.0), 0.25);
    let depth_grad = sqrt(gx_d * gx_d + gy_d * gy_d) / d_ref;
    let normal_grad = sqrt(dot(gx_n, gx_n) + dot(gy_n, gy_n));

    let e_depth = smoothstep(0.18, 0.42, depth_grad);
    let e_norm = smoothstep(1.25, 2.1, normal_grad);
    return max(max(e_depth, e_norm), mask_diff * 0.92);
}

@fragment
fn fs_outline(@builtin(position) frag_pos: vec4<f32>) -> @location(0) vec4<f32> {
    let dims = vec2<i32>(textureDimensions(beauty_hdr));
    let coord = clamp(vec2<i32>(frag_pos.xy), vec2<i32>(0), dims - vec2<i32>(1));
    let hdr = textureLoad(beauty_hdr, coord, 0).rgb;
    var mapped = tone_map(hdr, frame.fill_dir_and_tm.w);
    var srgb = linear_to_srgb(mapped);

    if frame.depth_range.z > 0.5 {
        let radius = max(1, i32(round(frame.depth_range.w * 0.5)));
        let edge = compute_edge(coord, dims, radius);
        srgb = mix(srgb, frame.outline_color.rgb, edge);
    }
    return vec4<f32>(srgb, 1.0);
}
