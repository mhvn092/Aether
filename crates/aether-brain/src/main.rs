//! `aether-brain`: Zero-GC 120 Hz audio, `.aethermeta` lookahead, and booth-sync daemon.

mod artnet;
mod audio;
mod dsp;
mod meta;
mod midi;
mod web_deck;

use std::net::UdpSocket;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aether_bus::shm::ShmBusWriter;
use aether_bus::{AetherFrame, UdpBusSender, DEFAULT_SHM_NAME, DEFAULT_UDP_ADDR};
use clap::Parser;
use serde::Deserialize;

use crate::artnet::ArtNetSender;
use crate::dsp::{OperatorClock, SpectralAnalyzer, FFT_SIZE};
use crate::meta::AetherMeta;

#[derive(Parser, Debug)]
#[command(name = "aether-brain", about = "AETHER 120 Hz zero-GC audio & lookahead brain")]
struct Args {
    /// Optional `.aethermeta` sidecar to evaluate in deterministic lookahead mode.
    #[arg(long)]
    meta: Option<PathBuf>,
    /// Soundcheck-tunable LED/swapchain lead-time offset in milliseconds (-150..+150).
    #[arg(long, default_value_t = 0.0)]
    led_latency_ms: f32,
    /// Fallback operator BPM when no `.aethermeta` is loaded.
    #[arg(long, default_value_t = 128.0)]
    bpm: f32,
    /// Prefer WASAPI loopback (true) over line-in/ASIO input (false).
    #[arg(long, default_value_t = true)]
    loopback: bool,
    /// Optional max tick count (for smoke testing); 0 = run forever.
    #[arg(long, default_value_t = 0)]
    max_ticks: u64,
    /// Optional Art-Net DMX target (e.g. 255.255.255.255:6454).
    #[arg(long)]
    artnet: Option<String>,
    /// Disable Web DJ Deck HTTP server (:3000).
    #[arg(long, default_value_t = false)]
    no_web: bool,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
enum BoothCommand {
    Tap,
    Nudge { beats: f64 },
    LedLatency { ms: f32 },
    Blackout { active: bool },
    Playhead { t_ms: f64 },
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "aether_brain=info".into()),
        )
        .init();

    let args = Args::parse();
    let meta = args.meta.as_deref().map(AetherMeta::load).transpose()?;
    if let Some(ref m) = meta {
        tracing::info!(
            title = %m.title,
            bpm = m.bpm,
            downbeats = m.downbeats_ms.len(),
            "Loaded .aethermeta lookahead sidecar"
        );
    }

    let shm_writer = ShmBusWriter::open_or_create(DEFAULT_SHM_NAME)?;
    let udp_sender = UdpBusSender::new(DEFAULT_UDP_ADDR)?;
    let cmd_socket = UdpSocket::bind("127.0.0.1:9801")?;
    cmd_socket.set_nonblocking(true)?;

    let _midi_conn = midi::start_midi_listener();
    let capture = audio::start_capture(args.loopback);
    let sample_rate = capture
        .as_ref()
        .map(|(_, ring)| ring.sample_rate)
        .unwrap_or(48_000);
    let mut analyzer = SpectralAnalyzer::new(sample_rate);
    let mut clock = OperatorClock::new(meta.as_ref().map(|m| m.bpm).unwrap_or(args.bpm));

    let mut frame = AetherFrame::default();
    frame.led_latency_ms = args.led_latency_ms.clamp(-150.0, 150.0);
    if let Some(ref m) = meta {
        frame.deck_a_hash = m.track_hash;
        frame.hero_id = m.hero_id;
        frame.palette_rgb = m.palette_rgb;
        frame.accent_rgb = m.accent_rgb;
        frame.warmth = m.warmth;
    }

    let shared_frame = Arc::new(Mutex::new(frame));
    if !args.no_web {
        web_deck::spawn_web_deck(Arc::clone(&shared_frame));
    }
    let mut artnet_tx = args
        .artnet
        .as_deref()
        .and_then(|addr| ArtNetSender::new(addr, 0).ok());

    let mut fft_buf = vec![0.0f32; FFT_SIZE];
    let mut cmd_buf = [0u8; 1024];
    let hop = Duration::from_secs_f64(1.0 / 120.0);
    let start = Instant::now();
    let mut last_tick = start;
    let mut playhead_ms = 0.0f64;
    let mut tick_count = 0u64;

    tracing::info!(
        shm = DEFAULT_SHM_NAME,
        udp = DEFAULT_UDP_ADDR,
        "aether-brain running at 120 Hz"
    );

    loop {
        let loop_start = Instant::now();
        let dt_ms = loop_start.duration_since(last_tick).as_secs_f64() * 1000.0;
        last_tick = loop_start;
        let uptime_ms = loop_start.duration_since(start).as_secs_f64() * 1000.0;
        playhead_ms += dt_ms;

        // Drain non-blocking booth commands (Tap Tempo, Phase Nudge, LED offset, Blackout).
        while let Ok((n, _)) = cmd_socket.recv_from(&mut cmd_buf) {
            if let Ok(cmd) = serde_json::from_slice::<BoothCommand>(&cmd_buf[..n]) {
                match cmd {
                    BoothCommand::Tap => clock.tap(uptime_ms),
                    BoothCommand::Nudge { beats } => clock.nudge(beats),
                    BoothCommand::LedLatency { ms } => {
                        frame.led_latency_ms = ms.clamp(-150.0, 150.0);
                    }
                    BoothCommand::Blackout { active } => {
                        frame.blackout = u8::from(active);
                    }
                    BoothCommand::Playhead { t_ms } => {
                        playhead_ms = t_ms.max(0.0);
                    }
                }
            }
        }

        if let Some((_, ref ring)) = capture {
            ring.copy_latest(&mut fft_buf);
        }
        let feat = analyzer.process(&fft_buf);

        frame.kick = feat.kick;
        frame.snare = feat.snare;
        frame.hat = feat.hat;
        frame.vocal = feat.vocal;
        frame.bass = feat.bass;
        frame.mid = feat.mid;
        frame.treble = feat.treble;
        frame.loudness = feat.loudness;
        frame.centroid = feat.centroid;
        frame.flatness = feat.flatness;
        frame.bands_16 = feat.bands_16;
        frame.chroma = feat.chroma;

        if let Some(ref m) = meta {
            let ev = m.evaluate(playhead_ms, frame.led_latency_ms);
            frame.t_ms = ev.effective_ms;
            frame.bpm = m.bpm;
            frame.beat = ev.beat;
            frame.beat_phase = ev.beat_phase;
            frame.bar = ev.bar;
            frame.beat_in_bar = ev.beat_in_bar;
            frame.phrase = ev.phrase;
            frame.section = ev.section as u8;
            frame.drop_in_bars = ev.drop_in_bars;
            frame.stem_drums = ev.stems.drums;
            frame.stem_bass = ev.stems.bass;
            frame.stem_vocals = ev.stems.vocals;
            frame.stem_other = ev.stems.other;
        } else {
            let (beat, beat_phase, bar, beat_in_bar) = clock.advance(dt_ms);
            frame.t_ms = playhead_ms;
            frame.bpm = clock.bpm;
            frame.beat = beat;
            frame.beat_phase = beat_phase;
            frame.bar = bar;
            frame.beat_in_bar = beat_in_bar;
            frame.phrase = bar / 8;
        }

        shm_writer.publish(&frame);
        let _ = udp_sender.send(&frame);
        if let Some(ref mut an) = artnet_tx {
            an.send_frame(&frame);
        }
        if let Ok(mut guard) = shared_frame.lock() {
            *guard = frame;
        }

        tick_count += 1;
        if args.max_ticks > 0 && tick_count >= args.max_ticks {
            break;
        }

        let elapsed = loop_start.elapsed();
        if elapsed < hop {
            std::thread::sleep(hop - elapsed);
        }
    }

    Ok(())
}
