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
@group(0) @binding(1) var beauty_tex: texture_2d<f32>;
@group(0) @binding(2) var aov_tex: texture_2d<f32>; // RG = normal XY, B = depth, A = emissive mask
@group(0) @binding(3) var tex_sampler: sampler;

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

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.blackout > 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let beauty = textureSample(beauty_tex, tex_sampler, in.uv);
    let mask = beauty.a;
    if (mask < 0.02) {
        discard;
    }

    let aov = textureSample(aov_tex, tex_sampler, in.uv);
    let nxy = aov.xy * 2.0 - 1.0;
    let nz = sqrt(max(0.0, 1.0 - dot(nxy, nxy)));
    let normal = normalize(vec3<f32>(nxy, nz));
    let depth = aov.z;
    let emissive_mask = aov.w;

    // Live beat-synced orbiting rim light across the pre-baked Normal pass.
    let light_angle = u.time * (u.bpm / 120.0) * 1.25;
    let rim_dir = normalize(vec3<f32>(cos(light_angle), 0.35 + u.kick * 0.4, sin(light_angle) * 0.5 + 0.35));
    let ndotl = max(dot(normal, rim_dir), 0.0);
    let fresnel = pow(1.0 - max(normal.z, 0.0), 2.5);
    let rim_energy = (ndotl * 0.65 + fresnel * 0.95) * (0.35 + u.kick * 1.65 + u.strobe * 1.2);

    // Vocal-driven emissive seams / visor glow from the baked Emissive mask.
    let emissive = u.accent_rgb.rgb * emissive_mask * (0.4 + u.vocal * 2.4 + u.kick * 0.8);

    // Depth-aware atmospheric haze blend (farther parts pick up subtle rig scatter).
    let depth_haze = smoothstep(0.35, 0.95, depth) * 0.18 * u.primary_rgb.rgb;

    let lit = beauty.rgb * (0.45 + u.loudness * 0.45)
        + u.accent_rgb.rgb * rim_energy * 0.55
        + emissive
        + depth_haze;

    return vec4<f32>(lit * u.master_dimmer * mask, mask);
}
