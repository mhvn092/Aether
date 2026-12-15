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

// Returns vec4(dist, cell_z_idx, seam_mask, ao_hint)
fn map_cathedral(p: vec3<f32>) -> vec4<f32> {
    let spacing = 6.8 * max(u.scene_params.x, 0.4);
    let cell_z = round(p.z / spacing);
    var q = p;
    q.z = p.z - cell_z * spacing;
    q.x = abs(q.x);

    // Brutalist twin piers
    let pier_main = sdRoundBox(q - vec3<f32>(5.4, 5.2, 0.0), vec3<f32>(0.78, 5.4, 0.92), 0.08);
    let pier_plinth = sdRoundBox(q - vec3<f32>(5.4, 0.45, 0.0), vec3<f32>(1.10, 0.45, 1.25), 0.05);

    // Soaring angled brutalist ribs meeting at a pointed cathedral apex overhead (/\)
    var ap = q - vec3<f32>(3.05, 10.6, 0.0);
    let ang = rot2(0.58);
    let ap_xy = ang * ap.xy;
    ap = vec3<f32>(ap_xy.x, ap_xy.y, ap.z);
    let arch_rib = sdRoundBox(ap, vec3<f32>(0.64, 4.4, 0.85), 0.07);

    // Horizontal cross-tie beam near upper vault
    let tie = sdRoundBox(q - vec3<f32>(2.4, 8.8, 0.0), vec3<f32>(2.4, 0.16, 0.32), 0.04);

    // Combine bay geometry cleanly
    var d = opSmoothUnion(pier_main, arch_rib, 0.22);
    d = min(d, pier_plinth);
    d = min(d, tie);

    // Longitudinal outer aisle wall rail so corridor feels enclosed in darkness
    let side_curb = sdRoundBox(q - vec3<f32>(6.6, 0.35, 0.0), vec3<f32>(0.35, 0.35, spacing * 0.55), 0.04);
    d = min(d, side_curb);

    // Architectural seam on inner edge of piers & arch ribs
    let inner_pier_edge = smoothstep(0.18, 0.02, abs(q.x - 4.65)) * smoothstep(0.35, 0.08, abs(q.z)) * step(1.0, q.y) * step(q.y, 9.0);
    let inner_rib_edge = smoothstep(0.22, 0.03, abs(ap.x + 0.65)) * smoothstep(0.35, 0.08, abs(q.z)) * step(7.2, p.y);
    let seam = clamp(max(inner_pier_edge, inner_rib_edge), 0.0, 1.0);

    return vec4<f32>(d, cell_z, seam, 1.0);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.015;
    let d = map_cathedral(p).x;
    return normalize(vec3<f32>(
        map_cathedral(p + vec3<f32>(e, 0.0, 0.0)).x - d,
        map_cathedral(p + vec3<f32>(0.0, e, 0.0)).x - d,
        map_cathedral(p + vec3<f32>(0.0, 0.0, e)).x - d,
    ));
}

fn calc_ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var sca = 1.0;
    for (var i = 0; i < 4; i++) {
        let h = 0.08 + 0.26 * f32(i);
        let d = map_cathedral(p + h * n).x;
        occ += (h - d) * sca;
        sca *= 0.7;
    }
    return clamp(1.0 - 1.3 * occ, 0.08, 1.0);
}

