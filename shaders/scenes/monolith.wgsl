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

// Returns vec4(dist, mat_id, seam_mask, groove_ao)
fn map_monolith(p: vec3<f32>) -> vec4<f32> {
    let kick = u.audio_a.x;
    let bass = u.audio_a.w;
    let energy = u.audio_b.y;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;
    let gap_scale = u.scene_params.x;

    // 19.5m tall brutalist obsidian obelisk with slight architectural taper
    let h_norm = clamp(p.y / 20.0, 0.0, 1.0);
    let taper = 1.0 - 0.10 * h_norm;

    var q = p - vec3<f32>(0.0, 10.2, 0.0);
    q.x /= taper;
    let slab = sdRoundBox(q, vec3<f32>(3.05, 9.2, 1.45), 0.12) * taper;

    // Central architectural cleft/fissure
    let cleft_half = (0.12 + 0.03 * smoothstep(5.0, 17.0, p.y) + 0.025 * bass * drop_w) * gap_scale;
    let cleft_cut = sdBox(p - vec3<f32>(0.0, 10.6, 0.0), vec3<f32>(cleft_half, 8.2, 2.4));
    var d_slab = opChamferSub(slab, cleft_cut, 0.08);

    // Horizontal architectural reveal grooves every 2.4m
    let rib_period = 2.4;
    let rib_y = abs(fract((p.y - 1.2) / rib_period) - 0.5) * rib_period;
    let in_rib_zone = step(2.0, p.y) * step(p.y, 18.5);
    let groove_depth = (1.0 - smoothstep(0.025, 0.085, rib_y)) * in_rib_zone;
    d_slab += groove_depth * 0.045;

    // Vertical flank recesses
    let flank_x = abs(abs(p.x) - 2.05);
    let flank_groove = (1.0 - smoothstep(0.04, 0.11, flank_x)) * step(1.6, p.y) * step(p.y, 18.2);
    d_slab += flank_groove * 0.03;

    // Emissive seam mask: strictly recessed inside the inner cleft walls & two architectural accent bands (not striped)
    let cleft_seam = smoothstep(0.18, 0.03, abs(abs(p.x) - cleft_half - 0.02))
        * smoothstep(1.30, 0.85, abs(p.z))
        * step(2.8, p.y) * step(p.y, 18.4);
    let hero_band = smoothstep(0.16, 0.03, abs(p.y - 13.6)) + smoothstep(0.16, 0.03, abs(p.y - 3.6)) * 0.65;
    let rib_seam = hero_band * smoothstep(0.40, 0.10, abs(p.z) - 1.15) * (0.25 + 0.75 * bass);
    let seam_mask = clamp(max(cleft_seam, rib_seam * 0.85), 0.0, 1.0);

    // Stepped dark plinth at base
    let plinth_a = sdRoundBox(p - vec3<f32>(0.0, 0.35, 0.0), vec3<f32>(4.8, 0.35, 2.8), 0.05);
    let plinth_b = sdRoundBox(p - vec3<f32>(0.0, 0.85, 0.0), vec3<f32>(3.8, 0.22, 2.1), 0.04);
    let d_plinth = min(plinth_a, plinth_b);

    // Fractured obsidian halo behind the upper monolith
    var hp = p - vec3<f32>(0.0, 13.6, -1.75);
    let tilt = 0.05 * sin(u.time_res.x * 0.16);
    let hp_xy = rot2(tilt) * hp.xy;
    hp = vec3<f32>(hp_xy.x, hp_xy.y, hp.z);
    let hp_torus = vec3<f32>(hp.x, hp.z, hp.y);
    var d_halo = sdTorus(hp_torus, vec2<f32>(5.4, 0.22));
    let halo_gap = sdBox(hp, vec3<f32>(0.95, 6.2, 1.0));
    d_halo = max(d_halo, -halo_gap);
    let halo_seam = smoothstep(0.26, 0.10, abs(length(hp.xy) - 5.20))
        * step(0.15, abs(hp.x))
        * (0.20 + 0.55 * energy + 0.25 * kick) * (1.0 - 0.85 * break_w);

    var d = d_slab;
    var mat = 1.0;
    var seam = seam_mask;
    var ao_hint = 1.0 - 0.45 * max(groove_depth, flank_groove);

    if d_plinth < d {
        d = d_plinth;
        mat = 2.0;
        seam = 0.0;
        ao_hint = 1.0;
    }
    if d_halo < d {
        d = d_halo;
        mat = 3.0;
        seam = halo_seam;
        ao_hint = 1.0;
    }
    return vec4<f32>(d, mat, seam, ao_hint);
}

