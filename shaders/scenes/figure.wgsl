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

// Fast analytical SDF monumental basalt sentinel bust (~8.5m tall)
// Zero noise calls inside map_figure() so raymarching runs at 300+ FPS!
// Returns vec4(dist, mat_id, visor_mask, 0.0)
fn map_figure(p: vec3<f32>) -> vec4<f32> {
    let t = u.time_res.x;

    var q = p;
    let sway = 0.018 * sin(t * 0.35);
    let q_yz = rot2(sway) * (q.yz - vec2<f32>(4.5, 0.0)) + vec2<f32>(4.5, 0.0);
    q = vec3<f32>(q.x, q_yz.x, q_yz.y);

    var s = q;
    s.x = abs(s.x);

    // 1. Stepped dark obsidian plinth
    let plinth_a = sdRoundBox(p - vec3<f32>(0.0, 0.38, 0.0), vec3<f32>(3.8, 0.38, 2.4), 0.05);
    let plinth_b = sdRoundBox(p - vec3<f32>(0.0, 0.88, 0.0), vec3<f32>(3.0, 0.16, 1.85), 0.04);
    let plinth = min(plinth_a, plinth_b);

    // 2. Clean brutalist draped torso & angled architectural shoulder slopes (no ball joints!)
    var tp = s - vec3<f32>(0.0, 2.30, -0.10);
    let chest_ang = rot2(-0.24) * tp.xy;
    tp = vec3<f32>(chest_ang.x, chest_ang.y, tp.z);
    let torso = sdRoundBox(tp, vec3<f32>(2.45, 1.55, 1.02), 0.22);

    var sp = s - vec3<f32>(1.95, 2.85, -0.18);
    let sh_ang = rot2(0.46) * sp.xy;
    sp = vec3<f32>(sh_ang.x, sh_ang.y, sp.z);
    let shoulder = sdRoundBox(sp, vec3<f32>(1.15, 0.62, 0.84), 0.26);
    var body = opSmoothUnion(torso, shoulder, 0.38);

    // Collar bevel & subtle sternal split
    let collar = sdTorus(vec3<f32>(q.x, q.y - 3.72, q.z + 0.08), vec2<f32>(0.92, 0.20));
    body = opSmoothUnion(body, collar, 0.18);
    let chest_cleft = sdBox(q - vec3<f32>(0.0, 2.35, 0.92), vec3<f32>(0.04, 1.35, 0.32));
    body = opChamferSub(body, chest_cleft, 0.05);

    // 3. Neck column
    let neck = sdCylinder(q - vec3<f32>(0.0, 4.20, -0.10), 0.54, 0.78);
    body = opSmoothUnion(body, neck, 0.28);

    // 4. Sleek faceless sculpted basalt head + chamfered visor slit (no headphone blocks)
    var hp = q - vec3<f32>(0.0, 6.08, 0.08);
    let head_yz = rot2(-0.06) * hp.yz;
    hp = vec3<f32>(hp.x, head_yz.x, head_yz.y);
    var hs = hp;
    hs.x = abs(hs.x);

    let cranium = sdEllipsoid(hp - vec3<f32>(0.0, 0.25, -0.05), vec3<f32>(0.95, 1.28, 1.18));
    let jaw = sdRoundBox(hp - vec3<f32>(0.0, -0.62, 0.24), vec3<f32>(0.46, 0.60, 0.75), 0.22);
    var head = opSmoothUnion(cranium, jaw, 0.24);

    let cheek_cut = sdBox(hs - vec3<f32>(1.04, -0.15, 0.45), vec3<f32>(0.26, 1.4, 1.2));
    head = opChamferSub(head, cheek_cut, 0.12);

    let visor_slit = sdRoundBox(hp - vec3<f32>(0.0, 0.18, 1.05), vec3<f32>(0.62, 0.036, 0.30), 0.012);
    head = opChamferSub(head, visor_slit, 0.025);

    var d_statue = opSmoothUnion(body, head, 0.20);

    // 5. Thin dark obsidian halo arc behind head
    let rp = p - vec3<f32>(0.0, 6.25, -1.65);
    let d_halo = sdTorus(vec3<f32>(rp.x, rp.z, rp.y), vec2<f32>(3.35, 0.085));
    let halo_cut = sdBox(rp + vec3<f32>(0.0, 2.2, 0.0), vec3<f32>(4.0, 2.0, 1.0));
    let d_crown_arc = max(d_halo, -halo_cut);

    var d = d_statue;
    var mat = 1.0;
    if plinth < d {
        d = plinth;
        mat = 2.0;
    }
    if d_crown_arc < d {
        d = d_crown_arc;
        mat = 3.0;
    }

    let visor_glow = smoothstep(0.06, 0.01, abs(hp.y - 0.18)) * step(0.65, hp.z) * step(abs(hp.x), 0.60) * select(0.0, 1.0, mat < 1.5);
    return vec4<f32>(d, mat, visor_glow, 0.0);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.012;
    let d = map_figure(p).x;
    return normalize(vec3<f32>(
        map_figure(p + vec3<f32>(e, 0.0, 0.0)).x - d,
        map_figure(p + vec3<f32>(0.0, e, 0.0)).x - d,
        map_figure(p + vec3<f32>(0.0, 0.0, e)).x - d,
    ));
}

