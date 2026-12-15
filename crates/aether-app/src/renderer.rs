//! Multi-pass wgpu renderer: raymarch -> temporal -> particles -> 5-level bloom -> AgX composite -> HUD.

use std::collections::HashMap;
use std::path::Path;

use aether_audio::AudioState;
use wgpu::util::DeviceExt;

use crate::hud::{HudBuilder, HudGlobals, HudQuad};
use crate::params::{FrameUniforms, SceneId, SceneParams};
use crate::shader_loader::{compile_wgsl_safe, ShaderLoader};
use crate::show::ShowController;
use crate::targets::{BloomParamsUniform, RenderTargets, BLOOM_LEVELS};

pub const PARTICLE_COUNT: u32 = 32_768;
const MAX_HUD_QUADS: usize = 2048;

pub struct Renderer {
    pub targets: RenderTargets,
    pub surface_format: wgpu::TextureFormat,
    pub render_scale: f32,
    pub shader_loader: ShaderLoader,
    pub last_shader_error: Option<String>,
    pub frame_idx: u64,
    pub ref_active: bool,

    uniform_buf: wgpu::Buffer,
    particle_buf: wgpu::Buffer,
    sampler: wgpu::Sampler,

    scene_bgl: wgpu::BindGroupLayout,
    scene_bg: wgpu::BindGroup,
    scene_pipelines: HashMap<SceneId, wgpu::RenderPipeline>,

    part_compute_bgl: wgpu::BindGroupLayout,
    part_compute_bg: wgpu::BindGroup,
    part_compute_pipe: wgpu::ComputePipeline,

    part_render_bgl: wgpu::BindGroupLayout,
    part_render_bg: wgpu::BindGroup,
    part_render_pipe: wgpu::RenderPipeline,

    temporal_bgl: wgpu::BindGroupLayout,
    temporal_bgs: [wgpu::BindGroup; 2],
    temporal_pipe: wgpu::RenderPipeline,

    bloom_bgl: wgpu::BindGroupLayout,
    bloom_down_pipe: wgpu::RenderPipeline,
    bloom_up_pipe: wgpu::RenderPipeline,
    bloom_down_bufs: Vec<wgpu::Buffer>,
    bloom_up_bufs: Vec<wgpu::Buffer>,
    bloom_down_bg0: [wgpu::BindGroup; 2],
    bloom_down_bgs: Vec<wgpu::BindGroup>,
    bloom_up_bgs: Vec<wgpu::BindGroup>,

    comp_bgl: wgpu::BindGroupLayout,
    comp_bgs: [wgpu::BindGroup; 2],
    comp_surface_pipe: wgpu::RenderPipeline,
    comp_capture_pipe: wgpu::RenderPipeline,

    hud_globals_buf: wgpu::Buffer,
    hud_quads_buf: wgpu::Buffer,
    _hud_bgl: wgpu::BindGroupLayout,
    hud_bg: wgpu::BindGroup,
    hud_pipe: wgpu::RenderPipeline,
    hud_builder: HudBuilder,
}

