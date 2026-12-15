//! Built-in GPU HUD overlay: 5x7 bitmap font + instanced quads (never drawn in F12 captures).

use aether_audio::AudioState;
use bytemuck::{Pod, Zeroable};

use crate::params::{SceneId, SceneParams};
use crate::show::ShowController;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct HudGlobals {
    pub screen_size: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct HudQuad {
    pub rect: [f32; 4],
    pub color: [f32; 4],
    pub glyph_data: [u32; 4],
}

pub struct HudBuilder {
    pub quads: Vec<HudQuad>,
}

impl HudBuilder {
    pub fn new() -> Self {
        Self {
            quads: Vec::with_capacity(1024),
        }
    }

    pub fn build(
        &mut self,
        width: f32,
        height: f32,
        fps: f32,
        frame_ms: f32,
        scene: SceneId,
        params: &SceneParams,
        selected_param: usize,
        audio: &AudioState,
        show: &ShowController,
        shader_error: Option<&str>,
        status_msg: Option<&str>,
    ) {
        self.quads.clear();
        let pad = 16.0;
        let panel_w = 340.0;
        let panel_h = 330.0;

        // Translucent dark slate backdrop
        self.push_rect(pad, pad, panel_w, panel_h, [0.02, 0.02, 0.03, 0.78]);
        // Accent left bar
        let accent = [params.color_accent[0], params.color_accent[1], params.color_accent[2], 0.95];
        self.push_rect(pad, pad, 3.0, panel_h, accent);

        let mut y = pad + 12.0;
        let x = pad + 14.0;
        let scale = 2.0;

        self.push_text(x, y, scale, [0.95, 0.95, 0.96, 1.0], &format!("AETHER V4  [{}]", scene.label()));
        y += 20.0;

        let fps_col = if fps >= 58.0 { [0.55, 0.95, 0.65, 1.0] } else { [1.0, 0.45, 0.35, 1.0] };
        self.push_text(x, y, scale, fps_col, &format!("{fps:5.1} FPS  ({frame_ms:4.1} MS)"));
        y += 20.0;

        let mode_str = if audio.fake_mode { "FAKE 128" } else { "LIVE" };
        let ov_str = if audio.section_override.is_some() { "*" } else { "" };
        let hold_str = if audio.section_held { " HOLD" } else { "" };
        self.push_text(
            x,
            y,
            scale,
            [0.85, 0.87, 0.90, 1.0],
            &format!("BPM {:5.1}  BAR {:03}  {}{}{}", audio.bpm, audio.bar_count, audio.section.as_str(), ov_str, hold_str),
        );
        y += 18.0;
        self.push_text(
            x,
            y,
            scale,
            [0.65, 0.68, 0.72, 1.0],
            &format!("AUDIO: {}  DIM {:3.0}%", mode_str, show.master_dimmer * 100.0),
        );
        y += 22.0;

        // Envelope bars
        let envs = [
            ("KICK", audio.kick_env, accent),
            ("BASS", audio.bass_env, [0.95, 0.70, 0.35, 1.0]),
            ("VOCL", audio.vocal_env, [0.85, 0.88, 0.94, 1.0]),
            ("ENRG", audio.energy, [0.65, 0.90, 0.78, 1.0]),
        ];
        for (lbl, val, col) in envs {
            self.push_text(x, y + 1.0, 1.5, [0.75, 0.78, 0.82, 1.0], lbl);
            self.push_rect(x + 48.0, y + 2.0, 250.0, 8.0, [0.10, 0.11, 0.13, 0.9]);
            self.push_rect(x + 48.0, y + 2.0, 250.0 * val.clamp(0.0, 1.0), 8.0, col);
            y += 16.0;
        }
        y += 10.0;

        self.push_text(x, y, 1.5, [0.65, 0.68, 0.72, 1.0], "PARAMS (UP/DN SELECT, LT/RT EDIT, S SAVE)");
        y += 16.0;

        for i in 0..SceneParams::param_count() {
            let (name, val) = params.param_info(i);
            let is_sel = i == selected_param;
            let prefix = if is_sel { ">" } else { " " };
            let col = if is_sel { accent } else { [0.78, 0.80, 0.84, 1.0] };
            self.push_text(x, y, 1.5, col, &format!("{prefix} {name:<16} {val:5.3}"));
            y += 15.0;
        }

        // Bottom status / controls bar
        let bar_y = height - 34.0;
        self.push_rect(pad, bar_y, (width - pad * 2.0).max(200.0), 24.0, [0.02, 0.02, 0.03, 0.72]);
        self.push_text(
            pad + 10.0,
            bar_y + 6.0,
            1.5,
            [0.72, 0.75, 0.80, 1.0],
            "1-4 SCENE  SPACE LOCK  F1-F4 SECTION  F5 AUTO  T TAP  B BLACKOUT  F11 REF  F12 SNAP  H HUD",
        );

        if let Some(err) = shader_error {
            let ey = pad + panel_h + 10.0;
            self.push_rect(pad, ey, (width - pad * 2.0).min(820.0), 36.0, [0.45, 0.05, 0.05, 0.92]);
            let short_err: String = err.chars().take(90).collect();
            self.push_text(pad + 10.0, ey + 10.0, 1.5, [1.0, 0.85, 0.85, 1.0], &format!("SHADER ERR: {}", short_err.to_ascii_uppercase()));
        } else if let Some(msg) = status_msg {
            let sy = pad + panel_h + 10.0;
            self.push_rect(pad, sy, 420.0, 28.0, [0.04, 0.14, 0.08, 0.88]);
            self.push_text(pad + 10.0, sy + 8.0, 1.5, [0.80, 1.0, 0.85, 1.0], &msg.to_ascii_uppercase());
        }
    }

    fn push_rect(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.quads.push(HudQuad {
            rect: [x, y, w, h],
            color,
            glyph_data: [0, 0, 0, 0],
        });
    }

    fn push_text(&mut self, x: f32, y: f32, scale: f32, color: [f32; 4], text: &str) {
        let cw = 5.0 * scale;
        let ch = 7.0 * scale;
        let step = 6.0 * scale;
        for (i, ch_in) in text.chars().enumerate() {
            if ch_in == ' ' {
                continue;
            }
            let (lo, hi) = glyph_5x7(ch_in);
            if lo == 0 && hi == 0 {
                continue;
            }
            self.quads.push(HudQuad {
                rect: [x + i as f32 * step, y, cw, ch],
                color,
                glyph_data: [lo, hi, 1, 0],
            });
        }
    }
}

/// Encodes a 5x7 ASCII glyph into `(lo_20_bits, hi_15_bits)` row-major.
fn glyph_5x7(c: char) -> (u32, u32) {
    let rows: [u8; 7] = match c.to_ascii_uppercase() {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b01000],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '>' => [0b10000, 0b01000, 0b00100, 0b00010, 0b00100, 0b01000, 0b10000],
        '%' => [0b11001, 0b11010, 0b00010, 0b00100, 0b01000, 0b01011, 0b10011],
        '*' => [0b00100, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00100],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        _ => [0; 7],
    };

    let mut bits = 0u64;
    for (r, &row) in rows.iter().enumerate() {
        // Reverse bit order so bit 0 of row = x=0 (leftmost pixel)
        let mut rev = 0u64;
        for c in 0..5 {
            if (row >> (4 - c)) & 1 != 0 {
                rev |= 1 << c;
            }
        }
        bits |= rev << (r * 5);
    }
    let lo = (bits & ((1 << 20) - 1)) as u32;
    let hi = (bits >> 20) as u32;
    (lo, hi)
}
