//! Canonical `.glb` void hero loader with glTF skeletal skinning & mood motion.

use std::collections::HashMap;
use std::path::Path;

use aether_bus::{AetherFrame, Section};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use thiserror::Error;

pub const MAX_BONES: usize = 64;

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
    pub joints: [u32; 4],
    pub weights: [f32; 4],
}

#[derive(Debug, Clone)]
pub enum ChannelProperty {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}

#[derive(Debug, Clone)]
pub struct AnimChannel {
    pub node_idx: usize,
    pub times: Vec<f32>,
    pub property: ChannelProperty,
}

#[derive(Debug, Clone)]
pub struct HeroAnimation {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<AnimChannel>,
}

/// Complete glTF node hierarchy + skinning data for real-time GPU vertex skinning.
#[derive(Debug, Clone)]
pub struct HeroSkeleton {
    pub node_count: usize,
    pub parents: Vec<Option<usize>>,
    pub rest_local: Vec<Mat4>,
    pub rest_trs: Vec<(Vec3, Quat, Vec3)>,
    pub joint_nodes: Vec<usize>,
    pub inverse_binds: Vec<Mat4>,
    pub animations: Vec<HeroAnimation>,
    pub stage_root: Mat4,
}

impl Default for HeroSkeleton {
    fn default() -> Self {
        Self {
            node_count: 1,
            parents: vec![None],
            rest_local: vec![Mat4::IDENTITY],
            rest_trs: vec![(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)],
            joint_nodes: vec![0],
            inverse_binds: vec![Mat4::IDENTITY],
            animations: Vec::new(),
            stage_root: Mat4::IDENTITY,
        }
    }
}

impl HeroSkeleton {
    /// Evaluates skinning matrices (`[Mat4; MAX_BONES]`) at `time_s` for `anim_idx`.
    pub fn sample_bones(&self, anim_idx: usize, time_s: f32) -> [[f32; 16]; MAX_BONES] {
        let mut out = [Mat4::IDENTITY.to_cols_array(); MAX_BONES];
        let mut trs = self.rest_trs.clone();

        if let Some(anim) = self.animations.get(anim_idx) {
            let t = if anim.duration > 1e-4 {
                time_s.rem_euclid(anim.duration)
            } else {
                0.0
            };
            for ch in &anim.channels {
                if ch.node_idx >= trs.len() || ch.times.is_empty() {
                    continue;
                }
                let (i0, i1, alpha) = find_keyframes(&ch.times, t);
                match &ch.property {
                    ChannelProperty::Translation(vals) => {
                        trs[ch.node_idx].0 = vals[i0].lerp(vals[i1], alpha);
                    }
                    ChannelProperty::Rotation(vals) => {
                        trs[ch.node_idx].1 = vals[i0].slerp(vals[i1], alpha).normalize();
                    }
                    ChannelProperty::Scale(vals) => {
                        trs[ch.node_idx].2 = vals[i0].lerp(vals[i1], alpha);
                    }
                }
            }
        }

        let mut world = vec![Mat4::IDENTITY; self.node_count];
        for i in 0..self.node_count {
            let (t, r, s) = trs[i];
            let local = Mat4::from_scale_rotation_translation(s, r, t);
            world[i] = match self.parents[i] {
                Some(p) if p < i => world[p] * local,
                _ => local,
            };
        }

        for (b, &node_idx) in self.joint_nodes.iter().take(MAX_BONES).enumerate() {
            let ibm = self.inverse_binds.get(b).copied().unwrap_or(Mat4::IDENTITY);
            let skin = self.stage_root * world.get(node_idx).copied().unwrap_or(Mat4::IDENTITY) * ibm;
            out[b] = skin.to_cols_array();
        }
        out
    }
}

fn find_keyframes(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let idx = times.partition_point(|&x| x <= t).saturating_sub(1);
    let next = (idx + 1).min(last);
    let span = (times[next] - times[idx]).max(1e-6);
    (idx, next, ((t - times[idx]) / span).clamp(0.0, 1.0))
}

