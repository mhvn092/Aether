//! JSON schema + 6 curated starter presets for UE 5.8 dynamic scene generation.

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
        get_preset("hero_void")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct HeroSpec {
    pub enabled: bool,
    pub model: String,      // "quinn" | "manny" | custom asset name
    pub scale: f32,         // 2.8 .. 4.6
    pub height: f32,        // Z height in cm above floor (0.0 = grounded)
    pub anim: String,       // "idle" | "walk"
    pub anim_speed: f32,    // 0.18 .. 0.65
    pub material: String,   // "obsidian_chrome" | "basalt" | "kintsugi" | "liquid_chrome"
    pub seam_color: [f32; 3],
    pub seam_intensity: f32,
    pub pose: String,       // "grief_bow" | "awaken_ascend" | "ecstasy_open" | "trance_sway" | "colossus_still" | "titan_stance"
    pub head_pitch: f32,    // -30..28 deg (- = bowed down in grief, + = looking up into light)
    pub spine_bend: f32,    // -15..20 deg (+ = bowed inward, - = chest open)
    pub arm_raise: f32,     // 0.0..1.0 (0 = lowered/resting, 1 = raised toward sky)
    pub arm_spread: f32,    // 0.0..1.0 (0 = drawn inward, 1 = wide embrace)
    pub sway_amp: f32,      // 0.0..1.0 (half-time rhythmic body sway)
}

