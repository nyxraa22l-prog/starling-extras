//! The LumiNyx title screen: a night sky with aurora and stars, a glass card with the logo and
//! the menu buttons as glass pills. Everything is drawn by code (no resource pack), in GUI units
//! for the layout and in dp for the drawing.
use crate::android_control_theme::{Face, Ui, color};

/// Whether the title uses this look: on a phone only.
pub fn enabled() -> bool {
    let on = cfg!(target_os = "android");
    if on {
        init();
    }
    on
}

/// Once: every full-screen menu gets the code-drawn sky and every button turns to glass.
fn init() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        crate::ui::set_glass_buttons(true);
        crate::ui::set_menu_background_hook(menu_background);
    });
}

/// Seconds for the sky's motion (0 when the launcher animations are off).
pub fn time() -> f32 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    if crate::android_control_theme::motion::launcher_animations_disabled() {
        return 0.0;
    }
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f32()
}

/// The menu background hook: the sky over a screen of `size` GUI units.
fn menu_background(
    batch: &mut crate::hud::HudBatch,
    atlas: &crate::hud::HudAtlas,
    _size: [f32; 2],
) {
    let mut ui = Ui::mobile(atlas, batch, (-1.0, -1.0));
    draw_sky(&mut ui, time());
}

/// The glass card at the left, in GUI units.
pub fn card(w: f32, h: f32) -> [f32; 4] {
    let cw = (w * 0.44).clamp(150.0, 220.0);
    [8.0, 8.0, cw, (h - 16.0).max(60.0)]
}

/// Where each main-menu button sits, in GUI units: `(id, [x, y, w, h])`, buttons 20 high.
/// Ids: 1 singleplayer, 4 multiplayer, 3 settings, 2 quit, 5/6/7 icon buttons, 8 account,
/// 11 language.
pub fn layout(w: f32, h: f32, account: bool) -> Vec<(u8, [f32; 4])> {
    let c = card(w, h);
    let (bx, bw) = (c[0] + 14.0, c[2] - 28.0);
    let y0 = c[1] + 58.0;
    let half = ((bw - 4.0) * 0.5).floor();
    let mut out = vec![
        (1, [bx, y0, bw, 20.0]),
        (4, [bx, y0 + 24.0, bw, 20.0]),
        (3, [bx, y0 + 48.0, half, 20.0]),
        (2, [bx + half + 4.0, y0 + 48.0, half, 20.0]),
    ];
    for (i, id) in [5u8, 6, 7].into_iter().enumerate() {
        out.push((id, [bx + i as f32 * 24.0, y0 + 72.0, 20.0, 20.0]));
    }
    out.push((12, [bx + 72.0, y0 + 72.0, bw - 72.0, 20.0]));
    let mut right = w - 8.0;
    if account {
        out.push((8, [right - 72.0, 6.0, 72.0, 20.0]));
        right -= 76.0;
    }
    out.push((11, [right - 44.0, 6.0, 44.0, 20.0]));
    out
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32);
        (x + (y - x) * t).round() as u32
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// The logo's color at `u` (0 top left, 1 bottom right).
fn logo_color(u: f32) -> u32 {
    if u < 0.5 {
        mix(0x9BF6FF, 0x00E5FF, u * 2.0)
    } else {
        mix(0x00E5FF, 0x1E88FF, (u - 0.5) * 2.0)
    }
}

/// Runs of the logo's pixel grid at `alpha`, `width` dp wide; spans near `band` (0 left to 1
/// right, below -5 for none) turn toward white, so a shimmer stays inside the logo's shape.
fn draw_runs(
    ui: &mut Ui<'_>,
    (x, y, width): (f32, f32, f32),
    (runs, gw, gh): (&[(u16, u16, u16, u32)], u16, u16),
    alpha: f32,
    band: f32,
) {
    let px = width / gw as f32;
    for &(rx, ry, len, c) in runs {
        let a = ((c >> 24) as f32 * alpha.clamp(0.0, 1.0)) as u8;
        let mut rgb = c & 0x00FF_FFFF;
        if band > -5.0 {
            let d =
                (rx as f32 + len as f32 * 0.5) / gw as f32 * 0.85 + ry as f32 / gh as f32 * 0.15;
            let glow = (1.0 - (d - band).abs() / 0.16).max(0.0);
            if glow > 0.0 {
                rgb = mix(rgb, 0xFFFFFF, glow * 0.85);
            }
        }
        ui.fill(
            x + rx as f32 * px,
            y + ry as f32 * px,
            len as f32 * px + 0.3,
            px + 0.3,
            color::hex(rgb, a),
        );
    }
}

