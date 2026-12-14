//! `wgpu` 120 Hz Master Shield renderer: 2M compute particles, analytical lasers,
//! HDR `Rgba16Float` compositing, Jimenez-style bloom, AgX tonemap, and `#000000` clamp.

use std::path::Path;

use aether_hero::{HeroMesh, HeroSkeleton, HeroVertex, MAX_BONES};
use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;

use crate::aov::AovTextures;
use crate::uniforms::StageUniforms;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Particle {
    pos: [f32; 4],
    vel: [f32; 4],
}

pub struct StageRenderer {
    pub width: u32,
    pub height: u32,
    pub particle_count: u32,
    uniform_buf: wgpu::Buffer,
    particle_compute_pipeline: wgpu::ComputePipeline,
    particle_compute_bg: wgpu::BindGroup,
    laser_pipeline: wgpu::RenderPipeline,
    laser_bg: wgpu::BindGroup,
    aov_pipeline: wgpu::RenderPipeline,
    aov_bg: wgpu::BindGroup,
    pub aov_textures: AovTextures,
    pub aov_enabled: bool,
    hero_pipeline: wgpu::RenderPipeline,
    hero_bg: wgpu::BindGroup,
    hero_vbuf: wgpu::Buffer,
    hero_ibuf: wgpu::Buffer,
    hero_bones_buf: wgpu::Buffer,
    hero_skeleton: HeroSkeleton,
    hero_index_count: u32,
    hero_depth_view: wgpu::TextureView,
    pub hero_enabled: bool,
    particle_render_pipeline: wgpu::RenderPipeline,
    particle_render_bg: wgpu::BindGroup,
    post_pipeline: wgpu::RenderPipeline,
    post_bg: wgpu::BindGroup,
    post_bgl: wgpu::BindGroupLayout,
    hdr_view: wgpu::TextureView,
    hdr_sampler: wgpu::Sampler,
}

impl StageRenderer {
    pub fn new(
        device: &wgpu::Device,
        width: u32,
        height: u32,
        output_format: wgpu::TextureFormat,
        particle_count: u32,
    ) -> Self {
        let uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("stage_uniforms"),
            contents: bytemuck::bytes_of(&StageUniforms::zeroed()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let init_particles: Vec<Particle> = (0..particle_count)
            .map(|i| {
                let a = (i as f32) * 2.399_963_2;
                let r = 0.8 + ((i % 997) as f32 / 997.0) * 2.8;
                let y = (((i * 73) % 1000) as f32 / 1000.0 - 0.5) * 3.0;
                Particle {
                    pos: [a.cos() * r, y, a.sin() * r, (i % 100) as f32 * 0.01],
                    vel: [0.0, 0.0, 0.0, 0.5],
                }
            })
            .collect();

        let particle_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("particles_storage"),
            contents: bytemuck::cast_slice(&init_particles),
            usage: wgpu::BufferUsages::STORAGE,
        });

