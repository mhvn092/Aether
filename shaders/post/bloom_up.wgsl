struct BloomParams {
    texel_size: vec4<f32>, // xy = 1 / src_dim, z = unused, w = radius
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

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let ts = bp.texel_size.xy * bp.texel_size.w;
    let s1 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(-ts.x * 2.0, 0.0), 0.0).rgb;
    let s2 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>( ts.x * 2.0, 0.0), 0.0).rgb;
    let s3 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(0.0, -ts.y * 2.0), 0.0).rgb;
    let s4 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(0.0,  ts.y * 2.0), 0.0).rgb;

    let d1 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(-ts.x, -ts.y), 0.0).rgb * 2.0;
    let d2 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>( ts.x, -ts.y), 0.0).rgb * 2.0;
    let d3 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>(-ts.x,  ts.y), 0.0).rgb * 2.0;
    let d4 = textureSampleLevel(src_tex, samp, in.uv + vec2<f32>( ts.x,  ts.y), 0.0).rgb * 2.0;

    let sum = (s1 + s2 + s3 + s4 + d1 + d2 + d3 + d4) / 12.0;
    return vec4<f32>(max(sum, vec3<f32>(0.0)), 1.0);
}
