//! `.aethermeta` sidecar loader and deterministic timeline evaluator.
//!
//! Supports `LED_LATENCY_MS` lead-time compensation and non-linear DJ playhead
//! evaluation (Hot-Cue jumps and 4-bar loops never fire stale drop cues).

use std::path::Path;

use aether_bus::Section;
use serde::{Deserialize, Serialize};

/// Musical section span produced offline by `aether-prep`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SectionSpan {
    pub start_ms: f64,
    pub end_ms: f64,
    /// One of `"intro"`, `"build"`, `"drop"`, `"break"`, `"outro"`.
    pub kind: String,
}

/// 120 Hz pre-baked stem envelope sample (`0.0 .. 1.0`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default)]
pub struct StemSample {
    pub drums: f32,
    pub bass: f32,
    pub vocals: f32,
    pub other: f32,
}

/// Per-track metadata sidecar (`<track>.aethermeta`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AetherMeta {
    pub track_hash: u64,
    pub title: String,
    pub artist: String,
    pub bpm: f32,
    pub duration_ms: f64,
    pub mood: String,
    pub hero_id: u16,
    pub palette_rgb: [[f32; 3]; 4],
    pub accent_rgb: [f32; 3],
    pub warmth: f32,
    /// Sample-accurate downbeat timestamps in milliseconds.
    pub downbeats_ms: Vec<f64>,
    pub sections: Vec<SectionSpan>,
    /// 120 Hz (`8.333 ms` step) stem envelopes.
    pub stems_120hz: Vec<StemSample>,
}

/// Result of evaluating an [`AetherMeta`] at a lead-compensated playhead time.
#[derive(Debug, Clone, Copy, Default)]
pub struct TimelineEval {
    pub effective_ms: f64,
    pub beat: u32,
    pub beat_phase: f32,
    pub bar: u32,
    pub beat_in_bar: u8,
    pub phrase: u32,
    pub section: Section,
    /// Bars until the next `"drop"` section (`0.0 .. 4.0`), or `-1.0` outside build windows.
    pub drop_in_bars: f32,
    pub stems: StemSample,
}

impl AetherMeta {
    /// Loads an `.aethermeta` JSON sidecar from disk.
    pub fn load(path: &Path) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let raw = std::fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    /// Evaluates musical timing, drop lookahead, and stem envelopes at `playhead_ms`.
    ///
    /// `led_latency_ms` shifts the lookup early (negative or positive magnitude
    /// subtracted? Positive `led_latency_ms` means LEDs lag audio by N ms, so we
    /// look ahead by `+led_latency_ms` to trigger visuals early).
    pub fn evaluate(&self, playhead_ms: f64, led_latency_ms: f32) -> TimelineEval {
        let effective_ms = (playhead_ms + led_latency_ms as f64).max(0.0);
        let beat_ms = 60_000.0 / (self.bpm.max(40.0) as f64);

        // Find nearest preceding downbeat if available, otherwise fall back to BPM grid.
        let (bar, beat_in_bar, beat_phase, beat) = if !self.downbeats_ms.is_empty() {
            let idx = self
                .downbeats_ms
                .partition_point(|&db| db <= effective_ms)
                .saturating_sub(1);
            let db_ms = self.downbeats_ms[idx];
            let dt = (effective_ms - db_ms).max(0.0);
            let beats_since_db = dt / beat_ms;
            let beat_in_bar_f = beats_since_db.rem_euclid(4.0);
            let beat_in_bar = (beat_in_bar_f.floor() as u8).min(3);
            let beat_phase = beat_in_bar_f.fract() as f32;
            let bar = idx as u32;
            let beat = bar * 4 + beat_in_bar as u32;
            (bar, beat_in_bar, beat_phase, beat)
        } else {
            let total_beats = effective_ms / beat_ms;
            let beat = total_beats.floor() as u32;
            let beat_phase = total_beats.fract() as f32;
            let bar = beat / 4;
            let beat_in_bar = (beat % 4) as u8;
            (bar, beat_in_bar, beat_phase, beat)
        };

        let phrase = bar / 8;
        let section = self.section_at(effective_ms);
        let drop_in_bars = self.drop_in_bars_at(effective_ms, beat_ms);
        let stems = self.stems_at(effective_ms);

        TimelineEval {
            effective_ms,
            beat,
            beat_phase,
            bar,
            beat_in_bar,
            phrase,
            section,
            drop_in_bars,
            stems,
        }
    }

    fn section_at(&self, t_ms: f64) -> Section {
        for span in &self.sections {
            if t_ms >= span.start_ms && t_ms < span.end_ms {
                return match span.kind.as_str() {
                    "build" => Section::Build,
                    "drop" => Section::Drop,
                    "break" => Section::Break,
                    "outro" => Section::Outro,
                    _ => Section::Intro,
                };
            }
        }
        Section::Intro
    }

    fn drop_in_bars_at(&self, t_ms: f64, beat_ms: f64) -> f32 {
        let bar_ms = beat_ms * 4.0;
        for span in &self.sections {
            if span.kind == "drop" && span.start_ms >= t_ms {
                let bars_away = ((span.start_ms - t_ms) / bar_ms) as f32;
                if bars_away <= 4.0 {
                    return bars_away.max(0.0);
                }
                break;
            }
        }
        -1.0
    }

    fn stems_at(&self, t_ms: f64) -> StemSample {
        if self.stems_120hz.is_empty() {
            return StemSample::default();
        }
        let idx = ((t_ms / (1000.0 / 120.0)).round() as usize)
            .min(self.stems_120hz.len().saturating_sub(1));
        self.stems_120hz[idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluate_lead_latency_and_hot_cue_jump() {
        let meta = AetherMeta {
            track_hash: 0xDEAD_BEEF,
            title: "Test Track".into(),
            artist: "AETHER".into(),
            bpm: 120.0,
            duration_ms: 60_000.0,
            mood: "abyssal".into(),
            hero_id: 1,
            palette_rgb: [[0.0; 3]; 4],
            accent_rgb: [1.0, 0.2, 0.1],
            warmth: 0.4,
            downbeats_ms: vec![0.0, 2000.0, 4000.0, 6000.0, 8000.0],
            sections: vec![
                SectionSpan {
                    start_ms: 0.0,
                    end_ms: 8000.0,
                    kind: "build".into(),
                },
                SectionSpan {
                    start_ms: 8000.0,
                    end_ms: 24_000.0,
                    kind: "drop".into(),
                },
            ],
            stems_120hz: vec![StemSample {
                drums: 0.9,
                bass: 0.8,
                vocals: 0.2,
                other: 0.5,
            }],
        };

        // At 7940 ms with +60 ms LED latency compensation, effective_ms == 8000 ms (Drop!).
        let ev = meta.evaluate(7940.0, 60.0);
        assert_eq!(ev.section, Section::Drop);
        assert_eq!(ev.bar, 4);

        // Hot-cue jump backward to 2000 ms immediately re-evaluates to Build, 3 bars away.
        let jumped = meta.evaluate(2000.0, 0.0);
        assert_eq!(jumped.section, Section::Build);
        assert!((jumped.drop_in_bars - 3.0).abs() < 0.01);
    }
}
