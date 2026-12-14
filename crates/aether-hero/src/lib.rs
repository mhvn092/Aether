//! Canonical `.glb` void hero loader, mood/beat motion blender, and presets.

use std::path::Path;

use aether_bus::{AetherFrame, Section};
use bytemuck::{Pod, Zeroable};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HeroError {
    #[error("glTF load error: {0}")]
    Gltf(#[from] gltf::Error),
    #[error("no mesh primitives found in glTF asset")]
    EmptyMesh,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct HeroVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

/// Normalized 3D hero geometry (feet at `y = 0`, monumental `~5.5 m` scale).
#[derive(Debug, Clone)]
pub struct HeroMesh {
    pub vertices: Vec<HeroVertex>,
    pub indices: Vec<u32>,
}

/// Concert material presets for void heroes.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MaterialPreset {
    #[default]
    LiquidChrome = 0,
    CrackedMarbleEmissive = 1,
    ObsidianGlass = 2,
}

/// Mood-tagged skeletal/procedural motion states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionClip {
    IdleVoid,
    AwakenReach,
    BuildCoil,
    DropImpact,
}

/// Evaluated per-frame hero transform, half-time clip phase, and shader weights.
#[derive(Debug, Clone, Copy)]
pub struct HeroMotionState {
    pub clip: MotionClip,
    pub half_time_speed: f32,
    pub levitate_y: f32,
    pub dissolve: f32,
    pub emissive_gain: f32,
}

impl HeroMotionState {
    /// Computes half-time `(bpm / 120.0) * 0.5` concert motion and breakdown dissolve.
    pub fn evaluate(frame: &AetherFrame, time_s: f32) -> Self {
        let section = Section::from(frame.section);
        let clip = if frame.drop_in_bars >= 0.0 && frame.drop_in_bars <= 2.0 {
            MotionClip::BuildCoil
        } else {
            match section {
                Section::Intro | Section::Break | Section::Outro => MotionClip::IdleVoid,
                Section::Build => MotionClip::AwakenReach,
                Section::Drop => MotionClip::DropImpact,
            }
        };

        let half_time_speed = (frame.bpm.max(40.0) / 120.0) * 0.5;
        let levitate_y = (time_s * half_time_speed * 1.1).sin() * 0.14
            + match clip {
                MotionClip::DropImpact => frame.kick * 0.12,
                MotionClip::BuildCoil => 0.18,
                _ => 0.0,
            };

        // Dissolve vertices into swirling embers on quiet Breaks; snap solid on Drop Beat 1.
        let dissolve = match section {
            Section::Break => (0.45 + frame.vocal * 0.35).clamp(0.0, 0.85),
            Section::Drop => 0.0,
            _ => 0.04 * (1.0 - frame.kick).max(0.0),
        };
        let emissive_gain = 0.35 + frame.vocal.max(frame.stem_vocals) * 2.2 + frame.kick * 0.7;

        Self {
            clip,
            half_time_speed,
            levitate_y,
            dissolve,
            emissive_gain,
        }
    }
}

