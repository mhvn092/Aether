use std::path::Path;

use aether_audio::AudioState;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SceneId {
    Monolith = 0,
    Cathedral = 1,
    Surface = 2,
    Figure = 3,
}

impl SceneId {
    pub const ALL: [SceneId; 4] = [
        SceneId::Monolith,
        SceneId::Cathedral,
        SceneId::Surface,
        SceneId::Figure,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SceneId::Monolith => "monolith",
            SceneId::Cathedral => "cathedral",
            SceneId::Surface => "surface",
            SceneId::Figure => "figure",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SceneId::Monolith => "MONOLITH",
            SceneId::Cathedral => "CATHEDRAL",
            SceneId::Surface => "SURFACE",
            SceneId::Figure => "FIGURE",
        }
    }

    pub fn shader_rel_path(self) -> &'static str {
        match self {
            SceneId::Monolith => "scenes/monolith.wgsl",
            SceneId::Cathedral => "scenes/cathedral.wgsl",
            SceneId::Surface => "scenes/surface.wgsl",
            SceneId::Figure => "scenes/figure.wgsl",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "monolith" => Some(SceneId::Monolith),
            "cathedral" => Some(SceneId::Cathedral),
            "surface" => Some(SceneId::Surface),
            "figure" => Some(SceneId::Figure),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            SceneId::Monolith => SceneId::Cathedral,
            SceneId::Cathedral => SceneId::Surface,
            SceneId::Surface => SceneId::Figure,
            SceneId::Figure => SceneId::Monolith,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneParams {
    pub color_neutral: [f32; 3],
    pub color_accent: [f32; 3],
    pub accent_strength: f32,
    pub fog_density: f32,
    pub fog_falloff: f32,
    pub light_intensity: f32,
    pub exposure: f32,
    pub bloom_intensity: f32,
    pub vignette: f32,
    pub grain: f32,
    pub fov_deg: f32,
    pub cam_drift_speed: f32,
    pub p0: f32,
    pub p1: f32,
    pub p2: f32,
    pub p3: f32,
}

impl SceneParams {
    pub fn defaults_for(scene: SceneId) -> Self {
        match scene {
            SceneId::Monolith => Self {
                color_neutral: [1.0, 0.94, 0.86],
                color_accent: [1.0, 0.34, 0.05], // Deep molten amber
                accent_strength: 0.85,
                fog_density: 0.065,
                fog_falloff: 0.42,
                light_intensity: 1.85,
                exposure: 0.90,
                bloom_intensity: 0.16,
                vignette: 0.52,
                grain: 0.022,
                fov_deg: 56.0,
                cam_drift_speed: 0.12,
                p0: 1.0,  // cleft gap scale
                p1: 0.0,
                p2: 0.0,
                p3: 0.0,
            },
            SceneId::Cathedral => Self {
                color_neutral: [0.92, 0.96, 1.0],
                color_accent: [0.18, 0.78, 1.0], // Cold ice cyan accent
                accent_strength: 0.65,
                fog_density: 0.16,
                fog_falloff: 0.10,
                light_intensity: 2.20,
                exposure: 0.95,
                bloom_intensity: 0.20,
                vignette: 0.46,
                grain: 0.022,
                fov_deg: 58.0,
                cam_drift_speed: 0.18,
                p0: 1.0, // arch spacing scale
                p1: 1.0, // light wave speed
                p2: 0.0,
                p3: 0.0,
            },
            SceneId::Surface => Self {
                color_neutral: [0.98, 0.95, 0.90],
                color_accent: [0.95, 0.22, 0.12], // Deep crimson/amber ribbon
                accent_strength: 0.80,
                fog_density: 0.09,
                fog_falloff: 0.22,
                light_intensity: 2.40,
                exposure: 0.90,
                bloom_intensity: 0.19,
                vignette: 0.48,
                grain: 0.020,
                fov_deg: 46.0,
                cam_drift_speed: 0.10,
                p0: 1.0, // swell amplitude
                p1: 1.0, // ripple strength
                p2: 0.0,
                p3: 0.0,
            },
            SceneId::Figure => Self {
                color_neutral: [0.96, 0.96, 0.98],
                color_accent: [1.0, 0.48, 0.10], // Molten gold fissure
                accent_strength: 0.85,
                fog_density: 0.125,
                fog_falloff: 0.15,
                light_intensity: 2.30,
                exposure: 0.94,
                bloom_intensity: 0.18,
                vignette: 0.44,
                grain: 0.022,
                fov_deg: 44.0,
                cam_drift_speed: 0.12,
                p0: 1.0, // fissure glow
                p1: 1.0, // dissolve sensitivity
                p2: 0.0,
                p3: 0.0,
            },
        }
    }

    pub fn load_or_default(scene: SceneId, dir: &Path) -> Self {
        let path = dir.join(format!("{}.json", scene.name()));
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<Self>(&text) {
                return parsed;
            }
        }
        Self::defaults_for(scene)
    }

    pub fn save(&self, scene: SceneId, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(format!("{}.json", scene.name()));
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        std::fs::write(path, text)
    }

    /// Editable parameter list for the live keyboard HUD editor.
    pub fn param_count() -> usize {
        8
    }

    pub fn param_info(&self, idx: usize) -> (&'static str, f32) {
        match idx {
            0 => ("FOG DENSITY", self.fog_density),
            1 => ("LIGHT INTENSITY", self.light_intensity),
            2 => ("EXPOSURE", self.exposure),
            3 => ("BLOOM", self.bloom_intensity),
            4 => ("ACCENT MIX", self.accent_strength),
            5 => ("VIGNETTE", self.vignette),
            6 => ("GRAIN", self.grain),
            _ => ("SCENE P0", self.p0),
        }
    }

    pub fn adjust_param(&mut self, idx: usize, delta: f32) {
        match idx {
            0 => self.fog_density = (self.fog_density + delta * 0.015).clamp(0.01, 0.6),
            1 => self.light_intensity = (self.light_intensity + delta * 0.15).clamp(0.2, 8.0),
            2 => self.exposure = (self.exposure + delta * 0.06).clamp(0.2, 3.0),
            3 => self.bloom_intensity = (self.bloom_intensity + delta * 0.025).clamp(0.0, 0.8),
            4 => self.accent_strength = (self.accent_strength + delta * 0.05).clamp(0.0, 1.0),
            5 => self.vignette = (self.vignette + delta * 0.04).clamp(0.0, 1.0),
            6 => self.grain = (self.grain + delta * 0.005).clamp(0.0, 0.12),
            _ => self.p0 = (self.p0 + delta * 0.08).clamp(0.2, 3.0),
        }
    }
}

