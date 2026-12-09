//! The LumiNyx title screen: a night sky with aurora and stars, a glass card with the logo and
//! the menu buttons as glass pills. Everything is drawn by code (no resource pack), in GUI units
//! for the layout and in dp for the drawing.
use crate::android_control_theme::{Face, Ui, color};

/// The LumiNyx logo traced from its artwork: shapes made of rings, in a 1000-wide box.
pub const LOGO_H: f32 = 589.4;
pub const LOGO_SHAPES: &[&[&[[f32; 2]]]] = &[
    &[&[
        [716.3, 344.4],
        [663.4, 375.3],
        [598.2, 408.4],
        [496.7, 450.3],
        [623.6, 587.2],
        [628.0, 581.7],
    ]],
    &[&[
        [868.7, 153.4],
        [820.1, 203.1],
        [774.8, 238.4],
        [734.0, 266.0],
        [634.7, 323.4],
        [554.1, 362.0],
        [439.3, 407.3],
        [311.3, 447.0],
        [170.0, 482.3],
        [13.2, 515.5],
        [53.0, 517.7],
        [123.6, 516.6],
        [183.2, 511.0],
        [256.1, 500.0],
        [330.0, 484.5],
        [413.9, 462.5],
        [487.9, 438.2],
        [554.1, 411.7],
        [630.2, 375.3],
        [670.0, 353.2],
        [718.5, 322.3],
        [762.7, 289.2],
        [814.6, 239.5],
        [834.4, 215.2],
        [855.4, 183.2],
    ]],
    &[&[
        [555.2, 341.1],
        [453.6, 241.7],
        [365.3, 164.5],
        [334.4, 146.8],
        [300.2, 138.0],
        [262.7, 139.1],
        [170.0, 325.6],
        [102.6, 473.5],
        [272.6, 433.8],
        [341.1, 272.6],
        [452.5, 383.0],
        [521.0, 357.6],
    ]],
    &[&[
        [803.5, 24.3],
        [676.6, 23.2],
        [603.8, 195.4],
        [496.7, 88.3],
        [471.3, 68.4],
        [440.4, 50.8],
        [404.0, 38.6],
        [367.5, 34.2],
        [327.8, 36.4],
        [273.7, 48.6],
        [230.7, 64.0],
        [187.6, 85.0],
        [138.0, 115.9],
        [110.4, 136.9],
        [64.0, 181.0],
        [45.3, 203.1],
        [17.7, 243.9],
        [0.0, 282.6],
        [22.1, 250.6],
        [60.7, 208.6],
        [98.2, 176.6],
        [139.1, 149.0],
        [177.7, 129.1],
        [224.1, 112.6],
        [267.1, 104.9],
        [304.6, 104.9],
        [330.0, 109.3],
        [356.5, 118.1],
        [401.8, 145.7],
        [447.0, 185.4],
        [589.4, 322.3],
        [651.2, 290.3],
        [727.4, 246.1],
    ]],
    &[&[
        [902.9, 1.1],
        [894.0, 43.0],
        [883.0, 69.5],
        [874.2, 78.4],
        [856.5, 87.2],
        [806.8, 98.2],
        [855.4, 108.2],
        [873.1, 117.0],
        [883.0, 126.9],
        [892.9, 149.0],
        [902.9, 196.5],
        [909.5, 156.7],
        [921.6, 126.9],
        [931.6, 117.0],
        [945.9, 109.3],
        [968.0, 102.6],
        [997.8, 98.2],
        [948.1, 87.2],
        [931.6, 79.5],
        [922.7, 71.7],
        [909.5, 40.8],
    ]],
];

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

type LogoSpan = (f32, f32, f32, f32, u32);

