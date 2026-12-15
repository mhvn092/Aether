//! Section-driven show controller: scene transitions ONLY at Break start or 32-bar boundary,
//! 2-bar fade-through-black transition, Scene Lock, Blackout, Master Dimmer, and <= 3 Hz photosafe strobe.

use aether_audio::{AudioState, Section};

use crate::params::SceneId;

pub struct ShowController {
    pub active_scene: SceneId,
    pub pending_scene: Option<SceneId>,
    pub scene_lock: bool,
    pub auto_rotate: bool,
    pub blackout: bool,
    pub master_dimmer: f32,

    fade_black: f32,
    fade_dir: i8, // 1 = fading out to black, -1 = fading back in, 0 = steady
    last_bar: u32,
    last_section: Section,
    bars_on_scene: u32,
    strobe_flash: f32,
    strobe_cooldown: f32,
    last_drop_triggered: bool,
}

impl ShowController {
    pub fn new(initial_scene: SceneId) -> Self {
        Self {
            active_scene: initial_scene,
            pending_scene: None,
            scene_lock: false,
            auto_rotate: true,
            blackout: false,
            master_dimmer: 1.0,
            fade_black: 0.0,
            fade_dir: 0,
            last_bar: 0,
            last_section: Section::Intro,
            bars_on_scene: 0,
            strobe_flash: 0.0,
            strobe_cooldown: 0.0,
            last_drop_triggered: false,
        }
    }

    pub fn request_scene(&mut self, next: SceneId) {
        if next == self.active_scene && self.fade_dir == 0 {
            return;
        }
        self.pending_scene = Some(next);
        self.fade_dir = 1;
    }

    pub fn immediate_scene(&mut self, next: SceneId) {
        self.active_scene = next;
        self.pending_scene = None;
        self.fade_black = 0.0;
        self.fade_dir = 0;
        self.bars_on_scene = 0;
    }

    pub fn update(&mut self, audio: &AudioState, dt: f32) -> (f32, f32, f32) {
        let bar_changed = audio.bar_count != self.last_bar;
        if bar_changed {
            self.last_bar = audio.bar_count;
            self.bars_on_scene += 1;
        }

        let section_changed = audio.section != self.last_section;
        if section_changed {
            // Spec Section 5.1: flash on beat 1 of Drop (capped <= 3 Hz)
            if audio.section == Section::Drop && !self.last_drop_triggered {
                self.trigger_strobe();
                self.last_drop_triggered = true;
            } else if audio.section != Section::Drop {
                self.last_drop_triggered = false;
            }

            // Spec Section 5.3: Auto scene switch ONLY at Break start or 32-bar boundary
            if self.auto_rotate && !self.scene_lock && audio.section == Section::Break && self.bars_on_scene >= 8 {
                self.request_scene(self.active_scene.next());
            }
            self.last_section = audio.section;
        }

        if bar_changed && self.auto_rotate && !self.scene_lock && self.bars_on_scene >= 32 {
            self.request_scene(self.active_scene.next());
        }

        // 2-bar fade through black (each half = 1 bar)
        let bar_sec = (60.0 / audio.bpm.max(60.0)) * 4.0;
        let fade_rate = 1.0 / bar_sec.max(0.5);
        if self.fade_dir > 0 {
            self.fade_black = (self.fade_black + dt * fade_rate).min(1.0);
            if self.fade_black >= 1.0 {
                if let Some(next) = self.pending_scene.take() {
                    self.active_scene = next;
                    self.bars_on_scene = 0;
                }
                self.fade_dir = -1;
            }
        } else if self.fade_dir < 0 {
            self.fade_black = (self.fade_black - dt * fade_rate).max(0.0);
            if self.fade_black <= 0.0 {
                self.fade_dir = 0;
            }
        }

        // Photosafe strobe decay (<= 3 Hz)
        self.strobe_cooldown = (self.strobe_cooldown - dt).max(0.0);
        self.strobe_flash = (self.strobe_flash - dt * 6.0).max(0.0);

        let dimmer = if self.blackout { 0.0 } else { self.master_dimmer };
        (dimmer, self.fade_black, self.strobe_flash)
    }

    pub fn trigger_strobe(&mut self) {
        if self.strobe_cooldown <= 0.0 {
            self.strobe_flash = 1.0;
            self.strobe_cooldown = 1.0 / 3.0; // Strictly capped at <= 3 Hz
        }
    }
}