/// The logo for the menu card: its left edge at `x`, its top at `y`, `width` dp wide, with a
/// white sweep crossing it now and then.
pub fn draw_logo(ui: &mut Ui<'_>, x: f32, y: f32, width: f32) {
    use crate::lumi_logo::{SMALL, SMALL_H, SMALL_W};
    let t = time();
    let band = if t > 0.0 {
        (t % 6.0) / 1.4 * 1.5 - 0.35
    } else {
        -9.0
    };
    draw_runs(ui, (x, y, width), (SMALL, SMALL_W, SMALL_H), 1.0, band);
}

/// The logo's height in dp for `width` dp, at the menu card's resolution.
pub fn logo_height(width: f32) -> f32 {
    width * crate::lumi_logo::SMALL_H as f32 / crate::lumi_logo::SMALL_W as f32
}

/// A ridge of mountains: `(x, rise)` pairs, `x` a fraction of the screen width and `rise` how far
/// the ridge stands above the horizon, as a fraction of the screen height (negative is above).
const FAR: &[(f32, f32)] = &[
    (0.0, -0.03),
    (0.05, -0.07),
    (0.10, -0.04),
    (0.17, -0.09),
    (0.23, -0.05),
    (0.31, -0.08),
    (0.37, -0.04),
    (0.45, -0.10),
    (0.52, -0.05),
    (0.60, -0.08),
    (0.67, -0.04),
    (0.75, -0.09),
    (0.82, -0.05),
    (0.90, -0.07),
    (1.0, -0.03),
];
const MID: &[(f32, f32)] = &[
    (0.0, -0.015),
    (0.07, -0.045),
    (0.14, -0.02),
    (0.22, -0.05),
    (0.30, -0.02),
    (0.39, -0.045),
    (0.47, -0.015),
    (0.56, -0.05),
    (0.64, -0.02),
    (0.72, -0.045),
    (0.80, -0.015),
    (0.90, -0.04),
    (1.0, -0.01),
];
const NEAR: &[(f32, f32)] = &[
    (0.0, 0.0),
    (0.10, -0.02),
    (0.20, 0.0),
    (0.30, -0.025),
    (0.42, 0.005),
    (0.55, -0.02),
    (0.66, 0.0),
    (0.78, -0.03),
    (0.90, 0.0),
    (1.0, -0.015),
];

/// The aurora's colours, one after the other, round and round: it starts green.
const AURORA: [u32; 4] = [0x2BE8C0, 0x22D3EE, 0xA78BFA, 0xF472B6];

/// A layer of mountains standing on the horizon `horizon` dp down, dark to the bottom of the screen.
fn draw_ridge(ui: &mut Ui<'_>, ridge: &[(f32, f32)], horizon: f32, rgb: u32) {
    let (w, h) = (ui.w, ui.h);
    for pair in ridge.windows(2) {
        let ((x0, r0), (x1, r1)) = (pair[0], pair[1]);
        ui.fill_poly(
            [
                [x0 * w, horizon + r0 * h],
                [x1 * w, horizon + r1 * h],
                [x1 * w, h],
                [x0 * w, h],
            ],
            color::hex(rgb, 255),
        );
    }
}

