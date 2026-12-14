//! `aether-stage`: 120 Hz `wgpu` Master Shield compositor.

mod aov;
mod renderer;
mod uniforms;
mod video;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use aether_bus::shm::ShmBusReader;
use aether_bus::{AetherFrame, UdpBusReceiver, DEFAULT_SHM_NAME, DEFAULT_UDP_ADDR};
use aether_hero::HeroMesh;
use clap::Parser;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::renderer::StageRenderer;
use crate::uniforms::StageUniforms;

#[derive(Parser, Debug)]
#[command(name = "aether-stage", about = "AETHER 120 Hz wgpu Master Shield")]
struct Args {
    #[arg(long, default_value_t = 2_000_000)]
    particles: u32,
    #[arg(long, default_value_t = 2560)]
    width: u32,
    #[arg(long, default_value_t = 1440)]
    height: u32,
    /// Render headless for `--frames` and write PNG to this path, then exit.
    #[arg(long)]
    screenshot: Option<PathBuf>,
    #[arg(long, default_value_t = 30)]
    frames: u32,
    /// Enable the AOV relighted monolith demo layer.
    #[arg(long, default_value_t = false)]
    aov_demo: bool,
    /// Enable the native-4K 3D Void Hero sentinel layer.
    #[arg(long, default_value_t = false)]
    hero_demo: bool,
    /// Load a real rigged/animated `.glb` hero from disk (auto-scans `assets/heroes/` if omitted).
    #[arg(long)]
    hero_glb: Option<PathBuf>,
    /// Stream a pre-baked `.mp4` (`HEVC All-Intra`) stem via ffmpeg (auto-scans `assets/stems/` if omitted).
    #[arg(long)]
    stem_video: Option<PathBuf>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "aether_stage=info".into()),
        )
        .init();

    let args = Args::parse();
    if let Some(ref out_png) = args.screenshot {
        return run_headless(&args, out_png);
    }

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = StageApp::new(args)?;
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn run_headless(args: &Args, out_png: &PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let instance = wgpu::Instance::default();
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))
    .ok_or("No GPU adapter found")?;
    let info = adapter.get_info();
    tracing::info!(gpu = %info.name, backend = ?info.backend, "Headless GPU adapter");

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("aether_stage_headless"),
            required_limits: wgpu::Limits::downlevel_defaults()
                .using_resolution(adapter.limits()),
            ..Default::default()
        },
        None,
    ))?;

    let mut renderer = StageRenderer::new(
        &device,
        args.width,
        args.height,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        args.particles,
    );
    if args.aov_demo {
        renderer.aov_textures.upload_synthetic_monolith(&device, &queue);
        renderer.aov_enabled = true;
    }
    if args.hero_demo {
        renderer.hero_enabled = true;
    }
    if let Some(ref glb) = args.hero_glb {
        let mesh = HeroMesh::load_glb(glb)?;
        renderer.set_hero_mesh(&device, mesh);
    }
    let avg_ms = renderer.render_headless_png(&device, &queue, out_png, args.frames)?;
    let fps = 1000.0 / avg_ms.max(0.001);
    tracing::info!(
        width = args.width,
        height = args.height,
        particles = args.particles,
        avg_ms = format!("{avg_ms:.2}"),
        fps = format!("{fps:.1}"),
        out = %out_png.display(),
        "Headless benchmark complete"
    );
    Ok(())
}

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: StageRenderer,
    video_player: Option<video::VideoStemPlayer>,
    video_buf: Vec<u8>,
}

struct StageApp {
    args: Args,
    gpu: Option<GpuState>,
    shm: Option<ShmBusReader>,
    udp: Option<UdpBusReceiver>,
    latest: AetherFrame,
    manual_blackout: bool,
    manual_strobe: bool,
    start: Instant,
    last_frame: Instant,
}

impl StageApp {
    fn new(args: Args) -> Result<Self, Box<dyn std::error::Error>> {
        let shm = ShmBusReader::open_or_create(DEFAULT_SHM_NAME).ok();
        let udp = UdpBusReceiver::bind(DEFAULT_UDP_ADDR).ok();
        let now = Instant::now();
        Ok(Self {
            args,
            gpu: None,
            shm,
            udp,
            latest: AetherFrame::default(),
            manual_blackout: false,
            manual_strobe: false,
            start: now,
            last_frame: now,
        })
    }
}

