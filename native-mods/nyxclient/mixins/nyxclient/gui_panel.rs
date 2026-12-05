// LumiNyx Client menu v1.7.4: a touch screen in a luminous look (cyan-to-purple glass, sidebar with
// Home, Tempur, HUD, Tampilan, Media and Pengaturan). Every page is a list of sections of cards; a long page scrolls
// (wheel, finger drag on the cards, or the bar at the right edge). The effect level (Low, Medium, High) is picked on Tampilan. It opens as
// an Options screen over the world (the way the HUD editor of basic_hud does) and gives the
// world back when closed. Open it with the menu key or /nyx; close it with the x, a tap
// outside, or Escape.
// Every page but Home is a set of cards, one card per feature: a color strip and round icon in
// the color of the category (PvP orange, HUD info blue, lyrics purple, looks green; Recording and
// Settings follow the theme), name, one line of description, an ON/OFF switch when the feature has
// one, a sample of what it shows, and its buttons. `page_view` places them; drawing and touches
// both use it. Recording holds every button of NyxRecorder and NyxReplay.
// The lyrics pill sits at the top center until it is dragged; notices start below it while it is up.
// Crosshair, FPS and coordinates are drawn by the HUD hook (`hud`).
use super::Game;
use super::nyxreplay as replay;
use super::nyxextra as extra;
use horizon_client::extras::Corner;
use horizon_client::hud::HudBatch;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

pub(super) const ID: &str = "nyxclient";
pub(super) const KEY: &str = "menu";
pub(super) const DEFAULT_KEY: &str = "key.keyboard.n";
const VERSION: &str = "1.8.0";

const PAGES: [&str; 6] = ["Home", "Tempur", "HUD", "Tampilan", "Media", "Pengaturan"];
const PG_HOME: u8 = 0;
const PG_FIGHT: u8 = 1;
const PG_HUD: u8 = 2;
const PG_LOOK: u8 = 3;
const PG_MEDIA: u8 = 4;
const PG_SETTINGS: u8 = 5;
/// HUD editor boxes: the five older ones and the extra ones.
const NB: usize = 5 + extra::BOXES;
/// Effect levels: 0 = Low (no glow, no animation), 1 = Medium (thin glow, light animation), 2 = High (full glow, sparkles, streaks).
const FX: [&str; 3] = ["Low", "Medium", "High"];
const STYLES: [&str; 4] = ["Plus", "Titik", "Kotak", "Plus celah"];
const COLORS: [(&str, u32); 5] = [("Putih", 0xFFFFFF), ("Cyan", 0x55FFFF), ("Hijau", 0x55FF55), ("Merah", 0xFF5555), ("Ungu", 0xB48CFF)];
const THEMES: [&str; 7] = ["Lumi", "Ungu", "Gelap", "Merah", "Hijau", "Pink", "Emas"];

// The emblem of the NYX Client logo (a 360 x 189 box): two white pieces of the N, then the
// pieces in the accent colors (inner triangle, orbit ring, block, sparkle).
const LOGO_W: f32 = 360.0;
const LOGO_H: f32 = 189.0;
static LOGO_WHITE: [&[[f32; 2]]; 2] = [
    &[[211.0, 143.3], [245.0, 178.3], [248.7, 180.3], [300.3, 181.0], [249.7, 130.0]],
    &[[64.3, 153.3], [99.3, 147.3], [126.7, 84.0], [130.7, 79.7], [134.3, 77.7], [139.3, 77.0], [146.3, 79.3], [196.7, 123.3], [231.7, 110.7], [231.7, 109.7], [165.7, 46.0], [161.0, 42.7], [153.3, 40.3], [113.7, 40.3]],
];
static LOGO_BLUE: [&[[f32; 2]]; 4] = [
    &[[181.3, 128.3], [142.7, 94.3], [121.3, 144.7], [155.7, 136.3]],
    &[[354.0, 59.7], [352.3, 56.0], [348.3, 52.0], [335.7, 46.7], [342.7, 53.0], [343.7, 55.7], [343.0, 61.0], [339.3, 67.0], [334.3, 72.0], [319.0, 83.0], [296.0, 95.3], [271.0, 106.7], [228.0, 123.3], [189.0, 136.7], [133.3, 152.7], [82.7, 163.3], [50.7, 166.0], [38.0, 164.7], [29.0, 160.7], [26.0, 156.7], [25.7, 151.7], [29.3, 143.7], [41.0, 131.3], [63.0, 115.7], [62.3, 115.0], [41.7, 127.0], [22.3, 141.3], [10.0, 155.3], [7.0, 162.3], [7.0, 169.3], [12.0, 176.7], [22.7, 181.7], [36.7, 183.7], [58.0, 183.0], [77.3, 180.3], [104.3, 174.7], [183.7, 152.3], [257.7, 126.7], [292.3, 112.7], [312.7, 103.0], [335.0, 89.3], [348.0, 77.7], [353.7, 68.3]],
    &[[227.7, 36.0], [227.7, 89.3], [241.0, 103.7], [270.3, 92.0], [270.3, 36.0]],
    &[[317.0, 6.0], [315.7, 13.0], [311.0, 21.0], [305.0, 25.7], [295.3, 29.3], [302.7, 31.0], [310.7, 36.3], [314.7, 42.3], [317.7, 52.0], [319.3, 44.0], [323.3, 37.0], [329.7, 32.0], [339.3, 28.7], [329.7, 25.7], [323.0, 20.3], [319.7, 14.7]],
];

fn corner_of(i: u8) -> Corner {
    match i % 4 {
        0 => Corner::TopLeft,
        1 => Corner::TopRight,
        2 => Corner::BottomLeft,
        _ => Corner::BottomRight,
    }
}

// Held keys for the Keystrokes box (bit per key) and click times for CPS.
const K_W: u16 = 1;
const K_A: u16 = 2;
const K_S: u16 = 4;
const K_D: u16 = 8;
const K_SPACE: u16 = 16;
const K_LEFT: u16 = 32;
const K_RIGHT: u16 = 64;

struct Theme {
    veil: u32,
    top: u32,
    bot: u32,
    side: u32,
    g_top: u32,
    g_bot: u32,
    hov_top: u32,
    hov_bot: u32,
    act_top: u32,
    act_bot: u32,
    edge: u32,
    dim: u32,
    btn_dark: u32,
    thumb_top: u32,
    thumb_bot: u32,
    logo: u32,
}

static PALETTE: [Theme; 7] = [
    Theme { veil: 0x6005_080F, top: 0xDC10_1838, bot: 0xDC08_0C22, side: 0x6E14_1C3C, g_top: 0x8A2A_4A8A, g_bot: 0x7822_3A78, hov_top: 0xC84D_B8F0, hov_bot: 0xB47A_6AF0, act_top: 0xF53F_B4E8, act_bot: 0xF58B_5CF0, edge: 0xBE7A_E8FF, dim: 0x00A8_D8F5, btn_dark: 0xFF14_1C3C, thumb_top: 0xFF6C_E8FF, thumb_bot: 0xFF7A_5CE0, logo: 0xFF9B_EFFF },
    Theme { veil: 0x5A18_0C30, top: 0xD730_1C6E, bot: 0xD720_0F4E, side: 0x6E40_2288, g_top: 0x8A6A_4CB4, g_bot: 0x785C_40A4, hov_top: 0xC8A0_7CFF, hov_bot: 0xB48F_6CFF, act_top: 0xF58B_5CFF, act_bot: 0xF56A_3CF0, edge: 0xBEC4_A8FF, dim: 0x00D0_C0F0, btn_dark: 0xFF40_2288, thumb_top: 0xFFB0_70E8, thumb_bot: 0xFF50_3C9C, logo: 0xFFC4_A8FF },
    Theme { veil: 0x6600_0000, top: 0xDC16_1A26, bot: 0xDC0C_0E16, side: 0x6E20_2432, g_top: 0x8A3C_4458, g_bot: 0x7830_3848, hov_top: 0xC86A_7490, hov_bot: 0xB458_6078, act_top: 0xF55A_8CDC, act_bot: 0xF53C_64B4, edge: 0xA080_8CA8, dim: 0x00A0_A8B8, btn_dark: 0xFF20_2432, thumb_top: 0xFF6A_78B0, thumb_bot: 0xFF2C_3460, logo: 0xFFB0_C0E0 },
    Theme { veil: 0x5A30_0C0C, top: 0xD76E_1E21, bot: 0xD74E_1212, side: 0x6E84_2225, g_top: 0x8AB0_444D, g_bot: 0x789F_3647, hov_top: 0xC8FF_6C7A, hov_bot: 0xB4FF_5B66, act_top: 0xF5FF_5F67, act_bot: 0xF5F0_3737, edge: 0xBEFF_9DA1, dim: 0x00F0_B8BB, btn_dark: 0xFF84_2225, thumb_top: 0xFFDC_9758, thumb_bot: 0xFFA0_3832, logo: 0xFFFF_9CA1 },
    Theme { veil: 0x5A0C_301B, top: 0xD71E_6E3B, bot: 0xD712_4E2A, side: 0x6E22_8446, g_top: 0x8A44_B066, g_bot: 0x7836_9F50, hov_top: 0xC86C_FF99, hov_bot: 0xB45B_FF92, act_top: 0xF55F_FF97, act_bot: 0xF537_F081, edge: 0xBE9D_FFC0, dim: 0x00B8_F0CB, btn_dark: 0xFF22_8446, thumb_top: 0xFF58_DCCC, thumb_bot: 0xFF32_A064, logo: 0xFF9C_FFBF },
    Theme { veil: 0x5A30_0C1B, top: 0xD76E_1E44, bot: 0xD74E_122C, side: 0x6E84_2250, g_top: 0x8AB0_447C, g_bot: 0x789F_3674, hov_top: 0xC8FF_6CB9, hov_bot: 0xB4FF_5BAD, act_top: 0xF5FF_5FAC, act_bot: 0xF5F0_3787, edge: 0xBEFF_9DCC, dim: 0x00F0_B8D3, btn_dark: 0xFF84_2250, thumb_top: 0xFFDC_5E58, thumb_bot: 0xFFA0_325C, logo: 0xFFFF_9CCC },
    Theme { veil: 0x5A30_280C, top: 0xD76E_581E, bot: 0xD74E_4012, side: 0x6E84_6A22, g_top: 0x8AB0_8E44, g_bot: 0x789F_7636, hov_top: 0xC8FF_CF6C, hov_bot: 0xB4FF_CE5B, act_top: 0xF5FF_D25F, act_bot: 0xF5F0_C537, edge: 0xBEFF_E49D, dim: 0x00F0_E0B8, btn_dark: 0xFF84_6A22, thumb_top: 0xFFBC_DC58, thumb_bot: 0xFFA0_8C32, logo: 0xFFFF_E39C },
];

#[derive(Clone, Copy)]
struct Menu {
    page: u8,
    back: bool,
}

#[derive(Clone, Copy)]
struct Opts {
    fps: bool,
    cross: bool,
    style: u8,
    color: u8,
    coords: bool,
    theme: u8,
    keys: bool,
    cps: bool,
    mem: bool,
    /// HUD style: false = dark background, true = hotbar slots.
    hot: bool,
    /// Notice when health runs low.
    warn: bool,
    /// Effect level: 0 Low, 1 Medium, 2 High (see `FX`).
    fx: u8,
    /// Lyrics box on the HUD (element 4).
    lyric: bool,
    /// Corner of each HUD element: FPS and memory, coordinates, keystrokes, CPS.
    pos: [u8; 4],
    /// Dragged position of each HUD element as a fraction of the screen (top left of the
    /// element); a negative value means the element still sits in its corner.
    at: [[f32; 2]; NB],
    /// Size of each dragged element (1.0 = normal).
    scale: [f32; NB],
}

const DEFAULT_OPTS: Opts = Opts {
    fps: true,
    cross: false,
    style: 0,
    color: 0,
    coords: false,
    theme: 0,
    keys: false,
    cps: false,
    mem: false,
    hot: false,
    warn: false,
    fx: 1,
    lyric: false,
    pos: [1, 1, 2, 2],
    at: [[-1.0, -1.0]; NB],
    scale: [1.0; NB],
};

/// Size of the Keystrokes box (3 cells and 2 gaps wide; 2 cells, space bar, mouse row, 3 gaps).
const KEYS_SIZE: [f32; 2] = [44.0, 53.0];

/// Size of the lyrics pill (one line, round icon on the left, equalizer on the right).
const LYRIC_SIZE: [f32; 2] = [220.0, 20.0];

/// How far an arrow button of the HUD editor moves the chosen box, in screen units.
const NUDGE: f32 = 2.0;

struct Toast {
    source: String,
    text: String,
    at: Instant,
    life: f32,
}

#[derive(Clone, Copy)]
struct Stats {
    acc: f32,
    frames: u32,
    fps: u32,
    play: f32,
    /// Resident memory in MB (0 = unknown) and seconds since it was read.
    mem: u32,
    mem_acc: f32,
}

/// Lyrics player: an .lrc file from <game folder>/nyxlyrics/ shown line by line on the HUD. It has its
/// own clock (it runs from the moment Play is pressed); it does not hear or control any music.
struct Lyr {
    songs: Vec<String>,
    scanned: bool,
    pick: usize,
    loaded: String,
    lines: Vec<(f32, String)>,
    pos: f32,
    playing: bool,
    /// Seconds added to the clock (positive = lyrics come earlier).
    shift: f32,
}