/// Normalized 3D hero geometry + optional glTF skeletal rig.
#[derive(Debug, Clone)]
pub struct HeroMesh {
    pub vertices: Vec<HeroVertex>,
    pub indices: Vec<u32>,
    pub skeleton: HeroSkeleton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionClip {
    IdleVoid,
    AwakenReach,
    BuildCoil,
    DropImpact,
}

#[derive(Debug, Clone, Copy)]
pub struct HeroMotionState {
    pub clip: MotionClip,
    pub half_time_speed: f32,
    pub levitate_y: f32,
    pub dissolve: f32,
    pub emissive_gain: f32,
}

impl HeroMotionState {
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
    /// Loads a `.glb` / `.gltf` mesh, skinning weights, bone hierarchy, and animations.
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
                let normals: Vec<[f32; 3]> =
                    reader.read_normals().map(|n| n.collect()).unwrap_or_default();
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|t| t.into_f32().collect())
                    .unwrap_or_default();
                let joints: Vec<[u16; 4]> = reader
                    .read_joints(0)
                    .map(|j| j.into_u16().collect())
                    .unwrap_or_default();
                let weights: Vec<[f32; 4]> = reader
                    .read_weights(0)
                    .map(|w| w.into_f32().collect())
                    .unwrap_or_default();

                let base = vertices.len() as u32;
                for (i, pos) in positions.enumerate() {
                    let normal = normals.get(i).copied().unwrap_or([0.0, 1.0, 0.0]);
                    let uv = uvs.get(i).copied().unwrap_or([0.0, 0.0]);
                    let j16 = joints.get(i).copied().unwrap_or([0, 0, 0, 0]);
                    let w = weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                    vertices.push(HeroVertex {
                        pos,
                        normal,
                        uv,
                        joints: [j16[0] as u32, j16[1] as u32, j16[2] as u32, j16[3] as u32],
                        weights: w,
                    });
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

        let mut skeleton = parse_skeleton(&doc, &buffers);
        let mut mesh = Self {
            vertices,
            indices,
            skeleton: skeleton.clone(),
        };
        if mesh.skeleton.animations.is_empty() {
            mesh.normalize_to_stage();
        } else {
            // Compute rest-pose 3D bounding box so any orientation/aspect fits cleanly inside the 5.0m stage.
            let bones = skeleton.sample_bones(0, 0.0);
            let (mut min_v, mut max_v) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            for v in &mesh.vertices {
                let j = v.joints[0].min((MAX_BONES - 1) as u32) as usize;
                let m = Mat4::from_cols_array(&bones[j]);
                let p = m.transform_point3(Vec3::from_array(v.pos));
                min_v = min_v.min(p);
                max_v = max_v.max(p);
            }
            let extent = (max_v - min_v).max_element().max(1e-4);
            let s = 4.6 / extent;
            let center = (min_v + max_v) * 0.5;
            skeleton.stage_root =
                Mat4::from_scale(Vec3::splat(s)) * Mat4::from_translation(Vec3::new(-center.x, -min_v.y, -center.z));
            mesh.skeleton = skeleton;
        }
        Ok(mesh)
    }

