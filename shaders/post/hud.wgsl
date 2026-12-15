struct HudGlobals {
    screen_size: vec4<f32>, // xy = width, height
};

struct HudQuad {
    rect: vec4<f32>,      // x, y, w, h in pixels
    color: vec4<f32>,     // rgba
    glyph_data: vec4<u32>,// x = lo 28 bits (rows 0..3), y = hi 21 bits (rows 4..6), z = is_text (0 or 1), w = unused
};

@group(0) @binding(0) var<uniform> hg: HudGlobals;
@group(0) @binding(1) var<storage, read> quads: array<HudQuad>;

struct HudVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) glyph_lo: u32,
    @location(3) @interpolate(flat) glyph_hi: u32,
    @location(4) @interpolate(flat) is_text: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> HudVsOut {
    let q = quads[iid];
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );
    let c = corners[vid % 6u];
    let px = q.rect.xy + c * q.rect.zw;
    let ndc = vec2<f32>(
        (px.x / hg.screen_size.x) * 2.0 - 1.0,
        1.0 - (px.y / hg.screen_size.y) * 2.0,
    );

    var out: HudVsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    out.uv = c;
    out.color = q.color;
    out.glyph_lo = q.glyph_data.x;
    out.glyph_hi = q.glyph_data.y;
    out.is_text = q.glyph_data.z;
    return out;
}

@fragment
fn fs_main(in: HudVsOut) -> @location(0) vec4<f32> {
    if in.is_text == 0u {
        return in.color;
    }
    let gx = u32(clamp(floor(in.uv.x * 5.0), 0.0, 4.0));
    let gy = u32(clamp(floor(in.uv.y * 7.0), 0.0, 6.0));
    let bit_idx = gy * 5u + gx;
    var on = 0u;
    if bit_idx < 20u {
        on = (in.glyph_lo >> bit_idx) & 1u;
    } else {
        on = (in.glyph_hi >> (bit_idx - 20u)) & 1u;
    }
    if on == 0u {
        discard;
    }
    return in.color;
}