fn calc_ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var sca = 1.0;
    for (var i = 0; i < 4; i++) {
        let h = 0.06 + 0.20 * f32(i);
        let d = map_figure(p + h * n).x;
        occ += (h - d) * sca;
        sca *= 0.72;
    }
    return clamp(1.0 - 1.40 * occ, 0.06, 1.0);
}

fn shadow_vis(ro: vec3<f32>, rd: vec3<f32>, max_t: f32) -> f32 {
    var t = 0.12;
    var res = 1.0;
    for (var i = 0; i < 16; i++) {
        let h = map_figure(ro + rd * t).x;
        if h < 0.015 {
            return 0.0;
        }
        res = min(res, 9.0 * h / t);
        t += clamp(h, 0.14, 1.2);
        if t > max_t {
            break;
        }
    }
    return clamp(res, 0.0, 1.0);
}

fn shade_figure(p: vec3<f32>, rd: vec3<f32>, hit: vec4<f32>, light_pos: vec3<f32>, key_col: vec3<f32>) -> vec3<f32> {
    let n_base = calc_normal(p);
    let mp = p * 3.5;
    let n_micro = vec3<f32>(
        vnoise3(mp + vec3<f32>(0.1, 0.0, 0.0)) - vnoise3(mp - vec3<f32>(0.1, 0.0, 0.0)),
        vnoise3(mp + vec3<f32>(0.0, 0.1, 0.0)) - vnoise3(mp - vec3<f32>(0.0, 0.1, 0.0)),
        vnoise3(mp + vec3<f32>(0.0, 0.0, 0.1)) - vnoise3(mp - vec3<f32>(0.0, 0.0, 0.1)),
    );
    let n = normalize(n_base + n_micro * 0.042);
    let v = -rd;
    let ao = calc_ao(p, n);

    let l_vec = light_pos - p;
    let l_dist = length(l_vec);
    let l = l_vec / max(l_dist, 1e-4);
    let vis = shadow_vis(p + n * 0.03, l, min(l_dist, 16.0));
    let atten = 1.0 / (1.0 + 0.012 * l_dist * l_dist);

    // True obsidian basalt: very dark matte/satin front, sharp rim catch on bevels
    let albedo = select(vec3<f32>(0.010, 0.011, 0.013), vec3<f32>(0.008, 0.009, 0.011), hit.y > 1.5);
    let roughness = select(0.26, 0.20, hit.y > 2.5);
    var col = pbr_direct(n, v, l, albedo, 0.32, roughness, key_col * (14.0 * atten * vis));

    // Restrained side-top key rim so cheekbones/shoulders read cleanly without lifting front blacks
    let side_l = normalize(vec3<f32>(0.72, 0.62, -0.08));
    col += pbr_direct(n, v, side_l, albedo, 0.25, 0.28, u.color_neutral.rgb * (0.14 + 0.18 * u.audio_b.y) * ao);

    let fresnel = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 4.8);
    let rim_mask = smoothstep(-0.15, 0.85, dot(n, l));
    col += key_col * fresnel * (0.08 + 0.72 * rim_mask) * ao;

    // Sparse, hairline-thin molten-gold kintsugi fissures computed ONLY on surface hit!
    let vocal = u.audio_b.x;
    let kick = u.audio_a.x;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;
    let accent_gate = u.color_accent.w * (1.0 - 0.86 * break_w);

    if hit.y < 1.5 {
        let vein_field = abs(fbm3(p * 0.85 + vec3<f32>(1.7, 0.3, 2.9)) - 0.50);
        let region_mask = smoothstep(0.42, 0.72, vnoise3(p * 0.42 + vec3<f32>(3.1, 1.4, 7.2)));
        let hairline = smoothstep(0.012, 0.002, vein_field) * region_mask * step(1.05, p.y);
        let crack_mask = max(hairline, hit.z);
        let crack_power = crack_mask * accent_gate * u.scene_params.x * (0.22 + 2.3 * vocal + 0.85 * drop_w + 0.45 * kick);
        col += u.color_accent.rgb * crack_power * 2.2;
    }

    // Subtle inner rim on dark obsidian halo arc (never a flat white tube)
    if hit.y > 2.5 {
        let halo_rim = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 2.5);
        col += mix(u.color_neutral.rgb, u.color_accent.rgb, accent_gate * 0.4) * halo_rim * (0.45 + 0.75 * vocal);
    }

    return col;
}

