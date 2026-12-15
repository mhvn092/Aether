#include "common/uniforms.wgsl"
#include "common/noise.wgsl"

@group(0) @binding(0) var<uniform> u: FrameUniforms;
@group(0) @binding(1) var hdr_tex: texture_2d<f32>;
@group(0) @binding(2) var part_tex: texture_2d<f32>;
@group(0) @binding(3) var bloom_tex: texture_2d<f32>;
@group(0) @binding(4) var ref_tex: texture_2d<f32>;
@group(0) @binding(5) var samp: sampler;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    let x = f32((vid << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vid & 2u) * 2.0 - 1.0;
    var out: VertexOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

// Benjamin Wrensch / Troy Sobotka AgX approximation (filmic highlight desaturation)
fn agx_default_contrast(x: vec3<f32>) -> vec3<f32> {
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

fn tonemap_agx(col_in: vec3<f32>) -> vec3<f32> {
    let inset = mat3x3<f32>(
        vec3<f32>(0.84247906, 0.04232824, 0.04237565),
        vec3<f32>(0.07843360, 0.87846864, 0.07843360),
        vec3<f32>(0.07922375, 0.07916613, 0.87914297),
    );
    let outset = mat3x3<f32>(
        vec3<f32>( 1.19687900, -0.05289685, -0.05297163),
        vec3<f32>(-0.09802088,  1.15190313, -0.09804345),
        vec3<f32>(-0.09902974, -0.09896118,  1.15107368),
    );

    let min_ev = -12.47393;
    let max_ev = 4.026069;

    var v = inset * max(col_in, vec3<f32>(0.0));
    v = max(v, vec3<f32>(1e-10));
    v = log2(v);
    v = clamp((v - min_ev) / (max_ev - min_ev), vec3<f32>(0.0), vec3<f32>(1.0));
    v = agx_default_contrast(v);
    v = outset * v;
    return clamp(v, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    // F11 reference split-screen mode: show_ctrl.z carries split flag in high bit? No, use cam_fwd.w >= 10.0?
    // Wait: keep clean — ref split is stored in `scene_params.w > 0.5` only when ref is active?
    // Better: `show_ctrl.w` has fractional bit or `cam_right.w`? Let's encode split in `bands_1.w`? No!
    // Let's check: we can pass `ref_split_x` cleanly by checking `u.time_res.y < 0.0`? No, dt is positive.
    // Even cleaner: `textureDimensions(ref_tex).x > 1u` when F11 split view is active!
    let ref_dim = textureDimensions(ref_tex);
    if ref_dim.x > 1u && in.uv.x > 0.5 {
        let ref_col = textureSampleLevel(ref_tex, samp, vec2<f32>((in.uv.x - 0.5) * 2.0, in.uv.y), 0.0).rgb;
        return vec4<f32>(ref_col, 1.0);
    }

    let hdr_scene = textureSampleLevel(hdr_tex, samp, in.uv, 0.0).rgb;
    let hdr_part = textureSampleLevel(part_tex, samp, in.uv, 0.0).rgb;
    let hdr_bloom = textureSampleLevel(bloom_tex, samp, in.uv, 0.0).rgb;

    let bloom_mul = u.cam_up.w;
    let exposure = u.cam_right.w * (1.0 + 0.25 * u.show_ctrl.z);
    var hdr = (hdr_scene + hdr_part + hdr_bloom * bloom_mul) * exposure;

    // Strobe flash (photosafe <= 3 Hz additive lift on brights)
    hdr += hdr * u.show_ctrl.z * 0.45;

    // AgX cinematic tonemap
    var ldr = tonemap_agx(hdr);

    // Subtle filmic S-curve contrast boost
    ldr = mix(ldr, ldr * ldr * (3.0 - 2.0 * ldr), 0.22);

    // Elliptical vignette (stronger in Intro/Break per Spec Section 5.1)
    let break_w = u.section_weights.w;
    let intro_w = u.section_weights.x;
    let vig_strength = u.color_neutral.w * (1.0 + 0.35 * intro_w + 0.55 * break_w);
    let centered = in.uv * 2.0 - 1.0;
    let vig = clamp(1.0 - dot(centered * vec2<f32>(0.85, 1.0), centered * vec2<f32>(0.85, 1.0)) * vig_strength, 0.0, 1.0);
    ldr *= vig;

    // 35mm subtle monochrome film grain (eliminates LED gradient banding)
    let grain_amt = u.fog_params.w * (1.0 + 0.45 * break_w);
    let g = (ign_temporal(in.pos.xy, u.ray_res.z) - 0.5) * grain_amt;
    ldr = clamp(ldr + vec3<f32>(g * (0.25 + 0.75 * dot(ldr, vec3<f32>(0.333)))), vec3<f32>(0.0), vec3<f32>(1.0));

    // Rule 1: Hard LED black-floor clamp (never glow grey on black LED panels)
    let luma = dot(ldr, vec3<f32>(0.2126, 0.7152, 0.0722));
    let toe = smoothstep(0.008, 0.032, luma);
    ldr *= toe;

    // Master dimmer and fade-through-black transition
    let out_mul = clamp(u.show_ctrl.x, 0.0, 1.0) * clamp(1.0 - u.show_ctrl.y, 0.0, 1.0);
    ldr *= out_mul;

    // F11 divider line
    if ref_dim.x > 1u && abs(in.uv.x - 0.5) < 0.0015 {
        ldr = vec3<f32>(0.85);
    }

    return vec4<f32>(ldr, 1.0);
}