/// The night sky, all drawn by code: black and starry, a bright aurora on the horizon with rays
/// that fade upwards, and small mountains in front of it. It covers the whole screen.
pub fn draw_sky(ui: &mut Ui<'_>, t: f32) {
    let (w, h) = (ui.w, ui.h);
    let horizon = h * 0.72;
    ui.fill_v(
        0.0,
        0.0,
        w,
        horizon + 1.0,
        color::hex(0x010208, 255),
        color::hex(0x03101A, 255),
    );
    ui.fill(0.0, horizon, w, h - horizon, color::hex(0x010305, 255));
    let mut seed: u32 = 0x9E37_79B9;
    for i in 0..70 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sx = (seed >> 8) as f32 / 16_777_216.0 * w;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sy = (seed >> 8) as f32 / 16_777_216.0 * horizon * 0.9;
        let twinkle = 0.5 + 0.5 * (t * (0.8 + (i % 5) as f32 * 0.3) + i as f32).sin();
        let size = if i % 9 == 0 { 2.2 } else { 1.2 };
        let rgb = if i % 4 == 0 { 0x9BF6FF } else { 0xFFFFFF };
        ui.fill(
            sx,
            sy,
            size,
            size,
            color::hex(rgb, (60.0 + 170.0 * twinkle) as u8),
        );
    }
    // The aurora glows and fades, and its colour moves on from green to cyan, purple and pink.
    let still = t == 0.0;
    let pulse = if still {
        0.85
    } else {
        0.45 + 0.55 * (0.5 - 0.5 * (t * std::f32::consts::TAU / 11.0).cos())
    };
    let pos = (t / 45.0 * 4.0).rem_euclid(4.0);
    let i = pos.floor() as usize % 4;
    let rgb = mix(AURORA[i], AURORA[(i + 1) % 4], pos.fract());
    let glow = h * 0.5;
    ui.fill_v(
        0.0,
        horizon - glow,
        w,
        glow,
        color::hex(rgb, 0),
        color::hex(rgb, (110.0 * pulse) as u8),
    );
    let band = h * 0.08;
    ui.fill_v(
        0.0,
        horizon - band,
        w,
        band + 1.0,
        color::hex(rgb, 0),
        color::hex(rgb, (210.0 * pulse) as u8),
    );
    // Rays: thin bars standing on the horizon, each its own height, flickering on its own.
    let step = 7.0;
    let mut x = 0.0;
    let mut n = 0u32;
    while x < w {
        let k = n.wrapping_mul(2_654_435_761) >> 8;
        let base = 0.10 + (k % 100) as f32 / 100.0 * 0.32;
        let flicker = if still {
            0.8
        } else {
            0.7 + 0.3 * (t * 0.5 + n as f32 * 1.7).sin()
        };
        let height = h * base * flicker;
        let width = [3.0, 4.0, 5.0][(k % 3) as usize];
        let alpha = ((70 + k % 60) as f32 * pulse) as u8;
        ui.fill_v(
            x,
            horizon - height,
            width,
            height,
            color::hex(rgb, 0),
            color::hex(rgb, alpha),
        );
        x += step;
        n += 1;
    }
    // Small mountains in front, lit a little by the aurora's colour.
    draw_ridge(ui, FAR, horizon, mix(0x02060A, rgb, 0.30));
    draw_ridge(ui, MID, horizon, mix(0x02060A, rgb, 0.10));
    draw_ridge(ui, NEAR, horizon, 0x010305);
}

/// Seconds the press of a button plays.
const PRESS_SECS: f32 = 0.32;

thread_local! {
    /// The button last pressed on the title and when.
    static PRESS: std::cell::Cell<Option<(u8, std::time::Instant)>> =
        const { std::cell::Cell::new(None) };
    /// The screen last drawn (a tag) and when it first showed.
    static SHOWN: std::cell::Cell<(u64, Option<std::time::Instant>)> =
        const { std::cell::Cell::new((0, None)) };
}

/// Button `id` of the main menu was pressed: its little animation starts.
pub fn pressed(id: u8) {
    PRESS.set(Some((id, std::time::Instant::now())));
}

/// How far the press animation of button `id` is, from 0 to 1, while it plays.
pub fn press_progress(id: u8) -> Option<f32> {
    if crate::android_control_theme::motion::launcher_animations_disabled()
        || crate::android_control_theme::motion::reduced_motion()
    {
        return None;
    }
    let (pressed_id, at) = PRESS.get()?;
    let p = at.elapsed().as_secs_f32() / PRESS_SECS;
    (pressed_id == id && p < 1.0).then_some(p)
}