    /// Fallback smooth organic-chrome sculpture when no `.glb` is supplied yet.
    pub fn procedural_sentinel() -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let rings = [
            (0.00f32, 0.55f32),
            (0.90, 0.38),
            (2.20, 0.34),
            (3.40, 0.72),
            (4.05, 0.28),
            (4.55, 0.38),
            (5.25, 0.22),
            (5.50, 0.01),
        ];
        let segs = 48u32;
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
        Self {
            vertices,
            indices,
            skeleton: HeroSkeleton::default(),
        }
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

fn parse_skeleton(doc: &gltf::Document, buffers: &[gltf::buffer::Data]) -> HeroSkeleton {
    let nodes: Vec<_> = doc.nodes().collect();
    if nodes.is_empty() {
        return HeroSkeleton::default();
    }
    let node_count = nodes.len();
    let mut parents = vec![None; node_count];
    let mut rest_local = Vec::with_capacity(node_count);
    let mut rest_trs = Vec::with_capacity(node_count);

    for (idx, n) in nodes.iter().enumerate() {
        let (t, r, s) = n.transform().decomposed();
        let trs = (Vec3::from_array(t), Quat::from_array(r), Vec3::from_array(s));
        rest_local.push(Mat4::from_scale_rotation_translation(trs.2, trs.1, trs.0));
        rest_trs.push(trs);
        for child in n.children() {
            if child.index() < node_count {
                parents[child.index()] = Some(idx);
            }
        }
    }

    let mut joint_nodes = vec![0];
    let mut inverse_binds = vec![Mat4::IDENTITY];
    if let Some(skin) = doc.skins().next() {
        joint_nodes = skin.joints().map(|j| j.index()).collect();
        let reader = skin.reader(|b| Some(&buffers[b.index()]));
        if let Some(ibms) = reader.read_inverse_bind_matrices() {
            inverse_binds = ibms.map(|m| Mat4::from_cols_array_2d(&m)).collect();
        } else {
            inverse_binds = vec![Mat4::IDENTITY; joint_nodes.len()];
        }
    }

    let mut animations = Vec::new();
    for anim in doc.animations() {
        let mut channels = Vec::new();
        let mut max_t = 0.0f32;
        for ch in anim.channels() {
            let reader = ch.reader(|b| Some(&buffers[b.index()]));
            let Some(inputs) = reader.read_inputs() else {
                continue;
            };
            let times: Vec<f32> = inputs.collect();
            if let Some(&last) = times.last() {
                max_t = max_t.max(last);
            }
            let Some(outputs) = reader.read_outputs() else {
                continue;
            };
            let prop = match outputs {
                gltf::animation::util::ReadOutputs::Translations(v) => {
                    ChannelProperty::Translation(v.map(Vec3::from_array).collect())
                }
                gltf::animation::util::ReadOutputs::Rotations(v) => {
                    ChannelProperty::Rotation(v.into_f32().map(Quat::from_array).collect())
                }
                gltf::animation::util::ReadOutputs::Scales(v) => {
                    ChannelProperty::Scale(v.map(Vec3::from_array).collect())
                }
                _ => continue,
            };
            channels.push(AnimChannel {
                node_idx: ch.target().node().index(),
                times,
                property: prop,
            });
        }
        animations.push(HeroAnimation {
            name: anim.name().unwrap_or("clip").to_string(),
            duration: max_t,
            channels,
        });
    }

    let _ = HashMap::<usize, usize>::new();
    HeroSkeleton {
        node_count,
        parents,
        rest_local,
        rest_trs,
        joint_nodes,
        inverse_binds,
        animations,
        stage_root: Mat4::IDENTITY,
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
    let j = [0, 0, 0, 0];
    let w = [1.0, 0.0, 0.0, 0.0];
    verts.push(HeroVertex { pos: p0, normal, uv: [0.0, 0.0], joints: j, weights: w });
    verts.push(HeroVertex { pos: p1, normal, uv: [1.0, 0.0], joints: j, weights: w });
    verts.push(HeroVertex { pos: p2, normal, uv: [1.0, 1.0], joints: j, weights: w });
    verts.push(HeroVertex { pos: p3, normal, uv: [0.0, 1.0], joints: j, weights: w });
    idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skeleton_sampling_rotates_joint() {
        let skel = HeroSkeleton {
            node_count: 1,
            parents: vec![None],
            rest_local: vec![Mat4::IDENTITY],
            rest_trs: vec![(Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)],
            joint_nodes: vec![0],
            inverse_binds: vec![Mat4::IDENTITY],
            animations: vec![HeroAnimation {
                name: "reach".into(),
                duration: 2.0,
                channels: vec![AnimChannel {
                    node_idx: 0,
                    times: vec![0.0, 2.0],
                    property: ChannelProperty::Rotation(vec![
                        Quat::IDENTITY,
                        Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                    ]),
                }],
            }],
            stage_root: Mat4::IDENTITY,
        };
        let bones = skel.sample_bones(0, 1.0);
        let m = Mat4::from_cols_array(&bones[0]);
        let rotated = m.transform_point3(Vec3::X);
        assert!(rotated.z.abs() > 0.5);
    }

    #[test]
    fn procedural_sentinel_has_valid_bounds() {
        let mesh = HeroMesh::procedural_sentinel();
        assert!(!mesh.vertices.is_empty());
        let max_y = mesh.vertices.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max);
        assert!((max_y - 5.5).abs() < 0.05);
    }
}
