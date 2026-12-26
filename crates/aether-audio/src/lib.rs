//! Real-time audio capture, spectral DSP, envelope followers, BPM/phase tracker,
//! section detector, and deterministic fake-audio mode for AETHER v4.

pub mod capture;
pub mod dsp;
pub mod fake;
pub mod section;
pub mod tempo;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

pub use fake::sample_at;

/// Musical structure section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Section {
    Intro = 0,
    Build = 1,
    Drop = 2,
    Break = 3,
}

impl Section {
    pub fn as_str(self) -> &'static str {
        match self {
            Section::Intro => "INTRO",
            Section::Build => "BUILD",
            Section::Drop => "DROP",
            Section::Break => "BREAK",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Section::Intro,
            1 => Section::Build,
            2 => Section::Drop,
            _ => Section::Break,
        }
    }
}

/// Real-time emotional / musical mood inferred from section + spectral descriptors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum Mood {
    Melancholic = 0,
    Ethereal = 1,
    Hypnotic = 2,
    Tension = 3,
    Euphoric = 4,
    Aggressive = 5,
}

impl Mood {
    pub fn as_str(self) -> &'static str {
        match self {
            Mood::Melancholic => "MELANCHOLIC",
            Mood::Ethereal => "ETHEREAL",
            Mood::Hypnotic => "HYPNOTIC",
            Mood::Tension => "TENSION",
            Mood::Euphoric => "EUPHORIC",
            Mood::Aggressive => "AGGRESSIVE",
        }
    }
}

pub fn classify_mood(
    section: Section,
    energy: f32,
    kick_env: f32,
    vocal_env: f32,
    brightness: f32,
    harmonicity: f32,
    pulse_activity: f32,
) -> Mood {
    // Strict ambient gate: beatless / ambient music (no real drums) NEVER enters Euphoric, Aggressive, Tension, or Hypnotic
    if pulse_activity < 0.28 {
        if brightness < 0.42 || vocal_env > 0.22 {
            return Mood::Melancholic;
        }
        return Mood::Ethereal;
    }

    match section {
        Section::Break => {
            if vocal_env > 0.25 || harmonicity > 0.45 {
                Mood::Melancholic
            } else {
                Mood::Ethereal
            }
        }
        Section::Intro => {
            if energy < 0.38 || harmonicity > 0.45 {
                Mood::Ethereal
            } else {
                Mood::Hypnotic
            }
        }
        Section::Build => Mood::Tension,
        Section::Drop => {
            if brightness > 0.45 || harmonicity > 0.48 {
                Mood::Euphoric
            } else if kick_env > 0.2 || energy > 0.6 {
                Mood::Aggressive
            } else {
                Mood::Hypnotic
            }
        }
    }
}

/// Snapshot of audio analysis state consumed by the render thread.
/// Strictly `Copy`, lock-free via `TripleBuffer`.
#[derive(Debug, Clone, Copy)]
pub struct AudioState {
    pub bands: [f32; 8],
    pub kick_env: f32,
    pub snare_env: f32,
    pub hat_env: f32,
    pub bass_env: f32,
    pub vocal_env: f32,
    pub energy: f32,
    pub kick_hit: bool,
    pub snare_hit: bool,
    pub bpm: f32,
    pub beat_phase: f32,
    pub beat_in_bar: u32,
    pub bar_count: u32,
    pub section: Section,
    pub mood: Mood,
    pub brightness: f32,
    pub harmonicity: f32,
    pub pulse_activity: f32,
    /// Crossfaded section weights `[Intro, Build, Drop, Break]`.
    pub section_weights: [f32; 4],
    pub section_override: Option<Section>,
    pub section_held: bool,
    pub fake_mode: bool,
    pub has_signal: bool,
    /// Up to 6 expanding circular ripples `[age_sec, seed_x, seed_z, strength]`.
    pub kick_ripples: [[f32; 4]; 6],
}

impl Default for AudioState {
    fn default() -> Self {
        Self {
            bands: [0.0; 8],
            kick_env: 0.0,
            snare_env: 0.0,
            hat_env: 0.0,
            bass_env: 0.0,
            vocal_env: 0.0,
            energy: 0.0,
            kick_hit: false,
            snare_hit: false,
            bpm: 128.0,
            beat_phase: 0.0,
            beat_in_bar: 0,
            bar_count: 0,
            section: Section::Intro,
            mood: Mood::Ethereal,
            brightness: 0.35,
            harmonicity: 0.55,
            pulse_activity: 0.0,
            section_weights: [1.0, 0.0, 0.0, 0.0],
            section_override: None,
            section_held: false,
            fake_mode: false,
            has_signal: false,
            kick_ripples: [[100.0, 0.0, 0.0, 0.0]; 6],
        }
    }
}