impl Renderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
        render_scale: f32,
        surface_format: wgpu::TextureFormat,
        shader_root: &Path,
    ) -> Result<Self, String> {
        let targets = RenderTargets::new(device, queue, width, height, render_scale);
        let mut shader_loader = ShaderLoader::new(shader_root);

        let zero_uniforms = FrameUniforms {
            time_res: [0.0; 4],
            ray_res: [0.0; 4],
            audio_a: [0.0; 4],
            audio_b: [0.0; 4],
            bands_0: [0.0; 4],
            bands_1: [0.0; 4],
            section_weights: [1.0, 0.0, 0.0, 0.0],
            show_ctrl: [1.0, 0.0, 0.0, 0.0],
            cam_pos: [0.0, 1.8, 20.0, 0.5],
            cam_fwd: [0.0, 0.0, -1.0, 0.0],
            cam_right: [1.0, 0.0, 0.0, 1.0],
            cam_up: [0.0, 1.0, 0.0, 0.2],
            color_neutral: [1.0; 4],
            color_accent: [1.0, 0.4, 0.1, 0.8],
            fog_params: [0.14, 0.14, 2.0, 0.02],
            scene_params: [1.0, 0.0, 0.0, 0.0],
            ripples: [[100.0, 0.0, 0.0, 0.0]; 6],
        };
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("frame_uniforms"),
            contents: bytemuck::bytes_of(&zero_uniforms),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let init_particles = vec![[0.0f32; 8]; PARTICLE_COUNT as usize];
        let particle_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particles"),
            contents: bytemuck::cast_slice(&init_particles),
            usage: wgpu::BufferUsages::STORAGE,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear_clamp"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });

        let scene_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scene_bgl"),
            entries: &[ub_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let scene_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene_bg"),
            layout: &scene_bgl,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            }],
        });

        let part_compute_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("part_compute_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::COMPUTE),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let part_compute_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("part_compute_bg"),
            layout: &part_compute_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: particle_buf.as_entire_binding() },
            ],
        });

        let part_render_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("part_render_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                tex_entry(2, wgpu::ShaderStages::FRAGMENT, false),
            ],
        });

        let temporal_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("temporal_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex_entry(1, wgpu::ShaderStages::FRAGMENT, true),
                tex_entry(2, wgpu::ShaderStages::FRAGMENT, true),
                samp_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        let bloom_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex_entry(1, wgpu::ShaderStages::FRAGMENT, true),
                samp_entry(2, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        let comp_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("comp_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex_entry(1, wgpu::ShaderStages::FRAGMENT, true),
                tex_entry(2, wgpu::ShaderStages::FRAGMENT, true),
                tex_entry(3, wgpu::ShaderStages::FRAGMENT, true),
                tex_entry(4, wgpu::ShaderStages::FRAGMENT, true),
                samp_entry(5, wgpu::ShaderStages::FRAGMENT),
            ],
        });

        let hud_globals_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hud_globals"),
            contents: bytemuck::bytes_of(&HudGlobals { screen_size: [width as f32, height as f32, 0.0, 0.0] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let empty_quads = vec![HudQuad { rect: [0.0; 4], color: [0.0; 4], glyph_data: [0; 4] }; MAX_HUD_QUADS];
        let hud_quads_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hud_quads"),
            contents: bytemuck::cast_slice(&empty_quads),
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        });
        let hud_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hud_bgl"),
            entries: &[
                ub_entry(0, wgpu::ShaderStages::VERTEX),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let hud_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hud_bg"),
            layout: &hud_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: hud_globals_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: hud_quads_buf.as_entire_binding() },
            ],
        });

        let mut scene_pipelines = HashMap::new();
        for &scene in &SceneId::ALL {
            let rel = scene.shader_rel_path();
            if shader_root.join(rel).exists() {
                let src = shader_loader.load_preprocessed(rel)?;
                let pipe = build_scene_pipeline(device, &scene_bgl, scene.name(), &src)?;
                scene_pipelines.insert(scene, pipe);
            }
        }

        let part_upd_src = shader_loader.load_preprocessed("post/particles_update.wgsl")?;
        let part_rnd_src = shader_loader.load_preprocessed("post/particles_render.wgsl")?;
        let (part_compute_pipe, part_render_pipe) =
            build_particle_pipelines(device, &part_compute_bgl, &part_render_bgl, &part_upd_src, &part_rnd_src)?;

        let temp_src = shader_loader.load_preprocessed("post/temporal.wgsl")?;
        let temporal_pipe = build_quad_pipeline(device, &temporal_bgl, "temporal", &temp_src, wgpu::TextureFormat::Rgba16Float, false)?;

        let bdown_src = shader_loader.load_preprocessed("post/bloom_down.wgsl")?;
        let bloom_down_pipe = build_quad_pipeline(device, &bloom_bgl, "bloom_down", &bdown_src, wgpu::TextureFormat::Rgba16Float, false)?;

        let bup_src = shader_loader.load_preprocessed("post/bloom_up.wgsl")?;
        let bloom_up_pipe = build_quad_pipeline(device, &bloom_bgl, "bloom_up", &bup_src, wgpu::TextureFormat::Rgba16Float, true)?;

        let comp_src = shader_loader.load_preprocessed("post/composite.wgsl")?;
        let comp_surface_pipe = build_quad_pipeline(device, &comp_bgl, "comp_surface", &comp_src, surface_format, false)?;
        let comp_capture_pipe = build_quad_pipeline(device, &comp_bgl, "comp_capture", &comp_src, wgpu::TextureFormat::Rgba8UnormSrgb, false)?;

        let hud_src = shader_loader.load_preprocessed("post/hud.wgsl")?;
        let hud_pipe = build_hud_pipeline(device, &hud_bgl, &hud_src, surface_format)?;

        let (bloom_down_bufs, bloom_up_bufs) = create_bloom_bufs(device);

        let part_render_bg = make_part_render_bg(device, &part_render_bgl, &uniform_buf, &particle_buf, &targets);
        let temporal_bgs = make_temporal_bgs(device, &temporal_bgl, &uniform_buf, &targets, &sampler);
        let (bloom_down_bg0, bloom_down_bgs, bloom_up_bgs) = make_bloom_bgs(
            device, queue, &bloom_bgl, &bloom_down_bufs, &bloom_up_bufs, &targets, &sampler,
        );
        let comp_bgs = make_comp_bgs(device, &comp_bgl, &uniform_buf, &targets, &sampler);

        Ok(Self {
            targets,
            surface_format,
            render_scale,
            shader_loader,
            last_shader_error: None,
            frame_idx: 0,
            ref_active: false,
            uniform_buf,
            particle_buf,
            sampler,
            scene_bgl,
            scene_bg,
            scene_pipelines,
            part_compute_bgl,
            part_compute_bg,
            part_compute_pipe,
            part_render_bgl,
            part_render_bg,
            part_render_pipe,
            temporal_bgl,
            temporal_bgs,
            temporal_pipe,
            bloom_bgl,
            bloom_down_pipe,
            bloom_up_pipe,
            bloom_down_bufs,
            bloom_up_bufs,
            bloom_down_bg0,
            bloom_down_bgs,
            bloom_up_bgs,
            comp_bgl,
            comp_bgs,
            comp_surface_pipe,
            comp_capture_pipe,
            hud_globals_buf,
            hud_quads_buf,
            _hud_bgl: hud_bgl,
            hud_bg,
            hud_pipe,
            hud_builder: HudBuilder::new(),
        })
    }
}

