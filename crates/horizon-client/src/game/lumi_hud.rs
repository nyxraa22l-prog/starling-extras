//! LumiNyx HUD: FPS, CPS, keystrokes, coordinates and potion effects, drawn by the client itself.
//! Each one is switched from the hub's Mods tab (`android_mod_cfg`).
use super::Game;
use horizon_client::{
    android_mod_cfg,
    extras::Corner,
    extras_hud::{Corners, draw_lines},
    hud::HudBatch,
    lang,
};
use std::cell::Cell;

const K_W: u16 = 1;
const K_A: u16 = 2;
const K_S: u16 = 4;
const K_D: u16 = 8;
const K_SPACE: u16 = 16;
const K_LEFT: u16 = 32;
const K_RIGHT: u16 = 64;

thread_local! {
    static HELD: Cell<u16> = const { Cell::new(0) };
}

/// Remembers which movement keys and mouse buttons are down (called for every key event).
pub(super) fn track(key: &str, pressed: bool) {
    let bit = match key {
        "key.keyboard.w" => K_W,
        "key.keyboard.a" => K_A,
        "key.keyboard.s" => K_S,
        "key.keyboard.d" => K_D,
        "key.keyboard.space" => K_SPACE,
        "key.mouse.left" => K_LEFT,
        "key.mouse.right" => K_RIGHT,
        _ => return,
    };
    HELD.set(if pressed {
        HELD.get() | bit
    } else {
        HELD.get() & !bit
    });
}

fn roman(n: i64) -> String {
    match n {
        1 => "I".into(),
        2 => "II".into(),
        3 => "III".into(),
        4 => "IV".into(),
        5 => "V".into(),
        6 => "VI".into(),
        7 => "VII".into(),
        8 => "VIII".into(),
        9 => "IX".into(),
        10 => "X".into(),
        _ => n.to_string(),
    }
}

fn clock(ticks: i64) -> String {
    if ticks < 0 {
        return "inf".into();
    }
    let s = ticks / 20;
    format!("{}:{:02}", s / 60, s % 60)
}

fn facing(yaw: f32) -> &'static str {
    match ((yaw / 90.0).round() as i32).rem_euclid(4) {
        0 => "South (+Z)",
        1 => "West (-X)",
        2 => "North (-Z)",
        _ => "East (+X)",
    }
}

impl Game<'_> {
    /// Draws the LumiNyx HUD boxes the player switched on.
    pub(super) fn draw_lumi_hud(&mut self, batch: &mut HudBatch, corners: &mut Corners) {
        if !self.native_window() || !self.native_playing() {
            return;
        }
        let on = |i: usize| android_mod_cfg::is_on(i);
        let (fps_on, cps_on, keys_on, pos_on, fx_on) = (on(0), on(1), on(2), on(3), on(4));
        if !(fps_on || cps_on || keys_on || pos_on || fx_on) {
            return;
        }

        if self.native_corner_shown(Corner::TopLeft) {
            let mut text: Vec<String> = Vec::new();
            if fps_on {
                let (fps, _, _) = self.frame_reading();
                text.push(format!("FPS: {fps}"));
            }
            if cps_on {
                let ((l, r), _) = self.mouse_reading();
                text.push(format!("CPS: {l} | {r}"));
            }
            if pos_on && let Some(p) = self.native_player() {
                text.push(format!("XYZ: {:.1} / {:.1} / {:.1}", p.x, p.y, p.z));
                text.push(format!("Facing: {}", facing(p.yaw)));
            }
            let lines: Vec<(&str, u32)> = text.iter().map(|t| (t.as_str(), 0xFFFFFF)).collect();
            draw_lines(batch, &self.gui.atlas, corners, Corner::TopLeft, &lines);
        }

        if fx_on && self.native_corner_shown(Corner::TopRight) {
            let mut text: Vec<(String, u32)> = Vec::new();
            for e in &self.potions.effects.list {
                let id: &str = e.id;
                let short = id.rsplit(':').next().unwrap_or(id);
                let mut name = format!("{}", lang::get(&format!("effect.minecraft.{short}")));
                let amp = e.amplifier as i64;
                if amp > 0 {
                    name = format!("{name} {}", roman(amp + 1));
                }
                let dur = e.duration as i64;
                let color = if (0..200).contains(&dur) {
                    0xFF5555
                } else {
                    0xFFFFFF
                };
                text.push((format!("{name} {}", clock(dur)), color));
            }
            let lines: Vec<(&str, u32)> = text.iter().map(|(t, c)| (t.as_str(), *c)).collect();
            draw_lines(batch, &self.gui.atlas, corners, Corner::TopRight, &lines);
        }

        if keys_on && self.native_corner_shown(Corner::BottomLeft) {
            let held = HELD.get();
            let (cell, gap) = (14.0_f32, 1.0_f32);
            let w = cell * 3.0 + gap * 2.0;
            let h = cell * 2.0 + gap * 2.0 + 10.0 + gap + 12.0;
            let (x0, y0) = corners.place(Corner::BottomLeft, w, h);
            let step = cell + gap;
            let mut key = |rect: [f32; 4], label: &str, bit: u16| {
                let down = held & bit != 0;
                self.native_fill(batch, rect, if down { 0xC0FF_FFFF } else { 0x9000_0000 });
                let tw = self.native_text_width(label);
                let tx = rect[0] + (rect[2] - tw) / 2.0;
                let ty = rect[1] + (rect[3] - 8.0) / 2.0;
                self.native_text(
                    batch,
                    label,
                    [tx, ty],
                    if down { 0x000000 } else { 0xFFFFFF },
                    !down,
                );
            };
            key([x0 + step, y0, cell, cell], "W", K_W);
            key([x0, y0 + step, cell, cell], "A", K_A);
            key([x0 + step, y0 + step, cell, cell], "S", K_S);
            key([x0 + step * 2.0, y0 + step, cell, cell], "D", K_D);
            key([x0, y0 + step * 2.0, w, 10.0], "SPACE", K_SPACE);
            let by = y0 + step * 2.0 + 10.0 + gap;
            let half = (w - gap) / 2.0;
            key([x0, by, half, 12.0], "LMB", K_LEFT);
            key([x0 + half + gap, by, half, 12.0], "RMB", K_RIGHT);
        }
    }
}
