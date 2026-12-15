#include "common/uniforms.wgsl"

struct Particle {
    pos: vec4<f32>, // xyz=world pos, w=life 0..1
    vel: vec4<f32>, // xyz=velocity, w=size
};

@group(0) @binding(0) var<uniform> u: FrameUniforms;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;
@group(0) @binding(2) var depth_tex: texture_2d<f32>;

struct PartVsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) quad_uv: vec2<f32>,
    @location(1) view_z: f32,
    @location(2) alpha: f32,
};

@vertex
fn vs_render(@builtin(vertex_index) vid: u32, @builtin(instance_index) iid: u32) -> PartVsOut {
    let p = particles[iid];
    var out: PartVsOut;

    // Particles are a subtle dust garnish ONLY for MONOLITH (0) and FIGURE (3); keep CATHEDRAL (1) & SURFACE (2) razor-clean
    if u.show_ctrl.w > 0.5 && u.show_ctrl.w < 2.5 {
        out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.view_z = 999.0;
        out.alpha = 0.0;
        return out;
    }

    // Restrained garnish density: only render 1/16th in Intro, up to 1/4 in Drop
    let density_gate = u.section_weights.x * 0.05 + u.section_weights.y * 0.14 + u.section_weights.z * 0.25 + u.section_weights.w * 0.01;
    if f32(iid % 32u) / 32.0 > density_gate {
        out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.view_z = 999.0;
        out.alpha = 0.0;
        return out;
    }

    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0,  1.0),
    );
    let corner = corners[vid % 6u];
    out.quad_uv = corner;

    let rel = p.pos.xyz - u.cam_pos.xyz;
    let vz = dot(rel, u.cam_fwd.xyz);
    let vx = dot(rel, u.cam_right.xyz);
    let vy = dot(rel, u.cam_up.xyz);

    if vz <= 0.4 || vz > 85.0 {
        out.pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.view_z = 999.0;
        out.alpha = 0.0;
        return out;
    }

    let tan_half = u.cam_pos.w;
    let aspect = u.ray_res.w;
    let ndc_x = vx / (vz * aspect * tan_half);
    let ndc_y = vy / (vz * tan_half);

    let r_world = p.vel.w * (0.75 + 0.55 * u.section_weights.z);
    let sx = r_world / (vz * aspect * tan_half);
    let sy = r_world / (vz * tan_half);

    out.pos = vec4<f32>(ndc_x + corner.x * sx, ndc_y + corner.y * sy, 0.0, 1.0);
    out.view_z = vz;

    let life_fade = sin(clamp(p.pos.w, 0.0, 1.0) * 3.14159265);
    let sec_vis = u.section_weights.x * 0.25
        + u.section_weights.y * 0.65
        + u.section_weights.z * 1.0
        + u.section_weights.w * 0.03;
    let cone_dist = length(p.pos.xz * vec2<f32>(1.0, 0.8));
    let beam_lit = exp(-cone_dist * cone_dist * 0.045);
    out.alpha = life_fade * sec_vis * beam_lit;
    return out;
}

@fragment
fn fs_render(in: PartVsOut) -> @location(0) vec4<f32> {
    if in.alpha <= 0.005 {
        discard;
    }
    let r2 = dot(in.quad_uv, in.quad_uv);
    if r2 > 1.0 {
        discard;
    }

    let full_uv = in.pos.xy / u.time_res.zw;
    let ray_dim = textureDimensions(depth_tex);
    let ray_coord = clamp(
        vec2<i32>(full_uv * vec2<f32>(ray_dim)),
        vec2<i32>(0),
        vec2<i32>(ray_dim) - vec2<i32>(1),
    );
    let scene_t = textureLoad(depth_tex, ray_coord, 0).x;

    // Ray distance approx from view_z (conservative check along view ray)
    if in.view_z > scene_t - 0.5 {
        discard;
    }

    let soft = pow(1.0 - r2, 3.6);
    let ember_mix = clamp(u.section_weights.z * 0.75 + u.audio_a.x * 0.25, 0.0, 1.0) * u.color_accent.w;
    let col = mix(u.color_neutral.rgb, u.color_accent.rgb, ember_mix);
    return vec4<f32>(col * soft * in.alpha * (0.12 + 0.20 * u.audio_b.y), 1.0);
}