impl Renderer {
    pub fn resize(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.targets = RenderTargets::new(device, queue, width, height, self.render_scale);
        self.frame_idx = 0;
        self.ref_active = false;
        self.rebuild_target_bind_groups(device, queue);
    }

    pub fn load_ref_png(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, path: &Path) -> Result<(), String> {
        self.targets.load_ref_png(device, queue, path)?;
        self.ref_active = true;
        self.rebuild_target_bind_groups(device, queue);
        Ok(())
    }

    pub fn clear_ref_png(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.targets.ref_tex = RenderTargets::create_dummy_ref(device, queue);
        self.ref_active = false;
        self.rebuild_target_bind_groups(device, queue);
    }

    pub fn rebuild_target_bind_groups(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.part_render_bg = make_part_render_bg(device, &self.part_render_bgl, &self.uniform_buf, &self.particle_buf, &self.targets);
        self.temporal_bgs = make_temporal_bgs(device, &self.temporal_bgl, &self.uniform_buf, &self.targets, &self.sampler);
        let (bg0, down_bgs, up_bgs) = make_bloom_bgs(
            device, queue, &self.bloom_bgl, &self.bloom_down_bufs, &self.bloom_up_bufs, &self.targets, &self.sampler,
        );
        self.bloom_down_bg0 = bg0;
        self.bloom_down_bgs = down_bgs;
        self.bloom_up_bgs = up_bgs;
        self.comp_bgs = make_comp_bgs(device, &self.comp_bgl, &self.uniform_buf, &self.targets, &self.sampler);
    }