impl Lyr {
    const fn new() -> Self {
        Lyr { songs: Vec::new(), scanned: false, pick: 0, loaded: String::new(), lines: Vec::new(), pos: 0.0, playing: false, shift: 0.0 }
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
enum Act {
    Lyr(u8),
    /// The built-in song: 0 play or pause, 1 stop, 2 quieter, 3 louder.
    Music(u8),
    Opt(u8),
    Press(usize),
    Soon(&'static str),
    Page(u8),
    /// Opens a page scrolled to the start of its n-th section.
    PageSec(u8, u8),
    Reset,
    Edit,
    /// Opens the HUD editor with this box already picked.
    EditAt(u8),
    /// Picks a theme by its number.
    Theme(u8),
    /// Picks the effect level (0 Low, 1 Medium, 2 High).
    Fx(u8),
    /// Shows the TikTok notice.
    About,
    /// A switch of the extra HUD (see nyx_extra.rs).
    Extra(u8),
    ResetPos,
    ResetAll,
    Close,
}

thread_local! {
    static MENU: Cell<Option<Menu>> = const { Cell::new(None) };
    /// Frames left to open the menu: a command or key asks, the next frame in the world opens.
    static WANT: Cell<u32> = const { Cell::new(0) };
    /// The coming menu opens straight in the HUD editor (asked by the hub's Edit HUD button).
    static WANT_EDIT: Cell<bool> = const { Cell::new(false) };
    static CMD_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static OPTS: Cell<Opts> = const { Cell::new(DEFAULT_OPTS) };
    static LOADED: Cell<bool> = const { Cell::new(false) };
    /// The HUD editor (drag the boxes) is up, and which box is being dragged with its grab offset.
    static EDIT: Cell<bool> = const { Cell::new(false) };
    static DRAG: Cell<Option<(usize, [f32; 2])>> = const { Cell::new(None) };
    /// The box the editor's arrow and size buttons act on.
    static PICK: Cell<usize> = const { Cell::new(0) };
    static TOASTS: RefCell<VecDeque<Toast>> = const { RefCell::new(VecDeque::new()) };
    static LYR: RefCell<Lyr> = const { RefCell::new(Lyr::new()) };
    static HELD: Cell<u16> = const { Cell::new(0) };
    /// The low health notice was shown and health has not come back up yet.
    static LOW: Cell<bool> = const { Cell::new(false) };
    /// Scrolling of the current page: the first shown row, the wheel remainder, a drag of the bar, a drag of the cards.
    static SCROLL: Cell<usize> = const { Cell::new(0) };
    static SCROLL_ACC: Cell<f32> = const { Cell::new(0.0) };
    /// The smooth scroll: the page it belongs to, the shown offset, and when it was last moved.
    static GLIDE: Cell<Option<(u8, f32, Instant)>> = const { Cell::new(None) };
    static SBDRAG: Cell<bool> = const { Cell::new(false) };
    static CDRAG: Cell<Option<(f32, usize)>> = const { Cell::new(None) };
    /// When the menu started to pop in, and when it started to pop out (None = not doing that).
    static OPEN_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static CLOSE_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static CLICKS: RefCell<[VecDeque<Instant>; 2]> = const { RefCell::new([VecDeque::new(), VecDeque::new()]) };
    static STATS: Cell<Stats> = const { Cell::new(Stats { acc: 0.0, frames: 0, fps: 0, play: 0.0, mem: 0, mem_acc: 2.0 }) };
}

pub(super) fn active() -> bool {
    MENU.get().is_some()
}

/// The settings, read from the file the first time they are needed.
fn opts() -> Opts {
    if !LOADED.get() {
        LOADED.set(true);
        if let Some(saved) = load_opts() {
            OPTS.set(saved);
        }
    }
    OPTS.get()
}

thread_local! {
    static CFG_SEEN: Cell<Option<(Instant, Option<std::time::SystemTime>)>> = const { Cell::new(None) };
}

/// About once a second, re-reads the settings when the file was changed from outside
/// (the hub's Mods tab writes the same files).
fn poll_cmd() {
    let now = Instant::now();
    if CMD_AT.get().is_some_and(|t| now.duration_since(t).as_millis() < 250) {
        return;
    }
    CMD_AT.set(Some(now));
    let path = horizon_client::logging::player_dir().join("nyxcmd.txt");
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let _ = std::fs::remove_file(&path);
    if text.trim() == "edit" && !active() {
        WANT_EDIT.set(true);
        WANT.set(240);
    }
}

fn reload_cfg() {
    let now = Instant::now();
    let seen = CFG_SEEN.get();
    if seen.is_some_and(|(t, _)| now.duration_since(t).as_millis() < 1000) {
        return;
    }
    let stamp = std::fs::metadata(cfg_path()).and_then(|m| m.modified()).ok();
    if let Some((_, old)) = seen {
        if old != stamp {
            if let Some(saved) = load_opts() {
                OPTS.set(saved);
            }
        }
    }
    CFG_SEEN.set(Some((now, stamp)));
    extra::reload_if_changed();
}

/// Changes the settings and keeps them for the next time the game starts.
fn set_opts(o: Opts) {
    OPTS.set(o);
    save_opts(o);
}

fn cfg_path() -> std::path::PathBuf {
    horizon_client::logging::player_dir().join("nyxclient.cfg")
}

fn save_opts(o: Opts) {
    let b = |v: bool| u8::from(v);
    let mut text = format!(
        "fps={}\ncross={}\nstyle={}\ncolor={}\ncoords={}\ntheme={}\nkeys={}\ncps={}\nmem={}\nlyric={}\npos={},{},{},{}\n",
        b(o.fps), b(o.cross), o.style, o.color, b(o.coords), o.theme, b(o.keys), b(o.cps), b(o.mem), b(o.lyric),
        o.pos[0], o.pos[1], o.pos[2], o.pos[3]
    );
    for (i, a) in o.at.iter().enumerate() {
        text.push_str(&format!("at{i}={:.4},{:.4}\n", a[0], a[1]));
    }
    for (i, k) in o.scale.iter().enumerate() {
        text.push_str(&format!("scale{i}={k:.1}\n"));
    }
    text.push_str(&format!("hot={}\nwarn={}\nfx={}\n", b(o.hot), b(o.warn), o.fx));
    let path = cfg_path();
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn load_opts() -> Option<Opts> {
    let text = std::fs::read_to_string(cfg_path()).ok()?;
    let mut o = DEFAULT_OPTS;
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let (key, value) = (key.trim(), value.trim());
        let flag = value == "1";
        let small = value.parse::<u8>().unwrap_or(0);
        match key {
            "fps" => o.fps = flag,
            "cross" => o.cross = flag,
            "style" => o.style = small % STYLES.len() as u8,
            "color" => o.color = small % COLORS.len() as u8,
            "coords" => o.coords = flag,
            "theme" => o.theme = small % THEMES.len() as u8,
            "keys" => o.keys = flag,
            "cps" => o.cps = flag,
            "mem" => o.mem = flag,
            "lyric" => o.lyric = flag,
            "hot" => o.hot = flag,
            "warn" => o.warn = flag,
            "fx" => o.fx = small % FX.len() as u8,
            "pos" => {
                for (slot, part) in o.pos.iter_mut().zip(value.split(',')) {
                    *slot = part.trim().parse::<u8>().unwrap_or(0) % 4;
                }
            }
            k if k.starts_with("scale") => {
                if let (Ok(i), Ok(v)) = (k[5..].parse::<usize>(), value.parse::<f32>()) {
                    if i < NB && v.is_finite() {
                        o.scale[i] = v.clamp(0.6, 3.0);
                    }
                }
            }
            k if k.starts_with("at") => {
                if let Ok(i) = k[2..].parse::<usize>() {
                    if i < NB {
                        let mut parts = value.split(',').map(|p| p.trim().parse::<f32>().unwrap_or(-1.0));
                        let (a, b) = (parts.next().unwrap_or(-1.0), parts.next().unwrap_or(-1.0));
                        o.at[i] = if a.is_finite() && b.is_finite() && a >= 0.0 && b >= 0.0 { [a.min(1.0), b.min(1.0)] } else { [-1.0, -1.0] };
                    }
                }
            }
            _ => {}
        }
    }
    Some(o)
}

// ---- Lyrics (1.6.1): synced .lrc lyrics on the HUD ----

fn lyr_dir() -> std::path::PathBuf {
    horizon_client::logging::player_dir().join("nyxlyrics")
}

/// Reads the list of .lrc files (the folder is made if it is missing).
fn lyr_scan() {
    let dir = lyr_dir();
    let _ = std::fs::create_dir_all(&dir);
    let mut songs: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| {
            rd.filter_map(|e| {
                let path = e.ok()?.path();
                if path.extension()?.to_str()?.eq_ignore_ascii_case("lrc") {
                    Some(path.file_stem()?.to_str()?.to_string())
                } else {
                    None
                }
            })
            .collect()
        })
        .unwrap_or_default();
    songs.sort_by_key(|name| name.to_lowercase());
    LYR.with_borrow_mut(|l| {
        l.songs = songs;
        l.scanned = true;
        if l.pick >= l.songs.len() {
            l.pick = 0;
        }
    });
}

fn lyr_ensure() {
    if !LYR.with_borrow(|l| l.scanned) {
        lyr_scan();
    }
}

/// `[mm:ss.xx]` to seconds; None for tags such as `[ar:...]`.
fn parse_stamp(tag: &str) -> Option<f32> {
    let (m, s) = tag.split_once(':')?;
    let minutes = m.trim().parse::<u32>().ok()? as f32;
    let seconds = s.trim().parse::<f32>().ok()?;
    if !seconds.is_finite() || seconds < 0.0 {
        return None;
    }
    Some(minutes * 60.0 + seconds)
}

/// LRC text to (seconds, line) pairs in time order. Several stamps on one line, empty lines and
/// the `[offset:ms]` tag are understood; other tags are ignored.
fn parse_lrc(text: &str) -> Vec<(f32, String)> {
    let mut out: Vec<(f32, String)> = Vec::new();
    let mut offset = 0.0_f32;
    for raw in text.lines() {
        let mut rest = raw.trim().trim_start_matches('\u{feff}');
        let mut stamps: Vec<f32> = Vec::new();
        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else { break };
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            if let Some(t) = parse_stamp(tag) {
                stamps.push(t);
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse::<f32>().unwrap_or(0.0) / 1000.0;
            }
        }
        let line = rest.trim();
        for t in stamps {
            out.push((t, line.to_string()));
        }
    }
    for item in out.iter_mut() {
        item.0 = (item.0 - offset).max(0.0);
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Loads the chosen song and starts its clock at 0. Turns the lyrics box on.
fn lyr_load() -> bool {
    lyr_ensure();
    let Some(name) = LYR.with_borrow(|l| l.songs.get(l.pick).cloned()) else {
        toast("Lyrics", "Belum ada lagu. Taruh file .lrc di folder nyxlyrics.");
        return false;
    };
    let path = lyr_dir().join(format!("{name}.lrc"));
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let lines = parse_lrc(&text);
            if lines.is_empty() {
                toast("Lyrics", &format!("{name}: tidak ada baris berwaktu."));
                return false;
            }
            LYR.with_borrow_mut(|l| {
                l.loaded = name.clone();
                l.lines = lines;
                l.pos = 0.0;
                l.playing = true;
            });
            let mut o = opts();
            if !o.lyric {
                o.lyric = true;
                set_opts(o);
            }
            toast("Lyrics", &format!("Lirik mulai: {name}. Mulai musikmu sekarang."));
            true
        }
        Err(_) => {
            toast("Lyrics", &format!("Gagal membaca {name}.lrc"));
            false
        }
    }
}

/// Play or pause; loads the chosen song first when it is not the one that is loaded.
fn lyr_toggle() {
    lyr_ensure();
    let same = LYR.with_borrow(|l| !l.lines.is_empty() && l.songs.get(l.pick) == Some(&l.loaded));
    if same {
        let on = LYR.with_borrow_mut(|l| {
            l.playing = !l.playing;
            l.playing
        });
        toast("Lyrics", if on { "Lirik lanjut." } else { "Lirik dijeda." });
    } else {
        lyr_load();
    }
}

fn lyr_stop() {
    LYR.with_borrow_mut(|l| {
        l.pos = 0.0;
        l.playing = false;
    });
    toast("Lyrics", "Lirik berhenti (kembali ke awal).");
}

fn lyr_shift(delta: f32) {
    let v = LYR.with_borrow_mut(|l| {
        l.shift = (((l.shift + delta) * 10.0).round() / 10.0).clamp(-30.0, 30.0);
        l.shift
    });
    toast("Lyrics", &format!("Waktu lirik {v:+.1} detik"));
}

/// The lyrics clock runs with the game's frames while it is playing.
fn lyr_tick(dt: f32) {
    if dt <= 0.0 {
        return;
    }
    LYR.with_borrow_mut(|l| {
        if l.playing {
            l.pos += dt;
            if l.lines.last().is_some_and(|last| l.pos > last.0 + 10.0) {
                l.playing = false;
            }
        }
    });
}

// ---- The built-in song (1.7.3) ----

use horizon_client_render::nyxmusic as music;

/// The .lrc file that goes with the built-in song until another one is picked.
const SONG_LRC: &str = "love_me_not";

thread_local! {
    /// The .lrc picked for the song with "Ganti lirik"; None means SONG_LRC.
    static SONG_PICK: RefCell<Option<String>> = const { RefCell::new(None) };
    /// The loaded lyrics are running on the song's clock.
    static LINKED: Cell<bool> = const { Cell::new(false) };
}

fn song_lyrics_name() -> String {
    SONG_PICK.with_borrow(|p| p.clone()).unwrap_or_else(|| SONG_LRC.to_string())
}

/// Loads `name`.lrc to run with the song and turns the lyrics pill on. False when it cannot.
fn music_lyrics(name: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(lyr_dir().join(format!("{name}.lrc"))) else { return false };
    let lines = parse_lrc(&text);
    if lines.is_empty() {
        return false;
    }
    lyr_scan();
    LYR.with_borrow_mut(|l| {
        if let Some(i) = l.songs.iter().position(|n| n == name) {
            l.pick = i;
        }
        l.loaded = name.to_string();
        l.lines = lines;
        l.pos = 0.0;
        l.playing = false;
    });
    LINKED.set(true);
    let mut o = opts();
    if !o.lyric {
        o.lyric = true;
        set_opts(o);
    }
    true
}

/// Drops lyrics that are on screen, so a song without a lyrics file shows none.
fn music_no_lyrics() {
    LYR.with_borrow_mut(|l| {
        l.loaded.clear();
        l.lines.clear();
        l.pos = 0.0;
        l.playing = false;
    });
    LINKED.set(false);
}

/// One button for both: starts, pauses or resumes the song and its lyrics.
fn music_toggle() {
    if !music::active() {
        let name = song_lyrics_name();
        if !music_lyrics(&name) {
            music_no_lyrics();
            toast("Musik", &format!("Lagu diputar tanpa lirik: {name}.lrc belum bisa dibaca."));
        }
    }
    music::toggle();
    music_sync();
}

/// The next .lrc in the folder for this song; it joins at the song's current time.
fn music_next_lyrics() {
    lyr_scan();
    let songs = LYR.with_borrow(|l| l.songs.clone());
    if songs.is_empty() {
        toast("Musik", "Belum ada file .lrc di folder nyxlyrics.");
        return;
    }
    let now = LYR.with_borrow(|l| l.loaded.clone());
    let current = if now.is_empty() { song_lyrics_name() } else { now };
    let next = songs.iter().position(|n| *n == current).map_or(0, |i| (i + 1) % songs.len());
    let name = songs[next].clone();
    if music_lyrics(&name) {
        SONG_PICK.set(Some(name.clone()));
        music_sync();
        toast("Musik", &format!("Lirik: {name}"));
    } else {
        // Remember it anyway, so the next press moves past a broken file.
        music_no_lyrics();
        SONG_PICK.set(Some(name.clone()));
        LYR.with_borrow_mut(|l| l.loaded = name.clone());
        toast("Musik", &format!("{name}.lrc tidak bisa dibaca."));
    }
}

/// While the song is on, its lyrics take their time from the audio; when it ends, they end too.
fn music_sync() {
    if !LINKED.get() {
        return;
    }
    let on = music::active();
    LYR.with_borrow_mut(|l| {
        l.pos = if on { music::position() } else { 0.0 };
        l.playing = music::playing();
    });
    if !on {
        LINKED.set(false);
    }
}

/// Stops the song and its lyrics together.
fn music_stop() {
    music::stop();
    music_sync();
}

fn music_card(o: Opts) -> Card {
    let clock = |s: f32| format!("{}:{:02}", s as u32 / 60, s as u32 % 60);
    let loaded = LYR.with_borrow(|l| l.loaded.clone());
    let lyrics = if loaded.is_empty() { song_lyrics_name() } else { loaded };
    let shift = LYR.with_borrow(|l| l.shift);
    let state = if music::playing() { "Main" } else if music::active() { "Jeda" } else { "Mati" };
    let mut c = card(Cat::Lyric, "note", music::TITLE, "Lagu + lirik. Saklar: pill lirik");
    c.toggle = Some((o.lyric, Act::Opt(9)));
    c.sample = format!("{state} {} / {} | Vol {}% | Lirik {shift:+.1} dtk: {lyrics}", clock(music::position()), clock(music::LENGTH), music::volume());
    c.per_row = 2;
    c.buttons = vec![
        button(if music::playing() { "Jeda" } else { "Putar" }, Act::Music(0)),
        button("Stop", Act::Music(1)),
        button("Volume -", Act::Music(2)),
        button("Volume +", Act::Music(3)),
        button("Lirik lebih lambat", Act::Lyr(3)),
        button("Lirik lebih cepat", Act::Lyr(4)),
        button("Ganti lirik", Act::Music(4)),
        button("Posisi lirik", Act::EditAt(4)),
    ];
    c.full = true;
    c
}

/// What the lyrics pill needs this frame.
struct LyrNow {
    text: String,
    /// How far the current line has been sung (0 to 1); drives the highlighted word.
    frac: f32,
    /// Seconds since the current line started (for the light streak on a new line).
    since: f32,
    playing: bool,
    pos: f32,
    /// How far the whole song is (0 to 1).
    progress: f32,
}

/// The current line for the clock; None while no song is loaded.
fn lyr_now() -> Option<LyrNow> {
    LYR.with_borrow(|l| {
        if l.lines.is_empty() {
            return None;
        }
        let t = l.pos + l.shift;
        let n = l.lines.partition_point(|(s, _)| *s <= t);
        let total = l.lines.last().map(|x| x.0).unwrap_or(1.0).max(1.0);
        let (text, start, end) = match n.checked_sub(1) {
            Some(i) => (l.lines[i].1.clone(), l.lines[i].0, l.lines.get(n).map(|x| x.0).unwrap_or(l.lines[i].0 + 4.0)),
            None => (String::new(), 0.0, l.lines[0].0),
        };
        let dur = (end - start).clamp(0.8, 8.0) * 0.92;
        Some(LyrNow {
            text,
            frac: ((t - start) / dur).clamp(0.0, 1.0),
            since: (t - start).max(0.0),
            playing: l.playing,
            pos: l.pos,
            progress: (t / total).clamp(0.0, 1.0),
        })
    })
}

fn lyr_song_label() -> String {
    lyr_ensure();
    LYR.with_borrow(|l| l.songs.get(l.pick).cloned().unwrap_or_else(|| "-".to_string()))
}

/// `/nyx l ...`: `list`, a song number, `pause`, `stop`, `+` and `-` (half a second earlier or later).
fn lyric_command(arg: Option<&str>, number: Option<usize>) {
    if let Some(n) = number {
        lyr_scan();
        let ok = LYR.with_borrow_mut(|l| {
            if n >= 1 && n <= l.songs.len() {
                l.pick = n - 1;
                true
            } else {
                false
            }
        });
        if ok {
            lyr_load();
        } else {
            toast("Lyrics", "Nomor lagu tidak ada. Lihat /nyx l list");
        }
        return;
    }
    match arg {
        None | Some("list") => {
            lyr_scan();
            let text = LYR.with_borrow(|l| {
                if l.songs.is_empty() {
                    "Belum ada .lrc di folder nyxlyrics".to_string()
                } else {
                    l.songs.iter().enumerate().take(8).map(|(i, s)| format!("{}. {}", i + 1, s)).collect::<Vec<_>>().join(" | ")
                }
            });
            toast("Lyrics", &text);
        }
        Some("play" | "pause") => lyr_toggle(),
        Some("stop") => lyr_stop(),
        Some("+") => lyr_shift(0.5),
        Some("-") => lyr_shift(-0.5),
        _ => toast("Lyrics", "/nyx l list | <no> | pause | stop | + | -"),
    }
}

/// A small notice at the top of the screen, in place of a chat line.
pub(super) fn toast(source: &str, message: &str) {
    let message = message.trim();
    if message.is_empty() {
        return;
    }
    let life = (2.6 + message.chars().count() as f32 * 0.045).clamp(3.0, 7.0);
    TOASTS.with_borrow_mut(|q| {
        q.push_back(Toast { source: source.to_string(), text: message.to_string(), at: Instant::now(), life });
        while q.len() > 6 {
            q.pop_front();
        }
    });
}

/// `text` broken into at most `limit` lines of `max` width at `scale`; the last one ends in "..." when cut.
fn wrap(game: &Game<'_>, text: &str, max: f32, scale: f32, limit: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if cur.is_empty() || game.native_text_width(&next) * scale <= max {
            cur = next;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > limit {
        lines.truncate(limit);
        if let Some(last) = lines.last_mut() {
            last.push_str("...");
        }
    }
    lines
}

/// Where the notices start when the lyrics pill (`pill`) is up and in their way: just below it.
/// None keeps them at the very top (no pill, or a pill dragged aside or low on the screen).
fn toast_top(pill: Option<[f32; 4]>, sw: f32, sh: f32) -> Option<f32> {
    let [x, y, w, h] = pill?;
    let column = (sw - 24.0).clamp(80.0, 190.0);
    let left = (sw - column) / 2.0;
    let in_way = x < left + column && x + w > left && y < sh / 3.0;
    if in_way { Some(y + h + 4.0) } else { None }
}

/// The notices, stacked under each other at the top center. Each one drops in with a small
/// bounce and a flash of its edge while a streak of light crosses it; a bar shows how long it
/// stays. On the way out it shrinks and slides up, and the ones below glide up after it.
fn draw_toasts(game: &Game<'_>, batch: &mut HudBatch, pill: Option<[f32; 4]>) {
    let now = Instant::now();
    TOASTS.with_borrow_mut(|q| q.retain(|n| now.duration_since(n.at).as_secs_f32() < n.life));
    let list: Vec<(String, String, f32, f32)> = TOASTS.with_borrow(|q| {
        q.iter().map(|n| (n.source.clone(), n.text.clone(), now.duration_since(n.at).as_secs_f32(), n.life)).collect()
    });
    if list.is_empty() {
        return;
    }
    let o = opts();
    let t = theme(o);
    let (a1, a2) = accents(o);
    let size = game.gui_size();
    let sw = size.0;
    let max_w = (sw - 24.0).clamp(80.0, 190.0);
    let white = 0xFFFF_FFFF;
    let below = toast_top(pill, sw, size.1);
    let mut y = below.unwrap_or(6.0);
    for (source, text, age, life) in list {
        let lines = wrap(game, &text, max_w - 18.0, 0.85, 4);
        let text_w = lines.iter().map(|l| game.native_text_width(l) * 0.85).fold(0.0_f32, f32::max).min(max_w - 18.0);
        let src_w = game.native_text_width(&source) * 0.7;
        let w = (text_w.max(src_w) + 18.0).max(60.0);
        let h = 6.0 + 7.0 + lines.len() as f32 * 8.0 + 2.0;
        let x = ((sw - w) / 2.0).floor();
        let k_in = (age / 0.38).clamp(0.0, 1.0);
        let k_out = ((life - age) / 0.3).clamp(0.0, 1.0);
        let leaving = k_out < 1.0;
        let out = k_out * k_out * (3.0 - 2.0 * k_out);
        let k = if leaving { out } else { ease_out_back(k_in) };
        // Below the pill a notice only moves a little, so it never slides over the lyrics.
        let slide = if below.is_some() { 2.0 } else { h + 8.0 };
        let top = y - slide * (1.0 - k);
        if top + h > 0.0 {
            let start = batch.vertices.len();
            let flash = if o.fx >= 1 { (1.0 - age / 0.55).clamp(0.0, 1.0) } else { 0.0 };
            if flash > 0.0 {
                rrect(game, batch, [x - 2.0, top - 2.0, w + 4.0, h + 4.0], 7.0, with_alpha(a1, (flash * 90.0) as u32), with_alpha(a2, (flash * 70.0) as u32));
            }
            rrect(game, batch, [x - 0.5, top - 0.5, w + 1.0, h + 1.0], 5.5, lerp(with_alpha(a1, 0xD0), 0xFFFF_FFFF, flash * 0.85), lerp(with_alpha(a2, 0xB0), 0xFFFF_FFFF, flash * 0.6));
            rrect_g(game, batch, [x, top, w, h], 5.0, with_alpha(lerp(t.top, a1, 0.16), 0xF2), with_alpha(lerp(t.bot, a2, 0.16), 0xF6));
            rrect(game, batch, [x + 1.0, top + 1.0, w - 2.0, h * 0.4], 4.0, 0x20FF_FFFF, 0x00FF_FFFF);
            rrect(game, batch, [x + 3.5, top + 4.0, 2.0, h - 8.0], 1.0, a1, a2);
            text_at(game, batch, &source, [x + 10.0, top + 3.5], w - 14.0, 0.7, a1);
            for (i, line) in lines.iter().enumerate() {
                text_at(game, batch, line, [x + 10.0, top + 11.0 + i as f32 * 8.0], w - 14.0, 0.85, white);
            }
            if !leaving {
                let left = (1.0 - age / life).clamp(0.0, 1.0);
                hbar(game, batch, [x + 8.0, top + h - 2.5, (w - 16.0) * left, 1.0], a1, a2);
            }
            if o.fx >= 2 && age < 0.7 {
                sweep(game, batch, [x + 1.0, top + 2.0, w - 2.0, h - 4.0], age / 0.7, 0x48FF_FFFF);
            }
            let s = if leaving { 0.92 + 0.08 * out } else { 0.88 + 0.12 * k.min(1.06) };
            if o.fx >= 1 && (s - 1.0).abs() > 0.002 {
                batch.scale_since(start, x + w / 2.0, top, s, s);
            }
        }
        y += (h + 3.0) * (if leaving { out } else { 1.0 });
    }
}

fn theme(o: Opts) -> &'static Theme {
    &PALETTE[o.theme as usize % PALETTE.len()]
}

