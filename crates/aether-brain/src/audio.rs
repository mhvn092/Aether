//! Zero-CGO `cpal` audio capture (WASAPI loopback / input) into a fixed ring buffer.

use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::dsp::FFT_SIZE;

/// Thread-safe mono sample ring buffer feeding the 120 Hz FFT thread.
pub struct AudioRing {
    samples: Mutex<Vec<f32>>,
    pub sample_rate: u32,
}

impl AudioRing {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            samples: Mutex::new(vec![0.0; FFT_SIZE * 2]),
            sample_rate,
        }
    }

    pub fn push_interleaved(&self, data: &[f32], channels: usize) {
        if channels == 0 || data.is_empty() {
            return;
        }
        let Ok(mut buf) = self.samples.lock() else {
            return;
        };
        let frames = data.len() / channels;
        let cap = buf.len();
        if frames >= cap {
            for (i, dst) in buf.iter_mut().enumerate() {
                let src_idx = (frames - cap + i) * channels;
                *dst = sum_mono(&data[src_idx..src_idx + channels]);
            }
            return;
        }
        buf.rotate_left(frames);
        let start = cap - frames;
        for i in 0..frames {
            let src_idx = i * channels;
            buf[start + i] = sum_mono(&data[src_idx..src_idx + channels]);
        }
    }

    pub fn copy_latest(&self, out: &mut [f32]) {
        if let Ok(buf) = self.samples.lock() {
            let n = out.len().min(buf.len());
            let start = buf.len() - n;
            out[..n].copy_from_slice(&buf[start..]);
        }
    }
}

#[inline]
fn sum_mono(frame: &[f32]) -> f32 {
    let sum: f32 = frame.iter().copied().sum();
    sum / frame.len() as f32
}

/// Starts a `cpal` loopback (default output) or input stream, returning `(stream, ring)`.
/// Returns `None` cleanly if no audio device is present (e.g., headless CI).
pub fn start_capture(prefer_loopback: bool) -> Option<(cpal::Stream, Arc<AudioRing>)> {
    let host = cpal::default_host();
    let device = if prefer_loopback {
        host.default_output_device()
            .or_else(|| host.default_input_device())?
    } else {
        host.default_input_device()
            .or_else(|| host.default_output_device())?
    };

    let config = if prefer_loopback {
        device
            .default_output_config()
            .or_else(|_| device.default_input_config())
            .ok()?
    } else {
        device
            .default_input_config()
            .or_else(|_| device.default_output_config())
            .ok()?
    };

    let channels = config.channels() as usize;
    let sample_rate = config.sample_rate().0;
    let ring = Arc::new(AudioRing::new(sample_rate));
    let ring_cb = Arc::clone(&ring);

    let err_fn = |err| tracing::warn!("cpal audio stream error: {err}");
    let stream = device
        .build_input_stream(
            &config.into(),
            move |data: &[f32], _| ring_cb.push_interleaved(data, channels),
            err_fn,
            None,
        )
        .ok()?;

    if stream.play().is_err() {
        return None;
    }
    tracing::info!(
        device = device.name().unwrap_or_else(|_| "unknown".into()),
        sample_rate,
        channels,
        "Started cpal audio capture"
    );
    Some((stream, ring))
}
