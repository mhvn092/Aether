//! Musical section detector (Intro / Build / Drop / Break) per Spec Section 5.2.
//! Enforces bar-boundary changes, 4-bar hysteresis (except Drop interrupting Build),
//! and manual override priority.

use crate::dsp::follow_envelope;
use crate::Section;

#[derive(Debug, Clone, Copy)]
pub struct SectionOutput {
    pub section: Section,
    pub weights: [f32; 4],
}

pub struct SectionDetector {
    current: Section,
    weights: [f32; 4],
    override_sec: Option<Section>,
    held: bool,

    bars_in_section: u32,
    bars_without_kick: u32,
    bars_rising_energy: u32,
    bars_falling_energy: u32,
    prev_bar_energy: f32,
    bar_kicks: u32,
    bar_hats_snares: u32,
    total_bars: u32,
    had_drop_yet: bool,
}

impl SectionDetector {
    pub fn new() -> Self {
        Self {
            current: Section::Intro,
            weights: [1.0, 0.0, 0.0, 0.0],
            override_sec: None,
            held: false,
            bars_in_section: 0,
            bars_without_kick: 0,
            bars_rising_energy: 0,
            bars_falling_energy: 0,
            prev_bar_energy: 0.0,
            bar_kicks: 0,
            bar_hats_snares: 0,
            total_bars: 0,
            had_drop_yet: false,
        }
    }

    pub fn force(&mut self, s: Section) {
        self.override_sec = Some(s);
        self.current = s;
        self.bars_in_section = 0;
    }

    pub fn toggle_hold(&mut self) {
        self.held = !self.held;
    }

    pub fn clear_override(&mut self) {
        self.override_sec = None;
        self.held = false;
    }

    pub fn override_section(&self) -> Option<Section> {
        self.override_sec
    }

    pub fn is_held(&self) -> bool {
        self.held
    }

    pub fn update(
        &mut self,
        dt: f32,
        energy: f32,
        kick_hit: bool,
        snare_hit: bool,
        hat_hit: bool,
        bar_boundary: bool,
        _bar_count: u32,
    ) -> SectionOutput {
        if kick_hit {
            self.bar_kicks += 1;
        }
        if snare_hit || hat_hit {
            self.bar_hats_snares += 1;
        }

        if let Some(ov) = self.override_sec {
            self.current = ov;
        } else if bar_boundary && !self.held {
            self.total_bars += 1;
            self.bars_in_section += 1;

            let kicks_present = self.bar_kicks >= 2;
            if kicks_present {
                self.bars_without_kick = 0;
            } else {
                self.bars_without_kick += 1;
            }

            let d_energy = energy - self.prev_bar_energy;
            if d_energy > 0.025 {
                self.bars_rising_energy += 1;
                self.bars_falling_energy = 0;
            } else if d_energy < -0.025 {
                self.bars_falling_energy += 1;
                self.bars_rising_energy = 0;
            } else {
                self.bars_rising_energy = 0;
                self.bars_falling_energy = 0;
            }

            let drop_trigger = d_energy > 0.35 && kicks_present;
            let break_trigger = self.bars_without_kick >= 2 && (d_energy < 0.0 || self.bars_falling_energy >= 1);
            let build_trigger = self.bars_rising_energy >= 4
                || (self.bar_hats_snares >= 6 && !kicks_present);

            let can_switch = self.bars_in_section >= 4
                || (self.current == Section::Build && drop_trigger);

            if can_switch {
                let next = if drop_trigger {
                    self.had_drop_yet = true;
                    Section::Drop
                } else if break_trigger && self.had_drop_yet {
                    Section::Break
                } else if build_trigger {
                    Section::Build
                } else if !self.had_drop_yet && self.total_bars < 16 && !kicks_present {
                    Section::Intro
                } else if kicks_present && energy > 0.55 {
                    self.had_drop_yet = true;
                    Section::Drop
                } else {
                    self.current
                };

                if next != self.current {
                    self.current = next;
                    self.bars_in_section = 0;
                    self.bars_rising_energy = 0;
                    self.bars_falling_energy = 0;
                }
            }

            self.prev_bar_energy = energy;
            self.bar_kicks = 0;
            self.bar_hats_snares = 0;
        }

        // Smooth crossfade weights so visual transitions breathe smoothly
        for (i, w) in self.weights.iter_mut().enumerate() {
            let target = if i == self.current as usize { 1.0 } else { 0.0 };
            let tc = if self.current == Section::Drop { 0.12 } else { 0.65 };
            *w = follow_envelope(*w, target, dt, tc, tc);
        }

        SectionOutput {
            section: self.current,
            weights: self.weights,
        }
    }
}