fn with_alpha(color: u32, alpha: u32) -> u32 {
    (color & 0x00FF_FFFF) | (alpha << 24)
}

fn say(_game: &mut Game<'_>, message: &str) {
    toast("LumiNyx Client", message);
}

fn in_rect(point: [f32; 2], rect: [f32; 4]) -> bool {
    let [px, py] = point;
    let [x, y, w, h] = rect;
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Resident memory of the game in MB, from /proc (Linux and Android); None elsewhere.
fn rss_mb() -> Option<u32> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|l| l.starts_with("VmRSS:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some((kb / 1024) as u32)
}

/// Clicks of the left (0) and right (1) button in the last second.
fn cps() -> [u32; 2] {
    let now = Instant::now();
    CLICKS.with_borrow_mut(|c| {
        [0, 1].map(|i| {
            while c[i].front().is_some_and(|t| now.duration_since(*t) > Duration::from_secs(1)) {
                c[i].pop_front();
            }
            c[i].len() as u32
        })
    })
}

/// Follows keys and mouse buttons for the Keystrokes box and the CPS counter.
fn track(key: &str, pressed: bool) {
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
    let held = HELD.get();
    HELD.set(if pressed { held | bit } else { held & !bit });
    if pressed && (bit == K_LEFT || bit == K_RIGHT) {
        let side = usize::from(bit == K_RIGHT);
        CLICKS.with_borrow_mut(|c| {
            let q = &mut c[side];
            q.push_back(Instant::now());
            if q.len() > 64 {
                q.pop_front();
            }
        });
    }
}

/// Asks for the menu. It opens on a coming frame, once the game is back in the world (a
/// command is typed in the chat, which is not the world yet).
pub(super) fn open(game: &mut Game<'_>) {
    // The old menu is gone: the switches live in the LumiNyx hub, tab Mods.
    say(game, "Menu lama dimatikan. Buka menu LumiNyx lalu tab Mods.");
}

fn try_open(game: &mut Game<'_>) {
    let left = WANT.get();
    if left == 0 {
        return;
    }
    if active() {
        WANT.set(0);
        return;
    }
    if game.screen == super::Screen::Playing && game.player.is_some() && game.title.is_none() {
        WANT.set(0);
        game.open_options_at(false, horizon_client::options_ui::Page::Mods);
        game.options_to_game = true;
        game.capture(false);
        OPEN_AT.set(Some(Instant::now()));
        CLOSE_AT.set(None);
        SCROLL.set(0);
        MENU.set(Some(Menu { page: 0, back: true }));
        if WANT_EDIT.take() {
            EDIT.set(true);
            DRAG.set(None);
        }
    } else if left == 1 {
        WANT.set(0);
        WANT_EDIT.set(false);
        say(game, "Menu gagal dibuka: tutup chat atau inventori, lalu coba lagi.");
    } else {
        WANT.set(left - 1);
    }
}

/// The menu is asked to go (x, a tap outside, Escape): it shrinks away first, then `close` runs.
fn begin_close(game: &mut Game<'_>) {
    if CLOSE_AT.get().is_some() {
        return;
    }
    if EDIT.get() {
        close(game);
        return;
    }
    CLOSE_AT.set(Some(Instant::now()));
}

pub(super) fn close(game: &mut Game<'_>) {
    OPEN_AT.set(None);
    CLOSE_AT.set(None);
    game.dragging = false;
    EDIT.set(false);
    DRAG.set(None);
    let back = MENU.take().is_some_and(|m| m.back);
    if back && game.screen == super::Screen::Options && game.player.is_some() && game.title.is_none() {
        game.screen = super::Screen::Playing;
        game.keys.clear();
        game.capture(true);
    }
    game.options_to_game = false;
}

/// The menu is up but the mod was switched off: it goes.
fn lost(game: &mut Game<'_>) -> bool {
    if active() && !game.native_on(ID) {
        close(game);
        return true;
    }
    false
}

/// Every frame: the FPS and play time counters tick, the menu opens when asked, and goes when
/// another screen took over (death, disconnect).
pub(super) fn frame(game: &mut Game<'_>, elapsed: std::time::Duration) {
    poll_cmd();
    reload_cfg();
    if game.native_window() {
        let dt = elapsed.as_secs_f32();
        lyr_tick(dt);
        // The song ends with the world or the mod.
        if music::active() && (game.player.is_none() || game.title.is_some() || !game.native_on(ID)) {
            music_stop();
        }
        music_sync();
        if let Some(error) = music::take_error() {
            toast("Musik", &format!("Gagal memutar: {error}"));
        }
        let mut s = STATS.get();
        if dt > 0.0 {
            s.acc += dt;
            s.frames += 1;
            if s.acc >= 0.5 {
                s.fps = (s.frames as f32 / s.acc).round() as u32;
                s.acc = 0.0;
                s.frames = 0;
            }
            if game.player.is_some() && game.title.is_none() {
                s.play += dt;
            }
        }
        if dt > 0.0 && (opts().mem || active()) {
            s.mem_acc += dt;
            if s.mem_acc >= 2.0 {
                s.mem_acc = 0.0;
                s.mem = rss_mb().unwrap_or(0);
            }
        }
        STATS.set(s);
        low_health(game);
        let on = game.native_on(ID);
        extra::frame(game, elapsed, on);
        try_open(game);
        drag_step(game);
        if let Some(at) = CLOSE_AT.get() {
            if at.elapsed().as_secs_f32() >= CLOSE_SECS {
                close(game);
            }
        }
    }
    if game.native_window() && active() && (game.screen != super::Screen::Options || !game.native_on(ID)) {
        close(game);
    }
}

/// One notice when health drops to 3 hearts (6 points) or less. It can come again only after
/// health is back above 4 hearts, so it does not repeat while health hovers at the limit.
fn low_health(game: &mut Game<'_>) {
    if !opts().warn || !game.native_on(ID) || game.title.is_some() {
        LOW.set(false);
        return;
    }
    let Some(health) = game.player.as_ref().map(|p| p.health.health()) else { return };
    if health > 8.0 || health <= 0.0 {
        LOW.set(false);
    } else if health <= 6.0 && !LOW.get() {
        LOW.set(true);
        say(game, "Darah tipis!");
    }
}

pub(super) fn key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if game.native_window() && game.native_on(ID) {
        track(key, pressed);
    }
    if !pressed || !game.native_playing() {
        return;
    }
    if key != game.native_mod_key(ID, KEY, DEFAULT_KEY) {
        return;
    }
    if !game.native_on(ID) {
        say(game, "LumiNyx Client sedang mati. Nyalakan di Options > Mods.");
        return;
    }
    open(game);
}

/// `/nyx` opens the menu. `/nyx r <no>` presses a NyxRecorder button, `/nyx p <no>` a
/// NyxReplay button, by the numbers 1, 2, 3... in the Recording page.
pub(super) fn command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    if *ran {
        return;
    }
    let mut words = command.trim().trim_start_matches('/').split_whitespace();
    if words.next() != Some("nyx") {
        return;
    }
    *ran = true;
    if !game.native_on(ID) {
        say(game, "LumiNyx Client sedang mati. Nyalakan di Options > Mods.");
        return;
    }
    let rest: Vec<&str> = words.collect();
    let action = rest.first().copied();
    let arg = rest.get(1).copied();
    let number = arg.and_then(|n| n.parse::<usize>().ok());
    match (action, number) {
        (None | Some("menu"), _) => open(game),
        (Some("r"), Some(n)) if n >= 1 => press(game, 0, n - 1),
        (Some("p"), Some(n)) if n >= 1 => press(game, 1, n - 1),
        (Some("l"), _) => lyric_command(arg, number),
        _ => say(game, "Perintah: /nyx (buka menu) | /nyx r <no> | /nyx p <no> | /nyx l (lirik)"),
    }
}

pub(super) fn listed(mods: &mut Vec<super::native_hooks::NativeMod>) {
    use horizon_client_render::nyxrecorder as rec;
    let mut keys: Vec<[String; 3]> = vec![[rec::KEY.into(), "Rekam layar mulai/berhenti".into(), rec::DEFAULT_KEY.into()]];
    for &(name, label, key) in super::nyxreplay_glue::KEYS.iter() {
        keys.push([name.into(), label.into(), key.into()]);
    }
    keys.push([KEY.into(), "Buka menu".into(), DEFAULT_KEY.into()]);
    mods.push(super::native_hooks::NativeMod {
        id: ID.into(),
        title: format!("LumiNyx Client v{VERSION}"),
        description: "Rekam layar, replay kamera, crosshair, FPS, memori, koordinat, Keystrokes, CPS dan lirik (.lrc), dengan menu sentuh LumiNyx Client (tombol N). TikTok @nyxraa.a".into(),
        keys,
    });
}

/// The mod's page in Options > Mods: one button that opens the menu.
pub(super) fn settings(_mod_id: &str, _buttons: &mut Vec<String>) {}

