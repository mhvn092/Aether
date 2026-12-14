struct StageUniforms {
    resolution: vec2<f32>,
    time: f32,
    dt: f32,
    bpm: f32,
    beat_phase: f32,
    drop_in_bars: f32,
    section: u32,
    kick: f32,
    snare: f32,
    hat: f32,
    vocal: f32,
    bass: f32,
    loudness: f32,
    master_dimmer: f32,
    blackout: f32,
    strobe: f32,
    particle_count: u32,
    cam_drift_speed: f32,
    _pad0: f32,
    primary_rgb: vec4<f32>,
    secondary_rgb: vec4<f32>,
    accent_rgb: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: StageUniforms;
@group(0) @binding(1) var hdr_tex: texture_2d<f32>;
@group(0) @binding(2) var hdr_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var verts = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0)
    );
    let p = verts[idx];
    var out: VsOut;
    out.pos = vec4<f32>(p, 0.0, 1.0);
    out.uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    return out;
}

// AgX-inspired smooth highlight compression preserving saturated concert lasers.
fn agx_tonemap(x: vec3<f32>) -> vec3<f32> {
    let a = max(x, vec3<f32>(0.0));
    let mapped = (a * (2.51 * a + 0.03)) / (a * (2.43 * a + 0.59) + 0.14);
    return clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0));
}

fn ign_dither(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.blackout > 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    let texel = 1.0 / u.resolution;
    let center = textureSample(hdr_tex, hdr_sampler, in.uv).rgb;

    // 13-tap Karis-weighted HDR bloom kernel across two radii.
    var bloom = vec3<f32>(0.0);
    let r1 = texel * 3.5;
    let r2 = texel * 11.0;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>(-r1.x, -r1.y)).rgb * 0.12;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>( r1.x, -r1.y)).rgb * 0.12;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>(-r1.x,  r1.y)).rgb * 0.12;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>( r1.x,  r1.y)).rgb * 0.12;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>(-r2.x,  0.0)).rgb * 0.13;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>( r2.x,  0.0)).rgb * 0.13;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>( 0.0, -r2.y)).rgb * 0.13;
    bloom += textureSample(hdr_tex, hdr_sampler, in.uv + vec2<f32>( 0.0,  r2.y)).rgb * 0.13;

    let hdr = center + max(bloom - vec3<f32>(0.18), vec3<f32>(0.0)) * 0.65;
    var ldr = agx_tonemap(hdr);

    // Subtle IGN dither only on non-black lit regions, then HARD #000000 LED black-floor clamp.
    let peak = max(ldr.r, max(ldr.g, ldr.b));
    if (peak < 0.008) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let dither = (ign_dither(in.pos.xy) - 0.5) * (1.0 / 255.0);
    ldr = clamp(ldr + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(ldr, 1.0);
}
