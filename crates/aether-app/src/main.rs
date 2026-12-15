//! AETHER v4 — Look-First Procedural Audio-Visual Concert Engine.

mod hud;
mod midi;
mod params;
mod renderer;
mod shader_loader;
mod show;
mod targets;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use aether_audio::{sample_at, AudioCommand, AudioConfig, AudioEngine, Section};
use clap::Parser;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

use crate::midi::{MidiEvent, MidiListener};
use crate::params::{SceneId, SceneParams};
use crate::renderer::Renderer;
use crate::show::ShowController;

#[derive(Parser, Debug)]
#[command(name = "aether-app", about = "AETHER v4 Look-First Procedural Concert Visualizer")]
struct Args {
    #[arg(long, default_value = "monolith")]
    scene: String,
    #[arg(long, default_value_t = 1920)]
    width: u32,
    #[arg(long, default_value_t = 1080)]
    height: u32,
    #[arg(long, default_value_t = 0.75)]
    render_scale: f32,
    #[arg(long, default_value_t = false)]
    fullscreen: bool,
    #[arg(long, default_value_t = false)]
    fake_audio: bool,
    #[arg(long, default_value_t = false)]
    input_mic: bool,
    #[arg(long)]
    screenshot: Option<PathBuf>,
    #[arg(long, default_value_t = 24)]
    frames: u32,
    #[arg(long, default_value_t = 12.0)]
    time: f32,
    #[arg(long)]
    section: Option<String>,
}

fn parse_section(s: &str) -> Option<Section> {
    match s.trim().to_ascii_lowercase().as_str() {
        "intro" => Some(Section::Intro),
        "build" => Some(Section::Build),
        "drop" => Some(Section::Drop),
        "break" => Some(Section::Break),
        _ => None,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "aether_app=info,aether_audio=info".into()),
        )
        .init();

    let args = Args::parse();
    let initial_scene = SceneId::from_name(&args.scene).unwrap_or(SceneId::Monolith);

    if let Some(ref out_png) = args.screenshot {
        return run_headless(&args, initial_scene, out_png);
    }

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App::new(args, initial_scene);
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn run_headless(args: &Args, scene: SceneId, out_png: &Path) -> Result<(), Box<dyn std::error::Error>> {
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
            label: Some("aether_headless"),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            ..Default::default()
        },
        None,
    ))?;

    let mut renderer = Renderer::new(
        &device,
        &queue,
        args.width,
        args.height,
        args.render_scale.clamp(0.4, 1.0),
        wgpu::TextureFormat::Rgba8UnormSrgb,
        Path::new("shaders"),
    )?;

    let params = SceneParams::load_or_default(scene, Path::new("scenes"));
    let forced = args.section.as_deref().and_then(parse_section);
    let audio = sample_at(args.time, forced);
    let avg_ms = renderer.render_headless_png(
        &device,
        &queue,
        scene,
        &params,
        &audio,
        args.time,
        args.frames,
        out_png,
    )?;
    let fps = 1000.0 / avg_ms.max(0.001);
    tracing::info!(
        scene = scene.name(),
        width = args.width,
        height = args.height,
        frames = args.frames,
        avg_ms = format!("{avg_ms:.2}"),
        fps = format!("{fps:.1}"),
        out = %out_png.display(),
        "Headless render complete"
    );
    Ok(())
}

struct GpuState {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: Renderer,
}

struct App {
    args: Args,
    gpu: Option<GpuState>,
    audio: AudioEngine,
    midi: MidiListener,
    show: ShowController,
    params: [SceneParams; 4],
    selected_param: usize,
    show_hud: bool,
    status_msg: Option<(String, Instant)>,
    start_time: Instant,
    last_frame: Instant,
    fps_ema: f32,
    ms_ema: f32,
}

impl App {
    fn new(args: Args, initial_scene: SceneId) -> Self {
        let audio = AudioEngine::start(AudioConfig {
            prefer_loopback: !args.input_mic,
            fake_mode: args.fake_audio,
        });
        let midi = MidiListener::start();
        let dir = Path::new("scenes");
        let params = [
            SceneParams::load_or_default(SceneId::Monolith, dir),
            SceneParams::load_or_default(SceneId::Cathedral, dir),
            SceneParams::load_or_default(SceneId::Surface, dir),
            SceneParams::load_or_default(SceneId::Figure, dir),
        ];
        Self {
            args,
            gpu: None,
            audio,
            midi,
            show: ShowController::new(initial_scene),
            params,
            selected_param: 0,
            show_hud: true,
            status_msg: None,
            start_time: Instant::now(),
            last_frame: Instant::now(),
            fps_ema: 60.0,
            ms_ema: 16.6,
        }
    }

    fn set_status(&mut self, msg: impl Into<String>) {
        self.status_msg = Some((msg.into(), Instant::now()));
    }