/// Commands sent from UI / MIDI to the audio processing thread.
#[derive(Debug, Clone, Copy)]
pub enum AudioCommand {
    TapTempo,
    NudgePhase(f32),
    ForceSection(Section),
    ToggleHoldSection,
    ClearOverride,
    SetFakeMode(bool),
}

/// Lock-free single-producer / single-consumer triple buffer.
pub struct TripleBuffer<T: Copy> {
    slots: [std::cell::UnsafeCell<T>; 3],
    write_idx: std::cell::Cell<usize>,
    read_idx: std::cell::Cell<usize>,
    /// Packed index (bits 0..1) and dirty bit (bit 2).
    shared: AtomicUsize,
}

unsafe impl<T: Copy + Send> Send for TripleBuffer<T> {}
unsafe impl<T: Copy + Send> Sync for TripleBuffer<T> {}

impl<T: Copy> TripleBuffer<T> {
    pub fn new(init: T) -> Self {
        Self {
            slots: [
                std::cell::UnsafeCell::new(init),
                std::cell::UnsafeCell::new(init),
                std::cell::UnsafeCell::new(init),
            ],
            write_idx: std::cell::Cell::new(0),
            read_idx: std::cell::Cell::new(1),
            shared: AtomicUsize::new(2), // spare = 2, dirty = 0
        }
    }

    pub fn split(self: &Arc<Self>) -> (TripleProducer<T>, TripleConsumer<T>) {
        (
            TripleProducer {
                buf: Arc::clone(self),
            },
            TripleConsumer {
                buf: Arc::clone(self),
            },
        )
    }
}

pub struct TripleProducer<T: Copy> {
    buf: Arc<TripleBuffer<T>>,
}

unsafe impl<T: Copy + Send> Send for TripleProducer<T> {}

impl<T: Copy> TripleProducer<T> {
    pub fn publish(&self, value: T) {
        let w = self.buf.write_idx.get();
        // SAFETY: Only the single producer writes to `write_idx`.
        unsafe {
            *self.buf.slots[w].get() = value;
        }
        let prev = self.buf.shared.swap(w | 0b100, Ordering::AcqRel);
        self.buf.write_idx.set(prev & 0b11);
    }
}

pub struct TripleConsumer<T: Copy> {
    buf: Arc<TripleBuffer<T>>,
}

unsafe impl<T: Copy + Send> Send for TripleConsumer<T> {}

impl<T: Copy> TripleConsumer<T> {
    pub fn read(&self) -> T {
        let s = self.buf.shared.load(Ordering::Acquire);
        if (s & 0b100) != 0 {
            let r = self.buf.read_idx.get();
            let prev = self.buf.shared.swap(r, Ordering::AcqRel);
            self.buf.read_idx.set(prev & 0b11);
        }
        let r = self.buf.read_idx.get();
        // SAFETY: Only the single consumer reads `read_idx`.
        unsafe { *self.buf.slots[r].get() }
    }
}

/// Configuration for starting the audio engine.
#[derive(Debug, Clone)]
pub struct AudioConfig {
    pub prefer_loopback: bool,
    pub fake_mode: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            prefer_loopback: true,
            fake_mode: false,
        }
    }
}

/// Handle to the running background audio thread.
pub struct AudioEngine {
    consumer: TripleConsumer<AudioState>,
    cmd_tx: Sender<AudioCommand>,
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    _stream: Option<cpal::Stream>,
    pub device_name: String,
}

impl AudioEngine {
    pub fn start(cfg: AudioConfig) -> Self {
        let tb = Arc::new(TripleBuffer::new(AudioState::default()));
        let (producer, consumer) = tb.split();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_clone = Arc::clone(&stop_flag);

        let (stream_opt, ring_opt, device_name) = if cfg.fake_mode {
            (None, None, "Fake 128 BPM Script".to_string())
        } else {
            match capture::start_capture(cfg.prefer_loopback) {
                Some((stream, ring, name)) => (Some(stream), Some(ring), name),
                None => {
                    tracing::warn!("No audio device found; falling back to fake audio mode");
                    (None, None, "Fake 128 BPM Fallback".to_string())
                }
            }
        };

        let initial_fake = cfg.fake_mode || ring_opt.is_none();

        let handle = thread::Builder::new()
            .name("aether-audio".into())
            .spawn(move || {
                run_audio_loop(
                    ring_opt,
                    initial_fake,
                    producer,
                    cmd_rx,
                    stop_clone,
                );
            })
            .expect("Failed to spawn audio thread");

        Self {
            consumer,
            cmd_tx,
            stop_flag,
            handle: Some(handle),
            _stream: stream_opt,
            device_name,
        }
    }

    pub fn latest(&self) -> AudioState {
        self.consumer.read()
    }

