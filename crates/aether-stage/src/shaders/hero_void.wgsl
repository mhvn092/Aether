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
@group(0) @binding(1) var<uniform> bones: array<mat4x4<f32>, 64>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) view_dir: vec3<f32>,
    @location(2) local_pos: vec3<f32>,
};

@vertex
fn vs_main(in: VsIn, @builtin(vertex_index) vid: u32) -> VsOut {
    // Dual-weight skeletal skinning matrix (falls back cleanly to identity for static meshes).
    let w_sum = in.weights.x + in.weights.y + in.weights.z + in.weights.w;
    var skin = mat4x4<f32>(
        vec4<f32>(1.0, 0.0, 0.0, 0.0),
        vec4<f32>(0.0, 1.0, 0.0, 0.0),
        vec4<f32>(0.0, 0.0, 1.0, 0.0),
        vec4<f32>(0.0, 0.0, 0.0, 1.0)
    );
    if (w_sum > 0.01) {
        skin = bones[min(in.joints.x, 63u)] * in.weights.x
             + bones[min(in.joints.y, 63u)] * in.weights.y
             + bones[min(in.joints.z, 63u)] * in.weights.z
             + bones[min(in.joints.w, 63u)] * in.weights.w;
    }

    let skinned_pos = (skin * vec4<f32>(in.pos, 1.0)).xyz;
    let skinned_n = normalize((skin * vec4<f32>(in.normal, 0.0)).xyz);

    let half_time = (u.bpm / 120.0) * 0.5;
    let levitate = sin(u.time * half_time * 1.1) * 0.14 + u.kick * 0.08;
    let dissolve = select(0.0, 0.35 + u.vocal * 0.25, u.section == 3u);

    var p = skinned_pos + vec3<f32>(0.0, levitate - 2.35, 0.0);
    if (dissolve > 0.01) {
        let jitter = sin(f32(vid) * 1.73 + u.time * 2.5);
        p += skinned_n * dissolve * (0.3 + 0.7 * abs(jitter));
    }

    let angle = sin(u.time * u.cam_drift_speed) * 0.32;
    let ca = cos(angle);
    let sa = sin(angle);
    let rx = p.x * ca - p.z * sa;
    let rz = p.x * sa + p.z * ca + 7.2;

    let nx = skinned_n.x * ca - skinned_n.z * sa;
    let nz = skinned_n.x * sa + skinned_n.z * ca;

    let aspect = u.resolution.x / u.resolution.y;
    let fov = 1.55;
    let z = max(rz, 0.4);

    var out: VsOut;
    out.clip_pos = vec4<f32>((rx * fov) / (aspect * z), (p.y * fov) / z, clamp(0.1 / z, 0.001, 0.999), 1.0);
    out.world_normal = normalize(vec3<f32>(nx, skinned_n.y, nz));
    out.view_dir = normalize(vec3<f32>(-rx, -p.y, z));
    out.local_pos = skinned_pos;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (u.blackout > 0.5) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }

    let n = normalize(in.world_normal);
    let v = normalize(in.view_dir);
    let fresnel = pow(1.0 - max(dot(n, v), 0.0), 2.6);

    let la = u.time * (u.bpm / 120.0) * 1.1;
    let l1 = normalize(vec3<f32>(cos(la), 0.45, sin(la) * 0.6 + 0.4));
    let l2 = normalize(vec3<f32>(-cos(la * 0.7), -0.25, 0.65));
    let spec1 = pow(max(dot(reflect(-l1, n), v), 0.0), 28.0);
    let spec2 = pow(max(dot(reflect(-l2, n), v), 0.0), 16.0);
    let diff = max(dot(n, l1), 0.0) * 0.25 + 0.04;

    let visor = select(0.0, 1.0, abs(in.local_pos.y - 4.58) < 0.08 && abs(in.local_pos.x) < 0.24);
    let vein = smoothstep(0.95, 0.995, abs(sin(in.local_pos.y * 5.0 + in.local_pos.x * 7.0)));
    let emissive = u.accent_rgb.rgb * (visor * (1.2 + u.vocal * 2.5) + vein * (0.2 + u.kick * 1.1));

    let chrome = u.primary_rgb.rgb * (diff + spec2 * 0.6)
        + u.accent_rgb.rgb * (spec1 * (0.9 + u.kick * 1.4) + fresnel * (0.65 + u.strobe * 1.2));

    let hdr = (chrome + emissive) * u.master_dimmer;
    return vec4<f32>(hdr, 1.0);
}
