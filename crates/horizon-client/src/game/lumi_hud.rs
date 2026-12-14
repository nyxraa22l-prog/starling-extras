//! LumiNyx HUD: FPS, CPS, keystrokes, coordinates, effects, ping, clock, memory, item count,
//! speed, armour durability and a crosshair, drawn by the client itself. The hub's Mods tab switches each box on and moves it
//! (`android_mod_cfg`).
use super::Game;
use horizon_client::{android_mod_cfg, extras::Corner, extras_hud::Corners, hud::HudBatch, lang};
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};

const K_W: u16 = 1;
const K_A: u16 = 2;
const K_S: u16 = 4;
const K_D: u16 = 8;
const K_SPACE: u16 = 16;
const K_LEFT: u16 = 32;
const K_RIGHT: u16 = 64;

const WHITE: u32 = 0xFFFFFF;
const WARN: u32 = 0xFF5555;
const BACKGROUND: u32 = 0x7800_0000;

thread_local! {
    /// The screen last drawn and when it changed, for the fade-in of a new one.
    static SCREEN_AT: RefCell<Option<(super::Screen, bool, Instant)>> = const { RefCell::new(None) };
    static HELD: Cell<u16> = const { Cell::new(0) };
    static STARTED: Cell<Option<Instant>> = const { Cell::new(None) };
    /// Memory (MB) and ping (ms) are read about once a second.
    static SLOW: RefCell<Slow> = const { RefCell::new(Slow { at: None, mem: None, ping: None }) };
    /// Last position and when it was taken, and the speed measured from it.
    static MOVED: RefCell<Moved> = const { RefCell::new(Moved { at: None, pos: [0.0; 3], speed: 0.0 }) };
}

struct Slow {
    at: Option<Instant>,
    mem: Option<u32>,
    ping: Option<i32>,
}

struct Moved {
    at: Option<Instant>,
    pos: [f64; 3],
    speed: f64,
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

fn facing(yaw: f32, id: bool) -> &'static str {
    match ((yaw / 90.0).round() as i32).rem_euclid(4) {
        0 => {
            if id {
                "Selatan (+Z)"
            } else {
                "South (+Z)"
            }
        }
        1 => {
            if id {
                "Barat (-X)"
            } else {
                "West (-X)"
            }
        }
        2 => {
            if id {
                "Utara (-Z)"
            } else {
                "North (-Z)"
            }
        }
        _ => {
            if id {
                "Timur (+X)"
            } else {
                "East (+X)"
            }
        }
    }
}

/// The game's day time (0 is 06:00) as hours and minutes.
fn day_clock(ticks: i64) -> (i64, i64) {
    let day = ticks.rem_euclid(24000);
    ((day / 1000 + 6) % 24, (day % 1000) * 60 / 1000)
}

fn resident_mb() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some((kb / 1024) as u32)
}

/// A box of text lines, `(text, 0xRRGGBB)` each.
type Lines = Vec<(String, u32)>;

