struct FrameUniforms {
    time_res: vec4<f32>,        // x=time_sec, y=dt, z=width, w=height
    ray_res: vec4<f32>,         // x=ray_w, y=ray_h, z=frame_idx, w=aspect
    audio_a: vec4<f32>,         // x=kick_env, y=snare_env, z=hat_env, w=bass_env
    audio_b: vec4<f32>,         // x=vocal_env, y=energy, z=bpm, w=beat_phase
    bands_0: vec4<f32>,         // bands[0..4]
    bands_1: vec4<f32>,         // bands[4..8]
    section_weights: vec4<f32>, // x=intro, y=build, z=drop, w=break
    show_ctrl: vec4<f32>,       // x=master_dimmer, y=fade_black, z=strobe_flash, w=scene_id
    cam_pos: vec4<f32>,         // xyz=pos, w=tan_half_fov
    cam_fwd: vec4<f32>,         // xyz=forward, w=beat_in_bar
    cam_right: vec4<f32>,       // xyz=right, w=exposure
    cam_up: vec4<f32>,          // xyz=up, w=bloom_intensity
    color_neutral: vec4<f32>,   // rgb=neutral, w=vignette
    color_accent: vec4<f32>,    // rgb=accent, w=accent_strength
    fog_params: vec4<f32>,      // x=fog_density, y=fog_falloff, z=light_intensity, w=grain
    scene_params: vec4<f32>,    // tunable per-scene parameters p0..p3
    ripples: array<vec4<f32>, 6>, // x=age_sec, y=seed_x, z=seed_z, w=strength
};

struct FsOut {
    @location(0) hdr: vec4<f32>,
    @location(1) depth: f32,
};

fn fs_uv(frag_xy: vec2<f32>, res: vec2<f32>) -> vec2<f32> {
    return frag_xy / res;
}

fn primary_ray_dir(uv: vec2<f32>, u: FrameUniforms) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let tan_half = u.cam_pos.w;
    let aspect = u.ray_res.w;
    return normalize(
        u.cam_fwd.xyz
        + u.cam_right.xyz * (ndc.x * aspect * tan_half)
        + u.cam_up.xyz * (ndc.y * tan_half)
    );
}
