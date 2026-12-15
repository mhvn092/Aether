#include "common/uniforms.wgsl"
#include "common/noise.wgsl"

struct Particle {
    pos: vec4<f32>, // xyz=world pos, w=life 0..1
    vel: vec4<f32>, // xyz=velocity, w=size
};

@group(0) @binding(0) var<uniform> u: FrameUniforms;
@group(0) @binding(1) var<storage, read_write> particles: array<Particle>;

@compute @workgroup_size(128)
fn cs_update(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    let count = arrayLength(&particles);
    if idx >= count {
        return;
    }

    var p = particles[idx];
    let dt = clamp(u.time_res.y, 0.001, 0.05);
    let t = u.time_res.x;
    let drop_w = u.section_weights.z;
    let build_w = u.section_weights.y;
    let kick = u.audio_a.x;

    // Initialize or respawn dead particles around the volumetric beam halo (behind/beside subject, never cluttering dark foreground)
    if p.pos.w <= 0.0 || p.pos.w > 1.0 || p.pos.y < 0.25 || p.pos.y > 22.0 {
        let seed = vec3<f32>(f32(idx) * 0.137, t * 3.17, f32(idx % 97u) * 0.73);
        let h = hash33(seed);
        let angle = h.x * 6.2831853;
        let radius = 2.2 + pow(h.y, 0.75) * 9.5;
        let y = 0.6 + h.z * 19.5;
        p.pos = vec4<f32>(cos(angle) * radius, y, -1.5 - abs(sin(angle)) * radius * 0.75, 0.05 + fract(h.x * 7.1) * 0.35);
        p.vel = vec4<f32>(
            (h.y - 0.5) * 0.18,
            0.22 + h.z * 0.55 + drop_w * 0.5,
            (h.x - 0.5) * 0.18,
            0.032 + fract(h.z * 13.7) * 0.045,
        );
    }

    let np = p.pos.xyz * 0.22 + vec3<f32>(0.0, t * 0.12, 0.0);
    let drift = vec3<f32>(
        vnoise3(np) - 0.5,
        0.35 + 0.4 * vnoise3(np + vec3<f32>(7.1, 2.3, 4.9)),
        vnoise3(np + vec3<f32>(13.7, 5.1, 9.2)) - 0.5,
    );

    let speed_mul = 0.45 + 0.65 * build_w + 1.15 * drop_w + 0.35 * kick;
    p.vel.x = mix(p.vel.x, drift.x * 0.65, dt * 1.5);
    p.vel.y = mix(p.vel.y, (0.32 + drift.y * 0.65) * speed_mul, dt * 1.8);
    p.vel.z = mix(p.vel.z, drift.z * 0.65, dt * 1.5);

    p.pos = vec4<f32>(p.pos.xyz + p.vel.xyz * dt, p.pos.w + dt * (0.09 + 0.08 * drop_w));
    particles[idx] = p;
}