pub(super) fn click(_game: &mut Game<'_>, _mod_id: &str, _button: usize) {}

/// Button `index` of tab 0 (NyxRecorder) or tab 1 (NyxReplay).
fn press(game: &mut Game<'_>, tab: u8, index: usize) {
    use horizon_client_render::nyxrecorder as rec;
    if tab == 0 {
        if game.native_on(rec::ID) {
            let message = rec::click(index);
            toast("Recorder", &message);
        } else {
            say(game, "NyxRecorder sedang mati di Options > Mods.");
        }
    } else {
        super::nyxreplay_glue::click(game, replay::ID, index);
    }
}

fn labels(tab: u8) -> Vec<String> {
    use horizon_client_render::nyxrecorder as rec;
    if tab == 0 { rec::buttons() } else { replay::state().buttons() }
}

fn status(tab: u8) -> String {
    use horizon_client_render::nyxrecorder as rec;
    if tab == 0 { rec::status() } else { replay::state().status() }
}

fn onoff(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

/// The quick settings buttons on Home, with what they do.
fn quick_items(o: Opts) -> Vec<(String, Act)> {
    vec![
        (format!("Keys {}", onoff(o.keys)), Act::Opt(6)),
        (format!("CPS {}", onoff(o.cps)), Act::Opt(7)),
        ("Crosshair".into(), Act::Opt(1)),
        ("HUD Editor".into(), Act::Edit),
        ("Theme".into(), Act::Opt(5)),
        ("Lirik".into(), Act::PageSec(PG_MEDIA, 0)),
    ]
}

// ---- Feature cards: one card per feature, on every page but Home ----

/// The color family of a card.
#[derive(Clone, Copy)]
enum Cat {
    Pvp,
    Info,
    Lyric,
    Look,
    /// Follows the menu theme (Recording and Settings).
    Plain,
}

fn cat_colors(cat: Cat, o: Opts) -> (u32, u32) {
    match cat {
        Cat::Pvp => (0xFFFF_9F43, 0xFFFF_6B35),
        Cat::Info => (0xFF4D_A3FF, 0xFF3D_74E0),
        Cat::Lyric => (0xFFB0_7CFF, 0xFF7C_52E8),
        Cat::Look => (0xFF3D_DC97, 0xFF22_A878),
        Cat::Plain => accents(o),
    }
}

/// The color family of a page, for the dot next to its title.
fn page_cat(page: u8) -> Cat {
    match page {
        PG_FIGHT => Cat::Pvp,
        PG_HUD => Cat::Info,
        PG_MEDIA => Cat::Lyric,
        PG_LOOK => Cat::Look,
        _ => Cat::Plain,
    }
}

struct Card {
    cat: Cat,
    icon: &'static str,
    name: &'static str,
    desc: &'static str,
    /// The ON/OFF switch at the top right: its state and what a tap does.
    toggle: Option<(bool, Act)>,
    /// A status label in the place of the switch (it takes no taps).
    badge: Option<(&'static str, bool)>,
    /// A sample of what the feature shows.
    sample: String,
    /// The sample starts with a small picture of the crosshair.
    cross: bool,
    buttons: Vec<(String, Act)>,
    /// At most this many buttons in one row.
    per_row: usize,
    /// A low card with only the icon, the name and the description.
    slim: bool,
    /// The card takes the whole row.
    full: bool,
}

fn card(cat: Cat, icon: &'static str, name: &'static str, desc: &'static str) -> Card {
    Card { cat, icon, name, desc, toggle: None, badge: None, sample: String::new(), cross: false, buttons: Vec::new(), per_row: 3, slim: false, full: false }
}

fn button(label: &str, act: Act) -> (String, Act) {
    (label.to_string(), act)
}

/// The lyrics page: song, timing, looks and how to use it.
fn lyric_cards(o: Opts) -> Vec<Card> {
    lyr_ensure();
    let mut how = card(Cat::Lyric, "tool", "Lirik", "Taruh love_me_not.lrc di folder nyxlyrics");
    how.slim = true;
    how.full = true;
    vec![music_card(o), how]
}

/// The recording page: every button of NyxRecorder (tab 0) or NyxReplay (tab 1), grouped. The
/// labels are shortened to fit; button `i` still presses button `i`.
fn rec_cards(tab: u8) -> Vec<Card> {
    let names = labels(tab);
    let full = |i: usize| names.get(i).map(String::as_str).unwrap_or("");
    // What follows ": " in a label such as "Kualitas: 75".
    let value = |i: usize| full(i).split_once(": ").map(|x| x.1).unwrap_or("-");
    let active = full(0).starts_with("Berhenti");
    let press = |label: String, i: usize| (label, Act::Press(i + 100 * tab as usize));
    if tab == 0 {
        let mut rec = card(Cat::Plain, "rec", "Perekaman", "Video layar tanpa suara");
        rec.badge = Some((if active { "REC" } else { "Siap" }, active));
        rec.sample = "REC 00:12".to_string();
        rec.per_row = 1;
        rec.buttons = vec![press((if active { "Berhenti merekam" } else { "Mulai merekam" }).to_string(), 0), press("Status".to_string(), 4)];

        let mut quality = card(Cat::Plain, "bars", "Kualitas video", "Untuk rekaman berikutnya");
        quality.sample = format!("{} | {} fps | q{}", value(1), value(2), value(3));
        quality.per_row = 1;
        quality.buttons = vec![press(format!("Resolusi: {}", value(1)), 1), press(format!("FPS: {}", value(2)), 2), press(format!("Mutu: {}", value(3)), 3)];
        vec![rec, quality]
    } else {
        let speed = value(4);
        let mut run = card(Cat::Plain, "rec", "Rekam & putar", "Gerak kamera");
        run.badge = Some((if active { "REC" } else { "Siap" }, active));
        run.sample = "REC 00:12".to_string();
        run.buttons = vec![press((if active { "Stop rek." } else { "Rekam" }).to_string(), 0), press("Putar/jeda".to_string(), 1), press("Hentikan".to_string(), 2)];

        let mut file = card(Cat::Plain, "bolt", "Pemutaran", "File, kecepatan, loop");
        file.sample = format!("> 00:05 / 01:00 {speed}");
        file.buttons = vec![press("Berikutnya".to_string(), 3), press(speed.to_string(), 4), press(format!("Loop {}", value(5)), 5)];

        let mut path = card(Cat::Plain, "aim", "Jalur kamera", "Minimal 2 titik");
        let points = full(6).split_once('(').and_then(|x| x.1.split_once(')')).map(|x| x.0).unwrap_or("0");
        path.sample = format!("titik {points}");
        path.buttons = vec![press("+ Titik".to_string(), 6), press("Putar".to_string(), 7), press("Hapus".to_string(), 8)];

        let mut view = card(Cat::Plain, "eye", "Tampilan replay", "Indikator dan badan");
        view.sample = format!("|| 00:05 / 01:00 {speed}");
        view.per_row = 2;
        view.buttons = vec![press(format!("Info {}", value(9)), 9), press(format!("Badan {}", if value(10) == "tampil" { "ON" } else { "OFF" }), 10)];

        vec![run, file, path, view]
    }
}

/// The Extra page: three tabs of cards for the 1.6.6 features.
fn extra_cards(tab: u8) -> Vec<Card> {
    let f = extra::flags();
    let sw = |label: &str, on: bool, n: u8| (format!("{label} {}", if on { "ON" } else { "OFF" }), Act::Extra(n));
    let pos = |i: u8| button("Atur posisi", Act::EditAt(5 + i));
    let make = |cat, icon, name, desc, sample: &str, toggle: Option<(bool, u8)>, buttons: Vec<(String, Act)>| {
        let mut c = card(cat, icon, name, desc);
        c.sample = sample.to_string();
        c.toggle = toggle.map(|(on, n)| (on, Act::Extra(n)));
        c.per_row = 2;
        c.buttons = buttons;
        c
    };
    match tab {
        0 => vec![
            make(Cat::Pvp, "grid", "Armor HUD", "Sisa durability", "363/363", Some((f.armor, 0)), vec![sw("Awas", f.dura, 1), pos(0)]),
            make(Cat::Pvp, "clock", "Efek potion", "Nama dan sisa waktu", "Speed 1:30", Some((f.effects, 2)), vec![pos(1)]),
            make(Cat::Pvp, "grid", "Item", "Totem, apel, panah", "Totem x2", Some((f.items, 3)), vec![sw("CD", f.cool, 4), pos(2)]),
            make(Cat::Pvp, "aim", "Darah target", "Cek aturan server", "Steve: 20 HP", Some((f.target, 9)), vec![sw("Totem", f.totem, 8), pos(4)]),
        ],
        1 => vec![
            make(Cat::Info, "bars", "Ping", "Plus speed dan jam", "Ping: 35 ms", Some((f.ping, 5)), vec![sw("Speed", f.speed, 6), sw("Jam", f.clock, 7), pos(3)]),
            make(Cat::Info, "bolt", "Item baru", "Barang yang masuk", "+3 Apel", Some((f.pickup, 10)), vec![pos(5)]),
            make(Cat::Info, "grid", "Tab list", "Nama dan ping", "Pemain: 12", Some((f.tab, 11)), Vec::new()),
        ],
        _ => vec![
            make(Cat::Look, "pal", "Warna teks", "Teks HUD", extra::color_name(), None, vec![(format!("Warna: {}", extra::color_name()), Act::Extra(15))]),
            make(Cat::Look, "eye", "Transparansi", "Mode Background", extra::alpha_name(), None, vec![(format!("Isi: {}", extra::alpha_name()), Act::Extra(16))]),
            make(Cat::Look, "sun", "Bayangan", "Bayangan teks", "Teks HUD", Some((f.shadow, 14)), Vec::new()),
            make(Cat::Look, "grid", "Kotak extra", "Ikon dan ringkas", "363/363", None, vec![sw("Ikon", f.icons, 12), sw("Ringkas", f.compact, 13)]),
        ],
    }
}

/// A titled group of cards on a page.
struct Section {
    title: String,
    /// A short note at the right end of the title line.
    note: String,
    cards: Vec<Card>,
}

fn section(title: &str, cards: Vec<Card>) -> Section {
    Section { title: title.to_string(), note: String::new(), cards }
}

/// The sections of a page (Home has none). Similar features sit together in one section.
fn page_sections(game: &Game<'_>, menu: Menu, o: Opts) -> Vec<Section> {
    let stats = STATS.get();
    match menu.page {
        PG_FIGHT => {
            let mut keys = card(Cat::Pvp, "grid", "Keystrokes", "WASD, spasi, dan klik");
            keys.toggle = Some((o.keys, Act::Opt(6)));
            keys.sample = "W A S D | LMB RMB".to_string();
            keys.buttons = vec![button("Atur posisi", Act::EditAt(2))];
            let mut cps = card(Cat::Pvp, "pvp", "CPS", "Klik per detik: kiri | kanan");
            cps.toggle = Some((o.cps, Act::Opt(7)));
            cps.sample = "CPS 7 | 3".to_string();
            cps.buttons = vec![button("Atur posisi", Act::EditAt(3))];
            let mut warn = card(Cat::Pvp, "pvp", "Darah tipis", "Notif saat sisa 3 hati");
            warn.toggle = Some((o.warn, Act::Opt(11)));
            warn.sample = "Darah tipis!".to_string();
            let mut gear = extra_cards(0);
            let target = gear.split_off(3);
            vec![section("Dasar", vec![keys, cps, warn]), section("Perlengkapan", gear), section("Target", target)]
        }
        PG_HUD => {
            let mut fps = card(Cat::Info, "bars", "FPS", "Frame per detik di HUD");
            fps.toggle = Some((o.fps, Act::Opt(0)));
            fps.sample = format!("FPS {}", stats.fps);
            fps.buttons = vec![button("Atur posisi", Act::EditAt(0))];
            let mut mem = card(Cat::Info, "chip", "Memori", "RAM game di HUD");
            mem.toggle = Some((o.mem, Act::Opt(8)));
            mem.sample = if stats.mem > 0 { format!("MEM {} MB", stats.mem) } else { "MEM - MB".to_string() };
            mem.buttons = vec![button("Atur posisi", Act::EditAt(0))];
            let mut coords = card(Cat::Info, "aim", "Koordinat", "Posisimu di HUD");
            coords.toggle = Some((o.coords, Act::Opt(4)));
            coords.sample = match game.player.as_ref() {
                Some(p) => format!("XYZ {:.0} {:.0} {:.0}", p.position.x, p.position.y, p.position.z),
                None => "XYZ 120 64 -35".to_string(),
            };
            coords.buttons = vec![button("Atur posisi", Act::EditAt(1))];
            let mut played = card(Cat::Info, "clock", "Playtime", "Lama bermain sesi ini");
            played.sample = play_time(stats.play);
            played.buttons = vec![button("Reset playtime", Act::Reset)];
            vec![section("Performa", vec![fps, mem]), section("Posisi dan waktu", vec![coords, played]), section("Info tambahan", extra_cards(1))]
        }
        PG_LOOK => {
            let mut theme_card = card(Cat::Look, "pal", "Tema", "7 pilihan warna menu");
            theme_card.sample = format!("Tema: {}", THEMES[o.theme as usize % THEMES.len()]);
            theme_card.per_row = THEMES.len();
            theme_card.buttons = THEMES.iter().enumerate().map(|(i, name)| (name.to_string(), Act::Theme(i as u8))).collect();
            let mut fx = card(Cat::Look, "sun", "Efek cahaya", "Low, Medium, atau High");
            fx.sample = format!("Efek: {}", FX[o.fx as usize % FX.len()]);
            fx.per_row = 3;
            fx.buttons = FX.iter().enumerate().map(|(i, name)| (name.to_string(), Act::Fx(i as u8))).collect();
            let style = STYLES[o.style as usize % STYLES.len()];
            let color = COLORS[o.color as usize % COLORS.len()].0;
            let mut cross = card(Cat::Look, "aim", "Crosshair", "Bidikan di tengah layar");
            cross.toggle = Some((o.cross, Act::Opt(1)));
            cross.sample = color.to_string();
            cross.cross = true;
            cross.per_row = 1;
            cross.buttons = vec![(format!("Gaya: {style}"), Act::Opt(2)), (format!("Warna: {color}"), Act::Opt(3))];
            let mut shaders = card(Cat::Look, "sun", "Shaders", "Efek cahaya dan bayangan");
            shaders.badge = Some(("Segera", false));
            shaders.sample = "Belum tersedia".to_string();
            shaders.buttons = vec![button("Belum tersedia", Act::Soon("Shaders"))];
            let mut place = card(Cat::Look, "grid", "Posisi HUD", "Seret dan ubah ukuran");
            place.sample = format!("{NB} kotak HUD");
            place.per_row = 1;
            place.buttons = vec![button("Edit posisi", Act::Edit), button("Reset posisi dan ukuran", Act::ResetPos)];
            let mode = if o.hot { "Hotbar" } else { "Background" };
            let mut look = card(Cat::Look, "eye", "Gaya HUD", "FPS, XYZ, Keys, dan CPS");
            look.sample = format!("Mode: {mode}");
            look.per_row = 1;
            look.buttons = vec![(format!("Gaya: {mode}"), Act::Opt(10))];
            let mut hud = vec![place, look];
            hud.extend(extra_cards(2));
            vec![section("Menu", vec![theme_card, fx]), section("Layar", vec![cross, shaders]), section("HUD", hud)]
        }
        PG_MEDIA => {
            let mut rec = section("Rekam layar", rec_cards(0));
            rec.note = status(0);
            let mut replay_section = section("Replay kamera", rec_cards(1));
            replay_section.note = status(1);
            vec![section("Musik dan lirik", lyric_cards(o)), rec, replay_section]
        }
        PG_SETTINGS => {
            let mut reset = card(Cat::Plain, "gear", "Reset pengaturan", "Semua kembali ke awal");
            reset.sample = "Langsung diterapkan".to_string();
            reset.buttons = vec![button("Reset semua pengaturan", Act::ResetAll)];
            let mut about = card(Cat::Plain, "note", "Tentang", "Ikuti di TikTok");
            about.sample = "TikTok @nyxraa.a".to_string();
            about.per_row = 1;
            about.buttons = vec![button("Info TikTok", Act::About)];
            let mut close_card = card(Cat::Plain, "pvp", "Tutup menu", "Kembali ke permainan");
            close_card.sample = "Atau tekan Escape".to_string();
            close_card.buttons = vec![button("Tutup menu", Act::Close)];
            vec![section("Menu", vec![reset, about, close_card])]
        }
        _ => Vec::new(),
    }
}

/// A card with its place on the screen: the box, the switch and the buttons.
struct Slot {
    card: Card,
    rect: [f32; 4],
    switch: [f32; 4],
    buttons: Vec<[f32; 4]>,
    /// While gliding past an edge: the line the card is squashed toward, and its height factor.
    squash: (f32, f32),
}

fn button_rects(rect: [f32; 4], count: usize, per_row: usize) -> Vec<[f32; 4]> {
    if count == 0 {
        return Vec::new();
    }
    let [x, y, w, h] = rect;
    let per = per_row.clamp(1, count);
    let rows = count.div_ceil(per);
    let (bh, gap) = (10.0, 1.5);
    let (left, width) = (x + 6.0, w - 9.0);
    let top = y + h - 2.5 - rows as f32 * bh - (rows - 1) as f32 * gap;
    (0..count)
        .map(|i| {
            let row = i / per;
            // A last row with fewer buttons shares the whole width.
            let here = if row + 1 == rows { count - row * per } else { per };
            let bw = (width - (here - 1) as f32 * gap) / here as f32;
            [left + (i % per) as f32 * (bw + gap), top + row as f32 * (bh + gap), bw, bh]
        })
        .collect()
}

/// Height of a card: its text, then its rows of buttons.
fn card_h(c: &Card) -> f32 {
    if c.slim {
        return 14.0;
    }
    if c.buttons.is_empty() {
        return 32.0;
    }
    let per = c.per_row.clamp(1, c.buttons.len());
    let rows = c.buttons.len().div_ceil(per) as f32;
    31.0 + rows * 10.0 + (rows - 1.0) * 1.5 + 2.5
}

const HEAD_H: f32 = 10.0;
const ROW_GAP: f32 = 3.0;
/// How far a finger drags the cards for one row of scrolling.
const DRAG_ROW: f32 = 16.0;
/// Width of the column with the up and down buttons, and the height of each button.
const NAV_W: f32 = 18.0;
const NAV_H: f32 = 28.0;
/// How fast the page catches up with where it is scrolled to (higher is faster).
const GLIDE_SPEED: f32 = 13.0;

/// One row of a page: a section title, or one or two cards side by side.
struct Row {
    head: Option<(String, String)>,
    cards: Vec<Card>,
    h: f32,
}

fn page_rows(game: &Game<'_>, menu: Menu, o: Opts) -> Vec<Row> {
    let mut rows = Vec::new();
    for sec in page_sections(game, menu, o) {
        rows.push(Row { head: Some((sec.title, sec.note)), cards: Vec::new(), h: HEAD_H });
        let mut it = sec.cards.into_iter().peekable();
        while let Some(c) = it.next() {
            let pair = !c.full && matches!(it.peek(), Some(n) if !n.full);
            if pair {
                let n = it.next().unwrap();
                let h = card_h(&c).max(card_h(&n));
                rows.push(Row { head: None, cards: vec![c, n], h });
            } else {
                let h = card_h(&c);
                rows.push(Row { head: None, cards: vec![c], h });
            }
        }
    }
    rows
}

/// The row where the n-th section of a page starts.
fn section_row(game: &Game<'_>, menu: Menu, o: Opts, n: usize) -> usize {
    let mut seen = 0;
    for (i, r) in page_rows(game, menu, o).iter().enumerate() {
        if r.head.is_some() {
            if seen == n {
                return i;
            }
            seen += 1;
        }
    }
    0
}

/// What is on screen of a page right now: the cards, the section titles and the scroll bar.
struct PageView {
    slots: Vec<Slot>,
    heads: Vec<([f32; 4], String, String, (f32, f32))>,
    /// The up and down buttons, and the row each one scrolls to (None at the end of the page).
    up: [f32; 4],
    down: [f32; 4],
    up_to: Option<usize>,
    down_to: Option<usize>,
    /// The scroll bar track and its thumb (only when the page is longer than the screen).
    track: Option<[f32; 4]>,
    thumb: [f32; 4],
    /// The area the rows fill.
    port: [f32; 4],
    top: usize,
}

fn page_view(game: &Game<'_>, menu: Menu, o: Opts, content: [f32; 4]) -> PageView {
    let rows = page_rows(game, menu, o);
    let [cx, cy, cw, ch] = content;
    let (y0, avail) = (cy + 15.0, ch - 15.0 - 4.0);
    let total = rows.iter().map(|r| r.h).sum::<f32>() + ROW_GAP * rows.len().saturating_sub(1) as f32;
    let scrolls = total > avail + 0.01;
    // The first row that still lets all the rows after it fit: the furthest the page can scroll.
    let mut first = rows.len();
    let mut acc = 0.0f32;
    for (i, r) in rows.iter().enumerate().rev() {
        let need = acc + r.h + if acc > 0.0 { ROW_GAP } else { 0.0 };
        if need > avail + 0.01 {
            break;
        }
        acc = need;
        first = i;
    }
    let max_top = if scrolls { first } else { 0 };
    let cursor = game.native_cursor();
    let mut top = SCROLL.get().min(max_top);
    let nav_x = cx + cw - NAV_W - 2.0;
    let up = [nav_x, y0, NAV_W, NAV_H];
    let down = [nav_x, y0 + avail - NAV_H, NAV_W, NAV_H];
    let (track_y, track_h) = (y0 + NAV_H + 3.0, (avail - 2.0 * NAV_H - 6.0).max(1.0));
    if SBDRAG.get() && max_top > 0 {
        let f = ((cursor[1] - track_y) / track_h).clamp(0.0, 1.0);
        top = (f * max_top as f32).round() as usize;
    } else if let Some((start_y, start_top)) = CDRAG.get() {
        let d = ((start_y - cursor[1]) / DRAG_ROW).round() as i64;
        top = (start_top as i64 + d).clamp(0, max_top as i64) as usize;
    }
    top = top.min(max_top);
    SCROLL.set(top);

    // One press moves one row of cards; a section title travels along with the row under it.
    let is_head = |i: usize| rows.get(i).is_some_and(|r| r.head.is_some());
    let down_to = (top < max_top).then(|| (top + if is_head(top) { 2 } else { 1 }).min(max_top));
    let up_to = (top > 0).then(|| {
        let n = top - 1;
        if n > 0 && is_head(n - 1) { n - 1 } else { n }
    });

    // Where each row starts, counted from the top of the whole page.
    let mut offs = Vec::with_capacity(rows.len());
    let mut at = 0.0f32;
    for r in &rows {
        offs.push(at);
        at += r.h + ROW_GAP;
    }
    let goal = offs.get(top).copied().unwrap_or(0.0);
    let pos = glide(menu.page, goal);
    // The two resting places around the shown offset, and how far it is from the first to the second.
    let a = offs.iter().take(max_top + 1).rposition(|&v| v <= pos + 0.001).unwrap_or(0);
    let b = (a + 1).min(max_top);
    let f = if b > a { ((pos - offs[a]) / (offs[b] - offs[a])).clamp(0.0, 1.0) } else { 0.0 };
    // 1 when row `i` is shown while the page rests at row `t`.
    let fits: Vec<[f32; 2]> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| [a, b].map(|t| if i >= t && offs[i] - offs.get(t).copied().unwrap_or(0.0) + r.h <= avail + 0.01 { 1.0 } else { 0.0 }))
        .collect();

    let (x0, full) = (cx + 4.0, cw - 8.0 - NAV_W);
    let half = (full - 3.0) / 2.0;
    let mut slots = Vec::new();
    let mut heads = Vec::new();
    for (i, r) in rows.into_iter().enumerate() {
        let y = y0 + offs[i] - pos;
        let shown = fits[i][0] + (fits[i][1] - fits[i][0]) * f;
        // Never outside the page area: a row crossing an edge is squashed toward the inside.
        let inside = ((y + r.h).min(y0 + avail) - y.max(y0)) / r.h;
        let k = shown.min(inside).min(1.0);
        if k <= 0.06 {
            continue;
        }
        let k = if k > 0.995 { 1.0 } else { k };
        let squash = (if y < y0 { y + r.h } else { y }, k);
        if let Some((title, note)) = r.head {
            heads.push(([x0, y, full, r.h], title, note, squash));
        } else {
            for (n, card) in r.cards.into_iter().enumerate() {
                let rect = if card.full { [x0, y, full, r.h] } else { [x0 + n as f32 * (half + 3.0), y, half, r.h] };
                let switch = [rect[0] + rect[2] - 28.0, rect[1] + 3.0, 25.0, 10.0];
                let buttons = button_rects(rect, card.buttons.len(), card.per_row);
                slots.push(Slot { card, rect, switch, buttons, squash });
            }
        }
    }
    let track_x = nav_x + (NAV_W - 3.0) / 2.0;
    let track = if scrolls { Some([track_x, track_y, 3.0, track_h]) } else { None };
    let th = if scrolls { (track_h * avail / total).clamp(8.0_f32.min(track_h), track_h) } else { track_h };
    let end = offs.get(max_top).copied().unwrap_or(0.0);
    let ty = track_y + (track_h - th) * if end > 0.0 { (pos / end).clamp(0.0, 1.0) } else { 0.0 };
    PageView { slots, heads, up, down, up_to, down_to, track, thumb: [track_x, ty, 3.0, th], port: [cx, y0, cw - NAV_W - 2.0, avail], top }
}

/// Moves the shown scroll offset toward `goal`, fast at first and slowing down as it arrives.
/// A new page, or a menu that was not on screen for a moment, starts at the goal at once.
fn glide(page: u8, goal: f32) -> f32 {
    let now = Instant::now();
    let pos = match GLIDE.get() {
        Some((p, pos, at)) if p == page && now.duration_since(at).as_secs_f32() < 0.25 => {
            let dt = now.duration_since(at).as_secs_f32();
            let next = pos + (goal - pos) * (1.0 - (-GLIDE_SPEED * dt).exp());
            if (goal - next).abs() < 0.25 { goal } else { next }
        }
        _ => goal,
    };
    GLIDE.set(Some((page, pos, now)));
    pos
}

/// One up or down button: a big arrow, dim when there is nowhere left to go.
fn nav_button(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], up: bool, live: bool, hover: bool, t: &Theme, o: Opts) {
    pill(game, batch, rect, 5.0, t, false, live && hover, o);
    let color = if live { 0xFFFF_FFFF } else { 0x6000_0000 | t.dim };
    let (mx, my) = (rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0);
    let tip = if up { -3.5 } else { 3.5 };
    stroke(game, batch, [mx - 4.5, my - tip * 0.6], [mx, my + tip * 0.6], 1.8, color);
    stroke(game, batch, [mx, my + tip * 0.6], [mx + 4.5, my - tip * 0.6], 1.8, color);
}

/// The wheel (or a touch scroll) while the menu is up: moves the page by rows.
pub(super) fn scroll(game: &mut Game<'_>, amount: f32) -> bool {
    if !taken(game) {
        return false;
    }
    if MENU.get().is_none() || EDIT.get() || !amount.is_finite() {
        return true;
    }
    let acc = SCROLL_ACC.get() + amount;
    let steps = acc.trunc();
    SCROLL_ACC.set(acc - steps);
    let delta = (-steps as i64).clamp(-3, 3);
    if delta != 0 {
        SCROLL.set((SCROLL.get() as i64 + delta).max(0) as usize);
    }
    true
}

/// What a tap at `point` does on a card page.
fn card_hit(slots: &[Slot], point: [f32; 2]) -> Option<Act> {
    // A card that is still gliding past an edge is not where it is drawn, so it takes no taps.
    for slot in slots.iter().filter(|s| s.squash.1 >= 1.0) {
        if let Some((_, act)) = slot.card.toggle {
            // A little bigger than the drawn switch, for fingers.
            let [x, y, w, h] = slot.switch;
            if in_rect(point, [x - 2.0, y - 2.0, w + 4.0, h + 3.0]) {
                return Some(act);
            }
        }
        for (rect, (_, act)) in slot.buttons.iter().zip(&slot.card.buttons) {
            if in_rect(point, *rect) {
                return Some(*act);
            }
        }
    }
    None
}

fn run(game: &mut Game<'_>, menu: Menu, act: Act) {
    match act {
        Act::Opt(n) => {
            let mut o = opts();
            match n {
                0 => o.fps = !o.fps,
                1 => o.cross = !o.cross,
                2 => o.style = (o.style + 1) % STYLES.len() as u8,
                3 => o.color = (o.color + 1) % COLORS.len() as u8,
                4 => o.coords = !o.coords,
                5 => o.theme = (o.theme + 1) % THEMES.len() as u8,
                6 => o.keys = !o.keys,
                7 => o.cps = !o.cps,
                8 => o.mem = !o.mem,
                9 => o.lyric = !o.lyric,
                10 => o.hot = !o.hot,
                11 => o.warn = !o.warn,
                _ => {}
            }
            set_opts(o);
        }
        Act::Lyr(n) => match n {
            0 => {
                lyr_scan();
                let has = LYR.with_borrow_mut(|l| {
                    if l.songs.is_empty() {
                        return false;
                    }
                    if !l.loaded.is_empty() {
                        l.pick = (l.pick + 1) % l.songs.len();
                    }
                    true
                });
                if has {
                    lyr_load();
                } else {
                    toast("Lyrics", "Belum ada lagu. Taruh file .lrc di folder nyxlyrics.");
                }
            }
            1 => lyr_toggle(),
            2 => lyr_stop(),
            3 => lyr_shift(-0.5),
            _ => lyr_shift(0.5),
        },
        Act::Music(n) => match n {
            0 => music_toggle(),
            1 => music_stop(),
            2 => music::change_volume(-10),
            3 => music::change_volume(10),
            _ => music_next_lyrics(),
        },
        Act::Press(i) => press(game, (i / 100) as u8, i % 100),
        Act::Soon(name) => say(game, &format!("{name} belum tersedia di versi ini.")),
        Act::Page(p) => {
            SCROLL.set(0);
            MENU.set(Some(Menu { page: p, back: menu.back }));
        }
        Act::PageSec(p, n) => {
            let m = Menu { page: p, back: menu.back };
            MENU.set(Some(m));
            SCROLL.set(section_row(game, m, opts(), usize::from(n)));
        }
        Act::Reset => {
            let mut s = STATS.get();
            s.play = 0.0;
            STATS.set(s);
        }
        Act::Edit => {
            EDIT.set(true);
            DRAG.set(None);
        }
        Act::EditAt(idx) => {
            PICK.set(usize::from(idx).min(NB - 1));
            EDIT.set(true);
            DRAG.set(None);
        }
        Act::Theme(i) => {
            let mut o = opts();
            o.theme = i % THEMES.len() as u8;
            set_opts(o);
        }
        Act::ResetPos => {
            let mut o = opts();
            o.at = [[-1.0, -1.0]; NB];
            o.scale = [1.0; NB];
            set_opts(o);
            say(game, "Posisi dan ukuran HUD dikembalikan.");
        }
        Act::Fx(i) => {
            let mut o = opts();
            o.fx = i % FX.len() as u8;
            set_opts(o);
        }
        Act::About => say(game, "TikTok: @nyxraa.a (tiktok.com/@nyxraa.a)"),
        Act::Extra(n) => extra::toggle(n),
        Act::ResetAll => {
            set_opts(DEFAULT_OPTS);
            extra::reset();
            say(game, "Semua pengaturan dikembalikan ke awal.");
        }
        Act::Close => begin_close(game),
    }
}

struct Layout {
    panel: [f32; 4],
    close: [f32; 4],
    side_box: [f32; 4],
    side: Vec<[f32; 4]>,
    content: [f32; 4],
    items: Vec<[f32; 4]>,
    welcome: [f32; 4],
    cards: [[f32; 4]; 4],
    quick: [f32; 4],
    news: [f32; 4],
    foot: [f32; 4],
}

fn layout(game: &Game<'_>) -> Layout {
    let size = game.gui_size();
    let (vw, vh) = (size.0, size.1);
    let w = (vw - 16.0).clamp(300.0, 440.0);
    let h = (vh - 16.0).clamp(160.0, 235.0);
    let x = ((vw - w) / 2.0).floor();
    let y = ((vh - h) / 2.0).floor();
    let head = 22.0;
    let foot = 14.0;
    let sw = (w * 0.215).clamp(64.0, 96.0);
    let sy = y + head;
    let sh = h - head - foot - 3.0;
    let row = (sh - 4.0) / PAGES.len() as f32;
    let side: Vec<[f32; 4]> = (0..PAGES.len()).map(|i| [x + 7.0, sy + 2.0 + i as f32 * row, sw - 6.0, row - 1.5]).collect();
    let cx = x + 8.0 + sw;
    let cw = x + w - 4.0 - cx;

    // Home: welcome card, four stat cards, quick settings and news.
    let wh = (sh * 0.24).clamp(28.0, 48.0);
    let card_h = (sh * 0.16).clamp(22.0, 32.0);
    let qy = sy + wh + card_h + 6.0;
    let qh = (sy + sh - qy).max(30.0);
    let qw = (cw * 0.66).floor();
    let card_w = (cw - 9.0) / 4.0;
    let cards = [0, 1, 2, 3].map(|i| [cx + i as f32 * (card_w + 3.0), sy + wh + 3.0, card_w, card_h]);

    // Quick settings: two rows of three.
    let bw = (qw - 8.0 - 6.0) / 3.0;
    let bh = (qh - 14.0 - 4.0 - 3.0) / 2.0;
    let items: Vec<[f32; 4]> = (0..6).map(|i| [cx + 4.0 + (i % 3) as f32 * (bw + 3.0), qy + 14.0 + (i / 3) as f32 * (bh + 3.0), bw, bh]).collect();
    Layout {
        panel: [x, y, w, h],
        close: [x + w - 18.0, y + 4.0, 13.0, 12.0],
        side_box: [x + 4.0, sy, sw, sh],
        side,
        content: [cx, sy, cw, sh],
        items,
        welcome: [cx, sy, cw, wh],
        cards,
        quick: [cx, qy, qw, qh],
        news: [cx + qw + 3.0, qy, cw - qw - 3.0, qh],
        foot: [x + 5.0, y + h - 12.0, w - 10.0, 9.0],
    }
}

// ---- Drawing: everything is built from boxes of 0.5 game unit (about one screen pixel) ----

fn sn(v: f32) -> f32 {
    (v * 2.0).round() / 2.0
}

fn put(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], color: u32) {
    if rect[2] > 0.0 && rect[3] > 0.0 {
        game.native_fill(batch, rect, color);
    }
}

fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let ch = |s: u32| -> u32 {
        let x = ((a >> s) & 0xFF) as f32;
        let y = ((b >> s) & 0xFF) as f32;
        (x + (y - x) * t).round().clamp(0.0, 255.0) as u32
    };
    (ch(24) << 24) | (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

/// A rounded box with a vertical gradient. The corners are stepped in rows of 0.5 unit.
fn rrect(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], radius: f32, top: u32, bottom: u32) {
    let [x, y, w, h] = rect;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0);
    let mut yy = 0.0f32;
    while yy < h {
        let edge = yy < r || yy >= h - r;
        let mut step = if edge { 0.5 } else { 2.0f32.min(h - r - yy) };
        step = step.min(h - yy);
        if step <= 0.0 {
            break;
        }
        let mid = yy + step / 2.0;
        let d = if mid < r {
            r - mid
        } else if mid > h - r {
            mid - (h - r)
        } else {
            0.0
        };
        let inset = if d > 0.0 { sn(r - (r * r - d * d).max(0.0).sqrt()) } else { 0.0 };
        put(game, batch, [x + inset, y + yy, w - 2.0 * inset, step], lerp(top, bottom, mid / h));
        yy += step;
    }
}

fn ellipse(game: &Game<'_>, batch: &mut HudBatch, cx: f32, cy: f32, rx: f32, ry: f32, color: u32) {
    let mut y = sn(cy - ry);
    while y < cy + ry {
        let c = (y + 0.25 - cy) / ry;
        let k = 1.0 - c * c;
        if k > 0.0 {
            let hw = sn(rx * k.sqrt());
            put(game, batch, [cx - hw, y, 2.0 * hw, 0.5], color);
        }
        y += 0.5;
    }
}

fn ellipse_ring(game: &Game<'_>, batch: &mut HudBatch, cx: f32, cy: f32, rx: f32, ry: f32, t: f32, upper: bool, color: u32) {
    let mut y = sn(cy - ry);
    while y < cy + ry {
        let dy = y + 0.25 - cy;
        if !upper || dy <= 0.0 {
            let k = 1.0 - (dy / ry) * (dy / ry);
            if k > 0.0 {
                let hw = sn(rx * k.sqrt());
                let (irx, iry) = (rx - t, ry - t);
                let ki = if irx > 0.0 && iry > 0.0 { 1.0 - (dy / iry) * (dy / iry) } else { 0.0 };
                if ki > 0.0 {
                    let ihw = sn(irx * ki.sqrt());
                    put(game, batch, [cx - hw, y, hw - ihw, 0.5], color);
                    put(game, batch, [cx + ihw, y, hw - ihw, 0.5], color);
                } else {
                    put(game, batch, [cx - hw, y, 2.0 * hw, 0.5], color);
                }
            }
        }
        y += 0.5;
    }
}

/// A filled polygon, row by row.
fn poly(game: &Game<'_>, batch: &mut HudBatch, pts: &[[f32; 2]], color: u32) {
    if pts.len() < 3 {
        return;
    }
    let min_y = pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
    let max_y = pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    let mut y = sn(min_y);
    while y < max_y {
        let c = y + 0.25;
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if (a[1] <= c && b[1] > c) || (b[1] <= c && a[1] > c) {
                xs.push(a[0] + (c - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for pair in xs.chunks(2) {
            if pair.len() == 2 {
                let (x0, x1) = (sn(pair[0]), sn(pair[1]));
                put(game, batch, [x0, y, x1 - x0, 0.5], color);
            }
        }
        y += 0.5;
    }
}

fn stroke(game: &Game<'_>, batch: &mut HudBatch, a: [f32; 2], b: [f32; 2], t: f32, color: u32) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * t / 2.0, dx / len * t / 2.0);
    poly(game, batch, &[[a[0] + nx, a[1] + ny], [b[0] + nx, b[1] + ny], [b[0] - nx, b[1] - ny], [a[0] - nx, a[1] - ny]], color);
}

/// The plain N of the older logo, `s` times its base size of 14 x 13 units.
#[allow(dead_code)]
fn logo(game: &Game<'_>, batch: &mut HudBatch, x: f32, y: f32, s: f32, color: u32) {
    let p = |a: f32, b: f32| [x + a * s, y + b * s];
    poly(game, batch, &[p(0.0, 13.0), p(3.2, 13.0), p(3.2, 5.0), p(10.8, 13.0), p(14.0, 13.0), p(14.0, 0.0), p(10.8, 0.0), p(10.8, 8.0), p(3.2, 0.0), p(0.0, 0.0)], color);
}

/// An icon in an 8 x 8 box at (x, y).
fn icon(game: &Game<'_>, batch: &mut HudBatch, kind: &str, x: f32, y: f32, c: u32, dark: u32) {
    let p = |a: f32, b: f32| [x + a, y + b];
    match kind {
        "home" => poly(game, batch, &[p(0.0, 3.6), p(4.0, 0.0), p(8.0, 3.6), p(7.0, 3.6), p(7.0, 8.0), p(1.0, 8.0), p(1.0, 3.6)], c),
        "bolt" => poly(game, batch, &[p(4.8, 0.0), p(1.0, 4.6), p(3.6, 4.6), p(2.6, 8.0), p(7.0, 3.2), p(4.4, 3.2)], c),
        "eye" => {
            ellipse_ring(game, batch, x + 4.0, y + 4.0, 4.0, 2.8, 0.9, false, c);
            ellipse(game, batch, x + 4.0, y + 4.0, 1.5, 1.5, c);
        }
        "pvp" => {
            stroke(game, batch, p(1.0, 1.0), p(7.0, 7.0), 1.4, c);
            stroke(game, batch, p(7.0, 1.0), p(1.0, 7.0), 1.4, c);
        }
        "rec" => {
            rrect(game, batch, [x, y + 1.5, 5.5, 5.0], 1.0, c, c);
            poly(game, batch, &[p(5.5, 3.2), p(8.0, 1.6), p(8.0, 6.4), p(5.5, 4.8)], c);
        }
        "pal" => {
            ellipse(game, batch, x + 4.0, y + 4.0, 4.0, 3.6, c);
            ellipse(game, batch, x + 2.6, y + 3.2, 0.7, 0.7, dark);
            ellipse(game, batch, x + 4.6, y + 2.2, 0.7, 0.7, dark);
            ellipse(game, batch, x + 5.8, y + 4.2, 0.7, 0.7, dark);
        }
        "tool" => {
            stroke(game, batch, p(1.5, 7.0), p(5.5, 3.0), 1.6, c);
            ellipse(game, batch, x + 6.0, y + 2.4, 2.0, 2.0, c);
        }
        "gear" => ellipse_ring(game, batch, x + 4.0, y + 4.0, 3.8, 3.8, 1.3, false, c),
        "aim" => {
            ellipse_ring(game, batch, x + 4.0, y + 4.0, 3.2, 3.2, 0.8, false, c);
            stroke(game, batch, p(4.0, 0.0), p(4.0, 8.0), 0.8, c);
            stroke(game, batch, p(0.0, 4.0), p(8.0, 4.0), 0.8, c);
        }
        "clock" => {
            ellipse_ring(game, batch, x + 4.0, y + 4.0, 3.8, 3.8, 0.9, false, c);
            stroke(game, batch, p(4.0, 2.0), p(4.0, 4.2), 0.8, c);
            stroke(game, batch, p(4.0, 4.2), p(5.8, 5.2), 0.8, c);
        }
        "chip" => {
            rrect(game, batch, [x + 1.0, y + 1.0, 6.0, 6.0], 1.0, c, c);
            put(game, batch, [x + 2.5, y + 2.5, 3.0, 3.0], dark);
        }
        "bars" => {
            put(game, batch, [x + 0.5, y + 4.5, 1.8, 3.5], c);
            put(game, batch, [x + 3.1, y + 2.5, 1.8, 5.5], c);
            put(game, batch, [x + 5.7, y, 1.8, 8.0], c);
        }
        "wifi" => {
            ellipse(game, batch, x + 4.0, y + 7.0, 0.9, 0.9, c);
            ellipse_ring(game, batch, x + 4.0, y + 7.0, 3.0, 3.0, 0.8, true, c);
            ellipse_ring(game, batch, x + 4.0, y + 7.0, 5.2, 5.2, 0.8, true, c);
        }
        "sun" => {
            ellipse(game, batch, x + 4.0, y + 4.0, 1.8, 1.8, c);
            stroke(game, batch, p(4.0, 0.0), p(4.0, 1.4), 0.8, c);
            stroke(game, batch, p(4.0, 6.6), p(4.0, 8.0), 0.8, c);
            stroke(game, batch, p(0.0, 4.0), p(1.4, 4.0), 0.8, c);
            stroke(game, batch, p(6.6, 4.0), p(8.0, 4.0), 0.8, c);
        }
        "note" => {
            ellipse(game, batch, x + 2.0, y + 6.4, 1.8, 1.5, c);
            ellipse(game, batch, x + 6.2, y + 5.4, 1.8, 1.5, c);
            put(game, batch, [x + 3.0, y + 1.5, 1.0, 5.0], c);
            put(game, batch, [x + 7.0, y + 0.5, 1.0, 5.0], c);
            poly(game, batch, &[p(3.0, 1.5), p(8.0, 0.0), p(8.0, 1.8), p(3.0, 3.3)], c);
        }
        "grid" => {
            for (a, b) in [(0.5, 0.5), (4.5, 0.5), (0.5, 4.5), (4.5, 4.5)] {
                rrect(game, batch, [x + a, y + b, 3.0, 3.0], 0.5, c, c);
            }
        }
        _ => {}
    }
}

fn page_icon(page: usize) -> &'static str {
    ["home", "pvp", "bolt", "pal", "rec", "gear"][page % 6]
}

fn quick_icon(i: usize) -> &'static str {
    ["bolt", "sun", "aim", "grid", "pal", "note"][i % 6]
}

/// Text at `scale` (1.0 = 8 units tall), shrunk to fit `max` wide, left at `at`.
fn text_at(game: &Game<'_>, batch: &mut HudBatch, text: &str, at: [f32; 2], max: f32, scale: f32, color: u32) {
    let tw = game.native_text_width(text) * scale;
    let fit = if tw > max && tw > 0.0 { max / tw } else { 1.0 };
    let s = scale * fit;
    let start = batch.vertices.len();
    game.native_text(batch, text, at, color & 0x00FF_FFFF, false);
    if (s - 1.0).abs() > 0.001 {
        batch.scale_since(start, at[0], at[1], s, s);
    }
}

/// The same, centered on `mid_x`.
fn text_mid(game: &Game<'_>, batch: &mut HudBatch, text: &str, mid_x: f32, y: f32, max: f32, scale: f32, color: u32) {
    let tw = game.native_text_width(text) * scale;
    let fit = if tw > max && tw > 0.0 { max / tw } else { 1.0 };
    text_at(game, batch, text, [mid_x - tw * fit / 2.0, y], max, scale, color);
}

// ---- Looks and motion added in 1.6: accent pairs, gradients, lines, the emblem, easing ----

/// Main and second accent color of each theme (the two ends of every gradient).
const ACC: [(u32, u32); 7] = [
    (0xFF4D_E8FF, 0xFF9B_6BFF),
    (0xFFA7_8BFA, 0xFF5B_8CFF),
    (0xFF9A_A4B2, 0xFF5F_6B7A),
    (0xFFFF_5C6C, 0xFFFF_9A5C),
    (0xFF3D_DC97, 0xFF3D_B5DC),
    (0xFFFF_7AB6, 0xFFB0_7CFF),
    (0xFFF5_C451, 0xFFFF_8A4D),
];

/// Seconds the menu takes to pop in and to pop out.
const OPEN_SECS: f32 = 0.26;
const CLOSE_SECS: f32 = 0.16;

fn accents(o: Opts) -> (u32, u32) {
    ACC[o.theme as usize % ACC.len()]
}

fn shade(color: u32, k: f32) -> u32 {
    lerp(color, 0xFF00_0000, k)
}

/// 0 to 1 with a small overshoot near the end.
fn ease_out_back(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let c1 = 1.70158f32;
    let c3 = c1 + 1.0;
    let u = x - 1.0;
    1.0 + c3 * u * u * u + c1 * u * u
}

/// How far the menu is on screen (0 to 1) and whether it is on its way out.
fn anim_progress() -> (f32, bool) {
    if let Some(at) = CLOSE_AT.get() {
        let p = 1.0 - at.elapsed().as_secs_f32() / CLOSE_SECS;
        return (p.clamp(0.0, 1.0), true);
    }
    if let Some(at) = OPEN_AT.get() {
        return ((at.elapsed().as_secs_f32() / OPEN_SECS).clamp(0.0, 1.0), false);
    }
    (1.0, false)
}

/// A rounded box with a diagonal gradient from `a` (top left) to `b` (bottom right).
fn rrect_g(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], radius: f32, a: u32, b: u32) {
    let [x, y, w, h] = rect;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let r = radius.min(w / 2.0).min(h / 2.0);
    let seg = (w / 40.0).clamp(2.0, 8.0);
    let mut yy = 0.0f32;
    while yy < h {
        let edge = yy < r || yy >= h - r;
        let mut step = if edge { 0.5 } else { 2.0f32.min(h - r - yy) };
        step = step.min(h - yy);
        if step <= 0.0 {
            break;
        }
        let mid = yy + step / 2.0;
        let d = if mid < r {
            r - mid
        } else if mid > h - r {
            mid - (h - r)
        } else {
            0.0
        };
        let inset = if d > 0.0 { sn(r - (r * r - d * d).max(0.0).sqrt()) } else { 0.0 };
        let (x0, x1) = (x + inset, x + w - inset);
        let v = mid / h;
        let mut sx = x0;
        while sx < x1 {
            let sw = seg.min(x1 - sx);
            let u = ((sx - x) + sw / 2.0) / w;
            put(game, batch, [sx, y + yy, sw, step], lerp(a, b, (0.7 * u + 0.3 * v).clamp(0.0, 1.0)));
            sx += sw;
        }
        yy += step;
    }
}

/// A thin horizontal bar whose color runs from `a` on the left to `b` on the right.
fn hbar(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], a: u32, b: u32) {
    let [x, y, w, h] = rect;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let mut sx = 0.0f32;
    while sx < w {
        let sw = 2.0f32.min(w - sx);
        put(game, batch, [x + sx, y, sw, h], lerp(a, b, ((sx + sw / 2.0) / w).clamp(0.0, 1.0)));
        sx += sw;
    }
}

/// Thin slanted lines (a stripe texture) inside `rect`, `gap` units apart.
fn diag(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], gap: f32, color: u32) {
    let [x, y, w, h] = rect;
    if w <= 2.0 || h <= 2.0 {
        return;
    }
    let end = x + w + y + h;
    let mut c = x + y;
    while c < end {
        let mut yy = y;
        while yy < y + h - 1.0 {
            let xx = c - yy;
            if xx >= x && xx <= x + w - 1.0 {
                put(game, batch, [sn(xx), yy, 1.0, 1.0], color);
            }
            yy += 1.0;
        }
        c += gap;
    }
}

/// A slanted streak of light that crosses `rect` once as `p` goes from 0 to 1.
fn sweep(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], p: f32, color: u32) {
    let [x, y, w, h] = rect;
    if w <= 8.0 || h <= 4.0 {
        return;
    }
    let fade = (p.clamp(0.0, 1.0) * std::f32::consts::PI).sin().max(0.0);
    let a = ((color >> 24) as f32 * fade).round() as u32;
    if a == 0 {
        return;
    }
    let bw = (w * 0.12).clamp(8.0, 22.0);
    let slant = (h * 0.35).min(30.0);
    let xc = x - bw - slant + (w + 2.0 * (bw + slant)) * p.clamp(0.0, 1.0);
    let cl = |v: f32| v.clamp(x, x + w);
    poly(game, batch, &[[cl(xc + slant), y], [cl(xc + slant + bw), y], [cl(xc + bw), y + h], [cl(xc), y + h]], with_alpha(color, a));
}