/// How dark the veil over a screen is (0..=255): a screen that just opened fades in from dark.
/// `tag` names the screen; a new tag starts the fade.
pub fn fade_in_alpha(tag: u64) -> u8 {
    if crate::android_control_theme::motion::launcher_animations_disabled()
        || crate::android_control_theme::motion::reduced_motion()
    {
        return 0;
    }
    let (last, since) = SHOWN.get();
    let since = if last == tag && since.is_some() {
        since
    } else {
        let now = Some(std::time::Instant::now());
        SHOWN.set((tag, now));
        now
    };
    let p = since.map_or(1.0, |s| s.elapsed().as_secs_f32() / 0.28);
    if p >= 1.0 {
        return 0;
    }
    let left = 1.0 - crate::android_control_theme::motion::ease_out_cubic(p);
    (left * 200.0) as u8
}

/// The glass card, the logo, the name and the version, for a screen `w` by `h` GUI units.
pub fn draw_card(ui: &mut Ui<'_>, w: f32, h: f32) {
    let k = ui.from_gui(1.0);
    let c = card(w, h);
    let (cx, cy, cw, ch) = (c[0] * k, c[1] * k, c[2] * k, c[3] * k);
    ui.rounded(cx, cy, cw, ch, 16.0, color::hex(0xFFFFFF, 20));
    ui.border(cx, cy, cw, ch, 16.0, color::hex(0xFFFFFF, 56));
    let logo_w = 34.0;
    draw_logo(ui, cx + 14.0, cy + 10.0, logo_w);
    // The name in the logo's gradient, with a thin line of the same under it.
    let (name, size) = ("LumiNyx", 22.0);
    let tx = cx + 14.0 + logo_w + 12.0;
    let total = ui.measure(Face::SemiBold, size, name).max(1.0);
    let mut px = tx;
    for letter in name.chars() {
        let part = letter.to_string();
        let cw_part = ui.measure(Face::SemiBold, size, &part);
        let u = (px - tx + cw_part * 0.5) / total;
        ui.text(
            Face::SemiBold,
            size,
            px,
            cy + 8.0,
            color::hex(logo_color(u), 255),
            &part,
        );
        px += cw_part;
    }
    let pieces = 14;
    for i in 0..pieces {
        let u = (i as f32 + 0.5) / pieces as f32;
        ui.fill(
            tx + total * i as f32 / pieces as f32,
            cy + 33.0,
            total / pieces as f32 + 0.3,
            1.5,
            color::hex(logo_color(u), 255),
        );
    }
    ui.text(
        Face::Regular,
        10.0,
        tx + 1.0,
        cy + 37.0,
        color::hex(0x9FB0D8, 255),
        "Client",
    );
    ui.centered_fit(
        Face::Regular,
        9.0,
        [cx, cy + ch - 20.0, cw, 14.0],
        color::hex(0x9FB0D8, 255),
        "LumiNyx Client v1.0",
    );
}

/// The pill's rectangle (dp) squeezed a little while pressed, and the glow that spreads after.
fn press_shape(ui: &mut Ui<'_>, [x, y, w, h]: [f32; 4], press: Option<f32>) -> [f32; 4] {
    let Some(p) = press else {
        return [x, y, w, h];
    };
    let squeeze = 1.0 - 0.07 * (p * std::f32::consts::PI).sin();
    let (nw, nh) = (w * squeeze, h * squeeze);
    let grow = crate::android_control_theme::motion::ease_out_cubic(p) * 7.0;
    let alpha = ((1.0 - p) * 150.0) as u8;
    ui.border(
        x - grow,
        y - grow,
        w + grow * 2.0,
        h + grow * 2.0,
        h * 0.5 + grow,
        color::hex(0x67E8F9, alpha),
    );
    [x + (w - nw) * 0.5, y + (h - nh) * 0.5, nw, nh]
}

