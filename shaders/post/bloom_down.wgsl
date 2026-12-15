struct BloomParams {
    texel_size: vec4<f32>, // xy = 1 / src_dim, z = threshold_soft_knee (level 0), w = level
};

@group(0) @binding(0) var<uniform> bp: BloomParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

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

fn soft_threshold(c: vec3<f32>, thresh: f32) -> vec3<f32> {
    let lum = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    let knee = thresh * 0.5;
    let rq = clamp(lum - thresh + knee, 0.0, 2.0 * knee);
    let weight = max((rq * rq) / max(4.0 * knee, 1e-4), max(lum - thresh, 0.0)) / max(lum, 1e-4);
    return c * clamp(weight, 0.0, 1.0);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let ts = bp.texel_size.xy;
    let c0 = textureSampleLevel(src_tex, samp, in.uv, 0.0).rgb * 4.0;
    let c1 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(-ts.x, -ts.y), 0.0).rgb;
    let c2 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>( ts.x, -ts.y), 0.0).rgb;
    let c3 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(-ts.x,  ts.y), 0.0).rgb;
    let c4 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>( ts.x,  ts.y), 0.0).rgb;
    var sum = (c0 + c1 + c2 + c3 + c4) * 0.125;

    // Gentle soft-knee filter on pass 0 to prevent fog from turning milky
    if bp.texel_size.w < 0.5 {
        sum = soft_threshold(sum, bp.texel_size.z);
    }
    return vec4<f32>(max(sum, vec3<f32>(0.0)), 1.0);
}