fn shade_arch(p: vec3<f32>, rd: vec3<f32>, hit: vec4<f32>, portal_pos: vec3<f32>, key_col: vec3<f32>) -> vec3<f32> {
    let n = calc_normal(p);
    let v = -rd;
    let ao = calc_ao(p, n);

    // Traveling beat-wave along the arches (one arch per beat)
    let wave_speed = 1.0 + 0.5 * u.section_weights.z;
    let wave_pos = u.cam_pos.z - 6.0 - fract(u.time_res.x * (u.audio_b.z / 60.0) * 0.25 * wave_speed) * 68.0;
    let cell_world_z = hit.y * 6.8 * max(u.scene_params.x, 0.4);
    let wave_dist = abs(cell_world_z - wave_pos);
    let arch_wave = exp(-wave_dist * wave_dist * 0.028) * (1.0 - 0.85 * u.section_weights.w);

    let l_vec = portal_pos - p;
    let l_dist = length(l_vec);
    let l = l_vec / max(l_dist, 1e-4);
    let atten = 1.0 / (1.0 + 0.0012 * l_dist * l_dist);

    let albedo = vec3<f32>(0.008, 0.009, 0.011);
    var col = pbr_direct(n, v, l, albedo, 0.35, 0.24, key_col * (12.0 * atten));

    // Minimal skylight bounce so foreground piers read as crisp dark obsidian silhouettes
    let sky_l = normalize(vec3<f32>(0.0, 1.0, 0.15));
    col += pbr_direct(n, v, sky_l, albedo, 0.20, 0.32, u.color_neutral.rgb * (0.06 + 0.08 * u.audio_b.y) * ao);

    // Rim specular wrapping inner piers toward viewer
    let fresnel = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 4.6);
    col += key_col * fresnel * (0.08 + 0.35 * arch_wave) * ao;

    // Traveling cyan/white arch rim wave along the inner seam
    let kick = u.audio_a.x;
    let accent_gate = u.color_accent.w * (1.0 - 0.88 * u.section_weights.w);
    let seam_col = mix(u.color_neutral.rgb, u.color_accent.rgb, accent_gate);
    col += seam_col * hit.z * (0.08 + 2.4 * arch_wave * (0.5 + 0.5 * kick)) * (1.0 + 0.6 * u.section_weights.z);

    // Distance fog extinction into deep obsidian void
    let dist_cam = length(p - u.cam_pos.xyz);
    let fog_ext = exp(-dist_cam * 0.016);
    return col * fog_ext;
}

fn trace_cathedral(ro: vec3<f32>, rd: vec3<f32>, max_t: f32) -> vec4<f32> {
    var t = 0.05;
    for (var i = 0; i < 84; i++) {
        let p = ro + rd * t;
        let res = map_cathedral(p);
        if res.x < 0.01 * (1.0 + 0.02 * t) {
            return vec4<f32>(t, res.y, res.z, res.w);
        }
        t += res.x * 0.90;
        if t > max_t {
            break;
        }
    }
    return vec4<f32>(-1.0, 0.0, 0.0, 1.0);
}

fn integrate_corridor_rays(
    ro: vec3<f32>,
    rd: vec3<f32>,
    max_t: f32,
    portal_pos: vec3<f32>,
    key_col: vec3<f32>,
    pixel: vec2<f32>,
) -> vec3<f32> {
    let steps = 26;
    let t_start = 8.0;
    let t_end = min(max_t, 58.0);
    if t_end <= t_start + 0.5 {
        return vec3<f32>(0.0);
    }
    let step_len = (t_end - t_start) / f32(steps);
    let jitter = ign_temporal(pixel, u.ray_res.z);
    let spacing = 6.8 * max(u.scene_params.x, 0.4);

    let energy = u.audio_b.y;
    let kick = u.audio_a.x;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;
    let fog_density = u.fog_params.x;

    var accum = vec3<f32>(0.0);
    var trans = 1.0;

    for (var i = 0; i < steps; i++) {
        let t = t_start + (f32(i) + jitter) * step_len;
        let p = ro + rd * t;
        if p.y < 0.0 || p.y > 14.0 || abs(p.x) > 7.0 {
            continue;
        }

        // Overhead skylight shafts pouring down in the gaps BETWEEN arches
        let z_mod = abs(fract(p.z / spacing + 0.5) - 0.5) * spacing;
        let gap_shaft = smoothstep(1.25, 2.65, z_mod) * smoothstep(4.2, 1.0, abs(p.x));
        let floor_haze = exp(-max(p.y, 0.0) * 0.45) * 0.25;
        let d_local = fog_density * 0.14 * (0.25 * floor_haze + 0.75 * gap_shaft) * (1.0 + 0.20 * kick);
        if d_local < 0.0005 {
            continue;
        }

        let to_p = portal_pos - p;
        let dist_p = length(to_p);
        let l_dir = to_p / max(dist_p, 1e-4);
        let phase = hg_phase(dot(rd, l_dir), 0.78) * 1.05 + 0.02;
        let portal_atten = 1.0 / (1.0 + 0.005 * dist_p * dist_p);

        // Overhead skylight shaft contribution
        let sky_shaft = gap_shaft * exp(-max(10.5 - p.y, 0.0) * 0.16) * 0.16;
        let mist_n = 0.75 + 0.5 * vnoise3(p * 0.22 + vec3<f32>(0.0, 0.0, u.time_res.x * 0.1));
        let scatter = key_col * (phase * portal_atten * 0.28 + sky_shaft * 0.55) * d_local * mist_n * (0.55 + 0.5 * energy + 0.45 * drop_w) * (1.0 - 0.78 * break_w);

        accum += trans * scatter * step_len;
        trans *= exp(-d_local * 0.20 * step_len);
        if trans < 0.06 {
            break;
        }
    }
    return accum;
}