impl HeroMesh {
    /// Loads a canonical `.glb` / `.gltf` mesh and normalizes it to `5.5 m` height at `(0,0,0)`.
    pub fn load_glb(path: &Path) -> Result<Self, HeroError> {
        let (doc, buffers, _) = gltf::import(path)?;
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        for mesh in doc.meshes() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| Some(&buffers[b.index()]));
                let Some(positions) = reader.read_positions() else {
                    continue;
                };
                let normals: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|n| n.collect())
                    .unwrap_or_default();
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|t| t.into_f32().collect())
                    .unwrap_or_default();

                let base = vertices.len() as u32;
                for (i, pos) in positions.enumerate() {
                    let normal = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    vertices.push(HeroVertex { pos, normal, uv });
                }

                if let Some(idx_reader) = reader.read_indices() {
                    indices.extend(idx_reader.into_u32().map(|v| base + v));
                } else {
                    let count = (vertices.len() as u32) - base;
                    indices.extend(base..base + count);
                }
            }
        }

        if vertices.is_empty() {
            return Err(HeroError::EmptyMesh);
        }

        let mut mesh = Self { vertices, indices };
        mesh.normalize_to_stage();
        Ok(mesh)
    }

    /// Generates a sculpted faceted cybernetic monolith-sentinel for immediate void rendering.
    pub fn procedural_sentinel() -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();

        // Torso + monolith spire (lathe profile with 24 radial segments).
        let rings = [
            (0.00f32, 0.72f32),
            (1.10, 0.56),
            (2.40, 0.44),
            (3.45, 0.88), // broad brutalist shoulders
            (4.10, 0.34), // neck
            (4.55, 0.42), // head/visor
            (5.30, 0.26),
            (5.50, 0.01),
        ];
        let segs = 24u32;
        for r_idx in 0..rings.len() - 1 {
            let (y0, rad0) = rings[r_idx];
            let (y1, rad1) = rings[r_idx + 1];
            for s in 0..segs {
                let a0 = (s as f32 / segs as f32) * std::f32::consts::TAU;
                let a1 = ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                let p00 = [a0.cos() * rad0, y0, a0.sin() * rad0];
                let p10 = [a1.cos() * rad0, y0, a1.sin() * rad0];
                let p11 = [a1.cos() * rad1, y1, a1.sin() * rad1];
                let p01 = [a0.cos() * rad1, y1, a0.sin() * rad1];
                push_quad(&mut vertices, &mut indices, p00, p10, p11, p01);
            }
        }
        Self { vertices, indices }
    }

    fn normalize_to_stage(&mut self) {
        let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &self.vertices {
            for k in 0..3 {
                min[k] = min[k].min(v.pos[k]);
                max[k] = max[k].max(v.pos[k]);
            }
        }
        let h = (max[1] - min[1]).max(1e-4);
        let scale = 5.5 / h;
        let cx = (min[0] + max[0]) * 0.5;
        let cz = (min[2] + max[2]) * 0.5;
        for v in &mut self.vertices {
            v.pos[0] = (v.pos[0] - cx) * scale;
            v.pos[1] = (v.pos[1] - min[1]) * scale;
            v.pos[2] = (v.pos[2] - cz) * scale;
        }
    }
}

fn push_quad(
    verts: &mut Vec<HeroVertex>,
    idx: &mut Vec<u32>,
    p0: [f32; 3],
    p1: [f32; 3],
    p2: [f32; 3],
    p3: [f32; 3],
) {
    let u = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let v = [p3[0] - p0[0], p3[1] - p0[1], p3[2] - p0[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-5);
    let normal = [n[0] / len, n[1] / len, n[2] / len];

    let base = verts.len() as u32;
    verts.push(HeroVertex { pos: p0, normal, uv: [0.0, 0.0] });
    verts.push(HeroVertex { pos: p1, normal, uv: [1.0, 0.0] });
    verts.push(HeroVertex { pos: p2, normal, uv: [1.0, 1.0] });
    verts.push(HeroVertex { pos: p3, normal, uv: [0.0, 1.0] });
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn procedural_sentinel_has_valid_bounds() {
        let mesh = HeroMesh::procedural_sentinel();
        assert!(!mesh.vertices.is_empty());
        assert!(!mesh.indices.is_empty());
        let max_y = mesh.vertices.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max);
        assert!((max_y - 5.5).abs() < 0.05);
    }

    #[test]
    fn hero_motion_half_time_and_drop_snap() {
        let mut frame = AetherFrame::default();
        frame.bpm = 128.0;
        frame.section = Section::Break as u8;
        frame.vocal = 0.8;
        let brk = HeroMotionState::evaluate(&frame, 10.0);
        assert_eq!(brk.clip, MotionClip::IdleVoid);
        assert!(brk.dissolve > 0.4);
        assert!((brk.half_time_speed - (128.0 / 120.0) * 0.5).abs() < 1e-4);

        frame.section = Section::Drop as u8;
        let drp = HeroMotionState::evaluate(&frame, 10.0);
        assert_eq!(drp.clip, MotionClip::DropImpact);
        assert_eq!(drp.dissolve, 0.0);
    }
}