    pub fn poll_hot_reload(&mut self, device: &wgpu::Device) {
        if !self.shader_loader.poll_changed() {
            return;
        }
        let mut errs = Vec::new();
        for &scene in &SceneId::ALL {
            let rel = scene.shader_rel_path();
            if Path::new("shaders").join(rel).exists() {
                match self.shader_loader.load_preprocessed(rel)
                    .and_then(|s| build_scene_pipeline(device, &self.scene_bgl, scene.name(), &s))
                {
                    Ok(pipe) => { self.scene_pipelines.insert(scene, pipe); }
                    Err(e) => errs.push(e),
                }
            }
        }
        if let Ok(s) = self.shader_loader.load_preprocessed("post/composite.wgsl") {
            match build_quad_pipeline(device, &self.comp_bgl, "comp_surface", &s, self.surface_format, false)
                .and_then(|p1| {
                    build_quad_pipeline(device, &self.comp_bgl, "comp_capture", &s, wgpu::TextureFormat::Rgba8UnormSrgb, false)
                        .map(|p2| (p1, p2))
                })
            {
                Ok((p1, p2)) => {
                    self.comp_surface_pipe = p1;
                    self.comp_capture_pipe = p2;
                }
                Err(e) => errs.push(e),
            }
        }
        if let (Ok(u_src), Ok(r_src)) = (
            self.shader_loader.load_preprocessed("post/particles_update.wgsl"),
            self.shader_loader.load_preprocessed("post/particles_render.wgsl"),
        ) {
            match build_particle_pipelines(device, &self.part_compute_bgl, &self.part_render_bgl, &u_src, &r_src) {
                Ok((c, r)) => {
                    self.part_compute_pipe = c;
                    self.part_render_pipe = r;
                }
                Err(e) => errs.push(e),
            }
        }
        self.last_shader_error = errs.into_iter().next();
        if let Some(ref e) = self.last_shader_error {
            tracing::warn!("Shader hot-reload error: {e}");
        } else {
            tracing::info!("Hot-reloaded WGSL shaders cleanly");
        }
    }
}