fn trace_figure(ro: vec3<f32>, rd: vec3<f32>, max_t: f32) -> vec4<f32> {
    var t = 0.05;
    for (var i = 0; i < 80; i++) {
        let p = ro + rd * t;
        let res = map_figure(p);
        if res.x < 0.007 * (1.0 + 0.02 * t) {
            return vec4<f32>(t, res.y, res.z, res.w);
        }
        t += res.x * 0.92;
        if t > max_t {
            break;
        }
    }
    return vec4<f32>(-1.0, 0.0, 0.0, 1.0);
}

fn integrate_figure_vol(
    ro: vec3<f32>,
    rd: vec3<f32>,
    max_t: f32,
    light_pos: vec3<f32>,
    key_col: vec3<f32>,
    pixel: vec2<f32>,
) -> vec3<f32> {
    let steps = 24;
    let t_start = max(2.0, length(ro.xz) - 7.0);
    let t_end = min(max_t, length(ro.xz) + 8.0);
    if t_end <= t_start + 0.2 {
        return vec3<f32>(0.0);
    }
    let step_len = (t_end - t_start) / f32(steps);
    let jitter = ign_temporal(pixel, u.ray_res.z);

    let fog_density = u.fog_params.x;
    let fog_falloff = u.fog_params.y;
    let energy = u.audio_b.y;
    let kick = u.audio_a.x;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;

    var accum = vec3<f32>(0.0);
    var trans = 1.0;

    for (var i = 0; i < steps; i++) {
        let t = t_start + (f32(i) + jitter) * step_len;
        let p = ro + rd * t;
        if p.y < 0.0 {
            break;
        }

        let zone = exp(-(p.x * p.x * 0.055 + p.z * p.z * 0.045));
        let behind_mask = smoothstep(0.6, -1.6, p.z);
        let floor_haze = exp(-max(p.y, 0.0) * fog_falloff) * 0.42;
        let halo_haze = exp(-max(p.y - 5.5, 0.0) * 0.22) * 0.48 * behind_mask;
        let d_local = fog_density * 0.25 * zone * (floor_haze + halo_haze) * (1.0 + 0.18 * kick);
        if d_local < 0.0005 {
            continue;
        }

        let to_l = light_pos - p;
        let dist_l = length(to_l);
        let l_dir = to_l / max(dist_l, 1e-4);

        var vis = 1.0;
        var st = 0.25;
        for (var s = 0; s < 6; s++) {
            let sd = map_figure(p + l_dir * st).x;
            if sd < 0.03 {
                vis = 0.0;
                break;
            }
            vis = min(vis, 3.2 * sd / st);
            st += clamp(sd * 1.1, 0.30, 1.8);
            if st > dist_l {
                break;
            }
        }
        vis = clamp(vis, 0.0, 1.0);

        let phase = hg_phase(dot(rd, l_dir), 0.76) * 0.85 + 0.02;
        let atten = 1.0 / (1.0 + 0.018 * dist_l * dist_l);
        let scatter = key_col * vis * phase * atten * d_local * (0.75 + 0.55 * energy + 0.45 * drop_w) * (1.0 - 0.78 * break_w);

        accum += trans * scatter * step_len;
        trans *= exp(-d_local * 0.16 * step_len);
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

    let sec_light = intro_w * 0.36 + build_w * 0.80 + drop_w * 1.25 + break_w * 0.16;
    let light_power = u.fog_params.z * sec_light * (0.75 + 0.32 * energy + 0.22 * kick);
    let accent_mix = clamp(u.color_accent.w * (0.25 + 0.42 * drop_w + 0.20 * build_w) * (1.0 - 0.85 * break_w), 0.0, 0.58);
    let key_col = mix(u.color_neutral.rgb, u.color_accent.rgb, accent_mix) * light_power;

    let light_pos = vec3<f32>(0.0, 8.8, -6.5);

    var t_floor = 1e6;
    if rd.y < -0.0005 && ro.y > 0.0 {
        let tf = -ro.y / rd.y;
        if tf > 0.0 && tf < 90.0 {
            t_floor = tf;
        }
    }

    let hit = trace_figure(ro, rd, min(t_floor, 55.0));
    var t_final = 90.0;
    var hdr = vec3<f32>(0.0);

    if hit.x > 0.0 {
        t_final = hit.x;
        let p = ro + rd * hit.x;
        hdr = shade_figure(p, rd, hit, light_pos, key_col);
    } else if t_floor < 90.0 {
        t_final = t_floor;
        let pf = ro + rd * t_floor;
        let r_n = normalize(vec3<f32>(
            (vnoise2(pf.xz * 1.5) - 0.5) * 0.012,
            1.0,
            (vnoise2(pf.xz * 1.5 + vec2<f32>(5.3, 2.7)) - 0.5) * 0.012,
        ));
        let refl_rd = reflect(rd, r_n);
        let refl_hit = trace_figure(pf + r_n * 0.03, refl_rd, 40.0);
        var refl_col = vec3<f32>(0.0);
        if refl_hit.x > 0.0 {
            let rp = pf + refl_rd * refl_hit.x;
            refl_col = shade_figure(rp, refl_rd, refl_hit, light_pos, key_col);
        }
        let fresnel = 0.04 + 0.96 * pow(clamp(1.0 - max(dot(r_n, -rd), 0.0), 0.0, 1.0), 5.0);
        let fade = exp(-dot(pf.xz, pf.xz) * 0.005);
        hdr = refl_col * fresnel * 0.72 * fade;
    } else {
        let l_dir = normalize(light_pos - ro);
        let s_dot = max(dot(rd, l_dir), 0.0);
        hdr = key_col * (pow(s_dot, 320.0) * 2.5 + pow(s_dot, 54.0) * 0.12);
    }

    hdr += integrate_figure_vol(ro, rd, t_final, light_pos, key_col, frag_coord.xy);

    var out: FsOut;
    out.hdr = vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
    out.depth = t_final;
    return out;
}