/// Strictly 16-byte aligned uniform block matching `shaders/common/uniforms.wgsl`.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct FrameUniforms {
    pub time_res: [f32; 4],
    pub ray_res: [f32; 4],
    pub audio_a: [f32; 4],
    pub audio_b: [f32; 4],
    pub bands_0: [f32; 4],
    pub bands_1: [f32; 4],
    pub section_weights: [f32; 4],
    pub show_ctrl: [f32; 4],
    pub cam_pos: [f32; 4],
    pub cam_fwd: [f32; 4],
    pub cam_right: [f32; 4],
    pub cam_up: [f32; 4],
    pub color_neutral: [f32; 4],
    pub color_accent: [f32; 4],
    pub fog_params: [f32; 4],
    pub scene_params: [f32; 4],
    pub ripples: [[f32; 4]; 6],
}

impl FrameUniforms {
    pub fn build(
        scene: SceneId,
        params: &SceneParams,
        audio: &AudioState,
        time_sec: f32,
        dt: f32,
        width: u32,
        height: u32,
        ray_w: u32,
        ray_h: u32,
        frame_idx: u64,
        master_dimmer: f32,
        fade_black: f32,
        strobe_flash: f32,
    ) -> Self {
        let (pos, target) = compute_camera(scene, params, audio, time_sec);
        let fwd = (target - pos).normalize();
        let world_up = Vec3::Y;
        let right = fwd.cross(world_up).normalize();
        let up = right.cross(fwd).normalize();
        let tan_half_fov = (params.fov_deg.to_radians() * 0.5).tan();
        let aspect = width as f32 / height.max(1) as f32;

        Self {
            time_res: [time_sec, dt, width as f32, height as f32],
            ray_res: [ray_w as f32, ray_h as f32, (frame_idx % 4096) as f32, aspect],
            audio_a: [audio.kick_env, audio.snare_env, audio.hat_env, audio.bass_env],
            audio_b: [audio.vocal_env, audio.energy, audio.bpm, audio.beat_phase],
            bands_0: [audio.bands[0], audio.bands[1], audio.bands[2], audio.bands[3]],
            bands_1: [audio.bands[4], audio.bands[5], audio.bands[6], audio.bands[7]],
            section_weights: audio.section_weights,
            show_ctrl: [master_dimmer, fade_black, strobe_flash, scene as u8 as f32],
            cam_pos: [pos.x, pos.y, pos.z, tan_half_fov],
            cam_fwd: [fwd.x, fwd.y, fwd.z, audio.beat_in_bar as f32],
            cam_right: [right.x, right.y, right.z, params.exposure],
            cam_up: [up.x, up.y, up.z, params.bloom_intensity],
            color_neutral: [
                params.color_neutral[0],
                params.color_neutral[1],
                params.color_neutral[2],
                params.vignette,
            ],
            color_accent: [
                params.color_accent[0],
                params.color_accent[1],
                params.color_accent[2],
                params.accent_strength,
            ],
            fog_params: [
                params.fog_density,
                params.fog_falloff,
                params.light_intensity,
                params.grain,
            ],
            scene_params: [params.p0, params.p1, params.p2, params.p3],
            ripples: audio.kick_ripples,
        }
    }
}