impl Game<'_> {
    /// Draws the LumiNyx HUD boxes the player switched on.
    pub(super) fn draw_lumi_hud(&mut self, batch: &mut HudBatch, corners: &mut Corners) {
        if !self.native_window() || !self.native_playing() {
            return;
        }
        if STARTED.get().is_none() {
            STARTED.set(Some(Instant::now()));
        }
        let on: [bool; 12] = std::array::from_fn(android_mod_cfg::is_on);
        horizon_client::hud_layout::set_custom_crosshair(on[android_mod_cfg::CROSSHAIR]);
        if !on.iter().any(|b| *b) {
            return;
        }
        let id = android_mod_cfg::is_indonesian();
        let tl = Corner::TopLeft;

        if on[0] {
            let (fps, _, _) = self.frame_reading();
            self.lumi_box(batch, corners, tl, 0, &[(format!("FPS: {fps}"), WHITE)]);
        }
        if on[1] {
            let ((l, r), _) = self.mouse_reading();
            self.lumi_box(batch, corners, tl, 1, &[(format!("CPS: {l} | {r}"), WHITE)]);
        }
        if on[3]
            && let Some(p) = self.native_player()
        {
            let lines = [
                (format!("XYZ: {:.1} / {:.1} / {:.1}", p.x, p.y, p.z), WHITE),
                (
                    format!(
                        "{}: {}",
                        if id { "Arah" } else { "Facing" },
                        facing(p.yaw, id)
                    ),
                    WHITE,
                ),
            ];
            self.lumi_box(batch, corners, tl, 3, &lines);
        }
        if on[5] {
            let text = self.lumi_ping(id);
            self.lumi_box(batch, corners, tl, 5, &[(text, WHITE)]);
        }
        if on[6] {
            let mins = STARTED.get().map_or(0, |t| t.elapsed().as_secs() / 60);
            let (h, m) = day_clock(self.world.day_time);
            let lines = [
                (
                    format!(
                        "{}: {}",
                        if id { "Jam" } else { "Time" },
                        chrono::Local::now().format("%H:%M")
                    ),
                    WHITE,
                ),
                (
                    format!(
                        "{}: {h:02}:{m:02}",
                        if id { "Jam game" } else { "Game time" }
                    ),
                    WHITE,
                ),
                (
                    format!("{}: {mins} {}", if id { "Main" } else { "Played" }, "min"),
                    WHITE,
                ),
            ];
            self.lumi_box(batch, corners, tl, 6, &lines);
        }
        if on[7] {
            let mem = SLOW.with_borrow_mut(|s| {
                slow_refresh(s);
                s.mem
            });
            let text = match mem {
                Some(mb) => format!("{}: {mb} MB", if id { "Memori" } else { "Memory" }),
                None => format!("{}: -", if id { "Memori" } else { "Memory" }),
            };
            self.lumi_box(batch, corners, tl, 7, &[(text, WHITE)]);
        }
        if on[10] {
            let id = android_mod_cfg::is_indonesian();
            let names = if id {
                ["Helm", "Baju", "Celana", "Sepatu"]
            } else {
                ["Head", "Chest", "Legs", "Feet"]
            };
            let mut lines: Lines = Vec::new();
            for (name, piece) in names.iter().zip(&self.armor) {
                let Some(stack) = piece else { continue };
                let max = self.items().get(&stack.item).map_or(0, |i| i.max_damage);
                if max == 0 {
                    continue;
                }
                let left = max.saturating_sub(stack.damage) * 100 / max;
                lines.push((
                    format!("{name}: {left}%"),
                    if left < 20 { WARN } else { WHITE },
                ));
            }
            self.lumi_box(batch, corners, tl, 10, &lines);
        }
        if on[11] {
            self.lumi_crosshair(batch);
        }
        if on[9] {
            let speed = self.lumi_speed();
            let unit = if id { "blok/dtk" } else { "blocks/s" };
            let text = format!(
                "{}: {speed:.1} {unit}",
                if id { "Kecepatan" } else { "Speed" }
            );
            self.lumi_box(batch, corners, tl, 9, &[(text, WHITE)]);
        }
        if on[8]
            && let Some((item, _, _)) = self.native_held()
        {
            let total = self.native_count_items(&item);
            let short = item.rsplit(':').next().unwrap_or(&item).to_string();
            let mut name = format!("{}", lang::get(&format!("item.minecraft.{short}")));
            if name.starts_with("item.minecraft.") {
                name = format!("{}", lang::get(&format!("block.minecraft.{short}")));
            }
            if name.starts_with("block.minecraft.") {
                name = short;
            }
            self.lumi_box(
                batch,
                corners,
                tl,
                8,
                &[(format!("{name}: {total}"), WHITE)],
            );
        }
        if on[4] {
            let mut lines: Lines = Vec::new();
            for e in &self.potions.effects.list {
                let eid: &str = e.id;
                let short = eid.rsplit(':').next().unwrap_or(eid);
                let mut name = format!("{}", lang::get(&format!("effect.minecraft.{short}")));
                let amp = e.amplifier as i64;
                if amp > 0 {
                    name = format!("{name} {}", roman(amp + 1));
                }
                let dur = e.duration as i64;
                let color = if (0..200).contains(&dur) { WARN } else { WHITE };
                lines.push((format!("{name} {}", clock(dur)), color));
            }
            self.lumi_box(batch, corners, Corner::TopRight, 4, &lines);
        }
        if on[2] {
            self.lumi_keys(batch, corners);
        }
    }

    /// Ping to the server (read about once a second), or "local" in a single-player world.
    fn lumi_ping(&mut self, id: bool) -> String {
        let label = "Ping";
        if self.has_singleplayer_server() {
            return format!("{label}: {}", if id { "lokal" } else { "local" });
        }
        let due = SLOW.with_borrow(|s| s.at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)));
        if due {
            let own = self.own_profile_name();
            let ms = self.remote_tab_players().and_then(|(players, _, _)| {
                players
                    .iter()
                    .find(|p| p.name == own)
                    .map(|p| p.latency)
                    .filter(|ms| *ms >= 0)
            });
            SLOW.with_borrow_mut(|s| {
                s.ping = ms;
                slow_refresh(s);
            });
        }
        match SLOW.with_borrow(|s| s.ping) {
            Some(ms) => format!("{label}: {ms} ms"),
            None => format!("{label}: -"),
        }
    }

    /// The player's horizontal speed in blocks per second, measured every quarter second.
    /// A new screen (pause, options, inventory, back to the game) fades in from dark.
    #[cfg(target_os = "android")]
    pub(super) fn draw_screen_fade(&self, batch: &mut HudBatch) {
        use horizon_client::android_control_theme::motion;
        if motion::game_animations_disabled() || !horizon_client::lumi_title::enabled() {
            return;
        }
        let now = (self.screen, self.title.is_some());
        let started = SCREEN_AT.with_borrow_mut(|s| match *s {
            Some((screen, title, at)) if (screen, title) == now => at,
            _ => {
                let at = Instant::now();
                *s = Some((now.0, now.1, at));
                at
            }
        });
        const FADE: f32 = 0.18;
        let t = started.elapsed().as_secs_f32() / FADE;
        if t >= 1.0 {
            return;
        }
        let alpha = (0.6 * (1.0 - motion::ease_out_cubic(t)) * 255.0) as u32;
        let (w, h) = (batch.width, batch.height);
        self.native_fill(batch, [0.0, 0.0, w, h], alpha << 24);
    }

    #[cfg(not(target_os = "android"))]
    pub(super) fn draw_screen_fade(&self, _batch: &mut HudBatch) {}

    /// The crosshair in the middle of the screen: shape `style % 4`, colour `style / 4`.
    fn lumi_crosshair(&self, batch: &mut HudBatch) {
        let style = android_mod_cfg::crosshair_style();
        let rgb = [0xFFFFFF, 0x22D3EE, 0xF87171][usize::from(style / 4)];
        let argb = 0xFF00_0000 | rgb;
        let ox = ((batch.width - 1.0) / 2.0).trunc();
        let oy = ((batch.height - 1.0) / 2.0).trunc();
        let rects: &[[f32; 4]] = match style % 4 {
            0 => &[
                [0.0, -6.0, 1.0, 4.0],
                [0.0, 3.0, 1.0, 4.0],
                [-6.0, 0.0, 4.0, 1.0],
                [3.0, 0.0, 4.0, 1.0],
            ],
            1 => &[[-1.0, -1.0, 3.0, 3.0]],
            2 => &[
                [-2.0, -4.0, 5.0, 1.0],
                [-2.0, 4.0, 5.0, 1.0],
                [-4.0, -2.0, 1.0, 5.0],
                [4.0, -2.0, 1.0, 5.0],
                [-3.0, -3.0, 1.0, 1.0],
                [3.0, -3.0, 1.0, 1.0],
                [-3.0, 3.0, 1.0, 1.0],
                [3.0, 3.0, 1.0, 1.0],
            ],
            _ => &[
                [-1.0, -7.0, 3.0, 4.0],
                [-1.0, 4.0, 3.0, 4.0],
                [-7.0, -1.0, 4.0, 3.0],
                [4.0, -1.0, 4.0, 3.0],
            ],
        };
        for [dx, dy, w, h] in rects {
            self.native_fill(batch, [ox + dx, oy + dy, *w, *h], argb);
        }
    }

    fn lumi_speed(&self) -> f64 {
        let Some(p) = self.native_player() else {
            return 0.0;
        };
        MOVED.with_borrow_mut(|m| {
            let now = Instant::now();
            match m.at {
                Some(t) if t.elapsed() >= Duration::from_millis(250) => {
                    let dt = t.elapsed().as_secs_f64();
                    let (dx, dz) = (p.x - m.pos[0], p.z - m.pos[2]);
                    let moved = (dx * dx + dz * dz).sqrt();
                    // A teleport or a respawn is not speed.
                    m.speed = if moved > 40.0 { 0.0 } else { moved / dt };
                    m.at = Some(now);
                    m.pos = [p.x, p.y, p.z];
                }
                None => {
                    m.at = Some(now);
                    m.pos = [p.x, p.y, p.z];
                }
                _ => {}
            }
            m.speed
        })
    }

    /// One text box for feature `i`: starts where `corners` puts it, then moves by the player's
    /// offset and stays on screen.
    fn lumi_box(
        &self,
        batch: &mut HudBatch,
        corners: &mut Corners,
        corner: Corner,
        i: usize,
        lines: &[(String, u32)],
    ) {
        if lines.is_empty() || !self.native_corner_shown(corner) {
            return;
        }
        let w = lines
            .iter()
            .map(|(t, _)| self.native_text_width(t))
            .fold(0.0, f32::max)
            + 4.0;
        let h = 10.0 * lines.len() as f32 + 2.0;
        let (x, y) = self.lumi_place(batch, corners, corner, i, w, h);
        self.native_fill(batch, [x, y, w, h], BACKGROUND);
        for (n, (text, color)) in lines.iter().enumerate() {
            self.native_text(
                batch,
                text,
                [x + 2.0, y + 2.0 + 10.0 * n as f32],
                *color,
                true,
            );
        }
    }

    fn lumi_place(
        &self,
        batch: &HudBatch,
        corners: &mut Corners,
        corner: Corner,
        i: usize,
        w: f32,
        h: f32,
    ) -> (f32, f32) {
        let (x, y) = corners.place(corner, w, h);
        let (dx, dy) = android_mod_cfg::offset(i);
        let x = (x + dx as f32).clamp(0.0, (batch.width - w).max(0.0));
        let y = (y + dy as f32).clamp(0.0, (batch.height - h).max(0.0));
        (x, y)
    }

    /// W A S D, space and the two mouse buttons, lit while held.
    fn lumi_keys(&self, batch: &mut HudBatch, corners: &mut Corners) {
        if !self.native_corner_shown(Corner::BottomLeft) {
            return;
        }
        let held = HELD.get();
        let (cell, gap) = (14.0_f32, 1.0_f32);
        let w = cell * 3.0 + gap * 2.0;
        let h = cell * 2.0 + gap * 2.0 + 10.0 + gap + 12.0;
        let (x0, y0) = self.lumi_place(batch, corners, Corner::BottomLeft, 2, w, h);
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
                if down { 0x000000 } else { WHITE },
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

/// Reads the memory use again when a second has passed.
fn slow_refresh(s: &mut Slow) {
    if s.at.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        s.mem = resident_mb();
        s.at = Some(Instant::now());
    }
}