fn scaled_pts(pts: &[[f32; 2]], x: f32, y: f32, s: f32) -> Vec<[f32; 2]> {
    pts.iter().map(|p| [x + p[0] * s, y + p[1] * s]).collect()
}

/// The NYX Client emblem `w` units wide with its top left at (x, y): the N in `white`, the
/// orbit ring, block and sparkle in the two accent colors.
fn emblem(game: &Game<'_>, batch: &mut HudBatch, x: f32, y: f32, w: f32, white: u32, c1: u32, c2: u32) {
    let s = w / LOGO_W;
    for &pts in LOGO_WHITE.iter() {
        poly(game, batch, &scaled_pts(pts, x, y, s), white);
    }
    poly(game, batch, &scaled_pts(LOGO_BLUE[0], x, y, s), c1);
    poly(game, batch, &scaled_pts(LOGO_BLUE[1], x, y, s), lerp(c1, c2, 0.55));
    poly(game, batch, &scaled_pts(LOGO_BLUE[2], x, y, s), c1);
    poly(game, batch, &scaled_pts(LOGO_BLUE[3], x, y, s), lerp(c1, 0xFFFF_FFFF, 0.5));
}

/// A button: a glass box, or (when `on`) a gradient one with a bright rim.
fn pill(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], radius: f32, t: &Theme, on: bool, hover: bool, o: Opts) {
    if on {
        let (a1, a2) = accents(o);
        let [x, y, w, h] = rect;
        rrect(game, batch, [x - 0.5, y - 0.5, w + 1.0, h + 1.0], radius + 0.5, with_alpha(a1, 0xD0), with_alpha(a2, 0xB0));
        rrect_g(game, batch, rect, radius, shade(a1, 0.28), shade(a2, 0.28));
        if h >= 8.0 {
            rrect(game, batch, [x + 0.5, y + 0.5, w - 1.0, h * 0.42], (radius - 0.5).max(1.0), 0x28FF_FFFF, 0x00FF_FFFF);
        }
    } else {
        glass(game, batch, rect, radius, t, if hover { 1 } else { 0 });
    }
}

/// A glass box: halo, then the body. `state` 0 plain, 1 under the finger, 2 selected.
fn glass(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], radius: f32, t: &Theme, state: u8) {
    let [x, y, w, h] = rect;
    rrect(game, batch, [x - 0.5, y - 0.5, w + 1.0, h + 1.0], radius + 0.5, with_alpha(t.edge, 0x70), with_alpha(t.edge, 0x40));
    let (top, bottom) = match state {
        2 => (t.act_top, t.act_bot),
        1 => (t.hov_top, t.hov_bot),
        _ => (t.g_top, t.g_bot),
    };
    rrect(game, batch, rect, radius, top, bottom);
    if h >= 8.0 {
        rrect(game, batch, [x + 0.5, y + 0.5, w - 1.0, h * 0.45], (radius - 0.5).max(1.0), 0x1CFF_FFFF, 0x00FF_FFFF);
    }
}

fn play_time(seconds: f32) -> String {
    let minutes = (seconds / 60.0) as u32;
    format!("{}j {}m", minutes / 60, minutes % 60)
}

fn note(page: u8) -> &'static str {
    match page {
        PG_FIGHT => "Alat bantu saat bertarung.",
        PG_HUD => "Performa dan info di HUD.",
        PG_LOOK => "Tema, efek, dan layar.",
        PG_MEDIA => "Rekam, replay, dan lirik.",
        PG_SETTINGS => "Tersimpan otomatis.",
        _ => "",
    }
}

/// Crosshair bars around (cx, cy) in the chosen style.
fn cross_bars(style: u8, cx: f32, cy: f32) -> Vec<[f32; 4]> {
    match style {
        0 => vec![[cx - 3.0, cy, 7.0, 1.0], [cx, cy - 3.0, 1.0, 7.0]],
        1 => vec![[cx - 1.0, cy - 1.0, 3.0, 3.0]],
        2 => vec![[cx - 3.0, cy - 3.0, 7.0, 1.0], [cx - 3.0, cy + 3.0, 7.0, 1.0], [cx - 3.0, cy - 3.0, 1.0, 7.0], [cx + 3.0, cy - 3.0, 1.0, 7.0]],
        _ => vec![[cx - 5.0, cy, 3.0, 1.0], [cx + 3.0, cy, 3.0, 1.0], [cx, cy - 5.0, 1.0, 3.0], [cx, cy + 3.0, 1.0, 3.0]],
    }
}

/// `text` cut with "..." so that it fits `max` wide at `scale` without shrinking.
fn clip(game: &Game<'_>, text: &str, max: f32, scale: f32) -> String {
    if game.native_text_width(text) * scale <= max {
        return text.to_string();
    }
    let mut cut = text.to_string();
    while cut.pop().is_some() {
        let tried = format!("{cut}...");
        if game.native_text_width(&tried) * scale <= max {
            return tried;
        }
    }
    "...".to_string()
}

/// One feature card: color strip, round icon, name, switch or status, description, sample, buttons.
fn draw_card(game: &Game<'_>, batch: &mut HudBatch, slot: &Slot, t: &Theme, o: Opts, cur: [f32; 2]) {
    let card = &slot.card;
    let [x, y, w, h] = slot.rect;
    let (c1, c2) = cat_colors(card.cat, o);
    let white = 0xFFFF_FFFF;
    let dim = 0xFF00_0000 | t.dim;
    glass(game, batch, slot.rect, 5.0, t, 0);
    rrect_g(game, batch, [x + 0.5, y + 0.5, w - 1.0, h - 1.0], 4.5, with_alpha(c1, 0x34), with_alpha(c2, 0x14));
    rrect(game, batch, [x + 1.5, y + 3.0, 2.0, h - 6.0], 1.0, c1, c2);
    let (iy, radius) = if card.slim { (y + h / 2.0, 5.0) } else { (y + 8.0, 5.5) };
    let ix = x + 11.0;
    ellipse(game, batch, ix, iy, radius, radius, c1);
    ellipse(game, batch, ix, iy, radius - 0.7, radius - 0.7, shade(c2, 0.3));
    icon(game, batch, card.icon, ix - 4.0, iy - 4.0, white, shade(c2, 0.55));
    if card.slim {
        let name_w = game.native_text_width(card.name);
        text_at(game, batch, card.name, [x + 20.0, y + (h - 8.0) / 2.0], w - 24.0, 1.0, white);
        let dx = x + 26.0 + name_w;
        text_at(game, batch, card.desc, [dx, y + (h - 5.6) / 2.0], (x + w - 4.0 - dx).max(10.0), 0.7, dim);
        return;
    }
    let right = if card.toggle.is_some() || card.badge.is_some() { 31.0 } else { 4.0 };
    text_at(game, batch, card.name, [x + 20.0, y + 4.5], w - 20.0 - right, 0.95, white);
    let sw = slot.switch;
    let mid = sw[0] + sw[2] / 2.0;
    if let Some((on, _)) = card.toggle {
        if on {
            rrect(game, batch, [sw[0] - 0.5, sw[1] - 0.5, sw[2] + 1.0, sw[3] + 1.0], 5.5, with_alpha(c1, 0xF0), with_alpha(c2, 0xD0));
            rrect_g(game, batch, sw, 5.0, shade(c1, 0.2), shade(c2, 0.2));
            ellipse(game, batch, sw[0] + sw[2] - 5.0, sw[1] + 5.0, 3.5, 3.5, white);
            text_mid(game, batch, "ON", mid - 4.0, sw[1] + 2.0, sw[2] - 11.0, 0.75, white);
        } else {
            glass(game, batch, sw, 5.0, t, if in_rect(cur, sw) { 1 } else { 0 });
            ellipse(game, batch, sw[0] + 5.0, sw[1] + 5.0, 3.5, 3.5, dim);
            text_mid(game, batch, "OFF", mid + 4.0, sw[1] + 2.0, sw[2] - 11.0, 0.75, dim);
        }
    } else if let Some((label, lit)) = card.badge {
        let (top, bottom) = if lit { (shade(c1, 0.25), shade(c2, 0.25)) } else { (0x5000_0000, 0x5000_0000) };
        rrect(game, batch, sw, 3.0, top, bottom);
        text_mid(game, batch, label, mid, sw[1] + 2.0, sw[2] - 3.0, 0.75, if lit { white } else { dim });
    }
    text_at(game, batch, card.desc, [x + 7.0, y + 14.5], w - 10.0, 0.7, dim);
    // The sample, in a dark box like the HUD's.
    let lead = if card.cross { 11.0 } else { 0.0 };
    let max = (w - 18.0 - lead).max(10.0);
    let sample = clip(game, &card.sample, max, 0.75);
    let tw = (game.native_text_width(&sample) * 0.75).min(max);
    rrect(game, batch, [x + 7.0, y + 20.5, tw + lead + 8.0, 8.5], 2.0, 0x8000_0000, 0x8000_0000);
    if card.cross {
        let (px, py) = (x + 13.0, y + 24.5);
        let color = 0xFF00_0000 | COLORS[o.color as usize % COLORS.len()].1;
        let start = batch.vertices.len();
        for bar in cross_bars(o.style, px, py) {
            put(game, batch, bar, color);
        }
        batch.scale_since(start, px, py, 0.65, 0.65);
    }
    text_at(game, batch, &sample, [x + 11.0 + lead, y + 21.8], max, 0.75, white);
    for (rect, (label, act)) in slot.buttons.iter().zip(&card.buttons) {
        let hover = in_rect(cur, *rect);
        if let Act::Theme(i) = *act {
            // A color swatch; the chosen theme has a white rim.
            let (s1, s2) = ACC[i as usize % ACC.len()];
            let [bx, by, bw, bh] = *rect;
            if i == o.theme {
                rrect(game, batch, [bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0], 4.0, white, white);
            } else if hover {
                rrect(game, batch, [bx - 0.5, by - 0.5, bw + 1.0, bh + 1.0], 3.5, 0x90FF_FFFF, 0x90FF_FFFF);
            }
            rrect_g(game, batch, *rect, 3.0, s1, s2);
            continue;
        }
        let soon = matches!(act, Act::Soon(_));
        let picked = matches!(*act, Act::Fx(i) if i == o.fx);
        pill(game, batch, *rect, 3.5, t, picked, hover, o);
        text_mid(game, batch, label, rect[0] + rect[2] / 2.0, rect[1] + 1.8, rect[2] - 3.0, 0.8, if soon { dim } else { white });
    }
}

