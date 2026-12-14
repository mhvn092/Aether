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
    pos: vec4<f32>, // xyz + age
    vel: vec4<f32>, // xyz + hue_mix
};

@group(0) @binding(0) var<uniform> u: StageUniforms;
@group(0) @binding(1) var<storage, read_write> particles: array<Particle>;

fn hash11(p: f32) -> f32 {
    var x = fract(p * 0.1031);
    x *= x + 33.33;
    x *= x + x;
    return fract(x);
}

@compute @workgroup_size(256)
fn cs_main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= u.particle_count) {
        return;
    }

    var p = particles[idx];
    let pos = p.pos.xyz;
    let age = p.pos.w + u.dt * (0.25 + u.loudness * 0.45);

    // Thomas cyclically symmetric strange attractor + audio curl modulation.
    let b = 0.19 - u.bass * 0.045;
    let scale = 1.35;
    let sp = pos * scale;
    let attract = vec3<f32>(
        sin(sp.y) - b * sp.x,
        sin(sp.z) - b * sp.y,
        sin(sp.x) - b * sp.z
    );

    // Swirl around vertical monolith axis + inward compression during Drop builds.
    let r_xz = max(length(pos.xz), 0.05);
    let tangent = vec3<f32>(-pos.z, 0.0, pos.x) / r_xz;
    let build_pull = select(0.0, clamp(1.0 - u.drop_in_bars * 0.25, 0.0, 1.0), u.drop_in_bars >= 0.0);
    let radial = -normalize(pos + vec3<f32>(0.0, 0.001, 0.0)) * (build_pull * 1.8 - u.kick * 1.35);

    let vel = mix(p.vel.xyz, attract * 1.6 + tangent * (0.45 + u.vocal * 0.8) + radial, clamp(u.dt * 4.0, 0.0, 1.0));
    var next_pos = pos + vel * u.dt * (0.75 + u.kick * 0.65);

    // Respawn on overflow or age expiry into a clean torus/pillar ring.
    if (age > 1.0 || length(next_pos) > 7.5) {
        let seed = f32(idx) * 0.00137 + fract(u.time);
        let a = hash11(seed) * 6.2831853;
        let rad = 0.8 + hash11(seed + 17.1) * 2.6;
        let y = (hash11(seed + 43.7) - 0.5) * 3.2;
        next_pos = vec3<f32>(cos(a) * rad, y, sin(a) * rad);
        p.pos = vec4<f32>(next_pos, hash11(seed + 91.3) * 0.25);
    } else {
        p.pos = vec4<f32>(next_pos, age);
    }

    p.vel = vec4<f32>(vel, clamp(length(vel) * 0.35, 0.0, 1.0));
    particles[idx] = p;
}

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

    // Slow forced-perspective low-angle camera orbit.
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