/// Slow, locked architectural camera rules per Spec Section 1 Rule 4 & 5.
fn compute_camera(
    scene: SceneId,
    params: &SceneParams,
    audio: &AudioState,
    t: f32,
) -> (Vec3, Vec3) {
    let speed = params.cam_drift_speed.min(0.20);
    let slow_t = t * speed;
    let build_lift = audio.section_weights[1];
    let drop_w = audio.section_weights[2];

    match scene {
        SceneId::Monolith => {
            // Low wide-angle camera framing the entire 20m monolith + wet mirror reflection in black void
            let dolly = 28.5 - (slow_t * 0.85).sin() * 2.0 - drop_w * 1.2;
            let sway_x = (slow_t * 0.45).sin() * 1.1;
            let pos = Vec3::new(sway_x, 1.55 + 0.12 * (slow_t * 0.3).cos(), dolly);
            let target = Vec3::new(0.0, 7.6, 0.0);
            (pos, target)
        }
        SceneId::Cathedral => {
            // Continuous forward glide down the endless arch corridor
            let forward_speed = 1.6 + 1.2 * build_lift + 1.8 * drop_w;
            let z = -t * forward_speed * 0.55;
            let sway_x = (slow_t * 0.4).sin() * 0.35;
            let pos = Vec3::new(sway_x, 1.85, z);
            let target = Vec3::new(sway_x * 0.3, 4.8, z - 16.0);
            (pos, target)
        }
        SceneId::Surface => {
            // Grazing low-angle macro pan over dark liquid chrome
            let pan_x = (slow_t * 0.35).sin() * 1.4;
            let pos = Vec3::new(pan_x, 1.35 + 0.1 * (slow_t * 0.5).cos(), 6.8);
            let target = Vec3::new(pan_x * 0.3, 0.35, -3.5);
            (pos, target)
        }
        SceneId::Figure => {
            // Slow <= 10 deg orbit framing bust, plinth, halo, and mirror reflection in black void
            let orbit = (slow_t * 0.32).sin() * 0.16;
            let dist = 14.8 - drop_w * 0.6;
            let pos = Vec3::new(orbit.sin() * dist, 1.65, orbit.cos() * dist);
            let target = Vec3::new(0.0, 4.1, 0.0);
            (pos, target)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_uniforms_size_and_alignment() {
        assert_eq!(std::mem::size_of::<FrameUniforms>(), 352);
        assert_eq!(std::mem::size_of::<FrameUniforms>() % 16, 0);
    }
}