fn calc_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.012;
    let d = map_monolith(p).x;
    return normalize(vec3<f32>(
        map_monolith(p + vec3<f32>(e, 0.0, 0.0)).x - d,
        map_monolith(p + vec3<f32>(0.0, e, 0.0)).x - d,
        map_monolith(p + vec3<f32>(0.0, 0.0, e)).x - d,
    ));
}

fn calc_ao(p: vec3<f32>, n: vec3<f32>) -> f32 {
    var occ = 0.0;
    var sca = 1.0;
    for (var i = 0; i < 5; i++) {
        let h = 0.06 + 0.22 * f32(i);
        let d = map_monolith(p + h * n).x;
        occ += (h - d) * sca;
        sca *= 0.72;
    }
    return clamp(1.0 - 1.45 * occ, 0.05, 1.0);
}

fn shadow_visibility(ro: vec3<f32>, rd: vec3<f32>, max_t: f32) -> f32 {
    var t = 0.15;
    var res = 1.0;
    for (var i = 0; i < 20; i++) {
        let h = map_monolith(ro + rd * t).x;
        if h < 0.015 {
            return 0.0;
        }
        res = min(res, 10.0 * h / t);
        t += clamp(h, 0.15, 1.4);
        if t > max_t {
            break;
        }
    }
    return clamp(res, 0.0, 1.0);
}

fn shade_solid(p: vec3<f32>, rd: vec3<f32>, hit: vec4<f32>, light_pos: vec3<f32>, key_col: vec3<f32>) -> vec3<f32> {
    let n_base = calc_normal(p);
    let micro_p = p * 2.6;
    let n_detail = vec3<f32>(
        vnoise3(micro_p + vec3<f32>(0.1, 0.0, 0.0)) - vnoise3(micro_p - vec3<f32>(0.1, 0.0, 0.0)),
        vnoise3(micro_p + vec3<f32>(0.0, 0.1, 0.0)) - vnoise3(micro_p - vec3<f32>(0.0, 0.1, 0.0)),
        vnoise3(micro_p + vec3<f32>(0.0, 0.0, 0.1)) - vnoise3(micro_p - vec3<f32>(0.0, 0.0, 0.1)),
    );
    let n = normalize(n_base + n_detail * 0.04);
    let v = -rd;

    let ao = calc_ao(p, n) * hit.w;
    let l_vec = light_pos - p;
    let l_dist = length(l_vec);
    let l = l_vec / max(l_dist, 1e-4);

    let vis = shadow_visibility(p + n * 0.04, l, min(l_dist, 22.0));
    let atten = 1.0 / (1.0 + 0.0045 * l_dist * l_dist);

    // True obsidian/basalt: dark matte front, crisp metallic rim & bevel highlights
    let albedo = select(vec3<f32>(0.012, 0.013, 0.015), vec3<f32>(0.009, 0.010, 0.012), hit.y > 1.5);
    let roughness = select(0.24, 0.30, hit.y > 1.5);
    let metallic = 0.35;

    var col = pbr_direct(n, v, l, albedo, metallic, roughness, key_col * (18.0 * atten * vis));

    // Grazing rim highlight wrapping the silhouette against the backlight
    let fresnel = pow(clamp(1.0 - max(dot(n, v), 0.0), 0.0, 1.0), 4.8);
    let back_facing = smoothstep(-0.15, 0.85, dot(n, l));
    let rim_atten = 1.0 / (1.0 + 0.025 * length(p.xy - vec2<f32>(0.0, 12.0)));
    col += key_col * (fresnel * (0.08 + 0.65 * back_facing) * rim_atten * ao);

    // Subtle molten-amber emissive architectural seams
    let bass = u.audio_a.w;
    let kick = u.audio_a.x;
    let accent_gate = u.color_accent.w * (1.0 - 0.90 * u.section_weights.w);
    let seam_power = hit.z * accent_gate * (0.35 + 1.65 * bass + 0.55 * kick);
    col += u.color_accent.rgb * seam_power * 2.6;

    return col;
}