    pub fn send(&self, cmd: AudioCommand) {
        let _ = self.cmd_tx.send(cmd);
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run_audio_loop(
    ring: Option<Arc<capture::AudioRing>>,
    mut fake_mode: bool,
    producer: TripleProducer<AudioState>,
    cmd_rx: Receiver<AudioCommand>,
    stop_flag: Arc<AtomicBool>,
) {
    let sample_rate = ring.as_ref().map(|r| r.sample_rate as f32).unwrap_or(48_000.0);

    let mut analyzer = dsp::DspAnalyzer::new(sample_rate);
    let mut tempo = tempo::TempoTracker::new();
    let mut section_det = section::SectionDetector::new();
    let mut sample_buf = vec![0.0f32; dsp::FFT_SIZE];
    let mut fake_time = 0.0f32;
    let mut pulse_activity = 0.0f32;

    let tick = Duration::from_micros(8333); // ~120 Hz analysis rate
    let mut last = Instant::now();

    while !stop_flag.load(Ordering::Relaxed) {
        let now = Instant::now();
        let dt = (now - last).as_secs_f32().clamp(0.001, 0.05);
        last = now;

        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                AudioCommand::TapTempo => tempo.tap(),
                AudioCommand::NudgePhase(delta) => tempo.nudge(delta),
                AudioCommand::ForceSection(s) => section_det.force(s),
                AudioCommand::ToggleHoldSection => section_det.toggle_hold(),
                AudioCommand::ClearOverride => section_det.clear_override(),
                AudioCommand::SetFakeMode(f) => {
                    if ring.is_some() {
                        fake_mode = f;
                    }
                }
            }
        }

        if fake_mode || ring.is_none() {
            fake_time += dt;
            let mut st = fake::sample_at(fake_time, section_det.override_section());
            st.section_held = section_det.is_held();
            st.section_override = section_det.override_section();
            st.fake_mode = true;
            producer.publish(st);
        } else if let Some(ref r) = ring {
            r.copy_latest(&mut sample_buf);
            let dsp_out = analyzer.process(&sample_buf, dt);
            let tempo_out = tempo.update(
                dt,
                dsp_out.onset_flux,
                dsp_out.kick_hit,
                dsp_out.kick_strength,
            );
            let sec_out = section_det.update(
                dt,
                dsp_out.energy,
                dsp_out.kick_hit,
                dsp_out.snare_hit,
                dsp_out.hat_hit,
                tempo_out.bar_boundary,
                tempo_out.bar_count,
            );

            if dsp_out.has_signal {
                pulse_activity *= (-dt / 4.0).exp();
                if dsp_out.kick_hit {
                    pulse_activity += 0.22;
                }
                if dsp_out.snare_hit {
                    pulse_activity += 0.12;
                }
                pulse_activity = pulse_activity.clamp(0.0, 1.0);
            } else {
                pulse_activity *= (-dt / 1.5).exp();
            }

            let mood = classify_mood(
                sec_out.section,
                dsp_out.energy,
                dsp_out.kick_env,
                dsp_out.vocal_env,
                dsp_out.brightness,
                dsp_out.harmonicity,
                pulse_activity,
            );

            let state = AudioState {
                bands: dsp_out.bands,
                kick_env: dsp_out.kick_env,
                snare_env: dsp_out.snare_env,
                hat_env: dsp_out.hat_env,
                bass_env: dsp_out.bass_env,
                vocal_env: dsp_out.vocal_env,
                energy: dsp_out.energy,
                kick_hit: dsp_out.kick_hit,
                snare_hit: dsp_out.snare_hit,
                bpm: tempo_out.bpm,
                beat_phase: tempo_out.beat_phase,
                beat_in_bar: tempo_out.beat_in_bar,
                bar_count: tempo_out.bar_count,
                section: sec_out.section,
                mood,
                brightness: dsp_out.brightness,
                harmonicity: dsp_out.harmonicity,
                pulse_activity,
                section_weights: sec_out.weights,
                section_override: section_det.override_section(),
                section_held: section_det.is_held(),
                fake_mode: false,
                has_signal: dsp_out.has_signal,
                kick_ripples: tempo_out.ripples,
            };
            producer.publish(state);
        }

        let elapsed = now.elapsed();
        if elapsed < tick {
            thread::sleep(tick - elapsed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::{follow_envelope, DspAnalyzer, FFT_SIZE};
    use crate::section::SectionDetector;
    use crate::tempo::TempoTracker;

    #[test]
    fn silence_stays_zero() {
        let mut dsp = DspAnalyzer::new(48_000.0);
        let silence = vec![0.0f32; FFT_SIZE];
        for _ in 0..60 {
            let out = dsp.process(&silence, 1.0 / 120.0);
            assert!(!out.has_signal);
            for b in out.bands {
                assert_eq!(b, 0.0);
            }
            assert_eq!(out.kick_env, 0.0);
            assert_eq!(out.bass_env, 0.0);
            assert_eq!(out.vocal_env, 0.0);
        }
    }

    #[test]
    fn envelope_time_constants() {
        let dt = 0.01f32;
        // Attack 30ms toward 1.0: after 30ms (~3 steps), should reach ~1 - 1/e (~0.632)
        let mut env = 0.0f32;
        for _ in 0..3 {
            env = follow_envelope(env, 1.0, dt, 0.030, 0.400);
        }
        assert!(
            (env - 0.632).abs() < 0.05,
            "30ms attack expected ~0.632, got {env}"
        );

        // Release 150ms from 1.0: after 150ms (15 steps), should decay to ~1/e (~0.368)
        let mut rel = 1.0f32;
        for _ in 0..15 {
            rel = follow_envelope(rel, 0.0, dt, 0.0, 0.150);
        }
        assert!(
            (rel - 0.368).abs() < 0.05,
            "150ms release expected ~0.368, got {rel}"
        );
    }

    #[test]
    fn synthetic_128_bpm_kick_locks() {
        let mut tracker = TempoTracker::new();
        let dt = 1.0 / 120.0;
        let beat_period = 60.0 / 128.0; // 0.46875s
        let mut t = 0.0f32;
        let mut next_kick = 0.0f32;
        let mut out = tracker.update(dt, 0.0, false, 0.0);

        for _ in 0..(120 * 5) {
            let kick_hit = t >= next_kick;
            if kick_hit {
                next_kick += beat_period;
            }
            let flux = if kick_hit { 1.0 } else { 0.02 };
            out = tracker.update(dt, flux, kick_hit, if kick_hit { 0.9 } else { 0.0 });
            t += dt;
        }
        assert!(
            (out.bpm - 128.0).abs() <= 1.5,
            "Expected ~128 BPM, got {}",
            out.bpm
        );
    }

    #[test]
    fn section_transitions_and_manual_override() {
        let mut det = SectionDetector::new();
        let dt = 1.0 / 60.0;

        // Intro (4 bars, low energy, no kicks)
        let mut sec = Section::Intro;
        for _ in 0..4 {
            sec = det.update(dt, 0.15, false, false, false, true, 0).section;
        }
        assert_eq!(sec, Section::Intro);

        // Build (4 bars rising energy + hats)
        for i in 1..=5 {
            let e = 0.20 + i as f32 * 0.05;
            for _ in 0..6 {
                det.update(dt, e, false, false, true, false, 0);
            }
            sec = det.update(dt, e, false, false, true, true, 0).section;
        }
        assert_eq!(sec, Section::Build);

        // Drop interrupts Build immediately on large energy jump + kicks
        for _ in 0..4 {
            det.update(dt, 0.88, true, false, false, false, 0);
        }
        sec = det.update(dt, 0.90, true, false, false, true, 0).section;
        assert_eq!(sec, Section::Drop);

        // Break after >= 4 bars & >= 2 bars without kick & falling energy
        for _ in 0..4 {
            sec = det.update(dt, 0.90, true, false, false, true, 0).section;
        }
        for i in 1..=3 {
            let e = 0.80 - i as f32 * 0.22;
            sec = det.update(dt, e, false, false, false, true, 0).section;
        }
        assert_eq!(sec, Section::Break);

        // Manual override always wins
        det.force(Section::Drop);
        sec = det.update(dt, 0.05, false, false, false, true, 0).section;
        assert_eq!(sec, Section::Drop);
        det.clear_override();
    }

    #[test]
    fn break_with_tonal_mids_classifies_as_melancholic() {
        assert_eq!(
            classify_mood(Section::Break, 0.18, 0.0, 0.45, 0.30, 0.65, 0.05),
            Mood::Melancholic
        );
        assert_eq!(
            classify_mood(Section::Drop, 0.92, 0.90, 0.65, 0.62, 0.58, 0.90),
            Mood::Euphoric
        );
        assert_eq!(
            classify_mood(Section::Drop, 0.92, 0.95, 0.10, 0.28, 0.25, 0.90),
            Mood::Aggressive
        );
    }

    #[test]
    fn ambient_pad_without_drums_stays_ethereal_or_melancholic() {
        // High-energy beatless ambient pad swell (pulse_activity = 0.05) must never trigger Euphoric/Aggressive/Tension
        assert_eq!(
            classify_mood(Section::Drop, 0.85, 0.10, 0.60, 0.72, 0.85, 0.05),
            Mood::Melancholic
        );
        assert_eq!(
            classify_mood(Section::Drop, 0.85, 0.05, 0.10, 0.72, 0.85, 0.05),
            Mood::Ethereal
        );
    }
}
