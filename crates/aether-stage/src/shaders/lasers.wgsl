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
    out.uv = p * 0.5 + 0.5;
    return out;
}

fn beam_cone(uv: vec2<f32>, origin: vec2<f32>, dir: vec2<f32>, width: f32, soft: f32) -> f32 {
    let rel = uv - origin;
    let proj = dot(rel, dir);
    if (proj <= 0.0) {
        return 0.0;
    }
    let perp = abs(rel.x * dir.y - rel.y * dir.x);
    let spread = width + proj * soft;
    let core = smoothstep(spread, 0.0, perp);
    let atten = exp(-proj * 1.15);
    return core * atten;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.blackout > 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    let aspect = u.resolution.x / u.resolution.y;
    var p = (in.uv * 2.0 - 1.0);
    p.x *= aspect;

    var hdr = vec3<f32>(0.0);

    // Subtle mirror-wet obsidian horizon floor (y < -0.38).
    let floor_y = -0.38;
    let is_floor = p.y < floor_y;
    let sample_p = select(p, vec2<f32>(p.x, floor_y + (floor_y - p.y) * 0.85), is_floor);

    // Build-up narrows laser fan; Drop opens full fan.
    let build_tight = select(0.0, clamp(1.0 - u.drop_in_bars * 0.25, 0.0, 1.0), u.drop_in_bars >= 0.0);
    let fan_angle = mix(0.65, 0.14, build_tight) + u.kick * 0.12;
    let sweep = sin(u.time * (u.bpm / 120.0) * 0.785) * 0.28;

    // 10 analytical volumetric moving-head laser beams from upper rig.
    for (var i = 0; i < 10; i = i + 1) {
        let fi = f32(i) - 4.5;
        let origin = vec2<f32>(fi * 0.34, 1.08);
        let a = -1.5707963 + fi * fan_angle * 0.14 + sweep * select(-1.0, 1.0, (i % 2) == 0);
        let dir = vec2<f32>(cos(a), sin(a));
        let b = beam_cone(sample_p, origin, dir, 0.004 + u.hat * 0.005, 0.045 + u.kick * 0.04);
        let col = mix(u.primary_rgb.rgb, u.accent_rgb.rgb, f32(i % 2));
        hdr += col * b * (0.35 + u.kick * 0.75 + u.strobe * 1.4);
    }

    // Central sacred-geometry portal ring in the void.
    let ring_center = vec2<f32>(0.0, 0.08);
    let d_ring = length(sample_p - ring_center);
    let ring_r = 0.52 + u.bass * 0.05;
    let ring_glow = exp(-abs(d_ring - ring_r) * (42.0 - u.vocal * 16.0));
    hdr += u.secondary_rgb.rgb * ring_glow * (0.45 + u.vocal * 0.85);

    if (is_floor) {
        let floor_fade = exp(-(floor_y - p.y) * 3.8) * 0.42;
        hdr *= floor_fade;
    }

    hdr *= u.master_dimmer;
    return vec4<f32>(hdr, 1.0);
}
