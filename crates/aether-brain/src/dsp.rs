//! Zero-allocation real-time FFT spectral analyzer and Tap/Phase-Nudge beat clock.

use std::sync::Arc;

use realfft::num_complex::Complex32;
use realfft::{RealFftPlanner, RealToComplex};

pub const FFT_SIZE: usize = 2048;

/// Computed audio feature snapshot for one 120 Hz hop.
#[derive(Debug, Clone, Copy, Default)]
pub struct AudioFeatures {
    pub kick: f32,
    pub snare: f32,
    pub hat: f32,
    pub vocal: f32,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub loudness: f32,
    pub centroid: f32,
    pub flatness: f32,
    pub bands_16: [f32; 16],
    pub chroma: [f32; 12],
}

/// Pre-allocated FFT processor with Hann window and log-spaced band mapping.
pub struct SpectralAnalyzer {
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    input: Vec<f32>,
    spectrum: Vec<Complex32>,
    scratch: Vec<Complex32>,
    prev_mag: Vec<f32>,
    env_kick: f32,
    env_snare: f32,
    env_hat: f32,
    env_vocal: f32,
}

impl SpectralAnalyzer {
    pub fn new(sample_rate: u32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let scratch_len = fft.get_scratch_len();
        let spectrum = fft.make_output_vec();
        let spec_len = spectrum.len();

        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                0.5 * (1.0 - (2.0 * std::f32::consts::PI * i as f32 / (FFT_SIZE - 1) as f32).cos())
            })
            .collect();

        Self {
            sample_rate: sample_rate.max(8000) as f32,
            fft,
            window,
            input: vec![0.0; FFT_SIZE],
            spectrum,
            scratch: vec![Complex32::default(); scratch_len],
            prev_mag: vec![0.0; spec_len],
            env_kick: 0.0,
            env_snare: 0.0,
            env_hat: 0.0,
            env_vocal: 0.0,
        }
    }

    /// Analyzes the latest `FFT_SIZE` mono samples and returns normalized envelopes.
    pub fn process(&mut self, samples: &[f32]) -> AudioFeatures {
        let n = samples.len().min(FFT_SIZE);
        self.input.fill(0.0);
        let offset = FFT_SIZE - n;
        for (i, &s) in samples[samples.len() - n..].iter().enumerate() {
            self.input[offset + i] = s * self.window[offset + i];
        }

        let _ = self
            .fft
            .process_with_scratch(&mut self.input, &mut self.spectrum, &mut self.scratch);

        let bin_hz = self.sample_rate / FFT_SIZE as f32;
        let inv_norm = 2.0 / FFT_SIZE as f32;

        let mut kick_flux = 0.0f32;
        let mut snare_flux = 0.0f32;
        let mut hat_flux = 0.0f32;
        let mut vocal_energy = 0.0f32;
        let mut bass_e = 0.0f32;
        let mut mid_e = 0.0f32;
        let mut treble_e = 0.0f32;
        let mut total_e = 0.0f32;
        let mut weighted_freq = 0.0f32;
        let mut log_sum = 0.0f32;
        let mut active_bins = 0u32;

        let mut bands_16 = [0.0f32; 16];
        let mut band_counts = [0u32; 16];
        let mut chroma = [0.0f32; 12];

        for (bin, c) in self.spectrum.iter().enumerate().skip(1) {
            let hz = bin as f32 * bin_hz;
            if hz > 18_000.0 {
                break;
            }
            let mag = (c.re * c.re + c.im * c.im).sqrt() * inv_norm;
            let flux = (mag - self.prev_mag[bin]).max(0.0);
            self.prev_mag[bin] = mag;

            if (40.0..=120.0).contains(&hz) {
                kick_flux += flux;
            }
            if (150.0..=300.0).contains(&hz) || (2000.0..=6000.0).contains(&hz) {
                snare_flux += flux;
            }
            if (7000.0..=15_000.0).contains(&hz) {
                hat_flux += flux;
            }
            if (300.0..=3000.0).contains(&hz) {
                vocal_energy += mag;
            }

            if hz < 200.0 {
                bass_e += mag;
            } else if hz < 2500.0 {
                mid_e += mag;
            } else {
                treble_e += mag;
            }

            total_e += mag;
            weighted_freq += hz * mag;
            log_sum += (mag + 1e-6).ln();
            active_bins += 1;

            // Log-spaced 16 bands from 30 Hz to 16 kHz.
            let log_pos = ((hz.max(30.0) / 30.0).ln() / (16_000.0f32 / 30.0).ln()) * 15.99;
            let b_idx = (log_pos as usize).min(15);
            bands_16[b_idx] += mag;
            band_counts[b_idx] += 1;

            // 12-tone chroma mapping (A4 = 440 Hz).
            if hz >= 55.0 {
                let midi = 69.0 + 12.0 * (hz / 440.0).log2();
                let pc = (midi.round() as i32).rem_euclid(12) as usize;
                chroma[pc] += mag;
            }
        }

        for i in 0..16 {
            if band_counts[i] > 0 {
                bands_16[i] = (bands_16[i] / band_counts[i] as f32 * 18.0).clamp(0.0, 1.0);
            }
        }
        let chroma_max = chroma.iter().copied().fold(1e-5f32, f32::max);
        for c in &mut chroma {
            *c = (*c / chroma_max).clamp(0.0, 1.0);
        }

        // Fast attack, smooth exponential release for percussive punch.
        self.env_kick = smooth_env(self.env_kick, (kick_flux * 14.0).clamp(0.0, 1.0), 0.72);
        self.env_snare = smooth_env(self.env_snare, (snare_flux * 10.0).clamp(0.0, 1.0), 0.76);
        self.env_hat = smooth_env(self.env_hat, (hat_flux * 16.0).clamp(0.0, 1.0), 0.65);
        self.env_vocal = smooth_env(self.env_vocal, (vocal_energy * 2.5).clamp(0.0, 1.0), 0.85);

        let centroid = if total_e > 1e-6 {
            ((weighted_freq / total_e) / 8000.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let flatness = if active_bins > 0 && total_e > 1e-6 {
            let geo_mean = (log_sum / active_bins as f32).exp();
            let arith_mean = total_e / active_bins as f32;
            (geo_mean / arith_mean.max(1e-6)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        AudioFeatures {
            kick: self.env_kick,
            snare: self.env_snare,
            hat: self.env_hat,
            vocal: self.env_vocal,
            bass: (bass_e * 3.5).clamp(0.0, 1.0),
            mid: (mid_e * 2.0).clamp(0.0, 1.0),
            treble: (treble_e * 3.0).clamp(0.0, 1.0),
            loudness: (total_e * 1.4).clamp(0.0, 1.0),
            centroid,
            flatness,
            bands_16,
            chroma,
        }
    }
}

#[inline]
fn smooth_env(prev: f32, current: f32, release: f32) -> f32 {
    if current > prev {
        current
    } else {
        prev * release + current * (1.0 - release)
    }
}

/// Free-running beat clock with operator Tap Tempo and Phase Nudge (`<<` / `>>`).
pub struct OperatorClock {
    pub bpm: f32,
    phase_accum: f64,
    tap_times_ms: Vec<f64>,
}

impl OperatorClock {
    pub fn new(bpm: f32) -> Self {
        Self {
            bpm: bpm.clamp(40.0, 220.0),
            phase_accum: 0.0,
            tap_times_ms: Vec::with_capacity(8),
        }
    }

    /// Advances the beat accumulator by `dt_ms` and returns `(beat, beat_phase, bar, beat_in_bar)`.
    pub fn advance(&mut self, dt_ms: f64) -> (u32, f32, u32, u8) {
        let beats_per_ms = (self.bpm as f64) / 60_000.0;
        self.phase_accum = (self.phase_accum + dt_ms * beats_per_ms).max(0.0);
        let beat = self.phase_accum.floor() as u32;
        let beat_phase = self.phase_accum.fract() as f32;
        let bar = beat / 4;
        let beat_in_bar = (beat % 4) as u8;
        (beat, beat_phase, bar, beat_in_bar)
    }

    /// Nudges phase forward or backward (e.g. `+/- 0.05` beats) for live booth sync.
    pub fn nudge(&mut self, delta_beats: f64) {
        self.phase_accum = (self.phase_accum + delta_beats).max(0.0);
    }

    /// Registers a manual Tap Tempo press and updates BPM from the last 4 intervals.
    pub fn tap(&mut self, now_ms: f64) {
        if let Some(&last) = self.tap_times_ms.last() {
            if now_ms - last > 2000.0 {
                self.tap_times_ms.clear();
            }
        }
        self.tap_times_ms.push(now_ms);
        if self.tap_times_ms.len() > 5 {
            self.tap_times_ms.remove(0);
        }
        if self.tap_times_ms.len() >= 2 {
            let span = self.tap_times_ms.last().unwrap() - self.tap_times_ms.first().unwrap();
            let intervals = (self.tap_times_ms.len() - 1) as f64;
            let avg_ms = span / intervals;
            if avg_ms > 200.0 {
                self.bpm = (60_000.0 / avg_ms).clamp(40.0, 220.0) as f32;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectral_analyzer_detects_60hz_kick() {
        let sr = 48_000u32;
        let mut analyzer = SpectralAnalyzer::new(sr);
        let samples: Vec<f32> = (0..FFT_SIZE)
            .map(|i| (2.0 * std::f32::consts::PI * 60.0 * i as f32 / sr as f32).sin() * 0.8)
            .collect();
        let feat = analyzer.process(&samples);
        assert!(feat.kick > 0.2, "expected kick energy, got {}", feat.kick);
        assert!(feat.bass > feat.treble);
    }

    #[test]
    fn operator_clock_tap_tempo_converges() {
        let mut clk = OperatorClock::new(120.0);
        // 130 BPM => 461.538 ms per beat.
        let step = 60_000.0 / 130.0;
        clk.tap(1000.0);
        clk.tap(1000.0 + step);
        clk.tap(1000.0 + step * 2.0);
        clk.tap(1000.0 + step * 3.0);
        assert!((clk.bpm - 130.0).abs() < 0.2);
    }
}