impl Renderer {
    pub fn render_to_view(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target_view: &wgpu::TextureView,
        is_capture: bool,
        scene: SceneId,
        params: &SceneParams,
        audio: &AudioState,
        show: &ShowController,
        time_sec: f32,
        dt: f32,
        master_dimmer: f32,
        fade_black: f32,
        strobe_flash: f32,
        show_hud: bool,
        fps: f32,
        frame_ms: f32,
        selected_param: usize,
        status_msg: Option<&str>,
    ) {
        let write_idx = (self.frame_idx % 2) as usize;
        let u = FrameUniforms::build(
            scene,
            params,
            audio,
            time_sec,
            dt,
            self.targets.width,
            self.targets.height,
            self.targets.ray_w,
            self.targets.ray_h,
            self.frame_idx,
            master_dimmer,
            fade_black,
            strobe_flash,
        );
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(&u));

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("aether_frame"),
        });

        // 1. Raymarch scene -> ray_hdr + ray_depth
        if let Some(scene_pipe) = self.scene_pipelines.get(&scene) {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("raymarch"),
                color_attachments: &[
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.ray_hdr.view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                    }),
                    Some(wgpu::RenderPassColorAttachment {
                        view: &self.targets.ray_depth.view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::WHITE), store: wgpu::StoreOp::Store },
                    }),
                ],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(scene_pipe);
            pass.set_bind_group(0, &self.scene_bg, &[]);
            pass.draw(0..3, 0..1);
        }

        // 2. Temporal accumulation & upscale -> temporal_hist[write_idx]
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("temporal"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.temporal_hist[write_idx].view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.temporal_pipe);
            pass.set_bind_group(0, &self.temporal_bgs[write_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        // 3. Particle compute + depth-tested render -> part_hdr
        {
            let mut cpass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("part_compute"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(&self.part_compute_pipe);
            cpass.set_bind_group(0, &self.part_compute_bg, &[]);
            cpass.dispatch_workgroups(PARTICLE_COUNT / 128, 1, 1);
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("part_render"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.part_hdr.view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.part_render_pipe);
            pass.set_bind_group(0, &self.part_render_bg, &[]);
            pass.draw(0..6, 0..PARTICLE_COUNT);
        }

        // 4. 5-level Dual-Filter Kawase Bloom
        for i in 0..BLOOM_LEVELS {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom_down"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.bloom_mips[i].view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.bloom_down_pipe);
            let bg = if i == 0 { &self.bloom_down_bg0[write_idx] } else { &self.bloom_down_bgs[i - 1] };
            pass.set_bind_group(0, bg, &[]);
            pass.draw(0..3, 0..1);
        }
        for i in (1..BLOOM_LEVELS).rev() {
            let up_idx = BLOOM_LEVELS - 1 - i;
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("bloom_up"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.targets.bloom_mips[i - 1].view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.bloom_up_pipe);
            pass.set_bind_group(0, &self.bloom_up_bgs[up_idx], &[]);
            pass.draw(0..3, 0..1);
        }

        // 5. AgX Composite + Optional HUD
        let mut hud_count = 0u32;
        if show_hud && !is_capture {
            queue.write_buffer(
                &self.hud_globals_buf,
                0,
                bytemuck::bytes_of(&HudGlobals {
                    screen_size: [self.targets.width as f32, self.targets.height as f32, 0.0, 0.0],
                }),
            );
            self.hud_builder.build(
                self.targets.width as f32,
                self.targets.height as f32,
                fps,
                frame_ms,
                scene,
                params,
                selected_param,
                audio,
                show,
                self.last_shader_error.as_deref(),
                status_msg,
            );
            let n = self.hud_builder.quads.len().min(MAX_HUD_QUADS);
            if n > 0 {
                queue.write_buffer(&self.hud_quads_buf, 0, bytemuck::cast_slice(&self.hud_builder.quads[..n]));
                hud_count = n as u32;
            }
        }

        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(if is_capture { &self.comp_capture_pipe } else { &self.comp_surface_pipe });
            pass.set_bind_group(0, &self.comp_bgs[write_idx], &[]);
            pass.draw(0..3, 0..1);

            if hud_count > 0 {
                pass.set_pipeline(&self.hud_pipe);
                pass.set_bind_group(0, &self.hud_bg, &[]);
                pass.draw(0..6, 0..hud_count);
            }
        }

        queue.submit(Some(enc.finish()));
        self.frame_idx += 1;
    }
}

impl Renderer {
    pub fn readback_capture_png(&self, device: &wgpu::Device, queue: &wgpu::Queue, out_path: &Path) -> Result<(), String> {
        let w = self.targets.width;
        let h = self.targets.height;
        let bytes_per_row = (w * 4 + 255) & !255;
        let buf_size = (bytes_per_row * h) as u64;

        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("png_readback"),
            size: buf_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut enc = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("copy_capture"),
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.targets.capture_ldr.tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(h),
                },
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        device.poll(wgpu::Maintain::Wait);
        rx.recv().map_err(|e| e.to_string())?.map_err(|e| format!("{e:?}"))?;

