//! Pure stdlib HTTP/1.1 client for local Ollama (`gemma-4-12B`) dynamic UE5 scene generation,
//! with a prompt-aware fallback so prompts always produce a valid `AetherSceneBlueprint`.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::scene_schema::{get_preset, preset_names, AetherSceneBlueprint, LightSpec};

pub const DEFAULT_OLLAMA_MODEL: &str = "hf.co/bartowski/gemma-4-12B-it-GGUF:Q4_K_M";

#[derive(Serialize)]
struct OllamaReq<'a> {
    model: &'a str,
    prompt: &'a str,
    system: &'a str,
    format: &'a str,
    stream: bool,
    options: OllamaOpts,
}

#[derive(Serialize)]
struct OllamaOpts {
    temperature: f32,
    num_predict: i32,
}

#[derive(Deserialize)]
struct OllamaResp {
    response: String,
}

const SYSTEM_PROMPT: &str = r#"You are the AI Stage Designer for a live 4K Unreal Engine 5.8 electronic music concert visualizer (Anyma / Afterlife aesthetic).
Output ONLY a single JSON object matching this exact schema (no markdown, no explanation):
{
  "name": "short_snake_case_name",
  "description": "one line visual description",
  "hero": {
    "enabled": true,
    "model": "quinn" | "manny",
    "scale": 3.4 to 4.4,
    "height": 0.0,
    "anim": "idle" | "walk",
    "anim_speed": 0.25 to 0.55,
    "material": "obsidian_chrome" | "basalt" | "kintsugi" | "liquid_chrome",
    "seam_color": [r, g, b],
    "seam_intensity": 3.0 to 8.0,
    "pose": "grief_bow" | "awaken_ascend" | "ecstasy_open" | "trance_sway" | "colossus_still" | "titan_stance",
    "head_pitch": -30.0 to 28.0,
    "spine_bend": -15.0 to 20.0,
    "arm_raise": 0.0 to 1.0,
    "arm_spread": 0.0 to 1.0,
    "sway_amp": 0.0 to 1.0
  },
  "architecture": {
    "style": "orbital_rings" | "cathedral_arches" | "floating_shards" | "brutalist_pillars" | "prism_tunnel" | "eclipse_halo" | "void_minimal",
    "count": 2 to 18,
    "radius": 6.0 to 15.0,
    "height": 6.0 to 18.0,
    "scale": 0.8 to 1.4,
    "rotation_speed": 0.02 to 0.14,
    "material": "basalt" | "obsidian_panel" | "kintsugi" | "liquid_chrome",
    "emissive_color": [r, g, b],
    "emissive_intensity": 2.0 to 7.0
  },
  "floor": {
    "style": "wet_obsidian" | "basalt" | "chrome" | "void",
    "roughness": 0.03 to 0.20,
    "tile_scale": 6.0 to 12.0
  },
  "lights": [
    {
      "kind": "spot" | "rect",
      "pos": [x, y, z],
      "target": [0.0, 0.0, 5.5],
      "color": [r, g, b],
      "intensity": 120000.0 to 420000.0,
      "cone_angle": 24.0 to 50.0,
      "volumetric": 3.0 to 10.0,
      "reactive": "kick" | "bass" | "vocal" | "sweep" | "steady"
    }
  ],
  "fog": { "density": 0.012 to 0.028, "height_falloff": 0.18 to 0.30, "scattering": 0.65 to 0.82 },
  "camera": {
    "mode": "hero_orbit" | "low_dolly" | "slow_rise" | "corridor_glide" | "dramatic_wide",
    "fov": 36.0 to 50.0,
    "distance": 15.0 to 24.0,
    "elevation": 1.3 to 2.4,
    "orbit_speed": 0.04 to 0.10
  }
}
RULES:
- Keep UE coordinate convention: camera is around +X (x=+17..+22), hero at [0,0,height_m], backlight behind hero at x=-15..-24, z=9..16.
- Max 2 colors per scene (one neutral white/tungsten + one accent like amber/crimson/cyan/gold). Never rainbow RGB.
- Include 3 or 4 lights so the hero & architecture have strong volumetric rim light and dark shadows.
- Match the Hero's choreography strictly to the song MOOD:
  * MELANCHOLIC / sad / breakdown: pose="grief_bow", head_pitch=-24, spine_bend=15, arm_raise=0.05, arm_spread=0.08, sway_amp=0.15, dim cool/tungsten lighting.
  * ETHEREAL / intro: pose="awaken_ascend", head_pitch=14, spine_bend=-6, arm_raise=0.38, arm_spread=0.55, sway_amp=0.25.
  * TENSION / build: pose="awaken_ascend", head_pitch=10, spine_bend=-4, arm_raise=0.55, arm_spread=0.65, sway_amp=0.35.
  * EUPHORIC / drop: pose="ecstasy_open", head_pitch=22, spine_bend=-12, arm_raise=0.88, arm_spread=0.92, sway_amp=0.45.
  * AGGRESSIVE / industrial: pose="titan_stance", head_pitch=-8, spine_bend=5, arm_raise=0.22, arm_spread=0.55, sway_amp=0.45.
  * HYPNOTIC / groove: pose="trance_sway", head_pitch=4, spine_bend=-2, arm_raise=0.28, arm_spread=0.45, sway_amp=0.70."#;

