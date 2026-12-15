#include "common/uniforms.wgsl"
#include "common/noise.wgsl"
#include "common/sdf.wgsl"
#include "common/lighting.wgsl"

@group(0) @binding(0) var<uniform> u: FrameUniforms;

struct VertexOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VertexOut {
    let x = f32((vid << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(vid & 2u) * 2.0 - 1.0;
    var out: VertexOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

// Smooth ferrofluid / liquid-chrome heightfield driven by smoothed bass_env + kick ripples
fn surface_height(xz: vec2<f32>) -> f32 {
    let t = u.time_res.x;
    let bass = u.audio_a.w;
    let energy = u.audio_b.y;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;
    let swell_amp = u.scene_params.x * (0.045 + 0.14 * bass + 0.06 * drop_w) * (1.0 - 0.65 * break_w);

    // 3 broad Gerstner-like smooth swells (low frequency = heavy liquid metal, never jittery)
    let w1 = sin(dot(xz, vec2<f32>(0.48, 0.32)) - t * 1.15);
    let w2 = sin(dot(xz, vec2<f32>(-0.35, 0.56)) - t * 0.92 + 1.3);
    let w3 = cos(dot(xz, vec2<f32>(0.22, -0.44)) + t * 0.75);
    var h = (w1 * 0.45 + w2 * 0.35 + w3 * 0.20) * swell_amp;

    // Subtle organic liquid-metal FBM undulation
    let organic = (fbm2(xz * 0.35 + vec2<f32>(t * 0.08, -t * 0.06)) - 0.5) * (0.08 + 0.12 * energy);
    h += organic;

    // Expanding circular kick ripple rings (u.ripples[0..6]: age, seed_x, seed_z, strength)
    let ripple_amp = (0.035 + 0.065 * drop_w) * (1.0 - 0.85 * break_w);
    for (var i = 0; i < 6; i++) {
        let rp = u.ripples[i];
        let age = rp.x;
        if age < 3.6 && rp.w > 0.05 {
            let d = length(xz - rp.yz);
            let front = age * 4.4;
            let ring_env = exp(-abs(d - front) * 1.45) * exp(-age * 0.85);
            let ring_wave = sin((d - front) * 5.2);
            h += ring_wave * ring_env * rp.w * ripple_amp;
        }
    }

    // Smooth boundary fade so far horizon stays clean
    let dist_fade = exp(-dot(xz, xz) * 0.0012);
    return h * dist_fade;
}

fn surface_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.025;
    let h_l = surface_height(p.xz - vec2<f32>(e, 0.0));
    let h_r = surface_height(p.xz + vec2<f32>(e, 0.0));
    let h_d = surface_height(p.xz - vec2<f32>(0.0, e));
    let h_u = surface_height(p.xz + vec2<f32>(0.0, e));
    return normalize(vec3<f32>(h_l - h_r, 2.0 * e, h_d - h_u));
}

// Evaluate sculpted virtual studio area lights reflected in the liquid chrome (against pure #000000 void!)
fn sample_area_lights(rd: vec3<f32>) -> vec3<f32> {
    if rd.y <= 0.0 {
        return vec3<f32>(0.0);
    }

    let t = u.time_res.x;
    let snare = u.audio_a.y;
    let kick = u.audio_a.x;
    let energy = u.audio_b.y;
    let intro_w = u.section_weights.x;
    let build_w = u.section_weights.y;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;

    let power = u.fog_params.z * (intro_w * 0.35 + build_w * 0.85 + drop_w * 1.35 + break_w * 0.18) * (0.75 + 0.45 * energy);
    let accent_gate = u.color_accent.w * (1.0 - 0.85 * break_w);

    // Project reflected ray onto ceiling light plane y = 7.5
    let hit_t = 7.5 / max(rd.y, 0.008);
    let lp = rd.xz * hit_t;

    // Light 1: Sculpted tungsten architectural light bar sweeping across ceiling on snares
    let bar1_ang = 0.18 * sin(t * 0.25) + snare * 0.22 * (1.0 - break_w);
    let lp1 = rot2(bar1_ang) * (lp - vec2<f32>(0.0, -5.5));
    let d_bar1 = max(abs(lp1.x) - 10.5, abs(lp1.y) - 0.55);
    let bar1_soft = exp(-max(d_bar1, 0.0) * 1.65) * 0.85 + smoothstep(0.18, -0.05, d_bar1) * 3.8;
    let bar1_col = u.color_neutral.rgb * bar1_soft * power * (0.85 + 0.35 * snare);

    // Light 2: Deep crimson/amber horizon arc ribbon behind the swells (pulses on kicks & drops)
    let arc_dist = abs(length(lp - vec2<f32>(0.0, -14.0)) - 11.5);
    let bar2_soft = exp(-max(arc_dist - 0.45, 0.0) * 1.3) * 0.7 + smoothstep(0.45, 0.05, arc_dist) * 3.2;
    let bar2_col = u.color_accent.rgb * bar2_soft * power * accent_gate * (0.35 + 0.85 * drop_w + 0.55 * kick);

    // Horizon distance fade so far edge dissolves cleanly into #000000 black
    let sky_fade = exp(-dot(lp, lp) * 0.00055);
    return (bar1_col + bar2_col) * sky_fade;
}

fn trace_surface(ro: vec3<f32>, rd: vec3<f32>) -> f32 {
    if rd.y > 0.12 {
        return -1.0;
    }
    var t = 0.4;
    var prev_h = 0.0;
    var prev_t = t;

    for (var i = 0; i < 84; i++) {
        let p = ro + rd * t;
        let h = surface_height(p.xz);
        let diff = p.y - h;
        if diff < 0.008 * (1.0 + 0.02 * t) {
            // Binary refinement for crisp chrome normal
            var lo = prev_t;
            var hi = t;
            for (var b = 0; b < 5; b++) {
                let mid = 0.5 * (lo + hi);
                let mp = ro + rd * mid;
                if mp.y - surface_height(mp.xz) > 0.0 {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            return 0.5 * (lo + hi);
        }
        prev_t = t;
        prev_h = diff;
        t += max(diff * 0.48, 0.045 * (1.0 + 0.04 * t));
        if t > 75.0 || (p.y > 3.5 && rd.y > 0.0) {
            break;
        }
    }
    let _p = prev_h;
    return -1.0;
}

@fragment
fn fs_main(@builtin(position) frag_coord: vec4<f32>) -> FsOut {
    let uv = fs_uv(frag_coord.xy, u.ray_res.xy);
    let ro = u.cam_pos.xyz;
    let rd = primary_ray_dir(uv, u);

    let t_hit = trace_surface(ro, rd);
    var t_final = 90.0;
    var hdr = vec3<f32>(0.0);

    if t_hit > 0.0 {
        t_final = t_hit;
        let p = ro + rd * t_hit;
        let n = surface_normal(p);
        let v = -rd;
        let refl_rd = reflect(rd, n);

        // Dark liquid chrome Fresnel: near-black dark obsidian faces, sharp bright ribbon reflections on curves
        let ndotv = clamp(dot(n, v), 0.0, 1.0);
        let fresnel = 0.08 + 0.92 * pow(1.0 - ndotv, 4.2);

        // Multi-sample tiny gloss spread for silky liquid-chrome highlight roll-off
        let refl_c = sample_area_lights(refl_rd);
        let refl_r = sample_area_lights(normalize(refl_rd + vec3<f32>(0.015, 0.008, 0.0)));
        let refl_l = sample_area_lights(normalize(refl_rd - vec3<f32>(0.015, -0.008, 0.0)));
        let refl = refl_c * 0.55 + (refl_r + refl_l) * 0.225;

        // Subtle rim catch on wave crests facing away from camera
        let crest_ao = clamp(0.65 + p.y * 1.8, 0.25, 1.15);
        let horizon_fade = exp(-t_hit * 0.022);
        hdr = refl * fresnel * crest_ao * horizon_fade;
    } else {
        // Pure #000000 black void above the liquid-chrome horizon
        hdr = vec3<f32>(0.0);
    }

    var out: FsOut;
    out.hdr = vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
    out.depth = t_final;
    return out;
}