        let particles_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/particles.wgsl").into()),
        });
        let particles_render_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("particles_render.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/particles_render.wgsl").into()),
        });
        let lasers_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lasers.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/lasers.wgsl").into()),
        });
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("post.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/post.wgsl").into()),
        });
        let aov_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aov_relight.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/aov_relight.wgsl").into()),
        });
        let hero_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("hero_void.wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/hero_void.wgsl").into()),
        });

        // Compute pipeline
        let compute_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("compute_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::COMPUTE),
                storage_entry(1, wgpu::ShaderStages::COMPUTE, false),
            ],
        });
        let particle_compute_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("compute_bg"),
            layout: &compute_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: particle_buf.as_entire_binding() },
            ],
        });
        let compute_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("compute_pl"),
            bind_group_layouts: &[&compute_bgl],
            push_constant_ranges: &[],
        });
        let particle_compute_pipeline =
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("particle_compute"),
                layout: Some(&compute_pl),
                module: &particles_shader,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: None,
            });

        // Laser pass -> Rgba16Float HDR
        let hdr_format = wgpu::TextureFormat::Rgba16Float;
        let laser_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("laser_bgl"),
            entries: &[uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT)],
        });
        let laser_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("laser_bg"),
            layout: &laser_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() }],
        });
        let laser_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("laser_pl"),
            bind_group_layouts: &[&laser_bgl],
            push_constant_ranges: &[],
        });
        let laser_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("laser_pipeline"),
            layout: Some(&laser_pl),
            vertex: wgpu::VertexState {
                module: &lasers_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &lasers_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: None,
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

        // Particle additive pass -> Rgba16Float HDR
        let pr_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pr_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                storage_entry(1, wgpu::ShaderStages::VERTEX, true),
            ],
        });
        let particle_render_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pr_bg"),
            layout: &pr_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: particle_buf.as_entire_binding() },
            ],
        });
        let pr_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pr_pl"),
            bind_group_layouts: &[&pr_bgl],
            push_constant_ranges: &[],
        });
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        let particle_render_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("particle_render"),
                layout: Some(&pr_pl),
                vertex: wgpu::VertexState {
                    module: &particles_render_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &particles_render_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: hdr_format,
                        blend: Some(additive),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::PointList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // Post pass -> output_format
        let hdr_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let post_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let hdr_view = create_hdr_view(device, width, height);
        let aov_textures = AovTextures::new(device, 1280, 720);
        let aov_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aov_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                tex2d_entry(1),
                tex2d_entry(2),
                sampler_entry(3),
            ],
        });
        let aov_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aov_bg"),
            layout: &aov_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&aov_textures.beauty_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&aov_textures.aov_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&hdr_sampler) },
            ],
        });
        let aov_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aov_pl"),
            bind_group_layouts: &[&aov_bgl],
            push_constant_ranges: &[],
        });
        let aov_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("aov_relight"),
            layout: Some(&aov_pl),
            vertex: wgpu::VertexState {
                module: &aov_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &aov_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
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

        let sentinel = HeroMesh::procedural_sentinel();
        let hero_skeleton = sentinel.skeleton.clone();
        let hero_vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero_vbuf"),
            contents: bytemuck::cast_slice(&sentinel.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let hero_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero_ibuf"),
            contents: bytemuck::cast_slice(&sentinel.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let init_bones = hero_skeleton.sample_bones(0, 0.0);
        let hero_bones_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero_bones"),
            contents: bytemuck::cast_slice(&init_bones),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let hero_index_count = sentinel.indices.len() as u32;
        let hero_depth_view = create_depth_view(device, width, height);
        let hero_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("hero_bgl"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT),
                uniform_entry(1, wgpu::ShaderStages::VERTEX),
            ],
        });
        let hero_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hero_bg"),
            layout: &hero_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: hero_bones_buf.as_entire_binding() },
            ],
        });
        let hero_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("hero_pl"),
            bind_group_layouts: &[&hero_bgl],
            push_constant_ranges: &[],
        });
        let hero_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("hero_void"),
            layout: Some(&hero_pl),
            vertex: wgpu::VertexState {
                module: &hero_shader,
                entry_point: Some("vs_main"),
                buffers: &[wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<HeroVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x3,
                        1 => Float32x3,
                        2 => Float32x2,
                        3 => Uint32x4,
                        4 => Float32x4
                    ],
                }],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &hero_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: hdr_format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Greater,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let post_bg = make_post_bg(device, &post_bgl, &uniform_buf, &hdr_view, &hdr_sampler);
        let post_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("post_pl"),
            bind_group_layouts: &[&post_bgl],
            push_constant_ranges: &[],
        });
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("post_pipeline"),
            layout: Some(&post_pl),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: output_format,
                    blend: None,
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

        Self {
            width: width.max(1),
            height: height.max(1),
            particle_count,
            uniform_buf,
            particle_compute_pipeline,
            particle_compute_bg,
            laser_pipeline,
            laser_bg,
            aov_pipeline,
            aov_bg,
            aov_textures,
            aov_enabled: false,
            hero_pipeline,
            hero_bg,
            hero_vbuf,
            hero_ibuf,
            hero_bones_buf,
            hero_skeleton,
            hero_index_count,
            hero_depth_view,
            hero_enabled: false,
            particle_render_pipeline,
            particle_render_bg,
            post_pipeline,
            post_bg,
            post_bgl,
            hdr_view,
            hdr_sampler,
        }
    }

    pub fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        if width == 0 || height == 0 || (width == self.width && height == self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.hdr_view = create_hdr_view(device, width, height);
        self.hero_depth_view = create_depth_view(device, width, height);
        self.post_bg = make_post_bg(
            device,
            &self.post_bgl,
            &self.uniform_buf,
            &self.hdr_view,
            &self.hdr_sampler,
        );
    }

    pub fn set_hero_mesh(&mut self, device: &wgpu::Device, mesh: HeroMesh) {
        self.hero_vbuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero_vbuf"),
            contents: bytemuck::cast_slice(&mesh.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.hero_ibuf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("hero_ibuf"),
            contents: bytemuck::cast_slice(&mesh.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        self.hero_index_count = mesh.indices.len() as u32;
        self.hero_skeleton = mesh.skeleton;
        self.hero_enabled = true;
    }

    pub fn render(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        uniforms: &StageUniforms,
        target_view: &wgpu::TextureView,
    ) {
        queue.write_buffer(&self.uniform_buf, 0, bytemuck::bytes_of(uniforms));
        if self.hero_enabled && !self.hero_skeleton.animations.is_empty() {
            let half_time = uniforms.time * (uniforms.bpm / 120.0) * 0.5;
            let bones: [[f32; 16]; MAX_BONES] = self.hero_skeleton.sample_bones(0, half_time);
            queue.write_buffer(&self.hero_bones_buf, 0, bytemuck::cast_slice(&bones));
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("stage_frame"),
        });

        {
            let mut cpass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            cpass.set_pipeline(&self.particle_compute_pipeline);
            cpass.set_bind_group(0, &self.particle_compute_bg, &[]);
            cpass.dispatch_workgroups(self.particle_count.div_ceil(256), 1, 1);
        }

        {
            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hdr_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            rpass.set_pipeline(&self.laser_pipeline);
            rpass.set_bind_group(0, &self.laser_bg, &[]);
            rpass.draw(0..3, 0..1);

            if self.aov_enabled {
                rpass.set_pipeline(&self.aov_pipeline);
                rpass.set_bind_group(0, &self.aov_bg, &[]);
                rpass.draw(0..3, 0..1);
            }
        }

        if self.hero_enabled {
            let mut hpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("hero_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.hero_depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            hpass.set_pipeline(&self.hero_pipeline);
            hpass.set_bind_group(0, &self.hero_bg, &[]);
            hpass.set_vertex_buffer(0, self.hero_vbuf.slice(..));
            hpass.set_index_buffer(self.hero_ibuf.slice(..), wgpu::IndexFormat::Uint32);
            hpass.draw_indexed(0..self.hero_index_count, 0, 0..1);
        }

        {
            let mut ppass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("particle_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.hdr_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            ppass.set_pipeline(&self.particle_render_pipeline);
            ppass.set_bind_group(0, &self.particle_render_bg, &[]);
            ppass.draw(0..self.particle_count, 0..1);
        }

        {
            let mut post = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("post_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            post.set_pipeline(&self.post_pipeline);
            post.set_bind_group(0, &self.post_bg, &[]);
            post.draw(0..3, 0..1);
        }

        queue.submit(Some(encoder.finish()));
    }

    /// Renders `frames` headless and writes the final frame to `out_png` for verification.
    pub fn render_headless_png(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        out_png: &Path,
        frames: u32,
    ) -> Result<f64, Box<dyn std::error::Error>> {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("headless_out"),
            size: wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&Default::default());

        let mut frame_data = aether_bus::AetherFrame::default();
        frame_data.kick = 0.85;
        frame_data.vocal = 0.65;
        frame_data.bass = 0.78;

        let t0 = std::time::Instant::now();
        for i in 0..frames.max(1) {
            let u = StageUniforms::from_bus(
                &frame_data,
                self.width,
                self.height,
                i as f32 / 120.0,
                1.0 / 120.0,
                self.particle_count,
            );
            self.render(device, queue, &u, &view);
        }
        device.poll(wgpu::Maintain::Wait);
        let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / frames.max(1) as f64;

        let bytes_per_row = (self.width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("png_readback"),
            size: (bytes_per_row * self.height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(enc.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::Maintain::Wait);
        let mapped = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((self.width * self.height * 4) as usize);
        for row in 0..self.height as usize {
            let start = row * bytes_per_row as usize;
            pixels.extend_from_slice(&mapped[start..start + (self.width * 4) as usize]);
        }
        drop(mapped);
        readback.unmap();
        image::save_buffer(out_png, &pixels, self.width, self.height, image::ColorType::Rgba8)?;
        Ok(avg_ms)
    }
}

fn create_hdr_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hdr_target"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    tex.create_view(&Default::default())
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("hero_depth"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    tex.create_view(&Default::default())
}

fn make_post_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    hdr_view: &wgpu::TextureView,
    hdr_sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("post_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: uniform_buf.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(hdr_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(hdr_sampler) },
        ],
    })
}

fn uniform_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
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

fn storage_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex2d_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}