impl ApplicationHandler for StageApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("AETHER Stage — 120 Hz Master Shield")
            .with_inner_size(winit::dpi::LogicalSize::new(self.args.width, self.args.height));
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(Arc::clone(&window))
            .expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("GPU adapter");
        tracing::info!(gpu = %adapter.get_info().name, "Stage GPU ready");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("aether_stage"),
                required_limits: wgpu::Limits::downlevel_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            },
            None,
        ))
        .expect("request device");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 1,
        };
        surface.configure(&device, &config);

        let mut renderer = StageRenderer::new(
            &device,
            config.width,
            config.height,
            format,
            self.args.particles,
        );
        if self.args.aov_demo {
            renderer.aov_textures.upload_synthetic_monolith(&device, &queue);
            renderer.aov_enabled = true;
        }
        if self.args.hero_demo {
            renderer.hero_enabled = true;
        }
        let glb_path = self
            .args
            .hero_glb
            .clone()
            .or_else(|| find_first_with_ext("assets/heroes", "glb"));
        if let Some(ref glb) = glb_path {
            match HeroMesh::load_glb(glb) {
                Ok(mesh) => {
                    tracing::info!(path = %glb.display(), anims = mesh.skeleton.animations.len(), "Loaded .glb hero");
                    renderer.set_hero_mesh(&device, mesh);
                }
                Err(e) => tracing::warn!(path = %glb.display(), "Failed to load .glb hero: {e}"),
            }
        }
        let stem_path = self
            .args
            .stem_video
            .clone()
            .or_else(|| find_first_with_ext("assets/stems", "mp4"));
        let video_player = stem_path.and_then(|p| {
            match video::VideoStemPlayer::spawn(&p, 1280, 720) {
                Ok(vp) => {
                    tracing::info!(path = %p.display(), "Streaming video stem via ffmpeg");
                    renderer.aov_enabled = true;
                    Some(vp)
                }
                Err(e) => {
                    tracing::warn!(path = %p.display(), "Failed to start video stem: {e}");
                    None
                }
            }
        });
        self.gpu = Some(GpuState {
            window,
            surface,
            config,
            device,
            queue,
            renderer,
            video_player,
            video_buf: Vec::new(),
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(ref mut gpu) = self.gpu else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    gpu.config.width = new_size.width;
                    gpu.config.height = new_size.height;
                    gpu.surface.configure(&gpu.device, &gpu.config);
                    gpu.renderer.resize(&gpu.device, new_size.width, new_size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    match (code, event.state) {
                        (KeyCode::Escape, ElementState::Pressed) => event_loop.exit(),
                        (KeyCode::KeyB, ElementState::Pressed) => {
                            self.manual_blackout = !self.manual_blackout;
                        }
                        (KeyCode::Space, state) => {
                            self.manual_strobe = state == ElementState::Pressed;
                        }
                        (KeyCode::F11, ElementState::Pressed) => {
                            let fs = if gpu.window.fullscreen().is_some() {
                                None
                            } else {
                                Some(Fullscreen::Borderless(None))
                            };
                            gpu.window.set_fullscreen(fs);
                        }
                        _ => {}
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                if let Some(ref shm) = self.shm {
                    if let Some(snap) = shm.read_snapshot() {
                        self.latest = snap;
                    }
                }
                if let Some(ref udp) = self.udp {
                    if let Ok(Some(pkt)) = udp.recv_latest() {
                        self.latest = pkt;
                    }
                }

                let now = Instant::now();
                let dt = now.duration_since(self.last_frame).as_secs_f32();
                self.last_frame = now;
                let time = now.duration_since(self.start).as_secs_f32();

                let mut frame = self.latest;
                if self.manual_blackout {
                    frame.blackout = 1;
                }
                if self.manual_strobe {
                    frame.strobe_armed = 1;
                }

                let u = StageUniforms::from_bus(
                    &frame,
                    gpu.config.width,
                    gpu.config.height,
                    time,
                    dt,
                    gpu.renderer.particle_count,
                );

                if let Some(ref vp) = gpu.video_player {
                    if vp.read_frame(&mut gpu.video_buf) {
                        gpu.renderer
                            .aov_textures
                            .upload_frame(&gpu.queue, &gpu.video_buf, &gpu.video_buf);
                    }
                }

                match gpu.surface.get_current_texture() {
                    Ok(output) => {
                        let view = output.texture.create_view(&Default::default());
                        gpu.renderer.render(&gpu.device, &gpu.queue, &u, &view);
                        output.present();
                    }
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        gpu.surface.configure(&gpu.device, &gpu.config);
                    }
                    Err(e) => tracing::warn!("surface error: {e}"),
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(ref gpu) = self.gpu {
            gpu.window.request_redraw();
        }
    }
}

fn find_first_with_ext(dir: &str, ext: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(ext)) {
            return Some(p);
        }
    }
    None
}
