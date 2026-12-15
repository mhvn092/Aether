//! 2048-pt Hann-windowed FFT, 8 log-spaced bands with rolling 10s percentile auto-gain,
//! spectral-flux onset detectors, vocal flatness gate, and attack/release envelopes.

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::sync::Arc;

use realfft::{num_complex::Complex, RealFftPlanner, RealToComplex};

pub const FFT_SIZE: usize = 2048;
const NUM_BINS: usize = FFT_SIZE / 2 + 1;
const DB_FLOOR: f32 = -55.0;
const AUTO_GAIN_WINDOW_SEC: f32 = 10.0;

#[derive(Debug, Clone, Copy)]
pub struct DspOutput {
    pub bands: [f32; 8],
    pub kick_env: f32,
    pub snare_env: f32,
    pub hat_env: f32,
    pub bass_env: f32,
    pub vocal_env: f32,
    pub energy: f32,
    pub brightness: f32,
    pub harmonicity: f32,
    pub kick_hit: bool,
    pub snare_hit: bool,
    pub hat_hit: bool,
    pub kick_strength: f32,
    pub onset_flux: f32,
    pub has_signal: bool,
}

#[inline]
pub fn follow_envelope(env: f32, target: f32, dt: f32, attack_sec: f32, release_sec: f32) -> f32 {
    let tc = if target > env { attack_sec } else { release_sec };
    if tc <= 1e-5 {
        return target;
    }
    let alpha = 1.0 - (-dt / tc).exp();
    env + (target - env) * alpha
}

pub struct DspAnalyzer {
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    time_buf: Vec<f32>,
    spec_buf: Vec<Complex<f32>>,
    mag: Vec<f32>,
    prev_mag: Vec<f32>,

    band_ranges: [(usize, usize); 8],
    band_raw_history: [VecDeque<f32>; 8],
    band_sorted_scratch: Vec<f32>,
    max_hist_len: usize,

    flux_hist: [VecDeque<f32>; 3], // kick, snare, hat
    cooldown: [f32; 3],

    kick_env: f32,
    snare_env: f32,
    hat_env: f32,
    bass_env: f32,
    vocal_env: f32,
    energy_short: f32,
    energy_long: f32,
    energy_norm: f32,
    brightness_env: f32,
    harmonicity_env: f32,
}

impl DspAnalyzer {
    pub fn new(sample_rate: f32) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(FFT_SIZE);
        let spec_buf = fft.make_output_vec();

        let mut window = vec![0.0f32; FFT_SIZE];
        let mut win_sum = 0.0f32;
        for (i, w) in window.iter_mut().enumerate() {
            let v = 0.5 * (1.0 - (2.0 * PI * i as f32 / (FFT_SIZE - 1) as f32).cos());
            *w = v;
            win_sum += v;
        }
        let norm = 2.0 / win_sum.max(1.0);
        for w in &mut window {
            *w *= norm;
        }

        // 8 log-spaced frequency bands covering 25 Hz .. 16 kHz.
        let edges = [25.0f32, 60.0, 125.0, 250.0, 500.0, 1200.0, 3000.0, 7500.0, 16000.0];
        let bin_hz = sample_rate / FFT_SIZE as f32;
        let mut band_ranges = [(1usize, 2usize); 8];
        for i in 0..8 {
            let lo = ((edges[i] / bin_hz).floor() as usize).clamp(1, NUM_BINS - 2);
            let hi = ((edges[i + 1] / bin_hz).ceil() as usize).clamp(lo + 1, NUM_BINS);
            band_ranges[i] = (lo, hi);
        }

        let max_hist_len = (AUTO_GAIN_WINDOW_SEC * 120.0) as usize;
        let empty_q = || VecDeque::with_capacity(max_hist_len);