@fragment
fn fs_main(@builtin(position) frag_coord: vec4<f32>) -> FsOut {
    let uv = fs_uv(frag_coord.xy, u.ray_res.xy);
    let ro = u.cam_pos.xyz;
    let rd = primary_ray_dir(uv, u);

    let energy = u.audio_b.y;
    let kick = u.audio_a.x;
    let intro_w = u.section_weights.x;
    let build_w = u.section_weights.y;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;

    let sec_light = intro_w * 0.35 + build_w * 0.85 + drop_w * 1.35 + break_w * 0.16;
    let light_power = u.fog_params.z * sec_light * (0.75 + 0.35 * energy + 0.25 * kick);
    let accent_mix = clamp(u.color_accent.w * (0.30 + 0.40 * drop_w + 0.20 * build_w) * (1.0 - 0.85 * break_w), 0.0, 0.65);
    let key_col = mix(u.color_neutral.rgb, u.color_accent.rgb, accent_mix) * light_power;

    let portal_pos = vec3<f32>(0.0, 4.8, ro.z - 56.0);

    var t_floor = 1e6;
    if rd.y < -0.0005 && ro.y > 0.0 {
        let tf = -ro.y / rd.y;
        if tf > 0.0 && tf < 110.0 {
            t_floor = tf;
        }
    }

    let hit = trace_cathedral(ro, rd, min(t_floor, 80.0));
    var t_final = 110.0;
    var hdr = vec3<f32>(0.0);

    if hit.x > 0.0 {
        t_final = hit.x;
        let p = ro + rd * hit.x;
        hdr = shade_arch(p, rd, hit, portal_pos, key_col);
    } else if t_floor < 110.0 {
        t_final = t_floor;
        let pf = ro + rd * t_floor;
        let r_n = normalize(vec3<f32>(
            (vnoise2(pf.xz * 1.4) - 0.5) * 0.015,
            1.0,
            (vnoise2(pf.xz * 1.4 + vec2<f32>(9.1, 3.7)) - 0.5) * 0.015,
        ));
        let refl_rd = reflect(rd, r_n);
        let refl_hit = trace_cathedral(pf + r_n * 0.03, refl_rd, 55.0);
        var refl_col = vec3<f32>(0.0);
        if refl_hit.x > 0.0 {
            let rp = pf + refl_rd * refl_hit.x;
            refl_col = shade_arch(rp, refl_rd, refl_hit, portal_pos, key_col);
        } else {
            let to_p = normalize(portal_pos - pf);
            let p_align = max(dot(refl_rd, to_p), 0.0);
            refl_col = key_col * (pow(p_align, 28.0) * 1.6 + pow(p_align, 140.0) * 4.5);
        }
        let fresnel = 0.04 + 0.96 * pow(clamp(1.0 - max(dot(r_n, -rd), 0.0), 0.0, 1.0), 5.0);
        let dist_fade = exp(-length(pf - ro) * 0.022);
        hdr = refl_col * fresnel * 0.78 * dist_fade;
    } else {
        // Vanishing point portal glow in deep black corridor void
        let to_p = normalize(portal_pos - ro);
        let p_dot = max(dot(rd, to_p), 0.0);
        let portal = pow(p_dot, 54.0) * 0.45 + pow(p_dot, 260.0) * 3.2;
        let arch_mask = smoothstep(4.6, 1.8, abs(rd.x) * 14.0) * smoothstep(-0.02, 0.12, rd.y);
        hdr = key_col * portal * arch_mask;
    }

    hdr += integrate_corridor_rays(ro, rd, t_final, portal_pos, key_col, frag_coord.xy);

    var out: FsOut;
    out.hdr = vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
    out.depth = t_final;
    return out;
}
