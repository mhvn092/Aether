#include "common/uniforms.wgsl"

@group(0) @binding(0) var<uniform> u: FrameUniforms;
@group(0) @binding(1) var cur_tex: texture_2d<f32>;
@group(0) @binding(2) var hist_tex: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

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

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let cur = textureSampleLevel(cur_tex, samp, in.uv, 0.0).rgb;
    let texel = 1.0 / u.ray_res.xy;

    // 3x3 neighborhood AABB clamp to reject ghosting while stabilizing volumetric IGN noise
    var n_min = cur;
    var n_max = cur;
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            if dx == 0 && dy == 0 {
                continue;
            }
            let s = textureSampleLevel(cur_tex, samp, in.uv + vec2<f32>(f32(dx), f32(dy)) * texel, 0.0).rgb;
            n_min = min(n_min, s);
            n_max = max(n_max, s);
        }
    }

    let hist_raw = textureSampleLevel(hist_tex, samp, in.uv, 0.0).rgb;
    // Slight margin around 3x3 min/max so sub-pixel dithering averages smoothly
    let margin = (n_max - n_min) * 0.15 + vec3<f32>(0.002);
    let hist = clamp(hist_raw, max(n_min - margin, vec3<f32>(0.0)), n_max + margin);

    // Frame 0 starts fresh with no history blend
    let blend = select(0.78, 0.0, u.ray_res.z < 1.0);
    let out_rgb = mix(cur, hist, blend);
    return vec4<f32>(max(out_rgb, vec3<f32>(0.0)), 1.0);
}
