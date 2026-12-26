//! AETHER v6 Director: 2K PBR texture generator, 60 Hz Rust audio UDP streamer (with ripples),
//! and constrained Ollama (`gemma-4-12B`) Cybernetic Opera act director.

mod ollama;
mod scene_schema;
mod show_director;
mod textures;

use std::io::{self, BufRead, Write};
use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use aether_audio::{AudioCommand, AudioConfig, AudioEngine, Mood, Section};
use clap::Parser;
use serde::Serialize;

use crate::ollama::{fallback_from_prompt, generate_scene_with_ollama, DEFAULT_OLLAMA_MODEL};
use crate::scene_schema::{get_preset, preset_names, AetherSceneBlueprint};
use crate::show_director::{MoodSceneCache, ShowDirector};

#[derive(Parser, Debug)]
#[command(name = "aether-director", about = "AETHER v6 UE5.8 Cybernetic Opera Audio + Act Director")]
struct Args {
    #[arg(long, default_value_t = false)]
    generate_textures: bool,
    #[arg(long, default_value = "ue5/AetherStage/SourceTextures")]
    textures_dir: PathBuf,
    #[arg(long, default_value_t = false)]
    fake_audio: bool,
    #[arg(long, default_value_t = false)]
    input_mic: bool,
    #[arg(long)]
    preset: Option<String>,
    #[arg(long)]
    prompt: Option<String>,
    #[arg(long, default_value_t = false)]
    auto_ai: bool,
    #[arg(long, default_value = "127.0.0.1:9800")]
    udp_audio: String,
    #[arg(long, default_value = "127.0.0.1:9801")]
    udp_scene: String,
    #[arg(long, default_value = DEFAULT_OLLAMA_MODEL)]
    ollama_model: String,
    #[arg(long, default_value = "ue5/AetherStage/Saved/aether_scene.json")]
    scene_file: PathBuf,
}

#[derive(Serialize)]
struct AudioPacket {
    kick: f32,
    snare: f32,
    hat: f32,
    bass: f32,
    vocal: f32,
    energy: f32,
    bpm: f32,
    beat_phase: f32,
    bar: u32,
    section: &'static str,
    mood: &'static str,
    brightness: f32,
    harmonicity: f32,
    pulse: f32,
    intro_w: f32,
    build_w: f32,
    drop_w: f32,
    break_w: f32,
    ripples: [[f32; 4]; 2],
}

fn push_scene(sock: &UdpSocket, addr: &str, file: &PathBuf, scene: &AetherSceneBlueprint) {
    if let Ok(json) = serde_json::to_string_pretty(scene) {
        if let Some(p) = file.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(file, &json);
        let _ = sock.send_to(json.as_bytes(), addr);
    }
}

