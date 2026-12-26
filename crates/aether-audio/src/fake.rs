//! Deterministic 128 BPM fake-audio script (Intro 8 bars -> Build 8 bars -> Drop 16 bars -> Break 8 bars)
//! plus `sample_at(time_sec, forced_section)` for reproducible headless look-dev stills.

use crate::{classify_mood, AudioState, Section};

/// Evaluates deterministic 128 BPM synthetic music telemetry at `time_sec`.
pub fn sample_at(time_sec: f32, forced_section: Option<Section>) -> AudioState {
    let bpm = 128.0f32;
    let beat_sec = 60.0 / bpm; // 0.46875 s
    let bar_sec = beat_sec * 4.0; // 1.875 s

    let total_beats = time_sec.max(0.0) / beat_sec;
    let beat_phase = total_beats.fract();
    let beat_idx = total_beats.floor() as u32;
    let beat_in_bar = beat_idx % 4;
    let bar_count = beat_idx / 4;

    // 40-bar loop: 0..8 Intro, 8..16 Build, 16..32 Drop, 32..40 Break
    let cycle_bar = bar_count % 40;
    let auto_section = if cycle_bar < 8 {
        Section::Intro
    } else if cycle_bar < 16 {
        Section::Build
    } else if cycle_bar < 32 {
        Section::Drop
    } else {
        Section::Break
    };

    let section = forced_section.unwrap_or(auto_section);

    let mut weights = [0.0f32; 4];
    weights[section as usize] = 1.0;

    // Beat-synced envelope curves
    let beat_t = beat_phase * beat_sec;
    let kick_decay = (-beat_t / 0.15).exp();
    let snare_t = ((total_beats - 1.0).rem_euclid(2.0)) * beat_sec;
    let snare_decay = (-snare_t / 0.20).exp();
    let hat_t = (total_beats * 2.0).fract() * (beat_sec * 0.5);
    let hat_decay = (-hat_t / 0.10).exp();

    let (kick_env, snare_env, hat_env, bass_env, vocal_env, energy) = match section {
        Section::Intro => (
            0.25 * kick_decay,
            0.05 * snare_decay,
            0.15 * hat_decay,
            0.22 + 0.08 * (time_sec * 0.7).sin().abs(),
            0.15 + 0.10 * (time_sec * 0.4).sin().abs(),
            0.22,
        ),
        Section::Build => {
            let build_p = ((cycle_bar.saturating_sub(8)) as f32 + (beat_in_bar as f32 + beat_phase) * 0.25) / 8.0;
            let p = if forced_section.is_some() {
                0.65
            } else {
                build_p.clamp(0.1, 1.0)
            };
            (
                (0.35 + 0.45 * p) * kick_decay,
                (0.40 + 0.50 * p) * snare_decay,
                (0.55 + 0.40 * p) * hat_decay,
                0.35 + 0.40 * p,
                0.35 + 0.35 * (time_sec * 0.9).sin().abs(),
                0.35 + 0.48 * p,
            )
        }
        Section::Drop => (
            0.96 * kick_decay,
            0.78 * snare_decay,
            0.68 * hat_decay,
            0.72 + 0.24 * kick_decay,
            0.55 + 0.38 * (0.5 + 0.5 * (time_sec * 1.3).sin()),
            0.90 + 0.08 * kick_decay,
        ),
        Section::Break => (
            0.0,
            0.08 * snare_decay,
            0.08 * hat_decay,
            0.12 + 0.05 * (time_sec * 0.3).sin().abs(),
            0.48 + 0.22 * (time_sec * 0.55).sin().abs(),
            0.14,
        ),
    };

    // Populate expanding kick ripples (6 recent beats) for SURFACE
    let mut kick_ripples = [[100.0f32, 0.0, 0.0, 0.0]; 6];
    if matches!(section, Section::Drop | Section::Build) {
        let strength = if section == Section::Drop { 0.95 } else { 0.55 };
        for i in 0..6 {
            let b = beat_idx.saturating_sub(i as u32);
            let age = (total_beats - b as f32) * beat_sec;
            let hash = b.wrapping_mul(2654435761);
            let rx = ((hash & 0xFF) as f32 / 255.0 - 0.5) * 4.0;
            let rz = (((hash >> 8) & 0xFF) as f32 / 255.0 - 0.5) * 4.5 - 2.0;
            kick_ripples[i] = [age, rx, rz, strength];
        }
    }

    let (brightness, harmonicity, pulse_activity) = match section {
        Section::Intro => (0.36, 0.68, 0.0),
        Section::Build => (0.52, 0.56, 0.45),
        Section::Drop => (0.64, 0.55, 0.90),
        Section::Break => (0.28, 0.76, 0.05),
    };
    let mood = classify_mood(section, energy, kick_env, vocal_env, brightness, harmonicity, pulse_activity);

    let _ = bar_sec;
    AudioState {
        bands: [
            bass_env * 0.95,
            kick_env * 0.9,
            bass_env * 0.7,
            vocal_env * 0.65,
            vocal_env * 0.85,
            snare_env * 0.75,
            hat_env * 0.7,
            hat_env * 0.5,
        ],
        kick_env,
        snare_env,
        hat_env,
        bass_env,
        vocal_env,
        energy,
        kick_hit: beat_phase < 0.08 && section != Section::Break,
        snare_hit: (beat_in_bar == 1 || beat_in_bar == 3) && beat_phase < 0.08,
        bpm,
        beat_phase,
        beat_in_bar,
        bar_count,
        section,
        mood,
        brightness,
        harmonicity,
        pulse_activity,
        section_weights: weights,
        section_override: forced_section,
        section_held: false,
        fake_mode: true,
        has_signal: true,
        kick_ripples,
    }
}