fn draw(game: &Game<'_>, batch: &mut HudBatch) -> bool {
    let Some(menu) = MENU.get() else { return false };
    let o = opts();
    let t = theme(o);
    if EDIT.get() {
        draw_editor(game, batch, o, t);
        return true;
    }
    let (a1, a2) = accents(o);
    let (d1, d2) = (shade(a1, 0.28), shade(a2, 0.28));
    let (mut p, closing) = anim_progress();
    if o.fx == 0 {
        // Low: the menu appears and disappears at once.
        p = 1.0;
    }
    let l = layout(game);
    let cur = game.native_cursor();
    let [x, y, w, h] = l.panel;
    let [cx, cy, cw, _] = l.content;
    let white = 0xFFFF_FFFF;
    let fade = |a: u32| -> u32 { (a as f32 * p).round() as u32 };

    // A dark veil over the world and two soft glows in the accent colors; they fade with the menu.
    game.native_fill(batch, [0.0, 0.0, batch.width, batch.height], with_alpha(t.veil, fade(t.veil >> 24)));
    let glow_steps: &[f32] = match o.fx {
        0 => &[],
        1 => &[1.0],
        _ => &[1.0, 0.55],
    };
    for &s in glow_steps {
        ellipse(game, batch, x + w - 8.0, y + 6.0, 70.0 * s, 44.0 * s, with_alpha(a2, fade(0x12)));
        ellipse(game, batch, x + 10.0, y + h - 6.0, 78.0 * s, 46.0 * s, with_alpha(a1, fade(0x10)));
    }

    // Everything from here on pops in together (scaled around the bottom middle of the panel).
    let start = batch.vertices.len();

    // Glow around the panel: one thin layer on Medium, three soft layers on High, none on Low.
    if o.fx >= 1 {
        let layers: &[(f32, u32)] = if o.fx >= 2 { &[(6.0, 0x10), (3.5, 0x1C), (1.8, 0x30)] } else { &[(2.5, 0x1C)] };
        for &(g, a) in layers {
            rrect(game, batch, [x - 1.0 - g, y - 1.0 - g, w + 2.0 + 2.0 * g, h + 2.0 + 2.0 * g], 8.0 + g, with_alpha(a1, fade(a)), with_alpha(a2, fade(a)));
        }
    }
    // The panel: rim in both accents, glass body that deepens toward the second accent, bright upper band.
    let deep = shade(a2, 0.62);
    let bot = with_alpha(lerp(t.bot, deep, 0.5), 0xD9);
    rrect(game, batch, [x - 1.0, y - 1.0, w + 2.0, h + 2.0], 9.0, with_alpha(a1, 0xC8), with_alpha(a2, 0xA0));
    rrect(game, batch, l.panel, 8.0, t.top, bot);
    rrect(game, batch, [x + 1.0, y + 1.0, w - 2.0, h * 0.28], 7.0, 0x20FF_FFFF, 0x00FF_FFFF);
    // Corner brackets: first accent top left, second accent bottom right.
    let br = 9.0;
    if o.fx >= 1 {
        put(game, batch, [x + 3.0, y + 3.0, br, 1.0], a1);
        put(game, batch, [x + 3.0, y + 3.0, 1.0, br], a1);
        put(game, batch, [x + w - 3.0 - br, y + h - 4.0, br, 1.0], a2);
        put(game, batch, [x + w - 4.0, y + h - 3.0 - br, 1.0, br], a2);
    }
    // High: small sparkles drift slowly up the panel and twinkle.
    if o.fx >= 2 {
        let tm = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f32()).unwrap_or(0.0);
        for i in 0..7 {
            let f = i as f32;
            let px = x + 8.0 + ((f * 0.37 + tm * 0.02 * (1.0 + f * 0.15)) % 1.0) * (w - 16.0);
            let py = y + h - 14.0 - ((f * 0.23 + tm * 0.05 * (1.0 + f * 0.1)) % 1.0) * (h - 30.0);
            let tw = (tm * 2.0 + f * 1.7).sin() * 0.5 + 0.5;
            let c = if i % 2 == 0 { a1 } else { a2 };
            ellipse(game, batch, px, py, 0.8, 0.8, with_alpha(c, fade((48.0 + 160.0 * tw) as u32)));
        }
    }

    // Header: emblem, name in two tones, tagline, close, and a gradient line underneath.
    emblem(game, batch, x + 8.0, y + 5.0, 26.0, white, a1, a2);
    let hx = x + 40.0;
    let lumi_h = game.native_text_width("Lumi");
    let nyx_h = game.native_text_width("Nyx");
    text_at(game, batch, "Lumi", [hx, y + 3.0], w - 84.0, 1.0, a1);
    text_at(game, batch, "Nyx", [hx + lumi_h, y + 3.0], w - 84.0, 1.0, a2);
    text_at(game, batch, "Client", [hx + lumi_h + nyx_h + 3.0, y + 3.0], w - 84.0, 1.0, white);
    text_at(game, batch, "Light Up Your Game.", [hx, y + 12.0], w - 84.0, 0.6, t.dim);
    glass(game, batch, l.close, 3.0, t, if in_rect(cur, l.close) { 1 } else { 0 });
    icon(game, batch, "pvp", l.close[0] + 2.5, l.close[1] + 2.0, white, t.side);
    let line_w = w - 12.0;
    hbar(game, batch, [x + 6.0, y + 19.5, line_w * 0.65, 1.0], a1, a2);
    hbar(game, batch, [x + 6.0 + line_w * 0.65, y + 19.5, line_w * 0.35, 1.0], a2, with_alpha(a2, 0));

    // Sidebar: the page you are on is a gradient button with a bright edge.
    rrect(game, batch, [l.side_box[0] - 0.5, l.side_box[1] - 0.5, l.side_box[2] + 1.0, l.side_box[3] + 1.0], 7.0, with_alpha(a1, 0x60), with_alpha(a2, 0x40));
    rrect(game, batch, l.side_box, 6.5, t.side, t.side);
    for (i, (rect, name)) in l.side.iter().zip(PAGES).enumerate() {
        let on = i as u8 == menu.page;
        if on {
            pill(game, batch, *rect, 4.5, t, true, false, o);
            put(game, batch, [rect[0] + 1.0, rect[1] + 2.5, 1.5, rect[3] - 5.0], 0xE0FF_FFFF);
        } else if in_rect(cur, *rect) {
            rrect(game, batch, *rect, 4.5, t.hov_top, t.hov_bot);
        }
        let color = if on { white } else { 0xFF00_0000 | t.dim };
        icon(game, batch, page_icon(i), rect[0] + 5.0, rect[1] + (rect[3] - 8.0) / 2.0, color, t.side);
        text_at(game, batch, name, [rect[0] + 16.0, rect[1] + (rect[3] - 8.0) / 2.0], rect[2] - 18.0, 1.0, color);
    }

    if menu.page == PG_HOME {
        // Brand card: gradient body with stripes, the emblem, the name in two tones, a version pill.
        let [wx, wy, ww, wh] = l.welcome;
        glass(game, batch, l.welcome, 7.0, t, 0);
        rrect_g(game, batch, [wx + 0.5, wy + 0.5, ww - 1.0, wh - 1.0], 6.5, with_alpha(d1, 0xC0), with_alpha(d2, 0xC0));
        diag(game, batch, [wx + 3.0, wy + 3.0, ww - 6.0, wh - 6.0], 11.0, 0x12FF_FFFF);
        hbar(game, batch, [wx + 8.0, wy + 0.5, ww - 16.0, 1.0], a1, a2);
        hbar(game, batch, [wx + 8.0, wy + wh - 1.5, ww - 16.0, 1.0], a2, a1);
        // Two rings and two dots on the right.
        let rr = (wh / 2.0 - 3.0).max(8.0);
        let (rcx, rcy) = (wx + ww - rr - 6.0, wy + wh / 2.0);
        ellipse_ring(game, batch, rcx, rcy, rr, rr, 0.6, false, 0x44FF_FFFF);
        ellipse_ring(game, batch, rcx, rcy, rr * 0.62, rr * 0.62, 0.6, false, 0x30FF_FFFF);
        ellipse(game, batch, rcx + rr * 0.45, rcy - rr * 0.1, 0.9, 0.9, 0xCCFF_FFFF);
        ellipse(game, batch, rcx - rr * 0.3, rcy + rr * 0.35, 0.6, 0.6, 0x99FF_FFFF);
        // Emblem with a glow behind it.
        let ew = ((wh - 8.0) / (LOGO_H / LOGO_W)).clamp(26.0, 76.0);
        let eh = ew * LOGO_H / LOGO_W;
        let (ex, ey) = (wx + 7.0, wy + (wh - eh) / 2.0);
        if o.fx >= 1 {
            ellipse(game, batch, ex + ew / 2.0, ey + eh / 2.0, ew * 0.55, eh * 0.78, with_alpha(a1, 0x22));
        }
        if o.fx >= 2 {
            ellipse(game, batch, ex + ew / 2.0, ey + eh / 2.0, ew * 0.8, eh * 1.1, with_alpha(a2, 0x14));
        }
        emblem(game, batch, ex, ey, ew, white, a1, a2);
        // Name: "Nyx" in the accent color, "Client" in white, both with a soft shadow.
        let tx = ex + ew + 8.0;
        let tmax = (ww - (tx - wx) - rr * 2.0 - 14.0).max(40.0);
        let ts = if wh < 36.0 { 1.2 } else { 1.6 };
        let name_h = 8.0 * ts;
        let ty = wy + (wh - (name_h + 3.0 + 6.0)) / 2.0;
        let lumi_w = game.native_text_width("Lumi") * ts;
        let nyx_w = game.native_text_width("Nyx") * ts;
        let cli_w = game.native_text_width("Client") * ts;
        let gap = 2.0 * ts;
        let cx2 = tx + lumi_w + nyx_w + gap;
        text_at(game, batch, "Lumi", [tx + 0.5, ty + 0.5], tmax, ts, t.btn_dark);
        text_at(game, batch, "Nyx", [tx + lumi_w + 0.5, ty + 0.5], tmax, ts, t.btn_dark);
        text_at(game, batch, "Client", [cx2 + 0.5, ty + 0.5], tmax, ts, t.btn_dark);
        text_at(game, batch, "Lumi", [tx, ty], tmax, ts, lerp(a1, white, 0.25));
        text_at(game, batch, "Nyx", [tx + lumi_w, ty], tmax, ts, lerp(a2, white, 0.15));
        text_at(game, batch, "Client", [cx2, ty], tmax, ts, white);
        // Version pill right after the name.
        let ver = format!("v{VERSION}");
        let vs = 0.75;
        let vw = game.native_text_width(&ver) * vs + 8.0;
        let (px, py) = (cx2 + cli_w + 5.0, ty + (name_h - 9.0) / 2.0);
        rrect(game, batch, [px - 0.5, py - 0.5, vw + 1.0, 10.0], 4.5, with_alpha(a1, 0xE0), with_alpha(a2, 0xC0));
        rrect(game, batch, [px, py, vw, 9.0], 4.0, shade(a1, 0.55), shade(a2, 0.55));
        text_mid(game, batch, &ver, px + vw / 2.0, py + (9.0 - 8.0 * vs) / 2.0, vw, vs, white);
        // Description.
        text_at(game, batch, "Rekam, replay, dan HUD dengan sentuhan cahaya.", [tx, ty + name_h + 3.0], tmax, 0.75, lerp(a1, white, 0.6));
        // Stat cards, each with a gradient bar on its left edge.
        let stats = menu_stats();
        let labels = ["FPS", "Memory", "Ping", "Playtime"];
        let kinds = ["bars", "chip", "wifi", "clock"];
        for i in 0..4 {
            let r = l.cards[i];
            glass(game, batch, r, 5.0, t, 0);
            rrect(game, batch, [r[0] + 1.5, r[1] + 3.5, 1.5, r[3] - 7.0], 0.7, a1, a2);
            icon(game, batch, kinds[i], r[0] + 5.5, r[1] + (r[3] - 8.0) / 2.0, lerp(a1, white, 0.4), t.btn_dark);
            text_at(game, batch, labels[i], [r[0] + 17.0, r[1] + 3.0], r[2] - 19.0, 0.8, 0xFF00_0000 | t.dim);
            text_at(game, batch, &stats[i], [r[0] + 17.0, r[1] + r[3] - 12.0], r[2] - 19.0, 1.2, white);
        }
        // Quick settings: switched-on buttons are gradient.
        let [qx, qy, _, _] = l.quick;
        glass(game, batch, l.quick, 7.0, t, 0);
        text_at(game, batch, "Quick Settings", [qx + 6.0, qy + 4.0], l.quick[2] - 12.0, 1.0, white);
        let qtw = game.native_text_width("Quick Settings");
        hbar(game, batch, [qx + 10.0 + qtw, qy + 7.5, (l.quick[2] - 16.0 - qtw).max(0.0), 1.0], a1, with_alpha(a1, 0));
        for (i, (rect, (name, act))) in l.items.iter().zip(&quick_items(o)).enumerate() {
            let soon = matches!(act, Act::Soon(_));
            let on = name.ends_with(" ON");
            pill(game, batch, *rect, 5.0, t, on, in_rect(cur, *rect), o);
            let ic = if soon { 0xFF00_0000 | t.dim } else { lerp(a1, white, 0.45) };
            let iy = rect[1] + (rect[3] - 18.0) / 2.0;
            icon(game, batch, quick_icon(i), rect[0] + (rect[2] - 8.0) / 2.0, iy, ic, t.btn_dark);
            text_mid(game, batch, name, rect[0] + rect[2] / 2.0, iy + 11.0, rect[2] - 3.0, 0.8, if soon { 0xFF00_0000 | t.dim } else { white });
        }
        // News.
        let [nx, ny, nw, nh] = l.news;
        glass(game, batch, l.news, 7.0, t, 0);
        text_at(game, batch, "News", [nx + 6.0, ny + 4.0], nw - 12.0, 1.0, white);
        let ntw = game.native_text_width("News");
        hbar(game, batch, [nx + 10.0 + ntw, ny + 7.5, (nw - 16.0 - ntw).max(0.0), 1.0], a2, with_alpha(a2, 0));
        text_at(game, batch, &format!("LumiNyx Client v{VERSION}"), [nx + 6.0, ny + 15.0], nw - 12.0, 0.9, white);
        text_at(game, batch, "Halaman digabung dan", [nx + 6.0, ny + 25.0], nw - 12.0, 0.75, 0xFF00_0000 | t.dim);
        text_at(game, batch, "bisa digulir!", [nx + 6.0, ny + 32.0], nw - 12.0, 0.75, 0xFF00_0000 | t.dim);
        let th = [nx + 6.0, ny + 41.0, nw - 12.0, nh - 47.0];
        if th[3] > 8.0 {
            rrect_g(game, batch, th, 4.0, d1, d2);
            let (tx, ty2, tw, tb) = (th[0], th[1], th[2], th[1] + th[3] - 0.5);
            poly(game, batch, &[[tx + 3.0, tb], [tx + tw * 0.34, ty2 + th[3] * 0.42], [tx + tw * 0.52, ty2 + th[3] * 0.66], [tx + tw * 0.72, ty2 + th[3] * 0.3], [tx + tw - 3.0, tb]], shade(d2, 0.55));
        }
    } else {
        // Every other page: a heading with a dot in the page's color, then sections of cards.
        glass(game, batch, l.content, 7.0, t, 0);
        let (c1, c2) = cat_colors(page_cat(menu.page), o);
        ellipse(game, batch, cx + 9.0, cy + 8.0, 3.2, 3.2, with_alpha(c2, 0x80));
        ellipse(game, batch, cx + 9.0, cy + 8.0, 2.2, 2.2, c1);
        let title = PAGES[menu.page as usize % PAGES.len()];
        text_at(game, batch, title, [cx + 15.0, cy + 4.0], cw - 20.0, 1.0, white);
        // The page's note at the right end of the title row, a line between them.
        let ttw = game.native_text_width(title);
        let text = note(menu.page);
        let room = (cw - ttw - 30.0).max(10.0);
        let nw = (game.native_text_width(text) * 0.7).min(room);
        let nx = cx + cw - 6.0 - nw;
        text_at(game, batch, text, [nx, cy + 5.2], room, 0.7, 0xFF00_0000 | t.dim);
        hbar(game, batch, [cx + 19.0 + ttw, cy + 7.5, (nx - 4.0 - (cx + 19.0 + ttw)).max(0.0), 1.0], c1, with_alpha(c2, 0));
        let view = page_view(game, menu, o, l.content);
        for (rect, name, note_text, (anchor, k)) in &view.heads {
            let [hx, hy, hw, _] = *rect;
            let first = batch.vertices.len();
            let tw = (game.native_text_width(name) * 0.85).min(hw * 0.6);
            let nw = (game.native_text_width(note_text) * 0.7).min(hw * 0.4);
            text_at(game, batch, name, [hx + 2.0, hy + 1.0], hw * 0.6, 0.85, lerp(c1, white, 0.55));
            if !note_text.is_empty() {
                text_at(game, batch, note_text, [hx + hw - nw - 2.0, hy + 1.8], hw * 0.4, 0.7, 0xFF00_0000 | t.dim);
            }
            let line_x = hx + tw + 6.0;
            hbar(game, batch, [line_x, hy + 4.5, (hx + hw - nw - 8.0 - line_x).max(0.0), 1.0], c1, with_alpha(c2, 0));
            if *k < 1.0 {
                batch.scale_since(first, hx + hw / 2.0, *anchor, 1.0, *k);
            }
        }
        for slot in &view.slots {
            let first = batch.vertices.len();
            draw_card(game, batch, slot, t, o, cur);
            let (anchor, k) = slot.squash;
            if k < 1.0 {
                batch.scale_since(first, slot.rect[0] + slot.rect[2] / 2.0, anchor, 1.0, k);
            }
        }
        nav_button(game, batch, view.up, true, view.up_to.is_some(), in_rect(cur, view.up), t, o);
        nav_button(game, batch, view.down, false, view.down_to.is_some(), in_rect(cur, view.down), t, o);
        if let Some(track) = view.track {
            rrect(game, batch, track, 1.0, 0x30FF_FFFF, 0x30FF_FFFF);
            rrect(game, batch, view.thumb, 1.0, a1, a2);
        }
    }

    // The bottom bar: the mod's name and version, always shown, with an accent line on top.
    let f = l.foot;
    rrect(game, batch, f, 3.0, 0x30FF_FFFF, 0x18FF_FFFF);
    hbar(game, batch, [f[0] + 3.0, f[1], f[2] - 6.0, 1.0], a1, a2);
    text_mid(game, batch, &format!("LumiNyx Client  v{VERSION}  |  TikTok @nyxraa.a"), f[0] + f[2] / 2.0, f[1] + 0.5, f[2] - 8.0, 1.0, 0xFF00_0000 | t.dim);

    // Pop in and out: one streak of light on the way in, a shrink on the way out.
    if o.fx >= 2 && !closing && p < 1.0 {
        sweep(game, batch, [x + 2.0, y + 6.0, w - 4.0, h - 12.0], p, 0x44FF_FFFF);
    }
    let s = if closing { 0.86 + 0.14 * p * p } else { 0.84 + 0.16 * ease_out_back(p) };
    if (s - 1.0).abs() > 0.002 {
        batch.scale_since(start, x + w / 2.0, y + h * 0.92, s, s);
    }
    draw_toasts(game, batch, None);
    true
}

fn menu_stats() -> [String; 4] {
    let s = STATS.get();
    let mem = if s.mem > 0 { format!("{} MB", s.mem) } else { "-".to_string() };
    [s.fps.to_string(), mem, "-".to_string(), play_time(s.play)]
}

/// A press: `true` when the menu took it (it takes all of them while it is up).
fn mouse(game: &mut Game<'_>, pressed: bool, right: bool) -> bool {
    let Some(mut menu) = MENU.get() else { return false };
    game.dragging = false;
    if CLOSE_AT.get().is_some() {
        return true;
    }
    if EDIT.get() {
        if !right {
            edit_mouse(game, pressed);
        }
        return true;
    }
    if !pressed {
        SBDRAG.set(false);
        CDRAG.set(None);
    }
    if !pressed || right {
        return true;
    }
    let cursor = game.native_cursor();
    let l = layout(game);
    let view = if menu.page == PG_HOME { None } else { Some(page_view(game, menu, opts(), l.content)) };
    // What the tap hits inside the page: a quick setting on Home, else a switch or button of a card.
    let tapped = match &view {
        None => {
            let quick = quick_items(opts());
            l.items.iter().zip(&quick).find(|(r, _)| in_rect(cursor, **r)).map(|(_, item)| item.1)
        }
        Some(v) => card_hit(&v.slots, cursor),
    };
    let on_bar = view.as_ref().and_then(|v| v.track).is_some_and(|t| in_rect(cursor, [t[0] - 5.0, t[1], t[2] + 7.0, t[3]]));
    if in_rect(cursor, l.close) {
        begin_close(game);
    } else if let Some(i) = l.side.iter().position(|r| in_rect(cursor, *r)) {
        menu.page = i as u8;
        SCROLL.set(0);
        MENU.set(Some(menu));
    } else if let Some(v) = view.as_ref().filter(|v| in_rect(cursor, v.up) || in_rect(cursor, v.down)) {
        let to = if in_rect(cursor, v.up) { v.up_to } else { v.down_to };
        if let Some(row) = to {
            SCROLL.set(row);
        }
    } else if on_bar {
        SBDRAG.set(true);
    } else if let Some(act) = tapped {
        run(game, menu, act);
    } else if view.as_ref().is_some_and(|v| in_rect(cursor, v.port)) {
        CDRAG.set(Some((cursor[1], view.as_ref().map_or(0, |v| v.top))));
    } else if !in_rect(cursor, l.panel) {
        begin_close(game);
    }
    true
}

pub(super) fn draw_hook(game: &mut Game<'_>, batch: &mut HudBatch) -> ControlFlow<()> {
    if lost(game) || !draw(game, batch) { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
}

pub(super) fn mouse_hook(game: &mut Game<'_>, pressed: bool, right: bool) -> bool {
    if lost(game) {
        return true;
    }
    mouse(game, pressed, right)
}

/// Drag, scroll and the edit shortcuts are the menu's own while it is up.
pub(super) fn taken(game: &mut Game<'_>) -> bool {
    if lost(game) {
        return true;
    }
    active()
}

pub(super) fn options_key(game: &mut Game<'_>, key: winit::keyboard::KeyCode) -> bool {
    if lost(game) {
        return true;
    }
    if !active() {
        return false;
    }
    if key == winit::keyboard::KeyCode::Escape {
        if EDIT.get() {
            EDIT.set(false);
            DRAG.set(None);
            save_opts(opts());
            close(game);
        } else {
            begin_close(game);
        }
    }
    true
}

/// The crosshair in the middle of the screen, then the FPS and coordinates badges at the top
/// right, under NyxRecorder's timer and NyxReplay's indicator.
pub(super) fn hud(game: &Game<'_>, batch: &mut HudBatch, corners: &mut horizon_client::extras_hud::Corners) {
    if !game.native_on(ID) || !game.native_window() {
        return;
    }
    let o = opts();
    if EDIT.get() {
        return;
    }
    if o.cross && game.native_playing() {
        let cx = (batch.width / 2.0).floor();
        let cy = (batch.height / 2.0).floor();
        let c = 0xFF00_0000 | COLORS[o.color as usize % COLORS.len()].1;
        for bar in cross_bars(o.style, cx, cy) {
            game.native_fill(batch, bar, c);
        }
    }
    let size = game.gui_size();
    let (sw, sh) = (size.0, size.1);
    for idx in [0usize, 1, 3] {
        let lines = hud_lines(game, o, idx, false);
        if lines.is_empty() {
            continue;
        }
        let corner = corner_of(o.pos[idx]);
        if !game.native_corner_shown(corner) {
            continue;
        }
        let k = scale_of(o, idx);
        let base = block_size(game, &lines);
        if let Some([x, y]) = hud_origin(o, idx, [base[0] * k, base[1] * k], sw, sh) {
            draw_element(game, batch, o, idx, x, y, &lines);
        } else {
            for text in &lines {
                let width = game.native_text_width(text) + 8.0;
                corners.place(corner, width, 20.0);
                let (x, y) = corners.place(corner, width, 14.0);
                hud_panel(game, batch, [x, y, width, 14.0], o.hot);
                let (color, shadow, _) = extra::look();
                game.native_text(batch, text, [x + 4.0, y + 3.0], color, shadow);
            }
        }
    }
    if o.keys && game.native_playing() && game.native_corner_shown(corner_of(o.pos[2])) {
        let k = scale_of(o, 2);
        match hud_origin(o, 2, [KEYS_SIZE[0] * k, KEYS_SIZE[1] * k], sw, sh) {
            Some([x, y]) => draw_element(game, batch, o, 2, x, y, &[]),
            None => keystrokes(game, batch, corners, corner_of(o.pos[2])),
        }
    }
    let lyric = lyric_rect(game, o, sw, sh);
    if let Some([x, y, _, _]) = lyric {
        draw_element(game, batch, o, 4, x, y, &hud_lines(game, o, 4, false));
    }
    draw_toasts(game, batch, lyric);
}

/// The box of the lyrics pill on the HUD; None while it is not shown.
fn lyric_rect(game: &Game<'_>, o: Opts, sw: f32, sh: f32) -> Option<[f32; 4]> {
    if !o.lyric || !game.native_playing() || hud_lines(game, o, 4, false).is_empty() {
        return None;
    }
    let k = scale_of(o, 4);
    let size = [LYRIC_SIZE[0] * k, LYRIC_SIZE[1] * k];
    let [x, y] = hud_origin(o, 4, size, sw, sh).unwrap_or_else(|| lyric_home(size, sw));
    Some([x, y, size[0], size[1]])
}

pub(super) fn hotbar_style() -> bool {
    opts().hot
}

/// Where extra box `i` goes on the HUD and at what scale; None while the HUD editor is up.
pub(super) fn extra_place(i: usize, base: [f32; 2], sw: f32, sh: f32) -> Option<([f32; 2], f32)> {
    if EDIT.get() {
        return None;
    }
    let o = opts();
    let k = scale_of(o, 5 + i);
    let size = [base[0] * k, base[1] * k];
    let at = hud_origin(o, 5 + i, size, sw, sh).unwrap_or_else(|| extra::home(i, size, sw, sh));
    Some((at, k))
}

/// The text lines of HUD element `idx` (0 FPS and memory, 1 coordinates, 3 CPS, 4 lyrics). With `sample`
/// the editor gets them even when the element is off.
fn hud_lines(game: &Game<'_>, o: Opts, idx: usize, sample: bool) -> Vec<String> {
    let stats = STATS.get();
    let mut lines: Vec<String> = Vec::new();
    match idx {
        0 => {
            if o.fps || sample {
                lines.push(format!("FPS {}", stats.fps));
            }
            if (o.mem && stats.mem > 0) || sample {
                lines.push(if stats.mem > 0 { format!("MEM {} MB", stats.mem) } else { "MEM - MB".to_string() });
            }
        }
        1 => {
            if o.coords || sample {
                match game.player.as_ref() {
                    Some(p) => lines.push(format!("XYZ {:.0} {:.0} {:.0}", p.position.x, p.position.y, p.position.z)),
                    None if sample => lines.push("XYZ 0 64 0".to_string()),
                    None => {}
                }
            }
        }
        3 => {
            if (o.cps && game.native_playing()) || sample {
                let [l, r] = cps();
                lines.push(format!("CPS {l} | {r}"));
            }
        }
        4 => {
            // One empty line only says "draw the lyrics pill"; lyric_box reads the song itself.
            if (o.lyric && LYR.with_borrow(|l| !l.lines.is_empty())) || sample {
                lines.push(String::new());
            }
        }
        _ => {}
    }
    lines
}

fn block_size(game: &Game<'_>, lines: &[String]) -> [f32; 2] {
    let w = lines.iter().map(|l| game.native_text_width(l) + 8.0).fold(0.0_f32, f32::max);
    [w, (lines.len() as f32 * 15.0 - 1.0).max(0.0)]
}

/// The size an element has on screen (scaled once it has been dragged).
fn hud_size(game: &Game<'_>, o: Opts, idx: usize, sample: bool) -> [f32; 2] {
    let base = if idx >= 5 {
        extra::size(game, idx - 5, sample)
    } else if idx == 2 {
        KEYS_SIZE
    } else if idx == 4 {
        LYRIC_SIZE
    } else {
        block_size(game, &hud_lines(game, o, idx, sample))
    };
    let k = scale_of(o, idx);
    [base[0] * k, base[1] * k]
}

/// The scale of an element: only a dragged element (not one in its corner) is scaled.
fn scale_of(o: Opts, idx: usize) -> f32 {
    if o.at[idx][0] < 0.0 || o.at[idx][1] < 0.0 { 1.0 } else { o.scale[idx].clamp(0.6, 3.0) }
}

/// Draws element `idx` with its top left at (x, y), at its scale.
fn draw_element(game: &Game<'_>, batch: &mut HudBatch, o: Opts, idx: usize, x: f32, y: f32, lines: &[String]) {
    let k = scale_of(o, idx);
    let start = batch.vertices.len();
    if idx >= 5 {
        extra::draw_box(game, batch, idx - 5, x, y);
    } else if idx == 2 {
        keys_box(game, batch, x, y);
    } else if idx == 4 {
        lyric_box(game, batch, x, y, lines);
    } else {
        draw_block(game, batch, x, y, lines);
    }
    if (k - 1.0).abs() > 0.001 {
        batch.scale_since(start, x, y, k, k);
    }
}

/// Where a dragged element sits (top left), kept inside the screen; None while it is in its corner.
fn hud_origin(o: Opts, idx: usize, size: [f32; 2], sw: f32, sh: f32) -> Option<[f32; 2]> {
    let a = o.at[idx];
    if a[0] < 0.0 || a[1] < 0.0 {
        return None;
    }
    Some([(a[0] * sw).clamp(0.0, (sw - size[0]).max(0.0)), (a[1] * sh).clamp(0.0, (sh - size[1]).max(0.0))])
}

/// The same for the editor, which also shows the elements that are still in a corner.
fn editor_origin(game: &Game<'_>, o: Opts, idx: usize, size: [f32; 2], sw: f32, sh: f32) -> [f32; 2] {
    if let Some(at) = hud_origin(o, idx, size, sw, sh) {
        return at;
    }
    if idx >= 5 {
        return extra::home(idx - 5, size, sw, sh);
    }
    if idx == 4 {
        return lyric_home(size, sw);
    }
    let corner = o.pos[idx] % 4;
    let mut used = 0.0;
    for j in 0..idx {
        if o.pos[j] % 4 == corner && o.at[j][0] < 0.0 {
            used += hud_size(game, o, j, true)[1] + 2.0;
        }
    }
    let x = if corner % 2 == 0 { 4.0 } else { (sw - size[0] - 4.0).max(0.0) };
    let y = if corner < 2 { 4.0 + used } else { (sh - size[1] - 4.0 - used).max(0.0) };
    [x, y]
}

/// Where the lyrics box sits until it is dragged: top center.
fn lyric_home(size: [f32; 2], sw: f32) -> [f32; 2] {
    [((sw - size[0]) / 2.0).floor().max(0.0), 4.0]
}

/// The lyrics pill, in the look of the notices: gradient rim, glass body, light gloss, a round
/// emblem on the left, the current line in capitals with the word being sung lit in the accent
/// gradient, an equalizer on the right and a thin song-progress line along the bottom.
fn lyric_box(game: &Game<'_>, batch: &mut HudBatch, x: f32, y: f32, _lines: &[String]) {
    let [w, h] = LYRIC_SIZE;
    let o = opts();
    let t = theme(o);
    let (a1, a2) = accents(o);
    let now = lyr_now().unwrap_or(LyrNow { text: "Lirik tampil di sini".to_string(), frac: 0.45, since: 9.0, playing: false, pos: 0.0, progress: 0.35 });
    let r = h / 2.0;
    rrect(game, batch, [x - 0.5, y - 0.5, w + 1.0, h + 1.0], r + 0.5, with_alpha(a1, 0xD0), with_alpha(a2, 0xB0));
    rrect_g(game, batch, [x, y, w, h], r, with_alpha(lerp(t.top, a1, 0.16), 0xF2), with_alpha(lerp(t.bot, a2, 0.16), 0xF6));
    rrect(game, batch, [x + 1.0, y + 1.0, w - 2.0, h * 0.4], r - 1.0, 0x20FF_FFFF, 0x00FF_FFFF);
    // Round icon with the emblem.
    let (cx, cy) = (x + 11.0, y + h / 2.0);
    ellipse(game, batch, cx, cy, 8.0, 8.0, a1);
    ellipse(game, batch, cx, cy, 6.8, 6.8, shade(a2, 0.6));
    emblem(game, batch, cx - 4.5, cy - 2.4, 9.0, 0xFFFF_FFFF, a1, a2);
    // The line: capitals, the word being sung in a rounded accent box. A long line shrinks to fit.
    let text = if now.text.trim().is_empty() { "...".to_string() } else { now.text.to_uppercase() };
    let words: Vec<&str> = text.split_whitespace().collect();
    let sp = game.native_text_width(" ").max(3.0);
    let widths: Vec<f32> = words.iter().map(|wd| game.native_text_width(wd) + 0.5).collect();
    let total_w = widths.iter().sum::<f32>() + sp * words.len().saturating_sub(1) as f32 + 4.0;
    let weights: Vec<f32> = words.iter().map(|wd| wd.chars().count() as f32 + 1.0).collect();
    let target = now.frac * weights.iter().sum::<f32>().max(1.0);
    let mut active = words.len().saturating_sub(1);
    let mut acc = 0.0_f32;
    for (i, wt) in weights.iter().enumerate() {
        acc += wt;
        if target <= acc {
            active = i;
            break;
        }
    }
    let lit = text != "..." && !words.is_empty();
    let (tx, avail) = (x + 23.0, w - 23.0 - 25.0);
    let ty = y + (h - 8.0) / 2.0 - 0.5;
    let start = batch.vertices.len();
    let mut wx = tx;
    for (i, wd) in words.iter().enumerate() {
        if lit && i == active {
            rrect(game, batch, [wx - 2.0, ty - 1.5, widths[i] + 4.0, 11.0], 3.0, a1, a2);
        }
        game.native_text(batch, wd, [wx, ty], 0xFFFFFF, false);
        game.native_text(batch, wd, [wx + 0.5, ty], 0xFFFFFF, false);
        wx += widths[i] + sp;
    }
    let s = if total_w > avail && total_w > 0.0 { avail / total_w } else { 1.0 };
    if (s - 1.0).abs() > 0.001 {
        batch.scale_since(start, tx, y + h / 2.0, s, s);
    }
    // Equalizer: moves while the lyrics play, rests when paused.
    for i in 0..4 {
        let phase = now.pos * 6.5 + i as f32 * 1.9;
        let bar = if now.playing { 3.0 + 6.0 * (0.5 + 0.5 * phase.sin()) } else { [3.0, 6.0, 4.5, 5.0][i] };
        let bar = (bar * 2.0).round() / 2.0;
        let c = lerp(a1, a2, i as f32 / 3.0);
        rrect(game, batch, [x + w - 20.0 + i as f32 * 3.5, y + h / 2.0 + 4.5 - bar, 2.0, bar], 1.0, c, c);
    }
    // Song progress, and a streak of light when a new line starts.
    hbar(game, batch, [x + 20.0, y + h - 2.5, (w - 44.0) * now.progress, 1.0], a1, a2);
    if opts().fx >= 2 && now.playing && now.since < 0.7 {
        sweep(game, batch, [x + 1.0, y + 2.0, w - 2.0, h - 4.0], now.since / 0.7, 0x48FF_FFFF);
    }
}

/// The backing of a HUD text line in the chosen style.
pub(super) fn hud_panel(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], hot: bool) {
    if hot {
        hot_slot(game, batch, rect, false);
    } else {
        game.native_fill(batch, rect, extra::look().2);
    }
}