        let data = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for row in 0..h {
            let start = (row * bytes_per_row) as usize;
            pixels.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
        drop(data);
        staging.unmap();

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let img = image::RgbaImage::from_raw(w, h, pixels).ok_or("Invalid image dimensions")?;
        img.save(out_path).map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn render_headless_png(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: SceneId,
        params: &SceneParams,
        audio: &AudioState,
        time_sec: f32,
        frames: u32,
        out_path: &Path,
    ) -> Result<f32, String> {
        let show = ShowController::new(scene);
        let dt = 1.0 / 60.0;
        let t_start = std::time::Instant::now();
        let cap_view = self.targets.capture_ldr.tex.create_view(&wgpu::TextureViewDescriptor::default());

        for i in 0..frames.max(1) {
            let t = time_sec + (i as f32) * dt;
            self.render_to_view(
                device,
                queue,
                &cap_view,
                true,
                scene,
                params,
                audio,
                &show,
                t,
                dt,
                1.0,
                0.0,
                0.0,
                false,
                60.0,
                16.6,
                0,
                None,
            );
        }
        device.poll(wgpu::Maintain::Wait);
        let avg_ms = t_start.elapsed().as_secs_f32() * 1000.0 / frames.max(1) as f32;
        self.readback_capture_png(device, queue, out_path)?;
        Ok(avg_ms)
    }
}

fn ub_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex_entry(binding: u32, visibility: wgpu::ShaderStages, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn samp_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

fn create_bloom_bufs(device: &wgpu::Device) -> (Vec<wgpu::Buffer>, Vec<wgpu::Buffer>) {
    let init = BloomParamsUniform { texel_size: [0.0; 4] };
    let mut down = Vec::with_capacity(BLOOM_LEVELS);
    let mut up = Vec::with_capacity(BLOOM_LEVELS);
    for i in 0..BLOOM_LEVELS {
        down.push(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("bloom_down_ub_{i}")),
            contents: bytemuck::bytes_of(&init),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        }));
        up.push(device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("bloom_up_ub_{i}")),
            contents: bytemuck::bytes_of(&init),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        }));
    }
    (down, up)
}

fn build_scene_pipeline(device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, label: &str, src: &str) -> Result<wgpu::RenderPipeline, String> {
    let module = compile_wgsl_safe(device, label, src)?;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[bgl],
        push_constant_ranges: &[],
    });
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[
                Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::Rgba16Float, blend: None, write_mask: wgpu::ColorWrites::ALL }),
                Some(wgpu::ColorTargetState { format: wgpu::TextureFormat::R32Float, blend: None, write_mask: wgpu::ColorWrites::ALL }),
            ],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    }))
}

fn build_particle_pipelines(
    device: &wgpu::Device,
    c_bgl: &wgpu::BindGroupLayout,
    r_bgl: &wgpu::BindGroupLayout,
    upd_src: &str,
    rnd_src: &str,
) -> Result<(wgpu::ComputePipeline, wgpu::RenderPipeline), String> {
    let upd_module = compile_wgsl_safe(device, "particles_update", upd_src)?;
    let rnd_module = compile_wgsl_safe(device, "particles_render", rnd_src)?;
    let c_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("part_c_layout"),
        bind_group_layouts: &[c_bgl],
        push_constant_ranges: &[],
    });
    let c_pipe = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("part_compute"),
        layout: Some(&c_layout),
        module: &upd_module,
        entry_point: Some("cs_update"),
        compilation_options: Default::default(),
        cache: None,
    });
    let r_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("part_r_layout"),
        bind_group_layouts: &[r_bgl],
        push_constant_ranges: &[],
    });
    let r_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("part_render"),
        layout: Some(&r_layout),
        vertex: wgpu::VertexState { module: &rnd_module, entry_point: Some("vs_render"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &rnd_module,
            entry_point: Some("fs_render"),
            targets: &[Some(wgpu::ColorTargetState {
                format: wgpu::TextureFormat::Rgba16Float,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                    alpha: wgpu::BlendComponent::OVER,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    });
    Ok((c_pipe, r_pipe))
}

fn build_quad_pipeline(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    label: &str,
    src: &str,
    format: wgpu::TextureFormat,
    additive: bool,
) -> Result<wgpu::RenderPipeline, String> {
    let module = compile_wgsl_safe(device, label, src)?;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[bgl],
        push_constant_ranges: &[],
    });
    let blend = if additive {
        Some(wgpu::BlendState {
            color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            alpha: wgpu::BlendComponent::OVER,
        })
    } else {
        None
    };
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    }))
}