impl Default for HeroSpec {
    fn default() -> Self {
        Self {
            enabled: true,
            model: "quinn".into(),
            scale: 3.8,
            height: 0.0,
            anim: "idle".into(),
            anim_speed: 0.35,
            material: "obsidian_chrome".into(),
            seam_color: [1.0, 0.45, 0.10],
            seam_intensity: 6.0,
            pose: "colossus_still".into(),
            head_pitch: 2.0,
            spine_bend: 0.0,
            arm_raise: 0.12,
            arm_spread: 0.25,
            sway_amp: 0.25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ArchSpec {
    pub style: String,      // "orbital_rings" | "cathedral_arches" | "floating_shards" | "brutalist_pillars" | "prism_tunnel" | "eclipse_halo" | "void_minimal"
    pub count: u32,
    pub radius: f32,        // meters
    pub height: f32,        // meters
    pub scale: f32,
    pub rotation_speed: f32,// rad/s (<= 0.18)
    pub material: String,   // "basalt" | "obsidian_panel" | "kintsugi" | "liquid_chrome"
    pub emissive_color: [f32; 3],
    pub emissive_intensity: f32,
}

impl Default for ArchSpec {
    fn default() -> Self {
        Self {
            style: "void_minimal".into(),
            count: 6,
            radius: 9.0,
            height: 10.0,
            scale: 1.0,
            rotation_speed: 0.05,
            material: "obsidian_panel".into(),
            emissive_color: [1.0, 0.45, 0.10],
            emissive_intensity: 4.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FloorSpec {
    pub style: String,      // "wet_obsidian" | "basalt" | "chrome" | "void"
    pub roughness: f32,
    pub tile_scale: f32,
}

impl Default for FloorSpec {
    fn default() -> Self {
        Self {
            style: "wet_obsidian".into(),
            roughness: 0.05,
            tile_scale: 8.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LightSpec {
    pub kind: String,       // "spot" | "rect"
    pub pos: [f32; 3],      // meters (UE X=forward, Y=right, Z=up)
    pub target: [f32; 3],   // meters
    pub color: [f32; 3],
    pub intensity: f32,     // candelas / lumens scaled for UE5
    pub cone_angle: f32,    // degrees (for spot)
    pub volumetric: f32,    // volumetric scattering multiplier (1.0 .. 12.0)
    pub reactive: String,   // "kick" | "bass" | "vocal" | "sweep" | "steady"
}

impl Default for LightSpec {
    fn default() -> Self {
        Self {
            kind: "spot".into(),
            pos: [-16.0, 0.0, 12.0],
            target: [0.0, 0.0, 4.0],
            color: [1.0, 0.94, 0.86],
            intensity: 260000.0,
            cone_angle: 34.0,
            volumetric: 7.0,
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
            density: 0.017,
            height_falloff: 0.25,
            scattering: 0.74,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraSpec {
    pub mode: String,       // "hero_orbit" | "low_dolly" | "slow_rise" | "corridor_glide" | "dramatic_wide"
    pub fov: f32,           // 18 .. 55 deg
    pub distance: f32,      // meters
    pub elevation: f32,     // meters
    pub orbit_speed: f32,   // <= 0.14
}

impl Default for CameraSpec {
    fn default() -> Self {
        Self {
            mode: "hero_orbit".into(),
            fov: 44.0,
            distance: 19.0,
            elevation: 1.4,
            orbit_speed: 0.06,
        }
    }
}

pub fn preset_names() -> &'static [&'static str] {
    &[
        "hero_void",
        "orbital_sanctuary",
        "shattered_cathedral",
        "crimson_citadel",
        "chrome_abyss",
        "solar_eclipse",
    ]
}

pub fn get_preset(name: &str) -> AetherSceneBlueprint {
    match name.trim().to_ascii_lowercase().as_str() {
        "orbital_sanctuary" => AetherSceneBlueprint {
            name: "orbital_sanctuary".into(),
            description: "Grounded obsidian android encircled by giant rotating Kintsugi rings in a wet mirror void".into(),
            hero: HeroSpec {
                enabled: true,
                model: "quinn".into(),
                scale: 3.8,
                height: 0.0,
                anim: "idle".into(),
                anim_speed: 0.35,
                material: "kintsugi".into(),
                seam_color: [1.0, 0.48, 0.10],
                seam_intensity: 6.0,
                pose: "awaken_ascend".into(),
                head_pitch: 14.0,
                spine_bend: -8.0,
                arm_raise: 0.55,
                arm_spread: 0.72,
                sway_amp: 0.35,
            },
            architecture: ArchSpec {
                style: "orbital_rings".into(),
                count: 5,
                radius: 10.5,
                height: 6.5,
                scale: 1.0,
                rotation_speed: 0.09,
                material: "obsidian_panel".into(),
                emissive_color: [1.0, 0.42, 0.08],
                emissive_intensity: 4.5,
            },
            floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.06, tile_scale: 8.0 },
            lights: vec![
                LightSpec { kind: "spot".into(), pos: [-16.0, 0.0, 14.0], target: [0.0, 0.0, 6.0], color: [1.0, 0.92, 0.82], intensity: 280000.0, cone_angle: 34.0, volumetric: 7.0, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-12.0, -7.0, 10.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.42, 0.08], intensity: 180000.0, cone_angle: 30.0, volumetric: 6.0, reactive: "sweep".into() },
                LightSpec { kind: "spot".into(), pos: [-12.0, 7.0, 10.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.42, 0.08], intensity: 180000.0, cone_angle: 30.0, volumetric: 6.0, reactive: "sweep".into() },
                LightSpec { kind: "rect".into(), pos: [0.0, 0.0, 18.0], target: [0.0, 0.0, 5.0], color: [0.95, 0.95, 1.0], intensity: 45000.0, cone_angle: 45.0, volumetric: 2.0, reactive: "vocal".into() },
            ],
            fog: FogSpec { density: 0.018, height_falloff: 0.25, scattering: 0.72 },
            camera: CameraSpec { mode: "hero_orbit".into(), fov: 42.0, distance: 19.0, elevation: 1.8, orbit_speed: 0.07 },
        },
        "shattered_cathedral" => AetherSceneBlueprint {
            name: "shattered_cathedral".into(),
            description: "Brutalist basalt arches & levitating shards surrounding an illuminated sentinel".into(),
            hero: HeroSpec {
                enabled: true,
                model: "manny".into(),
                scale: 3.9,
                height: 0.0,
                anim: "idle".into(),
                anim_speed: 0.30,
                material: "basalt".into(),
                seam_color: [0.22, 0.78, 1.0],
                seam_intensity: 5.5,
                pose: "grief_bow".into(),
                head_pitch: -24.0,
                spine_bend: 15.0,
                arm_raise: 0.04,
                arm_spread: 0.08,
                sway_amp: 0.15,
            },
            architecture: ArchSpec {
                style: "cathedral_arches".into(),
                count: 10,
                radius: 7.5,
                height: 14.0,
                scale: 1.0,
                rotation_speed: 0.03,
                material: "basalt".into(),
                emissive_color: [0.25, 0.80, 1.0],
                emissive_intensity: 3.5,
            },
            floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.05, tile_scale: 10.0 },
            lights: vec![
                LightSpec { kind: "spot".into(), pos: [-26.0, 0.0, 11.0], target: [0.0, 0.0, 5.5], color: [0.85, 0.94, 1.0], intensity: 360000.0, cone_angle: 32.0, volumetric: 9.0, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-4.0, 0.0, 18.0], target: [0.0, 0.0, 3.0], color: [0.20, 0.78, 1.0], intensity: 160000.0, cone_angle: 38.0, volumetric: 5.0, reactive: "bass".into() },
                LightSpec { kind: "spot".into(), pos: [6.0, -5.0, 9.0], target: [0.0, 0.0, 5.0], color: [0.92, 0.96, 1.0], intensity: 60000.0, cone_angle: 35.0, volumetric: 1.5, reactive: "vocal".into() },
            ],
            fog: FogSpec { density: 0.022, height_falloff: 0.20, scattering: 0.76 },
            camera: CameraSpec { mode: "low_dolly".into(), fov: 46.0, distance: 21.0, elevation: 1.6, orbit_speed: 0.05 },
        },
        "crimson_citadel" => AetherSceneBlueprint {
            name: "crimson_citadel".into(),
            description: "Colossal dark pillars and floating obsidian shards bathed in crimson searchlights".into(),
            hero: HeroSpec {
                enabled: true,
                model: "manny".into(),
                scale: 4.0,
                height: 0.0,
                anim: "idle".into(),
                anim_speed: 0.35,
                material: "obsidian_chrome".into(),
                seam_color: [1.0, 0.14, 0.08],
                seam_intensity: 7.0,
                pose: "titan_stance".into(),
                head_pitch: -6.0,
                spine_bend: 4.0,
                arm_raise: 0.25,
                arm_spread: 0.55,
                sway_amp: 0.45,
            },
            architecture: ArchSpec {
                style: "brutalist_pillars".into(),
                count: 12,
                radius: 12.0,
                height: 18.0,
                scale: 1.0,
                rotation_speed: 0.05,
                material: "obsidian_panel".into(),
                emissive_color: [1.0, 0.12, 0.06],
                emissive_intensity: 4.0,
            },
            floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.07, tile_scale: 8.0 },
            lights: vec![
                LightSpec { kind: "spot".into(), pos: [-18.0, 0.0, 16.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.16, 0.08], intensity: 320000.0, cone_angle: 36.0, volumetric: 8.5, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-10.0, -9.0, 12.0], target: [0.0, 0.0, 6.0], color: [1.0, 0.90, 0.85], intensity: 160000.0, cone_angle: 28.0, volumetric: 5.5, reactive: "sweep".into() },
                LightSpec { kind: "spot".into(), pos: [-10.0, 9.0, 12.0], target: [0.0, 0.0, 6.0], color: [1.0, 0.90, 0.85], intensity: 160000.0, cone_angle: 28.0, volumetric: 5.5, reactive: "sweep".into() },
            ],
            fog: FogSpec { density: 0.020, height_falloff: 0.22, scattering: 0.74 },
            camera: CameraSpec { mode: "dramatic_wide".into(), fov: 44.0, distance: 22.0, elevation: 1.5, orbit_speed: 0.06 },
        },
        "chrome_abyss" => AetherSceneBlueprint {
            name: "chrome_abyss".into(),
            description: "Liquid-chrome android surrounded by orbiting obsidian monolith shards over pure chrome".into(),
            hero: HeroSpec {
                enabled: true,
                model: "quinn".into(),
                scale: 3.8,
                height: 0.0,
                anim: "walk".into(),
                anim_speed: 0.42,
                material: "liquid_chrome".into(),
                seam_color: [1.0, 0.95, 0.88],
                seam_intensity: 5.0,
                pose: "trance_sway".into(),
                head_pitch: 6.0,
                spine_bend: -3.0,
                arm_raise: 0.30,
                arm_spread: 0.45,
                sway_amp: 0.65,
            },
            architecture: ArchSpec {
                style: "floating_shards".into(),
                count: 16,
                radius: 9.5,
                height: 11.0,
                scale: 1.0,
                rotation_speed: 0.11,
                material: "liquid_chrome".into(),
                emissive_color: [1.0, 0.92, 0.80],
                emissive_intensity: 3.0,
            },
            floor: FloorSpec { style: "chrome".into(), roughness: 0.04, tile_scale: 6.0 },
            lights: vec![
                LightSpec { kind: "rect".into(), pos: [-8.0, 0.0, 14.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.96, 0.92], intensity: 140000.0, cone_angle: 60.0, volumetric: 4.0, reactive: "vocal".into() },
                LightSpec { kind: "spot".into(), pos: [-16.0, 5.0, 13.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.55, 0.20], intensity: 240000.0, cone_angle: 32.0, volumetric: 7.0, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-16.0, -5.0, 13.0], target: [0.0, 0.0, 5.5], color: [0.75, 0.88, 1.0], intensity: 220000.0, cone_angle: 32.0, volumetric: 6.5, reactive: "sweep".into() },
            ],
            fog: FogSpec { density: 0.014, height_falloff: 0.28, scattering: 0.70 },
            camera: CameraSpec { mode: "hero_orbit".into(), fov: 40.0, distance: 18.0, elevation: 1.7, orbit_speed: 0.08 },
        },
        "solar_eclipse" => AetherSceneBlueprint {
            name: "solar_eclipse".into(),
            description: "Monumental obsidian eclipse halo behind a floating sentinel in blinding golden backlight".into(),
            hero: HeroSpec {
                enabled: true,
                model: "quinn".into(),
                scale: 3.9,
                height: 0.0,
                anim: "idle".into(),
                anim_speed: 0.32,
                material: "obsidian_chrome".into(),
                seam_color: [1.0, 0.55, 0.12],
                seam_intensity: 7.5,
                pose: "ecstasy_open".into(),
                head_pitch: 22.0,
                spine_bend: -12.0,
                arm_raise: 0.85,
                arm_spread: 0.92,
                sway_amp: 0.40,
            },
            architecture: ArchSpec {
                style: "eclipse_halo".into(),
                count: 6,
                radius: 8.5,
                height: 7.5,
                scale: 1.0,
                rotation_speed: 0.06,
                material: "basalt".into(),
                emissive_color: [1.0, 0.52, 0.12],
                emissive_intensity: 6.0,
            },
            floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.05, tile_scale: 8.0 },
            lights: vec![
                LightSpec { kind: "spot".into(), pos: [-22.0, 0.0, 9.5], target: [0.0, 0.0, 6.2], color: [1.0, 0.68, 0.28], intensity: 420000.0, cone_angle: 34.0, volumetric: 10.0, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-14.0, 0.0, 16.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.95, 0.88], intensity: 180000.0, cone_angle: 36.0, volumetric: 5.5, reactive: "bass".into() },
            ],
            fog: FogSpec { density: 0.020, height_falloff: 0.24, scattering: 0.78 },
            camera: CameraSpec { mode: "slow_rise".into(), fov: 40.0, distance: 18.5, elevation: 1.4, orbit_speed: 0.05 },
        },
        _ => AetherSceneBlueprint {
            name: "hero_void".into(),
            description: "Colossal obsidian-chrome android standing grounded on flooded black mirror floor in volumetric rim light".into(),
            hero: HeroSpec {
                enabled: true,
                model: "quinn".into(),
                scale: 3.8,
                height: 0.0,
                anim: "idle".into(),
                anim_speed: 0.35,
                material: "obsidian_chrome".into(),
                seam_color: [1.0, 0.45, 0.10],
                seam_intensity: 6.0,
                pose: "colossus_still".into(),
                head_pitch: 2.0,
                spine_bend: 0.0,
                arm_raise: 0.12,
                arm_spread: 0.25,
                sway_amp: 0.25,
            },
            architecture: ArchSpec {
                style: "void_minimal".into(),
                count: 2,
                radius: 7.0,
                height: 7.0,
                scale: 1.0,
                rotation_speed: 0.05,
                material: "obsidian_panel".into(),
                emissive_color: [1.0, 0.45, 0.10],
                emissive_intensity: 4.0,
            },
            floor: FloorSpec { style: "wet_obsidian".into(), roughness: 0.05, tile_scale: 8.0 },
            lights: vec![
                LightSpec { kind: "spot".into(), pos: [-16.0, 0.0, 12.5], target: [0.0, 0.0, 5.8], color: [1.0, 0.94, 0.86], intensity: 340000.0, cone_angle: 32.0, volumetric: 8.5, reactive: "kick".into() },
                LightSpec { kind: "spot".into(), pos: [-10.0, -5.5, 11.0], target: [0.0, 0.0, 5.5], color: [1.0, 0.45, 0.10], intensity: 160000.0, cone_angle: 28.0, volumetric: 5.5, reactive: "bass".into() },
                LightSpec { kind: "spot".into(), pos: [5.0, 6.0, 8.5], target: [0.0, 0.0, 5.5], color: [0.92, 0.95, 1.0], intensity: 55000.0, cone_angle: 36.0, volumetric: 1.2, reactive: "vocal".into() },
            ],
            fog: FogSpec { density: 0.017, height_falloff: 0.26, scattering: 0.74 },
            camera: CameraSpec { mode: "hero_orbit".into(), fov: 40.0, distance: 17.5, elevation: 1.5, orbit_speed: 0.06 },
        },
    }
}
