//! JSON schema + 6 Pure Void & Real Eve Mocap presets (AETHER v6.2).
//! Eliminates UE5 mannequins, procedural bone offsets, and boxy background slabs.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AetherSceneBlueprint {
    pub name: String,
    pub description: String,
    pub hero: HeroSpec,
    pub architecture: ArchSpec,
    pub floor: FloorSpec,
    pub lights: Vec<LightSpec>,
    pub fog: FogSpec,
    pub camera: CameraSpec,
}

impl Default for AetherSceneBlueprint {
    fn default() -> Self {
        get_preset("eve_void")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroSpec {
    pub enabled: bool,
    pub model: String,      // "eve" | "nightshade" | "vanguard" | custom /Game/Heroes/<Name>
    pub scale: f32,         // 0.75 .. 1.35 multiplier around 3.2m target height
    pub height: f32,
    pub anim: String,       // "blendspace" | specific Mixamo clip name
    pub anim_speed: f32,
    pub material: String,   // "cyber_porcelain" | "native_cinema" | "obsidian_chrome" | "liquid_silver"
    pub seam_color: [f32; 3],
    pub seam_intensity: f32,
    pub pose: String,
    pub head_pitch: f32,
    pub spine_bend: f32,
    pub arm_raise: f32,
    pub arm_spread: f32,
    pub sway_amp: f32,
}

impl Default for HeroSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            model: "eve".into(),
            scale: 1.0,
            height: 0.0,
            anim: "blendspace".into(),
            anim_speed: 0.90,
            material: "cyber_porcelain".into(),
            seam_color: [0.52, 0.78, 1.0],
            seam_intensity: 3.5,
            pose: "blendspace".into(),
            head_pitch: 0.0,
            spine_bend: 0.0,
            arm_raise: 0.0,
            arm_spread: 0.0,
            sway_amp: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchSpec {
    pub style: String,      // "void" (default pure void) | "eclipse_ring"
    pub count: u32,
    pub radius: f32,
    pub height: f32,
    pub scale: f32,
    pub rotation_speed: f32,
    pub material: String,
    pub emissive_color: [f32; 3],
    pub emissive_intensity: f32,
}

impl Default for ArchSpec {
    fn default() -> Self {
        Self {
            style: "void".into(),
            count: 0,
            radius: 0.0,
            height: 0.0,
            scale: 1.0,
            rotation_speed: 0.0,
            material: "brushed_silver".into(),
            emissive_color: [0.52, 0.78, 1.0],
            emissive_intensity: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FloorSpec {
    pub style: String,      // "wet_obsidian" | "chrome" | "void"
    pub roughness: f32,     // clamped to 0.018..0.065
    pub tile_scale: f32,
}

impl Default for FloorSpec {
    fn default() -> Self {
        Self {
            style: "wet_obsidian".into(),
            roughness: 0.030,
            tile_scale: 4.2,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LightSpec {
    pub kind: String,       // "spot" | "rect"
    pub pos: [f32; 3],      // meters (STRICT guardrail: X <= 1.8)
    pub target: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    pub cone_angle: f32,    // 10..28 deg
    pub volumetric: f32,    // 0.2..3.8
    pub reactive: String,   // "kick" | "bass" | "vocal" | "sweep" | "steady"
}

impl Default for LightSpec {
    fn default() -> Self {
        Self {
            kind: "spot".into(),
            pos: [-9.5, 0.0, 5.6],
            target: [0.0, 0.0, 1.75],
            color: [0.92, 0.96, 1.0],
            intensity: 320000.0,
            cone_angle: 20.0,
            volumetric: 3.6,
            reactive: "kick".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FogSpec {
    pub density: f32,
    pub height_falloff: f32,
    pub scattering: f32,
}

impl Default for FogSpec {
    fn default() -> Self {
        Self {
            density: 0.015,
            height_falloff: 0.28,
            scattering: 0.78,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraSpec {
    pub mode: String,       // "void_wide" | "void_portrait" | "void_low_dolly" | "void_orbit"
    pub fov: f32,
    pub distance: f32,
    pub elevation: f32,
    pub orbit_speed: f32,
}

impl Default for CameraSpec {
    fn default() -> Self {
        Self {
            mode: "void_wide".into(),
            fov: 54.0,
            distance: 8.2,
            elevation: 1.05,
            orbit_speed: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectorCue {
    pub name: String,
    pub description: String,
    pub hero_model: String,
    pub anim: String,
    pub hero_material: String,
    pub pose: String,
    pub head_pitch: f32,
    pub spine_bend: f32,
    pub arm_raise: f32,
    pub arm_spread: f32,
    pub sway_amp: f32,
    pub arch_style: String,
    pub arch_material: String,
    pub accent_color: [f32; 3],
    pub camera_mode: String,
    pub fog_density: f32,
}

impl Default for DirectorCue {
    fn default() -> Self {
        Self {
            name: "eve_void".into(),
            description: "Cyber-porcelain Eve performing live mocap in pure volumetric Lunar Ice void".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "cyber_porcelain".into(),
            pose: "blendspace".into(),
            head_pitch: 0.0,
            spine_bend: 0.0,
            arm_raise: 0.0,
            arm_spread: 0.0,
            sway_amp: 0.0,
            arch_style: "void".into(),
            arch_material: "brushed_silver".into(),
            accent_color: [0.52, 0.78, 1.0],
            camera_mode: "void_wide".into(),
            fog_density: 0.015,
        }
    }
}

/// 8-fixture pure volumetric void concert rig (overhead Caravaggio key at X=+1.4m sculpts Eve's real face).
pub fn chiaroscuro_rig(neutral: [f32; 3], accent: [f32; 3], key_intensity: f32, blade_intensity: f32) -> Vec<LightSpec> {
    vec![
        LightSpec { kind: "spot".into(), pos: [-7.5, 0.0, 7.6], target: [0.0, 0.0, 1.4], color: neutral, intensity: key_intensity, cone_angle: 24.0, volumetric: 3.0, reactive: "kick".into() },
        LightSpec { kind: "spot".into(), pos: [-3.5, -5.8, 9.8], target: [0.0, 0.0, 1.4], color: accent, intensity: key_intensity * 0.72, cone_angle: 26.0, volumetric: 3.4, reactive: "bass".into() },
        LightSpec { kind: "spot".into(), pos: [-3.5, 5.8, 9.8], target: [0.0, 0.0, 1.4], color: neutral, intensity: key_intensity * 0.58, cone_angle: 26.0, volumetric: 3.4, reactive: "vocal".into() },
        LightSpec { kind: "spot".into(), pos: [-1.5, -15.5, 16.0], target: [0.5, 0.6, 0.0], color: accent, intensity: blade_intensity, cone_angle: 16.0, volumetric: 3.8, reactive: "sweep".into() },
        LightSpec { kind: "spot".into(), pos: [-1.5, 15.5, 16.0], target: [0.5, -0.6, 0.0], color: accent, intensity: blade_intensity, cone_angle: 16.0, volumetric: 3.8, reactive: "sweep".into() },
        LightSpec { kind: "rect".into(), pos: [1.8, 0.0, 7.8], target: [0.0, 0.0, 1.85], color: neutral, intensity: key_intensity * 0.34, cone_angle: 28.0, volumetric: 1.6, reactive: "vocal".into() },
        LightSpec { kind: "spot".into(), pos: [-3.8, -3.8, 0.95], target: [0.0, 0.0, 1.85], color: accent, intensity: key_intensity * 0.32, cone_angle: 24.0, volumetric: 1.8, reactive: "bass".into() },
        LightSpec { kind: "spot".into(), pos: [-3.8, 3.8, 0.95], target: [0.0, 0.0, 1.85], color: neutral, intensity: key_intensity * 0.26, cone_angle: 24.0, volumetric: 1.8, reactive: "bass".into() },
    ]
}

pub fn build_blueprint_from_cue(cue: &DirectorCue) -> AetherSceneBlueprint {
    let mut accent = cue.accent_color;
    if accent[0] > 1.0 || accent[1] > 1.0 || accent[2] > 1.0 {
        accent = [accent[0] / 255.0, accent[1] / 255.0, accent[2] / 255.0];
    }
    accent = [accent[0].clamp(0.05, 1.0), accent[1].clamp(0.05, 1.0), accent[2].clamp(0.05, 1.0)];

    let hero_model = if cue.hero_model.trim().is_empty() { "eve".into() } else { cue.hero_model.trim().to_ascii_lowercase() };
    let hero_mat = match cue.hero_material.trim().to_ascii_lowercase().as_str() {
        "native_cinema" | "native" => "native_cinema",
        "obsidian_chrome" | "obsidian" => "obsidian_chrome",
        "liquid_silver" | "chrome" | "liquid_titanium" => "liquid_silver",
        _ => "cyber_porcelain",
    };
    let arch_style = if cue.arch_style.trim().eq_ignore_ascii_case("eclipse_ring") { "eclipse_ring" } else { "void" };
    let cam_mode = match cue.camera_mode.trim().to_ascii_lowercase().as_str() {
        "void_portrait" | "void_sculpture_3q" | "void_low_dolly" | "void_orbit" | "void_wide" => cue.camera_mode.trim().to_ascii_lowercase(),
        _ => "void_wide".into(),
    };
    let neutral = [0.92, 0.95, 1.0];

    AetherSceneBlueprint {
        name: if cue.name.trim().is_empty() { "eve_void".into() } else { cue.name.trim().into() },
        description: if cue.description.trim().is_empty() { "Pure void real-mocap performance".into() } else { cue.description.trim().into() },
        hero: HeroSpec {
            enabled: true,
            model: hero_model,
            scale: 1.0,
            height: 0.0,
            anim: if cue.anim.trim().is_empty() { "blendspace".into() } else { cue.anim.trim().into() },
            anim_speed: 0.90,
            material: hero_mat.into(),
            seam_color: accent,
            seam_intensity: 3.5,
            pose: "blendspace".into(),
            head_pitch: 0.0,
            spine_bend: 0.0,
            arm_raise: 0.0,
            arm_spread: 0.0,
            sway_amp: 0.0,
        },
        architecture: ArchSpec {
            style: arch_style.into(),
            count: 0,
            radius: 0.0,
            height: 0.0,
            scale: 1.0,
            rotation_speed: 0.0,
            material: "brushed_silver".into(),
            emissive_color: accent,
            emissive_intensity: 1.25,
        },
        floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.030, tile_scale: 4.2 },
        lights: chiaroscuro_rig(neutral, accent, 320000.0, 420000.0),
        fog: FogSpec { density: cue.fog_density.clamp(0.010, 0.018), height_falloff: 0.28, scattering: 0.78 },
        camera: CameraSpec { mode: cam_mode, fov: 54.0, distance: 8.2, elevation: 1.05, orbit_speed: 0.0 },
    }
}

pub fn preset_names() -> &'static [&'static str] {
    &[
        "eve_void",
        "lunar_solitude",
        "ethereal_ritual",
        "kinetic_build",
        "amber_ascension",
        "crimson_eclipse",
    ]
}

pub fn get_preset(name: &str) -> AetherSceneBlueprint {
    match name.trim().to_ascii_lowercase().as_str() {
        "lunar_solitude" => build_blueprint_from_cue(&DirectorCue {
            name: "lunar_solitude".into(),
            description: "Cyber-porcelain Eve performing Sad_Idle/Praying_4 in Lunar Ice void (50mm f/2.0)".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "cyber_porcelain".into(),
            arch_style: "void".into(),
            accent_color: [0.52, 0.78, 1.0],
            camera_mode: "void_portrait".into(),
            fog_density: 0.015,
            ..Default::default()
        }),
        "ethereal_ritual" => build_blueprint_from_cue(&DirectorCue {
            name: "ethereal_ritual".into(),
            description: "Native-cinema Eve performing slow ritual mocap in silver volumetric shafts".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "native_cinema".into(),
            arch_style: "void".into(),
            accent_color: [0.72, 0.86, 1.0],
            camera_mode: "void_low_dolly".into(),
            fog_density: 0.014,
            ..Default::default()
        }),
        "kinetic_build" => build_blueprint_from_cue(&DirectorCue {
            name: "kinetic_build".into(),
            description: "Liquid-silver Eve rising through Spell_Casting mocap in amber volumetric blades".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "liquid_silver".into(),
            arch_style: "void".into(),
            accent_color: [1.0, 0.56, 0.16],
            camera_mode: "void_orbit".into(),
            fog_density: 0.015,
            ..Default::default()
        }),
        "amber_ascension" => build_blueprint_from_cue(&DirectorCue {
            name: "amber_ascension".into(),
            description: "Cyber-porcelain Eve performing full-body dance mocap inside Molten Amber void shafts".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "cyber_porcelain".into(),
            arch_style: "void".into(),
            accent_color: [1.0, 0.48, 0.10],
            camera_mode: "void_wide".into(),
            fog_density: 0.015,
            ..Default::default()
        }),
        "crimson_eclipse" => build_blueprint_from_cue(&DirectorCue {
            name: "crimson_eclipse".into(),
            description: "Obsidian-chrome Eve framed by single thin eclipse ring & Laser Crimson void beams".into(),
            hero_model: "eve".into(),
            anim: "blendspace".into(),
            hero_material: "obsidian_chrome".into(),
            arch_style: "eclipse_ring".into(),
            accent_color: [1.0, 0.14, 0.08],
            camera_mode: "void_wide".into(),
            fog_density: 0.016,
            ..Default::default()
        }),
        _ => build_blueprint_from_cue(&DirectorCue::default()),
    }
}