fn trace_scene(ro: vec3<f32>, rd: vec3<f32>, max_t: f32) -> vec4<f32> {
    var t = 0.05;
    for (var i = 0; i < 84; i++) {
        let p = ro + rd * t;
        let res = map_monolith(p);
        if res.x < 0.008 * (1.0 + 0.02 * t) {
            return vec4<f32>(t, res.y, res.z, res.w);
        }
        t += res.x * 0.92;
        if t > max_t {
            break;
        }
    }
    return vec4<f32>(-1.0, 0.0, 0.0, 1.0);
}

// Sculpted volumetric god rays + low ground mist strictly confined near the monument
fn integrate_volumetrics(
    ro: vec3<f32>,
    rd: vec3<f32>,
    max_march_t: f32,
    light_pos: vec3<f32>,
    key_col: vec3<f32>,
    pixel: vec2<f32>,
) -> vec3<f32> {
    let steps = 32;
    // Start marching only near the monument (skip clear air in front of camera so monolith stays crisp!)
    let t_start = max(2.0, length(ro.xz) - 18.0);
    let t_end = min(max_march_t, length(ro.xz) + 18.0);
    if t_end <= t_start + 0.2 {
        return vec3<f32>(0.0);
    }

    let step_len = (t_end - t_start) / f32(steps);
    let jitter = ign_temporal(pixel, u.ray_res.z);

    let fog_density = u.fog_params.x;
    let fog_falloff = u.fog_params.y;
    let kick = u.audio_a.x;
    let energy = u.audio_b.y;
    let drop_w = u.section_weights.z;
    let break_w = u.section_weights.w;

    var accum = vec3<f32>(0.0);
    var transmittance = 1.0;

    for (var i = 0; i < steps; i++) {
        let t = t_start + (f32(i) + jitter) * step_len;
        let p = ro + rd * t;
        if p.y < 0.0 {
            break;
        }

        // Strict void confinement:
        // 1) Keep mist tightly around the monument (`r < 14m`) so outer frame is pure #000000 void
        let monument_zone = exp(-(p.x * p.x * 0.018 + p.z * p.z * 0.012));
        // 2) Low floor mist (`y < 3m`) + beam corridor concentrated behind/through the cleft (keeps front obsidian razor-crisp)
        let floor_mist = exp(-max(p.y, 0.0) * fog_falloff) * 0.90;
        let behind_mask = smoothstep(3.2, -1.5, p.z);
        let beam_zone = exp(-abs(p.x) * 0.16) * exp(-max(p.y - 12.0, 0.0) * 0.08) * 0.50 * behind_mask;
        let d_local = fog_density * monument_zone * (floor_mist * 0.55 + beam_zone) * (1.0 + 0.20 * kick);
        if d_local < 0.0012 {
            continue;
        }

        let to_l = light_pos - p;
        let dist_l = length(to_l);
        let l_dir = to_l / max(dist_l, 1e-4);

        // Volumetric spotlight cone pointing downward/forward past top & through cleft
        let spot_cos = dot(-l_dir, normalize(vec3<f32>(0.0, -0.34, 1.0)));
        let spot_cone = smoothstep(0.62, 0.94, spot_cos);
        if spot_cone < 0.01 {
            continue;
        }

        // Crisp angular light-shaft modulation (architectural gobo beams around halo & shoulders)
        let ray_ang = atan2(p.x, max(16.5 - p.y, 0.5));
        let shaft_mod = 0.45 + 0.55 * pow(0.5 + 0.5 * cos(ray_ang * 14.0 + u.time_res.x * 0.08), 2.5);

        // Shadow march toward key light for razor-sharp god rays around slab & through cleft
        var vis = 1.0;
        var st = 0.4;
        for (var s = 0; s < 8; s++) {
            let sd = map_monolith(p + l_dir * st).x;
            if sd < 0.035 {
                vis = 0.0;
                break;
            }
            vis = min(vis, 3.2 * sd / st);
            st += clamp(sd * 1.08, 0.40, 2.5);
            if st > dist_l {
                break;
            }
        }
        vis = clamp(vis, 0.0, 1.0);

        let cos_theta = dot(rd, l_dir);
        let phase = hg_phase(cos_theta, 0.74) * 1.10 + 0.02;
        let atten = 1.0 / (1.0 + 0.005 * dist_l * dist_l);

        let mist_noise = 0.70 + 0.60 * vnoise3(p * vec3<f32>(0.22, 0.30, 0.22) + vec3<f32>(0.0, 0.0, u.time_res.x * 0.08));
        let in_scatter = key_col * (vis * spot_cone * shaft_mod * phase * atten * d_local * mist_noise * (1.85 + 1.35 * energy + 1.05 * drop_w) * (1.0 - 0.72 * break_w));

        accum += transmittance * in_scatter * step_len;
        transmittance *= exp(-d_local * 0.14 * step_len);
        if transmittance < 0.05 {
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

    let section_light = intro_w * 0.36 + build_w * 0.80 + drop_w * 1.35 + break_w * 0.15;
    let light_power = u.fog_params.z * section_light * (0.75 + 0.35 * energy + 0.30 * kick * (1.0 - break_w));
    let accent_mix = clamp(u.color_accent.w * (0.30 + 0.45 * drop_w + 0.20 * build_w) * (1.0 - 0.85 * break_w), 0.0, 0.68);
    let key_col = mix(u.color_neutral.rgb, u.color_accent.rgb, accent_mix) * light_power;

    let light_pos = vec3<f32>(0.0, 16.5 + sin(u.time_res.x * 0.12) * 0.25, -13.5);

    var t_floor = 1e6;
    if rd.y < -0.0005 && ro.y > 0.0 {
        let tf = -ro.y / rd.y;
        if tf > 0.0 && tf < 140.0 {
            t_floor = tf;
        }
    }

    let hit = trace_scene(ro, rd, min(t_floor, 90.0));
    var t_final = 140.0;
    var hdr = vec3<f32>(0.0);

    if hit.x > 0.0 {
        t_final = hit.x;
        let p = ro + rd * hit.x;
        hdr = shade_solid(p, rd, hit, light_pos, key_col);
    } else if t_floor < 140.0 {
        t_final = t_floor;
        let pf = ro + rd * t_floor;

        let n_rip1 = vnoise2(pf.xz * 1.15 + vec2<f32>(0.0, u.time_res.x * 0.10)) - 0.5;
        let n_rip2 = vnoise2(pf.xz * 3.2 - vec2<f32>(u.time_res.x * 0.06, 0.0)) - 0.5;
        let floor_n = normalize(vec3<f32>((n_rip1 * 0.012 + n_rip2 * 0.006), 1.0, (n_rip2 * 0.012 - n_rip1 * 0.006)));

        let refl_rd = reflect(rd, floor_n);
        let refl_hit = trace_scene(pf + floor_n * 0.03, refl_rd, 65.0);
        var refl_col = vec3<f32>(0.0);

        if refl_hit.x > 0.0 {
            let rp = pf + refl_rd * refl_hit.x;
            refl_col = shade_solid(rp, refl_rd, refl_hit, light_pos, key_col);
        } else {
            // Reflect localized corona behind the cleft/halo onto the wet floor
            let to_l = normalize(light_pos - pf);
            let beam_align = max(dot(refl_rd, to_l), 0.0);
            let corona = pow(beam_align, 42.0) * 1.2 + pow(beam_align, 220.0) * 4.0;
            let cleft_window = smoothstep(3.2, 0.0, abs(pf.x)) * (0.20 + 0.80 * smoothstep(0.32, 0.05, abs(pf.x)));
            refl_col = key_col * corona * cleft_window;
        }

        let to_l_dir = normalize(light_pos - pf);
        let floor_direct = pbr_direct(floor_n, -rd, to_l_dir, vec3<f32>(0.008), 0.15, 0.14, key_col * 0.85)
            * shadow_visibility(pf + floor_n * 0.05, to_l_dir, 26.0);

        let fresnel = 0.04 + 0.96 * pow(clamp(1.0 - max(dot(floor_n, -rd), 0.0), 0.0, 1.0), 5.0);
        let floor_fade = exp(-dot(pf.xz, pf.xz) * 0.0018);
        hdr = (refl_col * fresnel * 0.72 + floor_direct) * floor_fade;
    } else {
        // Pure #000000 black void except a tight localized corona directly behind the monolith
        let l_dir = normalize(light_pos - ro);
        let sun_dot = max(dot(rd, l_dir), 0.0);
        let sky_halo = pow(sun_dot, 360.0) * 4.5 + pow(sun_dot, 54.0) * 0.22;
        hdr = key_col * sky_halo;
    }

    hdr += integrate_volumetrics(ro, rd, t_final, light_pos, key_col, frag_coord.xy);

    var out: FsOut;
    out.hdr = vec4<f32>(max(hdr, vec3<f32>(0.0)), 1.0);
    out.depth = t_final;
    return out;
}