/// A glass pill for a button of `rect` GUI units. `accent` marks the main button; `press` is
/// how far its press animation is, while it plays.
pub fn draw_pill(
    ui: &mut Ui<'_>,
    rect: [f32; 4],
    label: &str,
    enabled: bool,
    hover: bool,
    accent: bool,
    press: Option<f32>,
) {
    let k = ui.from_gui(1.0);
    let whole = [rect[0] * k, rect[1] * k, rect[2] * k, rect[3] * k];
    let [x, y, w, h] = press_shape(ui, whole, press);
    let radius = h * 0.5;
    let flash = press.map_or(0, |p| ((1.0 - p) * 70.0) as u8);
    let (fill, line) = if accent {
        (
            color::hex(0x67E8F9, if hover { 78 } else { 52 }),
            color::hex(0x67E8F9, 255),
        )
    } else {
        (
            color::hex(0xFFFFFF, if hover { 46 } else { 22 }),
            color::hex(0xFFFFFF, if hover { 120 } else { 72 }),
        )
    };
    let alpha = if enabled { 1.0 } else { 0.45 };
    ui.rounded(x, y, w, h, radius, color::with_alpha(fill, alpha));
    if flash > 0 {
        ui.rounded(x, y, w, h, radius, color::hex(0x67E8F9, flash));
    }
    ui.border(x, y, w, h, radius, color::with_alpha(line, alpha));
    if !label.is_empty() {
        ui.centered_fit(
            Face::SemiBold,
            10.4,
            [x, y, w, h],
            color::with_alpha(color::hex(0xFFFFFF, 255), alpha),
            label,
        );
    }
}

/// The graphics button: a cyan pill with three bars, as many lit as the level (0 low .. 2 high).
pub fn draw_gfx_pill(
    ui: &mut Ui<'_>,
    rect: [f32; 4],
    label: &str,
    level: u8,
    hover: bool,
    press: Option<f32>,
) {
    let k = ui.from_gui(1.0);
    let whole = [rect[0] * k, rect[1] * k, rect[2] * k, rect[3] * k];
    let [x, y, w, h] = press_shape(ui, whole, press);
    let radius = h * 0.5;
    let base = [30u8, 50, 76][level.min(2) as usize];
    let flash = press.map_or(0, |p| ((1.0 - p) * 70.0) as u8);
    let fill = color::hex(0x00E5FF, if hover { base + 28 } else { base });
    ui.rounded(x, y, w, h, radius, fill);
    if flash > 0 {
        ui.rounded(x, y, w, h, radius, color::hex(0x9BF6FF, flash));
    }
    ui.border(x, y, w, h, radius, color::hex(0x00E5FF, 255));
    let bx = x + h * 0.5 + 1.0;
    let floor = y + h * 0.5 + 4.0;
    for i in 0..3u8 {
        let bar = 3.0 + i as f32 * 3.0;
        let a = if i <= level { 255 } else { 90 };
        ui.fill(
            bx + i as f32 * 3.6,
            floor - bar,
            2.4,
            bar,
            color::hex(0x9BF6FF, a),
        );
    }
    let left = bx + 11.0;
    ui.centered_fit(
        Face::SemiBold,
        9.4,
        [left, y, x + w - left - 4.0, h],
        color::hex(0x9BF6FF, 255),
        label,
    );
}