pub fn generate_scene_with_ollama(
    prompt: &str,
    model: &str,
    timeout_secs: u64,
) -> Result<AetherSceneBlueprint, String> {
    let req_body = OllamaReq {
        model,
        prompt,
        system: SYSTEM_PROMPT,
        format: "json",
        stream: false,
        options: OllamaOpts {
            temperature: 0.72,
            num_predict: 2048,
        },
    };
    let json_body = serde_json::to_string(&req_body).map_err(|e| e.to_string())?;
    let http_req = format!(
        "POST /api/generate HTTP/1.1\r\nHost: 127.0.0.1:11434\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        json_body.len(),
        json_body
    );

    let addr: SocketAddr = "127.0.0.1:11434".parse().unwrap();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))
        .map_err(|e| format!("Ollama unreachable on 127.0.0.1:11434: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(timeout_secs))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(5))).ok();
    stream.write_all(http_req.as_bytes()).map_err(|e| e.to_string())?;

    let mut raw = String::new();
    stream.read_to_string(&mut raw).map_err(|e| e.to_string())?;

    let (headers, body_raw) = raw
        .split_once("\r\n\r\n")
        .ok_or_else(|| "Malformed HTTP response from Ollama".to_string())?;

    let body = if headers.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        dechunk_http(body_raw)
    } else {
        body_raw.to_string()
    };

    let parsed: OllamaResp = serde_json::from_str(body.trim())
        .map_err(|e| format!("Ollama HTTP JSON parse failed: {e}"))?;

    let clean_json = extract_json_object(&parsed.response);
    parse_scene_json(clean_json)
}

pub fn parse_scene_json(clean_json: &str) -> Result<AetherSceneBlueprint, String> {
    let mut val: serde_json::Value =
        serde_json::from_str(clean_json).map_err(|e| format!("Scene JSON syntax error: {e}"))?;

    if let Some(obj) = val.as_object_mut() {
        // Filter `lights` so stray strings/nulls inside the array (e.g. "fog") never fail deserialization
        if let Some(serde_json::Value::Array(arr)) = obj.get_mut("lights") {
            let valid_lights: Vec<serde_json::Value> = arr
                .iter()
                .filter(|item| item.is_object())
                .filter_map(|item| {
                    serde_json::from_value::<LightSpec>(item.clone())
                        .ok()
                        .and_then(|ls| serde_json::to_value(ls).ok())
                })
                .collect();
            *arr = valid_lights;
        } else if obj.get("lights").is_some_and(|v| !v.is_array()) {
            obj.remove("lights");
        }

        for sub_key in ["hero", "architecture", "floor", "fog", "camera"] {
            if obj.get(sub_key).is_some_and(|v| !v.is_object()) {
                obj.remove(sub_key);
            }
        }
    }

    let mut scene: AetherSceneBlueprint =
        serde_json::from_value(val).map_err(|e| format!("Scene blueprint JSON parse failed: {e}"))?;
    clamp_scene(&mut scene);
    Ok(scene)
}

fn dechunk_http(mut s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    loop {
        let Some((len_hex, rest)) = s.split_once("\r\n") else {
            break;
        };
        let hex_clean = len_hex.split(';').next().unwrap_or("").trim();
        let Ok(len) = usize::from_str_radix(hex_clean, 16) else {
            break;
        };
        if len == 0 || rest.len() < len {
            break;
        }
        out.push_str(&rest[..len]);
        s = rest[len..].strip_prefix("\r\n").unwrap_or(&rest[len..]);
    }
    out
}

fn extract_json_object(s: &str) -> &str {
    let trimmed = s.trim();
    if let (Some(a), Some(b)) = (trimmed.find('{'), trimmed.rfind('}')) {
        if b >= a {
            return &trimmed[a..=b];
        }
    }
    trimmed
}

fn norm_rgb(c: &mut [f32; 3]) {
    if c[0] > 1.0 || c[1] > 1.0 || c[2] > 1.0 {
        c[0] /= 255.0;
        c[1] /= 255.0;
        c[2] /= 255.0;
    }
    c[0] = c[0].clamp(0.0, 1.0);
    c[1] = c[1].clamp(0.0, 1.0);
    c[2] = c[2].clamp(0.0, 1.0);
}