thread_local! {
    /// The logo's spans for one width and step, worked out once.
    static LOGO: std::cell::RefCell<Option<(u32, u32, Vec<LogoSpan>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The spans `(x, y, length, height, rgb)` that fill the logo `width` dp wide, `step` dp per row.
fn build_logo(width: f32, step: f32) -> Vec<LogoSpan> {
    let k = width / 1000.0;
    let mut out = Vec::new();
    for shape in LOGO_SHAPES {
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        for ring in *shape {
            for p in *ring {
                top = top.min(p[1]);
                bottom = bottom.max(p[1]);
            }
        }
        let mut row = top * k + step * 0.5;
        while row < bottom * k {
            let yy = row / k;
            let mut cuts: Vec<f32> = Vec::new();
            for ring in *shape {
                let n = ring.len();
                for i in 0..n {
                    let (a, b) = (ring[i], ring[(i + 1) % n]);
                    if (a[1] <= yy) != (b[1] <= yy) {
                        cuts.push(a[0] + (yy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.chunks_exact(2) {
                let (mut sx, ex) = (pair[0] * k, pair[1] * k);
                while sx < ex {
                    let len = (ex - sx).min(5.0);
                    let u = ((sx + len * 0.5) / width) * 0.7 + (row / (LOGO_H * k)) * 0.3;
                    out.push((sx, row, len, step, logo_color(u)));
                    sx += len;
                }
            }
            row += step;
        }
    }
    out
}

/// Fills the traced logo with its left edge at `x`, its top at `y` and `width` dp wide.
pub fn draw_logo(ui: &mut Ui<'_>, x: f32, y: f32, width: f32) {
    let step = (1.0 / ui.density).max(0.4);
    let key = (width.to_bits(), step.to_bits());
    LOGO.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(a, b, _)| (*a, *b) != key) {
            *cache = Some((key.0, key.1, build_logo(width, step)));
        }
        if let Some((_, _, spans)) = cache.as_ref() {
            for &(sx, sy, len, h, rgb) in spans {
                ui.fill(x + sx, y + sy, len + 0.3, h + 0.3, color::hex(rgb, 255));
            }
        }
    });
}

/// The night sky, all drawn by code: a deep gradient, aurora bands that drift smoothly, stars
/// that twinkle and two hill layers. It covers the whole screen.
pub fn draw_sky(ui: &mut Ui<'_>, t: f32) {
    let (w, h) = (ui.w, ui.h);
    let strips = 24;
    for i in 0..strips {
        let u = i as f32 / (strips - 1) as f32;
        let rgb = mix(0x04061A, 0x18235A, u * u);
        let y0 = h * i as f32 / strips as f32;
        ui.fill(0.0, y0, w, h / strips as f32 + 0.6, color::hex(rgb, 255));
    }
    let bands = [
        (0.22, 18.0, 0.55, 0x22D3EE, 36u8, 0.9),
        (0.30, 22.0, 0.40, 0xA78BFA, 40, 1.3),
        (0.14, 14.0, 0.70, 0x5CFFB0, 30, 0.6),
    ];
    let step = 10.0;
    for (base, amp, speed, rgb, alpha, freq) in bands {
        let mut x = 0.0;
        while x < w {
            let mx = x + step * 0.5;
            let wave = (t * speed + mx * 0.012 * freq).sin() * amp
                + (t * 0.3 + mx * 0.005).sin() * amp * 0.5;
            let y = h * base + wave;
            let thick = 26.0 + (mx * 0.02 + t * 0.4).sin() * 8.0;
            let a = |f: f32| color::hex(rgb, (alpha as f32 * f) as u8);
            ui.fill(x, y - thick * 0.5, step, thick * 0.5, a(0.35));
            ui.fill(x, y, step, thick, a(1.0));
            ui.fill(x, y + thick, step, thick * 0.6, a(0.45));
            ui.fill(x, y + thick * 1.6, step, thick * 0.6, a(0.18));
            x += step;
        }
    }
    let mut seed: u32 = 0x9E37_79B9;
    for i in 0..44 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sx = (seed >> 8) as f32 / 16_777_216.0 * w;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sy = (seed >> 8) as f32 / 16_777_216.0 * h * 0.62;
        let twinkle = 0.5 + 0.5 * (t * (0.8 + (i % 5) as f32 * 0.3) + i as f32).sin();
        let size = if i % 7 == 0 { 2.4 } else { 1.4 };
        let rgb = match i % 3 {
            0 => 0x67E8F9,
            1 => 0xA78BFA,
            _ => 0xFFFFFF,
        };
        ui.fill(
            sx,
            sy,
            size,
            size,
            color::hex(rgb, (60.0 + 170.0 * twinkle) as u8),
        );
    }
    let hill = 8.0;
    let mut x = 0.0;
    while x < w {
        let mx = x + hill * 0.5;
        let far = h * 0.80 + (mx * 0.011).sin() * 16.0 + (mx * 0.027 + 1.0).sin() * 7.0;
        let near = h * 0.88 + (mx * 0.016 + 2.0).sin() * 12.0 + (mx * 0.041).sin() * 4.0;
        ui.fill(x, far, hill, h - far, color::hex(0x0E1636, 255));
        ui.fill(x, near, hill, h - near, color::hex(0x080C24, 255));
        x += hill;
    }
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

type LogoSpan = (f32, f32, f32, f32, u32);

thread_local! {
    /// The logo's spans for one width and step, worked out once.
    static LOGO: std::cell::RefCell<Option<(u32, u32, Vec<LogoSpan>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The spans `(x, y, length, height, rgb)` that fill the logo `width` dp wide, `step` dp per row.
fn build_logo(width: f32, step: f32) -> Vec<LogoSpan> {
    let k = width / 1000.0;
    let mut out = Vec::new();
    for shape in LOGO_SHAPES {
        let (mut top, mut bottom) = (f32::MAX, f32::MIN);
        for ring in *shape {
            for p in *ring {
                top = top.min(p[1]);
                bottom = bottom.max(p[1]);
            }
        }
        let mut row = top * k + step * 0.5;
        while row < bottom * k {
            let yy = row / k;
            let mut cuts: Vec<f32> = Vec::new();
            for ring in *shape {
                let n = ring.len();
                for i in 0..n {
                    let (a, b) = (ring[i], ring[(i + 1) % n]);
                    if (a[1] <= yy) != (b[1] <= yy) {
                        cuts.push(a[0] + (yy - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
            }
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.chunks_exact(2) {
                let (mut sx, ex) = (pair[0] * k, pair[1] * k);
                while sx < ex {
                    let len = (ex - sx).min(5.0);
                    let u = ((sx + len * 0.5) / width) * 0.7 + (row / (LOGO_H * k)) * 0.3;
                    out.push((sx, row, len, step, logo_color(u)));
                    sx += len;
                }
            }
            row += step;
        }
    }
    out
}

/// Fills the traced logo with its left edge at `x`, its top at `y` and `width` dp wide.
pub fn draw_logo(ui: &mut Ui<'_>, x: f32, y: f32, width: f32) {
    let step = (1.0 / ui.density).max(0.4);
    let key = (width.to_bits(), step.to_bits());
    LOGO.with_borrow_mut(|cache| {
        if cache.as_ref().is_none_or(|(a, b, _)| (*a, *b) != key) {
            *cache = Some((key.0, key.1, build_logo(width, step)));
        }
        if let Some((_, _, spans)) = cache.as_ref() {
            for &(sx, sy, len, h, rgb) in spans {
                ui.fill(x + sx, y + sy, len + 0.3, h + 0.3, color::hex(rgb, 255));
            }
        }
    });
}

/// The night sky over the panorama: a dark wash, aurora bands that drift and stars that twinkle.
pub fn draw_sky(ui: &mut Ui<'_>, t: f32) {
    let (w, h) = (ui.w, ui.h);
    ui.fill(0.0, 0.0, w, h, color::hex(0x080B1E, 176));
    let bands = [
        (0.22, 18.0, 0.55, 0x22D3EE, 34u8, 0.9),
        (0.30, 22.0, 0.40, 0xA78BFA, 38, 1.3),
        (0.14, 14.0, 0.70, 0x38BDF8, 28, 0.6),
    ];
    for (base, amp, speed, rgb, alpha, freq) in bands {
        let mut x = 0.0;
        while x < w {
            let wave = (t * speed + x * 0.012 * freq).sin() * amp
                + (t * 0.3 + x * 0.005).sin() * amp * 0.5;
            let y = h * base + wave;
            let thick = 26.0 + (x * 0.02 + t * 0.4).sin() * 8.0;
            ui.fill(x, y, 7.0, thick, color::hex(rgb, alpha));
            ui.fill(x, y + thick, 7.0, thick * 0.6, color::hex(rgb, alpha / 3));
            x += 6.0;
        }
    }
    let mut seed: u32 = 0x9E37_79B9;
    for i in 0..44 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sx = (seed >> 8) as f32 / 16_777_216.0 * w;
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let sy = (seed >> 8) as f32 / 16_777_216.0 * h * 0.62;
        let twinkle = 0.5 + 0.5 * (t * (0.8 + (i % 5) as f32 * 0.3) + i as f32).sin();
        let size = if i % 7 == 0 { 2.4 } else { 1.4 };
        let rgb = if i % 3 == 0 {
            0x67E8F9
        } else if i % 3 == 1 {
            0xA78BFA
        } else {
            0xFFFFFF
        };
        ui.fill(
            sx,
            sy,
            size,
            size,
            color::hex(rgb, (60.0 + 170.0 * twinkle) as u8),
        );
    }
    // Hills along the bottom.
    let mut x = 0.0;
    while x < w {
        let far = h * 0.80 + (x * 0.011).sin() * 16.0 + (x * 0.027 + 1.0).sin() * 7.0;
        let near = h * 0.88 + (x * 0.016 + 2.0).sin() * 12.0 + (x * 0.041).sin() * 4.0;
        ui.fill(x, far, 7.0, h - far, color::hex(0x101733, 190));
        ui.fill(x, near, 7.0, h - near, color::hex(0x0B1028, 220));
        x += 6.0;
    }
}

/// The glass card, the logo, the name and the version, for a screen `w` by `h` GUI units.
pub fn draw_card(ui: &mut Ui<'_>, w: f32, h: f32) {
    let k = ui.from_gui(1.0);
    let c = card(w, h);
    let (cx, cy, cw, ch) = (c[0] * k, c[1] * k, c[2] * k, c[3] * k);
    ui.rounded(cx, cy, cw, ch, 16.0, color::hex(0xFFFFFF, 20));
    ui.border(cx, cy, cw, ch, 16.0, color::hex(0xFFFFFF, 56));
    let logo_w = 40.0;
    draw_logo(ui, cx + 14.0, cy + 12.0, logo_w);
    // The name in the logo's gradient, with a thin line of the same under it.
    let (name, size) = ("LumiNyx", 22.0);
    let tx = cx + 14.0 + logo_w + 12.0;
    let total = ui.measure(Face::SemiBold, size, name).max(1.0);
    let mut px = tx;
    for ch in name.chars() {
        let part = ch.to_string();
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

/// A glass pill for a button of `rect` GUI units. `accent` marks the main button.
pub fn draw_pill(
    ui: &mut Ui<'_>,
    rect: [f32; 4],
    label: &str,
    enabled: bool,
    hover: bool,
    accent: bool,
) {
    let k = ui.from_gui(1.0);
    let [x, y, w, h] = [rect[0] * k, rect[1] * k, rect[2] * k, rect[3] * k];
    let radius = h * 0.5;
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
pub fn draw_gfx_pill(ui: &mut Ui<'_>, rect: [f32; 4], label: &str, level: u8, hover: bool) {
    let k = ui.from_gui(1.0);
    let [x, y, w, h] = [rect[0] * k, rect[1] * k, rect[2] * k, rect[3] * k];
    let radius = h * 0.5;
    let base = [30u8, 50, 76][level.min(2) as usize];
    let fill = color::hex(0x00E5FF, if hover { base + 28 } else { base });
    ui.rounded(x, y, w, h, radius, fill);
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
