//! GPU uniform block synchronized every frame from `AetherFrame`.

use aether_bus::AetherFrame;
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct StageUniforms {
    pub resolution: [f32; 2],
    pub time: f32,
    pub dt: f32,
    pub bpm: f32,
    pub beat_phase: f32,
    pub drop_in_bars: f32,
    pub section: u32,
    pub kick: f32,
    pub snare: f32,
    pub hat: f32,
    pub vocal: f32,
    pub bass: f32,
    pub loudness: f32,
    pub master_dimmer: f32,
    pub blackout: f32,
    pub strobe: f32,
    pub particle_count: u32,
    pub cam_drift_speed: f32,
    pub _pad0: f32,
    pub primary_rgb: [f32; 4],
    pub secondary_rgb: [f32; 4],
    pub accent_rgb: [f32; 4],
}

impl StageUniforms {
    pub fn from_bus(
        frame: &AetherFrame,
        width: u32,
        height: u32,
        time: f32,
        dt: f32,
        particle_count: u32,
    ) -> Self {
        let p = frame.palette_rgb;
        Self {
            resolution: [width.max(1) as f32, height.max(1) as f32],
            time,
            dt: dt.clamp(0.0005, 0.05),
            bpm: frame.bpm.max(40.0),
            beat_phase: frame.beat_phase,
            drop_in_bars: frame.drop_in_bars,
            section: frame.section as u32,
            kick: frame.kick.max(frame.stem_drums),
            snare: frame.snare,
            hat: frame.hat,
            vocal: frame.vocal.max(frame.stem_vocals),
            bass: frame.bass.max(frame.stem_bass),
            loudness: frame.loudness,
            master_dimmer: frame.master_dimmer,
            blackout: f32::from(frame.blackout),
            strobe: if frame.strobe_armed != 0 { 1.0 } else { 0.0 },
            particle_count,
            cam_drift_speed: frame.cam_drift_speed,
            _pad0: 0.0,
            primary_rgb: [p[1][0], p[1][1], p[1][2], 1.0],
            secondary_rgb: [p[2][0], p[2][1], p[2][2], 1.0],
            accent_rgb: [frame.accent_rgb[0], frame.accent_rgb[1], frame.accent_rgb[2], 1.0],
        }
    }
}