    fn active_params_mut(&mut self) -> &mut SceneParams {
        &mut self.params[self.show.active_scene as usize]
    }

    fn active_params(&self) -> &SceneParams {
        &self.params[self.show.active_scene as usize]
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title("AETHER v4 — Concert Visual Engine")
            .with_inner_size(winit::dpi::LogicalSize::new(self.args.width, self.args.height));
        if self.args.fullscreen {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("create window"));

        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(Arc::clone(&window)).expect("create surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("No GPU adapter found");

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("aether_device"),
                required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            },
            None,
        ))
        .expect("Failed requesting device");

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or(caps.formats[0]);

        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let renderer = Renderer::new(
            &device,
            &queue,
            config.width,
            config.height,
            self.args.render_scale.clamp(0.4, 1.0),
            format,
            Path::new("shaders"),
        )
        .expect("Failed initializing renderer");

        self.gpu = Some(GpuState {
            window,
            surface,
            device,
            queue,
            config,
            renderer,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(new_size) => {
                if let Some(gpu) = &mut self.gpu {
                    if new_size.width > 0 && new_size.height > 0 {
                        gpu.config.width = new_size.width;
                        gpu.config.height = new_size.height;
                        gpu.surface.configure(&gpu.device, &gpu.config);
                        gpu.renderer.resize(&gpu.device, &gpu.queue, new_size.width, new_size.height);
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.handle_key(code, event_loop);
                }
            }
            WindowEvent::RedrawRequested => {
                self.render_tick();
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(gpu) = &self.gpu {
            gpu.window.request_redraw();
        }
    }
}

impl App {
    fn handle_key(&mut self, code: KeyCode, event_loop: &ActiveEventLoop) {
        match code {
            KeyCode::Escape => event_loop.exit(),
            KeyCode::Digit1 => self.show.immediate_scene(SceneId::Monolith),
            KeyCode::Digit2 => self.show.immediate_scene(SceneId::Cathedral),
            KeyCode::Digit3 => self.show.immediate_scene(SceneId::Surface),
            KeyCode::Digit4 => self.show.immediate_scene(SceneId::Figure),
            KeyCode::Space => {
                self.show.scene_lock = !self.show.scene_lock;
                self.set_status(if self.show.scene_lock { "SCENE LOCKED" } else { "SCENE UNLOCKED" });
            }
            KeyCode::F1 => self.audio.send(AudioCommand::ForceSection(Section::Intro)),
            KeyCode::F2 => self.audio.send(AudioCommand::ForceSection(Section::Build)),
            KeyCode::F3 => self.audio.send(AudioCommand::ForceSection(Section::Drop)),
            KeyCode::F4 => self.audio.send(AudioCommand::ForceSection(Section::Break)),
            KeyCode::F5 => {
                self.audio.send(AudioCommand::ClearOverride);
                self.set_status("AUTO SECTION RESUMED");
            }
            KeyCode::KeyH | KeyCode::Tab => self.show_hud = !self.show_hud,
            KeyCode::KeyT => self.audio.send(AudioCommand::TapTempo),
            KeyCode::BracketLeft => self.audio.send(AudioCommand::NudgePhase(-0.04)),
            KeyCode::BracketRight => self.audio.send(AudioCommand::NudgePhase(0.04)),
            KeyCode::KeyB => {
                self.show.blackout = !self.show.blackout;
                self.set_status(if self.show.blackout { "BLACKOUT ON" } else { "BLACKOUT OFF" });
            }
            KeyCode::Minus => {
                self.show.master_dimmer = (self.show.master_dimmer - 0.1).clamp(0.0, 1.0);
            }
            KeyCode::Equal => {
                self.show.master_dimmer = (self.show.master_dimmer + 0.1).clamp(0.0, 1.0);
            }
            KeyCode::ArrowUp => {
                if self.selected_param == 0 {
                    self.selected_param = SceneParams::param_count() - 1;
                } else {
                    self.selected_param -= 1;
                }
            }
            KeyCode::ArrowDown => {
                self.selected_param = (self.selected_param + 1) % SceneParams::param_count();
            }
            KeyCode::ArrowLeft => {
                let idx = self.selected_param;
                self.active_params_mut().adjust_param(idx, -1.0);
            }
            KeyCode::ArrowRight => {
                let idx = self.selected_param;
                self.active_params_mut().adjust_param(idx, 1.0);
            }
            KeyCode::KeyS => {
                let scene = self.show.active_scene;
                if self.active_params().save(scene, Path::new("scenes")).is_ok() {
                    self.set_status(format!("SAVED SCENES/{}.JSON", scene.name()));
                }
            }
            KeyCode::KeyF => {
                let fake = !self.audio.latest().fake_mode;
                self.audio.send(AudioCommand::SetFakeMode(fake));
            }
            KeyCode::F11 => self.toggle_ref_compare(),
            KeyCode::F12 => self.capture_f12(),
            _ => {}
        }
    }

    fn toggle_ref_compare(&mut self) {
        let scene = self.show.active_scene;
        let Some(gpu) = &mut self.gpu else { return; };
        if gpu.renderer.ref_active {
            gpu.renderer.clear_ref_png(&gpu.device, &gpu.queue);
            self.set_status("REF COMPARE OFF");
            return;
        }
        let dir = Path::new("docs/refs").join(scene.name());
        let found = std::fs::read_dir(&dir)
            .ok()
            .and_then(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .find(|p| p.extension().and_then(|s| s.to_str()).map(|s| s.eq_ignore_ascii_case("png")).unwrap_or(false))
            });
        if let Some(path) = found {
            if gpu.renderer.load_ref_png(&gpu.device, &gpu.queue, &path).is_ok() {
                self.set_status(format!("REF: {}", path.file_name().unwrap_or_default().to_string_lossy()));
            }
        } else {
            self.set_status(format!("NO PNG IN DOCS/REFS/{}", scene.name()));
        }
    }

    fn capture_f12(&mut self) {
        let scene = self.show.active_scene;
        let params = self.active_params().clone();
        let audio_state = self.audio.latest();
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let ts = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let png_path = PathBuf::from(format!("captures/{}_{}.png", scene.name(), ts));
        let json_path = PathBuf::from(format!("captures/{}_{}.json", scene.name(), ts));

        if let Some(gpu) = &mut self.gpu {
            let cap_view = gpu.renderer.targets.capture_ldr.tex.create_view(&wgpu::TextureViewDescriptor::default());
            gpu.renderer.render_to_view(
                &gpu.device,
                &gpu.queue,
                &cap_view,
                true,
                scene,
                &params,
                &audio_state,
                &self.show,
                time_sec,
                1.0 / 60.0,
                1.0,
                0.0,
                0.0,
                false,
                self.fps_ema,
                self.ms_ema,
                self.selected_param,
                None,
            );
            if gpu.renderer.readback_capture_png(&gpu.device, &gpu.queue, &png_path).is_ok() {
                let _ = std::fs::write(&json_path, serde_json::to_string_pretty(&params).unwrap_or_default());
                self.set_status(format!("CAPTURED {}", png_path.display()));
            }
        }
    }

    fn render_tick(&mut self) {
        while let Some(ev) = self.midi.poll() {
            match ev {
                MidiEvent::ToggleBlackout => self.show.blackout = !self.show.blackout,
                MidiEvent::SetDimmer(d) => self.show.master_dimmer = d,
                MidiEvent::ForceDrop => self.audio.send(AudioCommand::ForceSection(Section::Drop)),
                MidiEvent::ForceBreak => self.audio.send(AudioCommand::ForceSection(Section::Break)),
                MidiEvent::ToggleHold => self.audio.send(AudioCommand::ToggleHoldSection),
                MidiEvent::ToggleSceneLock => self.show.scene_lock = !self.show.scene_lock,
                MidiEvent::NextScene => {
                    let next = self.show.active_scene.next();
                    self.show.request_scene(next);
                }
                MidiEvent::TapTempo => self.audio.send(AudioCommand::TapTempo),
                MidiEvent::NudgePhase(d) => self.audio.send(AudioCommand::NudgePhase(d)),
                MidiEvent::Strobe => self.show.trigger_strobe(),
            }
        }

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0005, 0.05);
        self.last_frame = now;
        let inst_ms = dt * 1000.0;
        self.ms_ema = self.ms_ema * 0.92 + inst_ms * 0.08;
        self.fps_ema = 1000.0 / self.ms_ema.max(0.1);

        let audio_state = self.audio.latest();
        let (dimmer, fade_black, strobe_flash) = self.show.update(&audio_state, dt);
        let scene = self.show.active_scene;
        let params = self.params[scene as usize].clone();
        let time_sec = self.start_time.elapsed().as_secs_f32();
        let status = self
            .status_msg
            .as_ref()
            .filter(|(_, t)| t.elapsed().as_secs_f32() < 3.0)
            .map(|(s, _)| s.clone());

        let Some(gpu) = &mut self.gpu else { return; };
        gpu.renderer.poll_hot_reload(&gpu.device);

        let frame = match gpu.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                gpu.surface.configure(&gpu.device, &gpu.config);
                return;
            }
            Err(_) => return,
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        gpu.renderer.render_to_view(
            &gpu.device,
            &gpu.queue,
            &view,
            false,
            scene,
            &params,
            &audio_state,
            &self.show,
            time_sec,
            dt,
            dimmer,
            fade_black,
            strobe_flash,
            self.show_hud,
            self.fps_ema,
            self.ms_ema,
            self.selected_param,
            status.as_deref(),
        );
        frame.present();
    }
}