fn clamp_scene(s: &mut AetherSceneBlueprint) {
    s.hero.scale = s.hero.scale.clamp(2.5, 4.8);
    s.hero.height = s.hero.height.clamp(0.0, 20.0);
    s.hero.anim_speed = s.hero.anim_speed.clamp(0.18, 0.65);
    s.hero.seam_intensity = s.hero.seam_intensity.clamp(1.0, 12.0);
    s.hero.head_pitch = s.hero.head_pitch.clamp(-32.0, 30.0);
    s.hero.spine_bend = s.hero.spine_bend.clamp(-16.0, 22.0);
    s.hero.arm_raise = s.hero.arm_raise.clamp(0.0, 1.0);
    s.hero.arm_spread = s.hero.arm_spread.clamp(0.0, 1.0);
    s.hero.sway_amp = s.hero.sway_amp.clamp(0.0, 1.0);
    norm_rgb(&mut s.hero.seam_color);
    s.architecture.count = s.architecture.count.clamp(1, 24);
    s.architecture.radius = s.architecture.radius.clamp(5.0, 22.0);
    s.architecture.height = s.architecture.height.clamp(4.0, 24.0);
    s.architecture.rotation_speed = s.architecture.rotation_speed.clamp(0.0, 0.18);
    norm_rgb(&mut s.architecture.emissive_color);
    s.fog.density = s.fog.density.clamp(0.006, 0.045);
    s.camera.fov = s.camera.fov.clamp(26.0, 62.0);
    s.camera.distance = s.camera.distance.clamp(12.0, 28.0);
    if s.lights.is_empty() {
        s.lights = get_preset("hero_void").lights;
    }
    for lt in &mut s.lights {
        norm_rgb(&mut lt.color);
    }
    s.lights.truncate(6);
}

/// Deterministic prompt interpreter if Ollama is offline.
pub fn fallback_from_prompt(prompt: &str) -> AetherSceneBlueprint {
    let p = prompt.to_ascii_lowercase();
    let base_name = if p.contains("cathedral") || p.contains("arch") {
        "shattered_cathedral"
    } else if p.contains("ring") || p.contains("orbit") || p.contains("halo") {
        "orbital_sanctuary"
    } else if p.contains("pillar") || p.contains("citadel") || p.contains("temple") {
        "crimson_citadel"
    } else if p.contains("chrome") || p.contains("shard") || p.contains("mirror") {
        "chrome_abyss"
    } else if p.contains("eclipse") || p.contains("sun") {
        "solar_eclipse"
    } else {
        let names = preset_names();
        let hash = p.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
        names[hash % names.len()]
    };
    let mut s = get_preset(base_name);
    s.description = format!("Prompt fallback: {prompt}");
    if p.contains("crimson") || p.contains("red") || p.contains("blood") {
        s.hero.seam_color = [1.0, 0.12, 0.06];
        s.architecture.emissive_color = [1.0, 0.12, 0.06];
    } else if p.contains("cyan") || p.contains("ice") || p.contains("blue") {
        s.hero.seam_color = [0.20, 0.80, 1.0];
        s.architecture.emissive_color = [0.20, 0.80, 1.0];
    } else if p.contains("gold") || p.contains("amber") {
        s.hero.seam_color = [1.0, 0.50, 0.10];
        s.architecture.emissive_color = [1.0, 0.50, 0.10];
    }
    if p.contains("sad") || p.contains("melancholic") || p.contains("grief") || p.contains("break") {
        s.hero.pose = "grief_bow".into();
        s.hero.head_pitch = -24.0;
        s.hero.spine_bend = 15.0;
        s.hero.arm_raise = 0.05;
        s.hero.arm_spread = 0.08;
        s.hero.sway_amp = 0.15;
    } else if p.contains("euphoric") || p.contains("ecstasy") || p.contains("drop") {
        s.hero.pose = "ecstasy_open".into();
        s.hero.head_pitch = 22.0;
        s.hero.spine_bend = -12.0;
        s.hero.arm_raise = 0.88;
        s.hero.arm_spread = 0.92;
        s.hero.sway_amp = 0.45;
    } else if p.contains("tension") || p.contains("build") {
        s.hero.pose = "awaken_ascend".into();
        s.hero.head_pitch = 12.0;
        s.hero.spine_bend = -6.0;
        s.hero.arm_raise = 0.55;
        s.hero.arm_spread = 0.65;
    }
    if p.contains("manny") || p.contains("male") || p.contains("titan") {
        s.hero.model = "manny".into();
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tolerant_ollama_json_handles_missing_fields_and_stray_lights_entries() {
        // Reproduces all 3 failure modes seen in live Gemma-4 12B output:
        // 1) missing `height` on hero, 2) missing `cone_angle` on light, 3) stray `"fog"` string in `lights`
        let messy = r#"{
            "name": "cyber_temple",
            "hero": { "model": "manny", "seam_color": [255, 40, 10] },
            "architecture": { "style": "brutalist_pillars", "count": 12 },
            "lights": [
                { "kind": "spot", "pos": [-15, 0, 12], "color": [255, 120, 20], "intensity": 300000 },
                "fog"
            ]
        }"#;
        let sc = parse_scene_json(messy).expect("should parse messy Ollama JSON");
        assert_eq!(sc.name, "cyber_temple");
        assert_eq!(sc.hero.height, 0.0);
        assert!((sc.hero.seam_color[0] - 1.0).abs() < 1e-4);
        assert_eq!(sc.lights.len(), 1);
        assert_eq!(sc.lights[0].cone_angle, 34.0);
    }
}