/// The four 1-unit edges of `rect`; they do not overlap, so see-through colors stay even.
fn frame_lines(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], top_left: u32, bottom_right: u32) {
    let [x, y, w, h] = rect;
    game.native_fill(batch, [x, y, w - 1.0, 1.0], top_left);
    game.native_fill(batch, [x, y + 1.0, 1.0, h - 1.0], top_left);
    game.native_fill(batch, [x + w - 1.0, y, 1.0, h - 1.0], bottom_right);
    game.native_fill(batch, [x + 1.0, y + h - 1.0, w - 1.0, 1.0], bottom_right);
}

/// A box in the look of a hotbar slot, drawn from plain rectangles inside `rect`: a dark outline,
/// a raised grey frame and a see-through middle. A selected slot gets a thick white frame.
fn hot_slot(game: &Game<'_>, batch: &mut HudBatch, rect: [f32; 4], selected: bool) {
    let [x, y, w, h] = rect;
    let ring = [x + 1.0, y + 1.0, w - 2.0, h - 2.0];
    let inner = [x + 2.0, y + 2.0, w - 4.0, h - 4.0];
    frame_lines(game, batch, rect, 0xD010_1010, 0xD010_1010);
    if selected {
        frame_lines(game, batch, ring, 0xFFFF_FFFF, 0xFFE0_E0E0);
        frame_lines(game, batch, inner, 0xFFFF_FFFF, 0xFFE0_E0E0);
        game.native_fill(batch, [x + 3.0, y + 3.0, w - 6.0, h - 6.0], 0x80B0_B0B0);
    } else {
        frame_lines(game, batch, ring, 0xE0C6_C6C6, 0xE06E_6E6E);
        game.native_fill(batch, inner, 0x708B_8B8B);
    }
}

fn draw_block(game: &Game<'_>, batch: &mut HudBatch, x: f32, y: f32, lines: &[String]) {
    for (i, text) in lines.iter().enumerate() {
        let width = game.native_text_width(text) + 8.0;
        let ly = y + i as f32 * 15.0;
        hud_panel(game, batch, [x, ly, width, 14.0], opts().hot);
        let (color, shadow, _) = extra::look();
        game.native_text(batch, text, [x + 4.0, ly + 3.0], color, shadow);
    }
}

/// The two buttons of the HUD editor: done, and back to the corners.
fn edit_bar(sw: f32, sh: f32) -> [[f32; 4]; 2] {
    let (bw, bh, gap) = (74.0, 16.0, 6.0);
    let x0 = ((sw - bw * 2.0 - gap) / 2.0).floor();
    let y = (sh - bh - 8.0).floor();
    [[x0, y, bw, bh], [x0 + bw + gap, y, bw, bh]]
}

fn draw_editor(game: &Game<'_>, batch: &mut HudBatch, o: Opts, t: &Theme) {
    let size = game.gui_size();
    let (sw, sh) = (size.0, size.1);
    let cur = game.native_cursor();
    let white = 0xFFFF_FFFF;
    game.native_fill(batch, [0.0, 0.0, batch.width, batch.height], 0x4000_0000);
    put(game, batch, [(sw / 2.0).floor(), 0.0, 1.0, sh], with_alpha(t.logo, 0x30));
    put(game, batch, [0.0, (sh / 2.0).floor(), sw, 1.0], with_alpha(t.logo, 0x30));
    let dragging = DRAG.get().map(|d| d.0);
    let mut lyric = None;
    for idx in 0..NB {
        if !editor_shows(idx) {
            continue;
        }
        let sz = hud_size(game, o, idx, true);
        let [x, y] = editor_origin(game, o, idx, sz, sw, sh);
        draw_element(game, batch, o, idx, x, y, &hud_lines(game, o, idx, true));
        if idx == 4 {
            lyric = Some([x, y, sz[0], sz[1]]);
        }
        let c = if dragging == Some(idx) || PICK.get() == idx { with_alpha(t.logo, 0xFF) } else { with_alpha(white, 0x70) };
        put(game, batch, [x - 1.0, y - 1.0, sz[0] + 2.0, 1.0], c);
        put(game, batch, [x - 1.0, y + sz[1], sz[0] + 2.0, 1.0], c);
        put(game, batch, [x - 1.0, y, 1.0, sz[1]], c);
        put(game, batch, [x + sz[0], y, 1.0, sz[1]], c);
    }
    // Arrow and size buttons for the chosen box; the hint sits above them (the top belongs to
    // the lyrics box).
    let pad = edit_pad(sw, sh);
    text_mid(game, batch, "Ketuk kotak untuk memilih, seret untuk memindahkan", sw / 2.0, pad[0][1] - 20.0, sw - 20.0, 0.9, white);
    let pick = PICK.get().min(NB - 1);
    let older = ["FPS / Memori", "Koordinat", "Keystrokes", "CPS", "Lirik"];
    let name = if pick < 5 { older[pick] } else { extra::NAMES[pick - 5] };
    text_mid(game, batch, &format!("{name}  x{:.1}", scale_of(o, pick)), sw / 2.0, pad[0][1] - 10.0, sw - 20.0, 0.9, white);
    for (i, r) in pad.iter().enumerate() {
        glass(game, batch, *r, 4.0, t, if in_rect(cur, *r) { 1 } else { 0 });
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        match i {
            0 => poly(game, batch, &[[cx + 2.0, cy - 3.0], [cx + 2.0, cy + 3.0], [cx - 3.0, cy]], white),
            1 => poly(game, batch, &[[cx - 3.0, cy + 2.0], [cx + 3.0, cy + 2.0], [cx, cy - 3.0]], white),
            2 => poly(game, batch, &[[cx - 3.0, cy - 2.0], [cx + 3.0, cy - 2.0], [cx, cy + 3.0]], white),
            3 => poly(game, batch, &[[cx - 2.0, cy - 3.0], [cx - 2.0, cy + 3.0], [cx + 3.0, cy]], white),
            _ => {
                put(game, batch, [cx - 3.0, cy - 0.5, 6.0, 1.5], white);
                if i == 5 {
                    put(game, batch, [cx - 0.5, cy - 3.0, 1.5, 6.0], white);
                }
            }
        }
    }
    let bar = edit_bar(sw, sh);
    for (i, name) in ["Selesai", "Reset semua"].into_iter().enumerate() {
        let r = bar[i];
        glass(game, batch, r, 5.0, t, if in_rect(cur, r) { 1 } else { 0 });
        text_mid(game, batch, name, r[0] + r[2] / 2.0, r[1] + (r[3] - 8.0) / 2.0, r[2] - 4.0, 1.0, white);
    }
    draw_toasts(game, batch, lyric);
}

/// The editor shows the older boxes, the extra boxes that are on, and the picked one.
fn editor_shows(idx: usize) -> bool {
    idx < 5 || extra::enabled(idx - 5) || PICK.get() == idx
}

/// The six small buttons above the editor's bar: left, up, down, right, smaller, bigger.
fn edit_pad(sw: f32, sh: f32) -> [[f32; 4]; 6] {
    let (bw, bh, pitch) = (16.0, 14.0, 19.0);
    let x0 = ((sw - (pitch * 5.0 + 8.0 + bw)) / 2.0).floor();
    let y = (sh - 42.0).floor();
    let mut out = [[0.0; 4]; 6];
    for (i, r) in out.iter_mut().enumerate() {
        let extra = if i >= 4 { 8.0 } else { 0.0 };
        *r = [x0 + i as f32 * pitch + extra, y, bw, bh];
    }
    out
}

/// One tap on a pad button: moves the chosen box a little, or makes it smaller or bigger.
fn pad_action(game: &Game<'_>, which: usize, sw: f32, sh: f32) {
    let idx = PICK.get().min(NB - 1);
    let mut o = opts();
    if o.at[idx][0] < 0.0 || o.at[idx][1] < 0.0 {
        let sz = hud_size(game, o, idx, true);
        let [x, y] = editor_origin(game, o, idx, sz, sw, sh);
        o.at[idx] = [x / sw, y / sh];
    }
    let (mut x, mut y) = (o.at[idx][0] * sw, o.at[idx][1] * sh);
    match which {
        0 => x -= NUDGE,
        1 => y -= NUDGE,
        2 => y += NUDGE,
        3 => x += NUDGE,
        4 => o.scale[idx] = (((o.scale[idx] - 0.2) * 10.0).round() / 10.0).clamp(0.6, 3.0),
        _ => o.scale[idx] = (((o.scale[idx] + 0.2) * 10.0).round() / 10.0).clamp(0.6, 3.0),
    }
    let sz = hud_size(game, o, idx, true);
    x = x.clamp(0.0, (sw - sz[0]).max(0.0));
    y = y.clamp(0.0, (sh - sz[1]).max(0.0));
    o.at[idx] = [x / sw, y / sh];
    set_opts(o);
}

/// A press or release inside the HUD editor.
fn edit_mouse(game: &mut Game<'_>, pressed: bool) {
    if !pressed {
        if DRAG.take().is_some() {
            save_opts(opts());
        }
        return;
    }
    let cur = game.native_cursor();
    let size = game.gui_size();
    let (sw, sh) = (size.0, size.1);
    let bar = edit_bar(sw, sh);
    if in_rect(cur, bar[0]) {
        EDIT.set(false);
        DRAG.set(None);
        save_opts(opts());
        say(game, "Posisi HUD disimpan.");
        close(game);
    } else if in_rect(cur, bar[1]) {
        let mut o = opts();
        o.at = [[-1.0, -1.0]; NB];
        o.scale = [1.0; NB];
        set_opts(o);
        say(game, "Posisi dan ukuran HUD dikembalikan.");
    } else if let Some(i) = edit_pad(sw, sh).iter().position(|r| in_rect(cur, *r)) {
        pad_action(game, i, sw, sh);
    } else {
        let o = opts();
        for idx in (0..NB).rev() {
            if !editor_shows(idx) {
                continue;
            }
            let sz = hud_size(game, o, idx, true);
            let [x, y] = editor_origin(game, o, idx, sz, sw, sh);
            if in_rect(cur, [x - 2.0, y - 2.0, sz[0] + 4.0, sz[1] + 4.0]) {
                PICK.set(idx);
                DRAG.set(Some((idx, [cur[0] - x, cur[1] - y])));
                break;
            }
        }
    }
}

/// Every frame: the box being dragged follows the finger, snapping to the screen's center lines.
fn drag_step(game: &Game<'_>) {
    let Some((idx, grab)) = DRAG.get() else { return };
    if !active() || !EDIT.get() {
        DRAG.set(None);
        return;
    }
    let cur = game.native_cursor();
    let size = game.gui_size();
    let (sw, sh) = (size.0, size.1);
    let mut o = opts();
    let sz = hud_size(game, o, idx, true);
    let mut x = (cur[0] - grab[0]).clamp(0.0, (sw - sz[0]).max(0.0));
    let mut y = (cur[1] - grab[1]).clamp(0.0, (sh - sz[1]).max(0.0));
    if (x + sz[0] / 2.0 - sw / 2.0).abs() < 3.0 {
        x = ((sw - sz[0]) / 2.0).max(0.0);
    }
    if (y + sz[1] / 2.0 - sh / 2.0).abs() < 3.0 {
        y = ((sh - sz[1]) / 2.0).max(0.0);
    }
    o.at[idx] = [x / sw, y / sh];
    OPTS.set(o);
}

/// W, A S D, space and the two mouse buttons in a corner; a lit box is a held key.
fn keystrokes(game: &Game<'_>, batch: &mut HudBatch, corners: &mut horizon_client::extras_hud::Corners, corner: Corner) {
    let (x0, y0) = corners.place(corner, KEYS_SIZE[0], KEYS_SIZE[1]);
    keys_box(game, batch, x0, y0);
}

fn keys_box(game: &Game<'_>, batch: &mut HudBatch, x0: f32, y0: f32) {
    let held = HELD.get();
    let (cell, gap) = (14.0, 1.0);
    let w = cell * 3.0 + gap * 2.0;
    let key = |batch: &mut HudBatch, rect: [f32; 4], label: &str, bit: u16| {
        let on = held & bit != 0;
        let hot = opts().hot;
        if hot {
            hot_slot(game, batch, rect, on);
        } else {
            game.native_fill(batch, rect, if on { 0xC0FF_FFFF } else { 0x9000_0000 });
        }
        let tw = game.native_text_width(label);
        let tx = rect[0] + (rect[2] - tw) / 2.0;
        let ty = rect[1] + (rect[3] - 8.0) / 2.0;
        // A hotbar slot stays see-through when held, so its label stays white.
        let dark = on && !hot;
        game.native_text(batch, label, [tx, ty], if dark { 0x000000 } else { 0xFFFFFF }, !dark);
    };
    let step = cell + gap;
    key(batch, [x0 + step, y0, cell, cell], "W", K_W);
    key(batch, [x0, y0 + step, cell, cell], "A", K_A);
    key(batch, [x0 + step, y0 + step, cell, cell], "S", K_S);
    key(batch, [x0 + step * 2.0, y0 + step, cell, cell], "D", K_D);
    key(batch, [x0, y0 + step * 2.0, w, 10.0], "SPACE", K_SPACE);
    let by = y0 + step * 2.0 + 10.0 + gap;
    let half = (w - gap) / 2.0;
    key(batch, [x0, by, half, 12.0], "LMB", K_LEFT);
    key(batch, [x0 + half + gap, by, half, 12.0], "RMB", K_RIGHT);
}