/// The loading screen: the logo fades in under a white sweep with two cyan rings spreading
/// behind it, then the name, an underline that draws itself, "CLIENT" and a small moving bar.
pub fn draw_boot(atlas: &crate::hud::HudAtlas, batch: &mut crate::hud::HudBatch) {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let still = crate::android_control_theme::motion::launcher_animations_disabled();
    let t = if still {
        10.0
    } else {
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f32()
    };
    let ramp = |from: f32, len: f32| ((t - from) / len).clamp(0.0, 1.0);
    let fade_in = |t: f32| (t / 0.8).clamp(0.0, 1.0);
    let mut ui = Ui::mobile(atlas, batch, (-1.0, -1.0));
    let (w, h) = (ui.w, ui.h);
    ui.fill(0.0, 0.0, w, h, color::hex(0x000000, 255));
    let logo_w = (h * 0.3).min(w * 0.3).clamp(60.0, 150.0);
    let logo_h = logo_w * crate::lumi_logo::LARGE_H as f32 / crate::lumi_logo::LARGE_W as f32;
    let total = logo_h + 14.0 + 30.0 + 8.0 + 16.0 + 18.0 + 4.0;
    let top = ((h - total) / 2.0).max(4.0);
    let cx = w / 2.0;
    let (lx, ly) = (cx - logo_w / 2.0, top);
    let (mx, my) = (cx, ly + logo_h / 2.0);

    // Two rings spreading out from behind the logo, one after the other.
    if !still {
        for i in 0..2 {
            let phase = (t * 0.45 + i as f32 * 0.5).fract();
            let r = logo_w * 0.45 + phase * logo_w * 1.3;
            let fade = (1.0 - phase) * 0.4 * ramp(0.2, 0.6);
            ui.border(
                mx - r,
                my - r,
                r * 2.0,
                r * 2.0,
                r,
                color::hex(0x22D3EE, (fade * 255.0) as u8),
            );
        }
    }

    // A soft glow breathing behind the logo.
    if !still {
        let pulse = 0.6 + 0.4 * (t * 2.0).sin();
        for k in 0..4 {
            let r = logo_w * (0.5 + k as f32 * 0.16);
            ui.rounded(
                mx - r,
                my - r,
                r * 2.0,
                r * 2.0,
                r,
                color::hex(0x1E88FF, (fade_in(t) * pulse * 9.0) as u8),
            );
        }
    }

    // The logo, with the sweep crossing it once in a while.
    let fade = crate::android_control_theme::motion::ease_out_cubic(ramp(0.0, 0.8));
    let sweep = if still {
        -1.0
    } else {
        ((t - 0.7) % 2.2) / 1.1 * 1.5 - 0.35
    };
    {
        use crate::lumi_logo::{LARGE, LARGE_H, LARGE_W};
        draw_runs(
            &mut ui,
            (lx, ly, logo_w),
            (LARGE, LARGE_W, LARGE_H),
            fade,
            sweep,
        );
    }

    // The name, letter by letter in the logo's gradient.
    let (name, size) = ("LumiNyx", 26.0);
    let ty = ly + logo_h + 14.0;
    let total_w = ui.measure(Face::SemiBold, size, name).max(1.0);
    let mut px = cx - total_w / 2.0;
    let start = px;
    for (i, letter) in name.chars().enumerate() {
        let part = letter.to_string();
        let cw = ui.measure(Face::SemiBold, size, &part);
        let u = (px - start + cw * 0.5) / total_w;
        let al = ramp(0.5 + i as f32 * 0.07, 0.35);
        ui.text(
            Face::SemiBold,
            size,
            px,
            ty + (1.0 - al) * 6.0,
            color::hex(logo_color(u), (al * 255.0) as u8),
            &part,
        );
        px += cw;
    }

    // The underline draws itself from the middle.
    let line_w = total_w * crate::android_control_theme::motion::ease_out_cubic(ramp(1.1, 0.7));
    let pieces = 14;
    let ly2 = ty + 30.0 + 2.0;
    for i in 0..pieces {
        let x0 = start + total_w * i as f32 / pieces as f32;
        let (a, b) = (cx - line_w / 2.0, cx + line_w / 2.0);
        let (s, e) = (x0.max(a), (x0 + total_w / pieces as f32 + 0.3).min(b));
        if e > s {
            let u = (i as f32 + 0.5) / pieces as f32;
            ui.fill(s, ly2, e - s, 1.5, color::hex(logo_color(u), 255));
        }
    }

    // "CLIENT" fades in.
    let ca = ramp(1.5, 0.5);
    ui.text_centered(
        Face::Regular,
        10.0,
        cx,
        ly2 + 6.0,
        color::hex(0x9FB0D8, (ca * 255.0) as u8),
        "CLIENT",
    );

    // A short bar sliding to and fro.
    let (bw, bh) = (90.0, 3.0);
    let by = ly2 + 6.0 + 10.0 + 14.0;
    let ba = ramp(1.7, 0.4);
    ui.rounded(
        cx - bw / 2.0,
        by,
        bw,
        bh,
        bh / 2.0,
        color::hex(0xFFFFFF, (ba * 40.0) as u8),
    );
    let pw = bw * 0.35;
    let ping = ((t * 0.9).fract() * 2.0 - 1.0).abs();
    let ping = 1.0 - ping;
    ui.rounded(
        cx - bw / 2.0 + (bw - pw) * ping,
        by,
        pw,
        bh,
        bh / 2.0,
        color::hex(0x22D3EE, (ba * 255.0) as u8),
    );
    ui.finish();
}
