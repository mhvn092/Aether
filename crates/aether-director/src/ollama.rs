//! Pure stdlib HTTP/1.1 client for local Ollama (`gemma-4-12B`) constrained act direction
//! for AETHER v6.2 (Pure Infinite Void + Eve + Real 9-Clip Mixamo BlendSpace).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::scene_schema::{
    build_blueprint_from_cue, chiaroscuro_rig, get_preset, preset_names, AetherSceneBlueprint,
    DirectorCue, LightSpec,
};

pub const DEFAULT_OLLAMA_MODEL: &str = "hf.co/bartowski/gemma-4-12B-it-GGUF:Q4_K_M";

#[derive(Serialize)]
struct OllamaReq<'a> {
    model: &'a str,
    prompt: &'a str,
    system: &'a str,
    format: &'a str,
    stream: bool,
    keep_alive: &'a str,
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

const SYSTEM_PROMPT: &str = r#"You are the Lighting & Performance Director for AETHER v6.2 in UE 5.8.
Visual style: ONE real high-detail hero (Eve) performing live Mixamo motion-capture (BS_AetherPerformance BlendSpace) in a PURE INFINITE #000000 VOLUMETRIC VOID over a horizonless rippling black mirror floor. ZERO boxy slabs, ZERO mannequins, ZERO statues.
Output ONLY a compact JSON object matching these exact keys (no markdown):
{
  "name": "short_snake_case_name",
  "description": "one line visual description",
  "hero_model": "eve",
  "anim": "blendspace",
  "hero_material": "cyber_porcelain" | "native_cinema" | "obsidian_chrome" | "liquid_silver",
  "arch_style": "void" | "eclipse_ring",
  "accent_color": [r, g, b],
  "camera_mode": "void_wide" | "void_portrait" | "void_low_dolly" | "void_orbit",
  "fog_density": 0.012 to 0.018
}
PALETTE DISCIPLINE (neutral + one surgical accent):
- Lunar Ice: [0.52, 0.78, 1.0] (melancholic / ethereal)
- Molten Amber: [1.0, 0.48, 0.10] (euphoric / tension)
- Laser Crimson: [1.0, 0.14, 0.08] (aggressive)"#;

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
        keep_alive: "30m",
        options: OllamaOpts {
            temperature: 0.65,
            num_predict: 260,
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

    parse_scene_json(extract_json_object(&parsed.response))
}

pub fn parse_scene_json(clean_json: &str) -> Result<AetherSceneBlueprint, String> {
    let mut val: serde_json::Value =
        serde_json::from_str(clean_json).map_err(|e| format!("Scene JSON syntax error: {e}"))?;

    if let Some(obj) = val.as_object_mut() {
        if !obj.contains_key("hero") && !obj.contains_key("lights") {
            let cue: DirectorCue = serde_json::from_value(val)
                .map_err(|e| format!("Compact cue JSON parse failed: {e}"))?;
            let mut scene = build_blueprint_from_cue(&cue);
            clamp_scene(&mut scene);
            return Ok(scene);
        }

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
    s.hero.scale = s.hero.scale.clamp(0.75, 1.35);
    norm_rgb(&mut s.hero.seam_color);
    norm_rgb(&mut s.architecture.emissive_color);
    s.floor.roughness = s.floor.roughness.clamp(0.018, 0.065);
    s.fog.density = s.fog.density.clamp(0.008, 0.018);
    s.fog.scattering = s.fog.scattering.clamp(0.65, 0.88);
    if s.lights.is_empty() {
        s.lights = chiaroscuro_rig([0.92, 0.95, 1.0], s.hero.seam_color, 320000.0, 420000.0);
    }
    for lt in &mut s.lights {
        norm_rgb(&mut lt.color);
        if lt.pos[0] > 1.8 {
            lt.pos[0] = -6.2;
        }
        lt.cone_angle = lt.cone_angle.clamp(10.0, 28.0);
        lt.volumetric = lt.volumetric.clamp(0.2, 3.8);
    }
    s.lights.truncate(8);
}

pub fn fallback_from_prompt(prompt: &str) -> AetherSceneBlueprint {
    let p = prompt.to_ascii_lowercase();
    let base = if p.contains("sad") || p.contains("lunar") || p.contains("break") {
        "lunar_solitude"
    } else if p.contains("crimson") || p.contains("red") || p.contains("eclipse") {
        "crimson_eclipse"
    } else if p.contains("amber") || p.contains("drop") || p.contains("euphoric") || p.contains("dance") {
        "amber_ascension"
    } else if p.contains("silver") || p.contains("build") || p.contains("tension") {
        "kinetic_build"
    } else if p.contains("ritual") || p.contains("native") {
        "ethereal_ritual"
    } else {
        let names = preset_names();
        let h = p.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
        names[h % names.len()]
    };
    let mut s = get_preset(base);
    s.description = format!("Void fallback: {prompt}");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_front_fill_and_roughness_to_void_laws() {
        let messy = r#"{
            "name": "bad_lights",
            "hero": { "model": "eve", "scale": 3.5 },
            "floor": { "roughness": 0.42 },
            "lights": [
                { "kind": "spot", "pos": [9.0, 0.0, 5.0], "color": [255, 255, 255], "intensity": 200000, "cone_angle": 45.0, "volumetric": 9.0 }
            ]
        }"#;
        let sc = parse_scene_json(messy).expect("should clamp");
        assert!(sc.lights[0].pos[0] <= 1.8);
        assert!(sc.lights[0].cone_angle <= 28.0);
        assert!(sc.floor.roughness <= 0.065);
        assert_eq!(sc.hero.scale, 1.35);
    }

    #[test]
    fn compact_cue_expands_to_void_eve_blendspace_rig() {
        let cue = r#"{
            "name": "amber_drop",
            "hero_model": "eve",
            "anim": "blendspace",
            "hero_material": "cyber_porcelain",
            "arch_style": "void",
            "accent_color": [255, 122, 26],
            "camera_mode": "void_wide"
        }"#;
        let sc = parse_scene_json(cue).expect("cue parse");
        assert_eq!(sc.hero.model, "eve");
        assert_eq!(sc.hero.anim, "blendspace");
        assert_eq!(sc.architecture.style, "void");
        assert_eq!(sc.lights.len(), 8);
    }
}