        Self {
            sample_rate,
            fft,
            window,
            time_buf: vec![0.0; FFT_SIZE],
            spec_buf,
            mag: vec![0.0; NUM_BINS],
            prev_mag: vec![0.0; NUM_BINS],
            band_ranges,
            band_raw_history: [
                empty_q(), empty_q(), empty_q(), empty_q(),
                empty_q(), empty_q(), empty_q(), empty_q(),
            ],
            band_sorted_scratch: Vec::with_capacity(max_hist_len),
            max_hist_len,
            flux_hist: [
                VecDeque::with_capacity(48),
                VecDeque::with_capacity(48),
                VecDeque::with_capacity(48),
            ],
            cooldown: [0.0; 3],
            kick_env: 0.0,
            snare_env: 0.0,
            hat_env: 0.0,
            bass_env: 0.0,
            vocal_env: 0.0,
            energy_short: 0.0,
            energy_long: 1e-4,
            energy_norm: 0.0,
            brightness_env: 0.35,
            harmonicity_env: 0.50,
        }
    }

    pub fn process(&mut self, samples: &[f32], dt: f32) -> DspOutput {
        let n = samples.len().min(FFT_SIZE);
        self.time_buf.fill(0.0);
        let mut rms_acc = 0.0f32;
        for i in 0..n {
            let s = samples[i];
            rms_acc += s * s;
            self.time_buf[i] = s * self.window[i];
        }
        let rms = (rms_acc / n.max(1) as f32).sqrt();
        let rms_db = 20.0 * (rms + 1e-9).log10();
        let has_signal = rms_db > DB_FLOOR;

        let _ = self.fft.process(&mut self.time_buf, &mut self.spec_buf);

        std::mem::swap(&mut self.prev_mag, &mut self.mag);
        for (i, c) in self.spec_buf.iter().enumerate() {
            self.mag[i] = c.norm();
        }

        // 1. 8 log-spaced bands in dB -> rolling 10s ~92nd-percentile auto-gain
        let mut bands = [0.0f32; 8];
        if has_signal {
            for b in 0..8 {
                let (lo, hi) = self.band_ranges[b];
                let mut sum_sq = 0.0f32;
                for k in lo..hi {
                    sum_sq += self.mag[k] * self.mag[k];
                }
                let band_rms = (sum_sq / (hi - lo).max(1) as f32).sqrt();
                let db = (20.0 * (band_rms + 1e-9).log10()).clamp(DB_FLOOR, 0.0);
                let norm_db = ((db - DB_FLOOR) / -DB_FLOOR).clamp(0.0, 1.0);

                let hist = &mut self.band_raw_history[b];
                if hist.len() >= self.max_hist_len {
                    hist.pop_front();
                }
                hist.push_back(norm_db);

                // Downsample every 4th item for cheap percentile estimation
                self.band_sorted_scratch.clear();
                for (idx, &v) in hist.iter().enumerate() {
                    if idx % 4 == 0 {
                        self.band_sorted_scratch.push(v);
                    }
                }
                let ref_peak = if self.band_sorted_scratch.is_empty() {
                    0.5
                } else {
                    self.band_sorted_scratch.sort_by(|a, b| a.total_cmp(b));
                    let p_idx = ((self.band_sorted_scratch.len() - 1) * 92) / 100;
                    self.band_sorted_scratch[p_idx].max(0.22)
                };
                bands[b] = (norm_db / ref_peak).clamp(0.0, 1.0);
            }
        }

        // 2. Spectral flux onset detectors (kick 35-115 Hz, snare 180-1600 Hz, hat 5k-14k Hz)
        let bin_hz = self.sample_rate / FFT_SIZE as f32;
        let bin = |hz: f32| -> usize { ((hz / bin_hz).round() as usize).clamp(1, NUM_BINS - 1) };

        let flux_range = |lo_hz: f32, hi_hz: f32| -> f32 {
            let lo = bin(lo_hz);
            let hi = bin(hi_hz).max(lo + 1);
            let mut f = 0.0f32;
            for k in lo..hi {
                let d = self.mag[k] - self.prev_mag[k];
                if d > 0.0 {
                    f += d;
                }
            }
            f / (hi - lo) as f32
        };

        let kick_flux = flux_range(35.0, 115.0);
        let snare_flux = flux_range(180.0, 1600.0);
        let hat_flux = flux_range(5000.0, 14000.0);

        for cd in &mut self.cooldown {
            *cd = (*cd - dt).max(0.0);
        }

        let (kick_hit, kick_strength) = if has_signal {
            detect_onset(&mut self.flux_hist[0], &mut self.cooldown[0], kick_flux, 1.85, 0.0025, 0.14)
        } else {
            (false, 0.0)
        };
        let (snare_hit, snare_strength) = if has_signal {
            detect_onset(&mut self.flux_hist[1], &mut self.cooldown[1], snare_flux, 2.0, 0.0018, 0.14)
        } else {
            (false, 0.0)
        };
        let (hat_hit, hat_strength) = if has_signal {
            detect_onset(&mut self.flux_hist[2], &mut self.cooldown[2], hat_flux, 1.9, 0.0008, 0.065)
        } else {
            (false, 0.0)
        };

        // 3. Bass (40-120 Hz) and Vocal (300-3000 Hz with spectral flatness gating)
        let bass_raw = if has_signal {
            (bands[0] * 0.45 + bands[1] * 0.55).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let vocal_raw = if has_signal {
            let lo = bin(300.0);
            let hi = bin(3000.0).max(lo + 1);
            let mut arith = 0.0f32;
            let mut log_sum = 0.0f32;
            let count = (hi - lo) as f32;
            for k in lo..hi {
                let m = self.mag[k].max(1e-7);
                arith += m;
                log_sum += m.ln();
            }
            let mean = (arith / count).max(1e-7);
            let geom = (log_sum / count).exp();
            let flatness = (geom / mean).clamp(0.0, 1.0); // lower flatness = more harmonic/tonal (vocals/leads)
            let tonal_gate = ((0.65 - flatness) / 0.45).clamp(0.0, 1.0);
            let mid_energy = (bands[3] * 0.35 + bands[4] * 0.40 + bands[5] * 0.25).clamp(0.0, 1.0);
            (mid_energy * (0.25 + 0.75 * tonal_gate)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        // 3b. Psychoacoustic brightness (log spectral centroid 200..6000 Hz) & harmonicity (1 - flatness over 180..4000 Hz)
        let (bright_raw, harm_raw) = if has_signal {
            let b_lo = bin(200.0);
            let b_hi = bin(6000.0).max(b_lo + 1);
            let mut w_sum = 0.0f32;
            let mut log_f_sum = 0.0f32;
            for k in b_lo..b_hi {
                let m = self.mag[k];
                let freq = (k as f32 * bin_hz).max(200.0);
                w_sum += m;
                log_f_sum += m * freq.ln();
            }
            let centroid_hz = if w_sum > 1e-6 {
                (log_f_sum / w_sum).exp()
            } else {
                400.0
            };
            let b_norm = ((centroid_hz.ln() - 200.0f32.ln()) / (6000.0f32.ln() - 200.0f32.ln())).clamp(0.0, 1.0);

            let h_lo = bin(180.0);
            let h_hi = bin(4000.0).max(h_lo + 1);
            let mut arith = 0.0f32;
            let mut log_m = 0.0f32;
            let h_cnt = (h_hi - h_lo) as f32;
            for k in h_lo..h_hi {
                let m = self.mag[k].max(1e-7);
                arith += m;
                log_m += m.ln();
            }
            let flat = ((log_m / h_cnt).exp() / (arith / h_cnt).max(1e-7)).clamp(0.0, 1.0);
            (b_norm, (1.0 - flat).clamp(0.0, 1.0))
        } else {
            (0.25, 0.55)
        };
        self.brightness_env = follow_envelope(self.brightness_env, bright_raw, dt, 1.5, 1.5);
        self.harmonicity_env = follow_envelope(self.harmonicity_env, harm_raw, dt, 1.5, 1.5);

        // 4. Energy (4s fast vs 60s baseline)
        let inst_loudness = if has_signal {
            (bands[0] * 0.25
                + bands[1] * 0.25
                + bands[2] * 0.15
                + bands[3] * 0.12
                + bands[4] * 0.10
                + bands[5] * 0.07
                + bands[6] * 0.04
                + bands[7] * 0.02)
                .clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.energy_short = follow_envelope(self.energy_short, inst_loudness, dt, 0.8, 1.8);
        self.energy_long = follow_envelope(self.energy_long, inst_loudness.max(0.15), dt, 12.0, 30.0);
        let target_energy = (self.energy_short / self.energy_long.max(0.2)).clamp(0.0, 1.0);
        self.energy_norm = follow_envelope(self.energy_norm, target_energy, dt, 1.0, 3.0);

        // 5. Mandatory attack/release envelopes per Spec Section 4.1
        let kick_target = if kick_hit {
            kick_strength.max(0.85)
        } else {
            0.0
        };
        self.kick_env = if kick_hit {
            self.kick_env.max(kick_target)
        } else {
            follow_envelope(self.kick_env, 0.0, dt, 0.0, 0.15)
        };

        let snare_target = if snare_hit {
            snare_strength.max(0.8)
        } else {
            0.0
        };
        self.snare_env = if snare_hit {
            self.snare_env.max(snare_target)
        } else {
            follow_envelope(self.snare_env, 0.0, dt, 0.0, 0.20)
        };

        let hat_target = if hat_hit {
            hat_strength.max(0.65)
        } else {
            0.0
        };
        self.hat_env = if hat_hit {
            self.hat_env.max(hat_target)
        } else {
            follow_envelope(self.hat_env, 0.0, dt, 0.0, 0.10)
        };

        self.bass_env = follow_envelope(self.bass_env, bass_raw, dt, 0.030, 0.400);
        self.vocal_env = follow_envelope(self.vocal_env, vocal_raw, dt, 0.080, 0.600);

        DspOutput {
            bands,
            kick_env: self.kick_env,
            snare_env: self.snare_env,
            hat_env: self.hat_env,
            bass_env: self.bass_env,
            vocal_env: self.vocal_env,
            energy: self.energy_norm,
            brightness: self.brightness_env,
            harmonicity: self.harmonicity_env,
            kick_hit,
            snare_hit,
            hat_hit,
            kick_strength,
            onset_flux: (kick_flux * 2.0 + snare_flux).clamp(0.0, 5.0),
            has_signal,
        }
    }
}

fn detect_onset(
    hist: &mut VecDeque<f32>,
    cooldown: &mut f32,
    flux: f32,
    mult: f32,
    abs_floor: f32,
    refract_sec: f32,
) -> (bool, f32) {
    if hist.len() >= 40 {
        hist.pop_front();
    }
    let avg = if hist.is_empty() {
        0.0
    } else {
        hist.iter().sum::<f32>() / hist.len() as f32
    };
    hist.push_back(flux);

    let thresh = (avg * mult + abs_floor).max(abs_floor);
    if *cooldown <= 0.0 && flux > thresh && hist.len() >= 8 {
        *cooldown = refract_sec;
        let strength = ((flux - thresh) / thresh.max(1e-5) + 0.6).clamp(0.5, 1.0);
        (true, strength)
    } else {
        (false, 0.0)
    }
}