fn build_hud_pipeline(device: &wgpu::Device, bgl: &wgpu::BindGroupLayout, src: &str, format: wgpu::TextureFormat) -> Result<wgpu::RenderPipeline, String> {
    let module = compile_wgsl_safe(device, "hud", src)?;
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("hud_layout"),
        bind_group_layouts: &[bgl],
        push_constant_ranges: &[],
    });
    Ok(device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("hud"),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), buffers: &[], compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    }))
}

fn make_part_render_bg(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    ub: &wgpu::Buffer,
    pb: &wgpu::Buffer,
    targets: &RenderTargets,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("part_render_bg"),
        layout: bgl,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: pb.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.ray_depth.view) },
        ],
    })
}

fn make_temporal_bgs(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    ub: &wgpu::Buffer,
    targets: &RenderTargets,
    sampler: &wgpu::Sampler,
) -> [wgpu::BindGroup; 2] {
    [
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("temporal_bg_0"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.ray_hdr.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[1].view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("temporal_bg_1"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.ray_hdr.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[0].view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
    ]
}

fn make_bloom_bgs(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    bgl: &wgpu::BindGroupLayout,
    down_bufs: &[wgpu::Buffer],
    up_bufs: &[wgpu::Buffer],
    targets: &RenderTargets,
    sampler: &wgpu::Sampler,
) -> ([wgpu::BindGroup; 2], Vec<wgpu::BindGroup>, Vec<wgpu::BindGroup>) {
    let bp0 = BloomParamsUniform {
        texel_size: [1.0 / targets.width.max(1) as f32, 1.0 / targets.height.max(1) as f32, 0.85, 0.0],
    };
    queue.write_buffer(&down_bufs[0], 0, bytemuck::bytes_of(&bp0));
    let bg0 = [
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom_down_0a"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: down_bufs[0].as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[0].view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom_down_0b"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: down_bufs[0].as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[1].view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
    ];

    let mut down_bgs = Vec::with_capacity(BLOOM_LEVELS - 1);
    for i in 1..BLOOM_LEVELS {
        let prev = &targets.bloom_mips[i - 1];
        let bp = BloomParamsUniform {
            texel_size: [1.0 / prev.width.max(1) as f32, 1.0 / prev.height.max(1) as f32, 0.85, i as f32],
        };
        queue.write_buffer(&down_bufs[i], 0, bytemuck::bytes_of(&bp));
        down_bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom_down_bg"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: down_bufs[i].as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&prev.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }));
    }

    let mut up_bgs = Vec::with_capacity(BLOOM_LEVELS - 1);
    for i in (1..BLOOM_LEVELS).rev() {
        let src = &targets.bloom_mips[i];
        let up_idx = BLOOM_LEVELS - 1 - i;
        let bp = BloomParamsUniform {
            texel_size: [1.0 / src.width.max(1) as f32, 1.0 / src.height.max(1) as f32, 0.0, 1.0],
        };
        queue.write_buffer(&up_bufs[up_idx], 0, bytemuck::bytes_of(&bp));
        up_bgs.push(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bloom_up_bg"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: up_bufs[up_idx].as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&src.view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }));
    }

    (bg0, down_bgs, up_bgs)
}

fn make_comp_bgs(
    device: &wgpu::Device,
    bgl: &wgpu::BindGroupLayout,
    ub: &wgpu::Buffer,
    targets: &RenderTargets,
    sampler: &wgpu::Sampler,
) -> [wgpu::BindGroup; 2] {
    [
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("comp_bg_0"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[0].view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.part_hdr.view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&targets.bloom_mips[0].view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&targets.ref_tex.view) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("comp_bg_1"),
            layout: bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ub.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&targets.temporal_hist[1].view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&targets.part_hdr.view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&targets.bloom_mips[0].view) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&targets.ref_tex.view) },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        }),
    ]
}