fn build_scene_from_prompt(prompt: &str, model: &str) -> AetherSceneBlueprint {
    println!("[AI] Asking Ollama ({model}) to design: \"{prompt}\" ...");
    match generate_scene_with_ollama(prompt, model, 45) {
        Ok(sc) => {
            println!("[AI] Generated '{}' — {}", sc.name, sc.description);
            sc
        }
        Err(e) => {
            println!("[AI] Ollama fallback ({e})");
            let sc = fallback_from_prompt(prompt);
            println!("[AI] Fallback '{}' — {}", sc.name, sc.description);
            sc
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "aether_director=info,aether_audio=info".into()),
        )
        .init();

    let args = Args::parse();

    if args.generate_textures {
        println!("Generating 2048x2048 PBR textures into {} ...", args.textures_dir.display());
        textures::generate_all_textures(&args.textures_dir)?;
        println!("Done! Generated 16 crisp 2K PBR PNG maps.");
        return Ok(());
    }

    let scene_sock = UdpSocket::bind("0.0.0.0:0")?;

    // Single-shot prompt mode (great for CLI testing & scripting)
    if let Some(ref prompt_text) = args.prompt {
        let sc = build_scene_from_prompt(prompt_text, &args.ollama_model);
        push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
        println!("{}", serde_json::to_string_pretty(&sc)?);
        return Ok(());
    }

    // Push initial preset
    let initial = args.preset.as_deref().unwrap_or("eve_void");
    let init_scene = get_preset(initial);
    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &init_scene);
    println!("Initial scene '{}' sent -> {}", init_scene.name, args.udp_scene);

    let audio = AudioEngine::start(AudioConfig {
        prefer_loopback: !args.input_mic,
        fake_mode: args.fake_audio,
    });
    println!("Audio source: {}", audio.device_name);

    let auto_ai = Arc::new(AtomicBool::new(args.auto_ai));
    let auto_clone = Arc::clone(&auto_ai);

    // Pre-warmed zero-wait per-mood scene cache + background Ollama refiller
    let mood_cache = MoodSceneCache::new();
    let cache_worker = Arc::clone(&mood_cache);
    let (ai_tx, ai_rx) = mpsc::channel::<Mood>();
    let (cmd_tx, cmd_rx) = mpsc::channel::<String>();

    let auto_model = args.ollama_model.clone();
    thread::spawn(move || {
        let mut last_gen = Instant::now() - Duration::from_secs(60);
        // Warm up remaining moods asynchronously when Ollama is online
        while let Ok(req_mood) = ai_rx.recv() {
            if last_gen.elapsed() < Duration::from_secs(6) {
                continue;
            }
            let mut batch = vec![req_mood];
            for m in cache_worker.needing_refill() {
                if m != req_mood {
                    batch.push(m);
                }
            }
            for mood in batch.into_iter().take(2) {
                last_gen = Instant::now();
                let prompt = match mood {
                    Mood::Melancholic => "Melancholic breakdown: cyber_porcelain Eve in pure Lunar Ice void, void_portrait 50mm f/2.0",
                    Mood::Ethereal => "Ethereal ambient: cyber_porcelain Eve performing slow ritual mocap in pure silver void",
                    Mood::Tension => "Rising tension build: liquid_silver Eve in amber volumetric void beams, void_orbit",
                    Mood::Euphoric => "Euphoric drop: cyber_porcelain Eve full-body dance mocap in Molten Amber volumetric void, void_wide",
                    Mood::Aggressive => "Aggressive climax: obsidian_chrome Eve with thin eclipse_ring and Laser Crimson beams",
                    Mood::Hypnotic => "Hypnotic groove: native_cinema Eve performing fluid mocap in silver mist void",
                };
                if let Ok(sc) = generate_scene_with_ollama(prompt, &auto_model, 25) {
                    cache_worker.push(mood, sc);
                }
            }
        }
    });
    // Kick off initial background pre-bake immediately
    let _ = ai_tx.send(Mood::Euphoric);

    println!("\n=== AETHER v6 CYBERNETIC OPERA DIRECTOR ===");
    println!("Presets [1-6]: {}", preset_names().join(", "));
    println!("Moods: sad, ethereal, hypnotic, tension, euphoric, aggressive");
    println!("Commands: 1..6 (preset), auto (toggle auto AI), drop/break/build/intro/auto_sec, quit");
    println!("Or type ANY act description to direct lighting/material/posture/camera live!\n");

    thread::spawn(move || {
        let stdin = io::stdin();
        loop {
            print!("director> ");
            let _ = io::stdout().flush();
            let mut line = String::new();
            match stdin.lock().read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let _ = cmd_tx.send(line);
                }
            }
        }
    });

    let sock = UdpSocket::bind("0.0.0.0:0")?;
    let mut show_director = ShowDirector::new();

    loop {
        while let Ok(raw) = cmd_rx.try_recv() {
            let cmd = raw.trim();
            if cmd.is_empty() {
                continue;
            }
            match cmd.to_ascii_lowercase().as_str() {
                "quit" | "exit" | "q" => return Ok(()),
                "auto" => {
                    let next = !auto_clone.load(Ordering::Relaxed);
                    auto_clone.store(next, Ordering::Relaxed);
                    println!("Auto AI scene rotation: {}", if next { "ON" } else { "OFF" });
                }
                "drop" => audio.send(AudioCommand::ForceSection(Section::Drop)),
                "break" => audio.send(AudioCommand::ForceSection(Section::Break)),
                "build" => audio.send(AudioCommand::ForceSection(Section::Build)),
                "intro" => audio.send(AudioCommand::ForceSection(Section::Intro)),
                "auto_sec" => audio.send(AudioCommand::ClearOverride),
                "1" | "2" | "3" | "4" | "5" | "6" => {
                    let idx: usize = cmd.parse::<usize>().unwrap() - 1;
                    let sc = get_preset(preset_names()[idx]);
                    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                    println!("Switched to preset '{}' -> {}", sc.name, args.udp_scene);
                }
                "sad" | "melancholic" => {
                    let sc = build_scene_from_prompt(
                        "Melancholic breakdown: cyber_porcelain Eve in pure Lunar Ice void, void_portrait 50mm f/2.0",
                        &args.ollama_model,
                    );
                    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                }
                "euphoric" | "ethereal" | "hypnotic" | "tension" | "aggressive" => {
                    let prompt = format!("Concert stage tailored to a {cmd} musical mood with matching hero choreography and volumetric lighting");
                    let sc = build_scene_from_prompt(&prompt, &args.ollama_model);
                    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                }
                _ if preset_names().contains(&cmd.to_ascii_lowercase().as_str()) => {
                    let sc = get_preset(cmd);
                    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                    println!("Switched to preset '{}' -> {}", sc.name, args.udp_scene);
                }
                _ => {
                    let sc = build_scene_from_prompt(cmd, &args.ollama_model);
                    push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                }
            }
        }

        let st = audio.latest();
        let pkt = AudioPacket {
            kick: st.kick_env,
            snare: st.snare_env,
            hat: st.hat_env,
            bass: st.bass_env,
            vocal: st.vocal_env,
            energy: st.energy,
            bpm: st.bpm,
            beat_phase: st.beat_phase,
            bar: st.bar_count,
            section: st.section.as_str(),
            mood: st.mood.as_str(),
            brightness: st.brightness,
            harmonicity: st.harmonicity,
            pulse: st.pulse_activity,
            intro_w: st.section_weights[0],
            build_w: st.section_weights[1],
            drop_w: st.section_weights[2],
            break_w: st.section_weights[3],
            ripples: [st.kick_ripples[0], st.kick_ripples[1]],
        };
        if let Ok(json) = serde_json::to_string(&pkt) {
            let _ = sock.send_to(json.as_bytes(), &args.udp_audio);
        }
        if auto_clone.load(Ordering::Relaxed) {
            if let Some((chapter, next_mood)) = show_director.on_frame(st.mood, st.section, st.bar_count, st.pulse_activity) {
                let sc = mood_cache.pop_instant(next_mood);
                push_scene(&scene_sock, &args.udp_scene, &args.scene_file, &sc);
                println!(
                    "[SHOW] Chapter {} | Mood {} ({:.0} BPM {}) -> '{}'",
                    chapter.as_str(),
                    next_mood.as_str(),
                    st.bpm,
                    st.section.as_str(),
                    sc.name
                );
                let _ = ai_tx.send(next_mood);
            }
        }
        thread::sleep(Duration::from_micros(16666));
    }
}
