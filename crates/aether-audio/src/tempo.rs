//! 80-180 BPM onset autocorrelation, kick phase-lock, Tap Tempo, Phase Nudge,
//! and circular kick-ripple ring buffer for SURFACE.

use std::collections::VecDeque;
use std::time::Instant;

const SAMPLE_HZ: f32 = 120.0;
const ONSET_BUF_LEN: usize = 360; // 3 seconds @ 120 Hz

#[derive(Debug, Clone, Copy)]
pub struct TempoOutput {
    pub bpm: f32,
    pub beat_phase: f32,
    pub beat_in_bar: u32,
    pub bar_count: u32,
    pub bar_boundary: bool,
    pub ripples: [[f32; 4]; 6],
}

pub struct TempoTracker {
    bpm: f32,
    beat_phase: f32,
    beat_in_bar: u32,
    bar_count: u32,

    onset_buf: VecDeque<f32>,
    sample_accum: f32,
    est_timer: f32,

    taps: VecDeque<Instant>,
    manual_bpm_lock_sec: f32,

    ripples: [[f32; 4]; 6],
    ripple_cursor: usize,
    ripple_seed: u32,
}

impl TempoTracker {
    pub fn new() -> Self {
        Self {
            bpm: 128.0,
            beat_phase: 0.0,
            beat_in_bar: 0,
            bar_count: 0,
            onset_buf: VecDeque::with_capacity(ONSET_BUF_LEN),
            sample_accum: 0.0,
            est_timer: 0.0,
            taps: VecDeque::with_capacity(8),
            manual_bpm_lock_sec: 0.0,
            ripples: [[100.0, 0.0, 0.0, 0.0]; 6],
            ripple_cursor: 0,
            ripple_seed: 1,
        }
    }

    pub fn tap(&mut self) {
        let now = Instant::now();
        if let Some(&prev) = self.taps.back() {
            if now.duration_since(prev).as_secs_f32() > 2.0 {
                self.taps.clear();
            }
        }
        self.taps.push_back(now);
        if self.taps.len() > 6 {
            self.taps.pop_front();
        }
        if self.taps.len() >= 2 {
            let mut sum = 0.0f32;
            let mut cnt = 0;
            for w in self.taps.iter().collect::<Vec<_>>().windows(2) {
                sum += w[1].duration_since(*w[0]).as_secs_f32();
                cnt += 1;
            }
            if cnt > 0 && sum > 0.0 {
                let avg = sum / cnt as f32;
                let tap_bpm = (60.0 / avg).clamp(70.0, 190.0);
                self.bpm = tap_bpm;
                self.manual_bpm_lock_sec = 20.0;
            }
        }
        // Align beat phase softly on tap
        self.beat_phase = 0.0;
    }

    pub fn nudge(&mut self, delta: f32) {
        self.beat_phase = (self.beat_phase + delta).rem_euclid(1.0);
    }

    pub fn update(
        &mut self,
        dt: f32,
        onset_flux: f32,
        kick_hit: bool,
        kick_strength: f32,
    ) -> TempoOutput {
        // Advance ripple ages and spawn on kick
        for r in &mut self.ripples {
            r[0] = (r[0] + dt).min(100.0);
        }
        if kick_hit {
            self.ripple_seed = self.ripple_seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let rx = (((self.ripple_seed >> 8) & 0xFF) as f32 / 255.0 - 0.5) * 4.5;
            let rz = (((self.ripple_seed >> 16) & 0xFF) as f32 / 255.0 - 0.5) * 5.0 - 2.0;
            self.ripples[self.ripple_cursor] = [0.0, rx, rz, kick_strength.clamp(0.5, 1.0)];
            self.ripple_cursor = (self.ripple_cursor + 1) % 6;
        }

        // Resample onset strength at ~120 Hz for BPM autocorrelation
        self.sample_accum += dt;
        let step = 1.0 / SAMPLE_HZ;
        while self.sample_accum >= step {
            self.sample_accum -= step;
            if self.onset_buf.len() >= ONSET_BUF_LEN {
                self.onset_buf.pop_front();
            }
            let weight = if kick_hit { onset_flux + 1.5 } else { onset_flux };
            self.onset_buf.push_back(weight);
        }

        self.manual_bpm_lock_sec = (self.manual_bpm_lock_sec - dt).max(0.0);
        self.est_timer += dt;
        if self.est_timer >= 0.45 && self.manual_bpm_lock_sec <= 0.0 && self.onset_buf.len() >= 240 {
            self.est_timer = 0.0;
            if let Some(est) = self.estimate_bpm_autocorr() {
                self.bpm = self.bpm * 0.82 + est * 0.18;
            }
        }

        // Advance phase + phase-lock softly to kicks
        let prev_phase = self.beat_phase;
        let beats_per_sec = self.bpm / 60.0;
        let mut new_phase = prev_phase + dt * beats_per_sec;

        if kick_hit {
            let wrapped = new_phase.fract();
            let err = if wrapped > 0.5 { wrapped - 1.0 } else { wrapped };
            new_phase -= err * 0.18;
        }

        let mut bar_boundary = false;
        while new_phase >= 1.0 {
            new_phase -= 1.0;
            self.beat_in_bar += 1;
            if self.beat_in_bar >= 4 {
                self.beat_in_bar = 0;
                self.bar_count += 1;
                bar_boundary = true;
            }
        }
        if new_phase < 0.0 {
            new_phase = new_phase.rem_euclid(1.0);
        }
        self.beat_phase = new_phase;

        TempoOutput {
            bpm: self.bpm,
            beat_phase: self.beat_phase,
            beat_in_bar: self.beat_in_bar,
            bar_count: self.bar_count,
            bar_boundary,
            ripples: self.ripples,
        }
    }

    fn estimate_bpm_autocorr(&self) -> Option<f32> {
        let data: Vec<f32> = self.onset_buf.iter().copied().collect();
        let n = data.len();
        let mean = data.iter().sum::<f32>() / n as f32;
        let centered: Vec<f32> = data.iter().map(|v| (v - mean).max(0.0)).collect();
        let energy: f32 = centered.iter().map(|v| v * v).sum();
        if energy < 1e-4 {
            return None;
        }

        let min_lag = (SAMPLE_HZ * 60.0 / 180.0).floor() as usize; // 180 BPM
        let max_lag = (SAMPLE_HZ * 60.0 / 80.0).ceil() as usize;   // 80 BPM

        let mut best_score = 0.0f32;
        let mut best_lag = 0usize;

        for lag in min_lag..=max_lag.min(n / 2) {
            let mut corr = 0.0f32;
            for i in 0..(n - lag) {
                corr += centered[i] * centered[i + lag];
            }
            // Slight bias toward 120-135 BPM electronic music range to avoid half/double-time errors
            let cand_bpm = SAMPLE_HZ * 60.0 / lag as f32;
            let prior = 1.0 - 0.12 * ((cand_bpm - 126.0) / 55.0).powi(2);
            let score = corr * prior;
            if score > best_score {
                best_score = score;
                best_lag = lag;
            }
        }

        if best_lag == 0 {
            None
        } else {
            Some((SAMPLE_HZ * 60.0 / best_lag as f32).clamp(80.0, 180.0))
        }
    }
}
