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

struct Particle {
    pos: vec4<f32>,
    vel: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: StageUniforms;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) alpha: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) v_idx: u32) -> VsOut {
    let p = particles[v_idx];
    let angle = u.time * u.cam_drift_speed;
    let ca = cos(angle);
    let sa = sin(angle);

    let world = p.pos.xyz;
    let rx = world.x * ca - world.z * sa;
    let rz = world.x * sa + world.z * ca + 5.8;
    let ry = world.y - 0.35;

    let aspect = u.resolution.x / u.resolution.y;
    let fov = 1.45;
    let z = max(rz, 0.2);

    var out: VsOut;
    out.clip_pos = vec4<f32>((rx * fov) / (aspect * z), (ry * fov) / z, clamp(0.1 / z, 0.0, 0.999), 1.0);

    let energy = p.vel.w;
    let col = mix(u.primary_rgb.rgb, u.accent_rgb.rgb, energy);
    let life_fade = sin(clamp(p.pos.w, 0.0, 1.0) * 3.1415926);
    out.color = col * (0.28 + u.kick * 0.55 + u.vocal * 0.35);
    out.alpha = life_fade * 0.22 * u.master_dimmer * (1.0 - u.blackout);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(in.color * in.alpha, in.alpha);
}
