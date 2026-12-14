//! LumiNyx HUD settings: the hub's Mods tab changes them and the in-game HUD reads them.
//! They live in `lumihud.cfg` (key=value lines) in the player folder:
//! `fps=1` switches a box on, `fps.x=8` and `fps.y=-4` move it, `lang=id` picks Indonesian.
use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    path::PathBuf,
    sync::atomic::{AtomicU8, Ordering},
    time::{Duration, Instant},
};

/// Card label and file key, in the order the HUD asks for them.
pub const FEATURES: [(&str, &str); 12] = [
    ("FPS", "fps"),
    ("CPS", "cps"),
    ("Keystrokes", "keys"),
    ("Coordinates", "coords"),
    ("Effects", "effects"),
    ("Ping", "ping"),
    ("Clock", "clock"),
    ("Memory", "mem"),
    ("Items", "items"),
    ("Speed", "speed"),
    ("Armor %", "armor"),
    ("Crosshair", "crosshair"),
];

const N: usize = FEATURES.len();

fn path() -> PathBuf {
    crate::logging::player_dir().join("lumihud.cfg")
}

struct Cache {
    at: Option<Instant>,
    on: [bool; N],
    off: [(i32, i32); N],
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { at: None, on: [false; N], off: [(0, 0); N] }) };
    static SELECTED: Cell<Option<usize>> = const { Cell::new(None) };
    static STEP: Cell<usize> = const { Cell::new(1) };
    static ADJUSTING: Cell<bool> = const { Cell::new(false) };
    static SIDE: Cell<u8> = const { Cell::new(1) };
}

/// Language: 0 not read yet, 1 English, 2 Indonesian.
static LANG: AtomicU8 = AtomicU8::new(0);

fn read_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then_some(v.trim())
    })
}

fn refresh(c: &mut Cache) {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    for (i, (_, key)) in FEATURES.iter().enumerate() {
        c.on[i] = read_value(&text, key).is_some_and(|v| v != "0");
        let x = read_value(&text, &format!("{key}.x")).and_then(|v| v.parse().ok());
        let y = read_value(&text, &format!("{key}.y")).and_then(|v| v.parse().ok());
        c.off[i] = (x.unwrap_or(0), y.unwrap_or(0));
    }
    c.at = Some(Instant::now());
}

fn with_fresh<R>(f: impl FnOnce(&Cache) -> R) -> R {
    CACHE.with_borrow_mut(|c| {
        if c.at
            .is_none_or(|t| t.elapsed() > Duration::from_millis(500))
        {
            refresh(c);
        }
        f(c)
    })
}

/// Whether switch `i` is on (re-read from the file at most every half second).
pub fn is_on(i: usize) -> bool {
    with_fresh(|c| c.on.get(i).copied().unwrap_or(false))
}

/// How far box `i` was moved from its place, in GUI pixels.
pub fn offset(i: usize) -> (i32, i32) {
    with_fresh(|c| c.off.get(i).copied().unwrap_or((0, 0)))
}

/// Sets `key` to `value` and keeps every other line of the file as it was.
fn write_key(key: &str, value: &str) {
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let line = format!("{key}={value}");
    let mut found = false;
    let mut out: Vec<String> = text
        .lines()
        .map(|l| {
            if l.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
                found = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !found {
        out.push(line);
    }
    let mut body = out.join("\n");
    body.push('\n');
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
    CACHE.with_borrow_mut(|c| c.at = None);
}

/// Flips switch `i`.
pub fn toggle(i: usize) {
    let Some((_, key)) = FEATURES.get(i).copied() else {
        return;
    };
    let next = !is_on(i);
    write_key(key, if next { "1" } else { "0" });
}

/// Moves box `i` by `dx`, `dy` GUI pixels.
pub fn nudge(i: usize, dx: i32, dy: i32) {
    let Some((_, key)) = FEATURES.get(i).copied() else {
        return;
    };
    let (x, y) = offset(i);
    write_key(
        &format!("{key}.x"),
        &(x + dx).clamp(-2000, 2000).to_string(),
    );
    write_key(
        &format!("{key}.y"),
        &(y + dy).clamp(-2000, 2000).to_string(),
    );
}

/// Puts box `i` back in its place.
pub fn reset_pos(i: usize) {
    let Some((_, key)) = FEATURES.get(i).copied() else {
        return;
    };
    write_key(&format!("{key}.x"), "0");
    write_key(&format!("{key}.y"), "0");
}

/// The feature whose position panel is open in the Mods tab.
pub fn selected() -> Option<usize> {
    SELECTED.with(Cell::get)
}

pub fn select(i: Option<usize>) {
    SELECTED.with(|s| s.set(i));
}

/// Whether the hub is shut so the player can move the selected box on the open screen.
pub fn adjusting() -> Option<usize> {
    if ADJUSTING.with(Cell::get) {
        selected()
    } else {
        None
    }
}

pub fn set_adjusting(on: bool) {
    ADJUSTING.with(|a| a.set(on));
}

/// Where the small adjust panel sits: 0 left, 1 middle, 2 right.
pub fn adjust_side() -> u8 {
    SIDE.with(Cell::get)
}

pub fn next_adjust_side() {
    SIDE.with(|s| s.set((s.get() + 1) % 3));
}

const STEPS: [i32; 3] = [2, 6, 16];

/// How far one arrow tap moves a box.
pub fn step() -> i32 {
    STEPS[STEP.with(Cell::get) % STEPS.len()]
}

pub fn next_step() {
    STEP.with(|s| s.set((s.get() + 1) % STEPS.len()));
}

/// Whether the menus and the HUD are in Indonesian.
pub fn is_indonesian() -> bool {
    if LANG.load(Ordering::Relaxed) == 0 {
        let text = std::fs::read_to_string(path()).unwrap_or_default();
        let id = read_value(&text, "lang") == Some("id");
        LANG.store(if id { 2 } else { 1 }, Ordering::Relaxed);
    }
    LANG.load(Ordering::Relaxed) == 2
}

/// Switches between English and Indonesian.
pub fn toggle_language() {
    let id = !is_indonesian();
    LANG.store(if id { 2 } else { 1 }, Ordering::Relaxed);
    write_key("lang", if id { "id" } else { "en" });
}

static FPS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The game's frames per second, shown under the hub's title.
pub fn set_fps(fps: u32) {
    FPS.store(fps, Ordering::Relaxed);
}

pub fn fps() -> u32 {
    FPS.load(Ordering::Relaxed)
}

/// Index of the crosshair box in [`FEATURES`].
pub const CROSSHAIR: usize = 11;
/// How many crosshair looks there are: 4 shapes in 3 colours.
pub const CROSSHAIR_STYLES: u8 = 12;

static CROSSHAIR_STYLE: AtomicU8 = AtomicU8::new(255);

/// The crosshair look, 0 to 11: shape `style % 4` (cross, dot, circle, thick plus), colour
/// `style / 4` (white, cyan, red).
pub fn crosshair_style() -> u8 {
    let v = CROSSHAIR_STYLE.load(Ordering::Relaxed);
    if v < CROSSHAIR_STYLES {
        return v;
    }
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    let style = read_value(&text, "crosshair.style")
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|v| *v < CROSSHAIR_STYLES)
        .unwrap_or(0);
    CROSSHAIR_STYLE.store(style, Ordering::Relaxed);
    style
}

/// Switches to the next crosshair look.
pub fn cycle_crosshair() {
    let next = (crosshair_style() + 1) % CROSSHAIR_STYLES;
    CROSSHAIR_STYLE.store(next, Ordering::Relaxed);
    write_key("crosshair.style", &next.to_string());
}

/// Graphics level: 0 low, 1 medium, 2 high; 255 until read from the file.
static GFX: AtomicU8 = AtomicU8::new(255);
/// Set when the level changed in the game, so the running game applies it.
static GFX_DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The graphics level (0 low, 1 medium, 2 high), medium by default.
pub fn gfx() -> u8 {
    let v = GFX.load(Ordering::Relaxed);
    if v <= 2 {
        return v;
    }
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    let level = read_value(&text, "gfx")
        .and_then(|v| v.parse::<u8>().ok())
        .filter(|v| *v <= 2)
        .unwrap_or(1);
    GFX.store(level, Ordering::Relaxed);
    level
}

/// Whether the player ever picked a level: until then the game's own options stay as they are.
pub fn gfx_chosen() -> bool {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    read_value(&text, "gfx").is_some()
}

/// The name of the level, in the menu language.
pub fn gfx_name() -> &'static str {
    match (gfx(), is_indonesian()) {
        (0, true) => "Rendah",
        (0, false) => "Low",
        (1, true) => "Sedang",
        (1, false) => "Medium",
        (_, true) => "Tinggi",
        (_, false) => "High",
    }
}

/// "Graphics: Medium", in the menu language.
pub fn gfx_label() -> String {
    format!(
        "{}: {}",
        if is_indonesian() {
            "Grafik"
        } else {
            "Graphics"
        },
        gfx_name()
    )
}

/// Applies the level to the options: the distances, the clouds, the particles and the shadows.
pub fn apply_graphics(s: &mut crate::settings::Settings) {
    match gfx() {
        0 => {
            s.render_distance = 4;
            s.simulation_distance = 5;
            s.clouds = "false".to_string();
            s.particles = 2;
            s.entity_shadows = false;
            s.smooth_lighting = false;
            s.entity_distance = 0.5;
            s.biome_blend = 0;
            s.vignette = false;
        }
        1 => {
            s.render_distance = 8;
            s.simulation_distance = 6;
            s.clouds = "fast".to_string();
            s.particles = 1;
            s.entity_shadows = false;
            s.smooth_lighting = true;
            s.entity_distance = 1.0;
            s.biome_blend = 2;
            s.vignette = false;
        }
        _ => {
            s.render_distance = 12;
            s.simulation_distance = 8;
            s.clouds = "true".to_string();
            s.particles = 0;
            s.entity_shadows = true;
            s.smooth_lighting = true;
            s.entity_distance = 1.5;
            s.biome_blend = 3;
            s.vignette = true;
        }
    }
}

/// Moves to the next level (low, medium, high, low...), remembers it and writes it to the
/// options file; a running game picks it up through `take_gfx_dirty`.
pub fn cycle_gfx() {
    let next = (gfx() + 1) % 3;
    GFX.store(next, Ordering::Relaxed);
    write_key("gfx", &next.to_string());
    let options = crate::logging::player_dir().join("options.txt");
    if options.exists() {
        let mut settings = crate::settings::Settings::load(&options);
        apply_graphics(&mut settings);
        settings.save(&options);
    }
    GFX_DIRTY.store(true, Ordering::Relaxed);
}

/// True once after the level changed: the game applies it to its own settings.
pub fn take_gfx_dirty() -> bool {
    GFX_DIRTY.swap(false, Ordering::Relaxed)
}

/// The Indonesian text for an English menu text, or the text itself.
/// A label with a value (`Opacity|85%`) is translated before the bar.
pub fn tr(text: &str) -> Cow<'_, str> {
    if !is_indonesian() {
        return Cow::Borrowed(text);
    }
    if let Some(id) = lookup(text) {
        return Cow::Borrowed(id);
    }
    if let Some((label, value)) = text.split_once('|')
        && let Some(id) = lookup(label)
    {
        return Cow::Owned(format!("{id}|{value}"));
    }
    Cow::Borrowed(text)
}

fn lookup(en: &str) -> Option<&'static str> {
    Some(match en {
        // Tabs and the hub.
        "Home" => "Beranda",
        "Controls" => "Kontrol",
        "Aiming" => "Bidik",
        "Buttons" => "Tombol",
        "Advanced" => "Lanjutan",
        "Mods" => "Mod",
        "All" => "Semua",
        "Some changes apply after the game restarts." => "Sebagian perubahan berlaku setelah game dimulai ulang.",
        "Back" => "Kembali",
        "Cancel" => "Batal",
        "Copy" => "Salin",
        "Enabled" => "Aktif",
        "Disabled" => "Nonaktif",
        "Keys" => "Tombol",
        "Inv" => "Tas",
        "Chat" => "Obrolan",
        "Reset" => "Atur ulang",
        "Language" => "Bahasa",
        "Graphics" => "Grafik",
        "Language: English" => "Bahasa: Inggris",
        "Language: Indonesian" => "Bahasa: Indonesia",
        "Edit controls" => "Atur kontrol",
        "Open Logs" => "Buka log",
        "Force Kill" => "Paksa tutup",
        "Welcome to LumiNyx Client" => "Selamat datang di LumiNyx Client",
        // Home tab.
        "CONTROL MODE" => "MODE KONTROL",
        "Control Presets" => "Preset kontrol",
        "Customize Controls" => "Atur kontrol",
        "Switch Control System" => "Ganti sistem kontrol",
        "Custom layout & keybinds" => "Tata letak & tombol sendiri",
        "Vanilla touch controls" => "Kontrol sentuh bawaan",
        "MCPE (Default)" => "MCPE (Bawaan)",
        "MCPE Controls" => "Kontrol MCPE",
        "GoyControl" => "GoyControl",
        "GoyControl HUD" => "HUD GoyControl",
        "Open layout editor" => "Buka editor tata letak",
        "Open layout & property studio" => "Buka studio tata letak",
        "Movement & Aim Mode" => "Mode gerak & bidik",
        "Joystick + Crosshair" => "Joystick + Crosshair",
        "Joystick + Tap to Interact" => "Joystick + ketuk untuk interaksi",
        "D-Pad + Crosshair/Touch" => "D-Pad + Crosshair/Sentuh",
        // Aiming tab.
        "AIMING, VIRTUAL MOUSE & GYROSCOPE" => "BIDIK, MOUSE VIRTUAL & GIROSKOP",
        "POINTER, CAMERA & AIM" => "KURSOR, KAMERA & BIDIK",
        "FAST AIM, VIRTUAL MOUSE & CONTROLS" => "BIDIK CEPAT, MOUSE VIRTUAL & KONTROL",
        "Gyroscope Aiming" => "Bidik giroskop",
        "Gyroscope Sensitivity" => "Sensitivitas giroskop",
        "Tilt device for fine camera and bow aiming" => "Miringkan HP untuk bidik kamera dan busur",
        "Invert Y-Axis" => "Balik sumbu Y",
        "Reverse vertical camera look direction" => "Balik arah lihat kamera vertikal",
        "Touch Look Sensitivity" => "Sensitivitas sentuh",
        "Split Touch (Aim & Look)" => "Sentuh terpisah (bidik & lihat)",
        "Pointer Size" => "Ukuran kursor",
        "Virtual Mouse Speed" => "Kecepatan mouse virtual",
        "Virtual Mouse Button" => "Tombol mouse virtual",
        "Use center crosshair instead of tap-anywhere interaction" => {
            "Pakai crosshair tengah, bukan ketuk di mana saja"
        }
        "Windows 11 pointer; auto-shows when MCPE controls are hidden" => {
            "Kursor Windows 11; muncul otomatis saat kontrol MCPE disembunyikan"
        }
        // Buttons tab.
        "BUTTON SIZING, HANDEDNESS & BEHAVIOR" => "UKURAN, SISI & PERILAKU TOMBOL",
        "Global Button Scale" => "Skala semua tombol",
        "Left-Handed Layout" => "Tata letak kidal",
        "Mirror movement and action buttons horizontally" => {
            "Balik tombol gerak dan aksi secara horizontal"
        }
        "Toggle Sprint" => "Lari tetap",
        "Latch sprint on tap instead of holding" => {
            "Lari tetap menyala saat diketuk, tanpa ditahan"
        }
        "Separate Shield Button" => "Tombol perisai terpisah",
        "Off uses crouching to raise the shield" => "Mati: jongkok untuk mengangkat perisai",
        "Offhand Button" => "Tombol tangan kiri",
        "Show the swap-hands button" => "Tampilkan tombol tukar tangan",
        "Keyboard Button" => "Tombol keyboard",
        "Show Keys beside Back; fields still open the keyboard automatically" => {
            "Tampilkan Keys di samping Back; kolom tetap membuka keyboard otomatis"
        }
        "Send Custom Input (Keyboard / Mouse / Action)" => {
            "Kirim input sendiri (Keyboard / Mouse / Aksi)"
        }
        // Advanced tab.
        "FEEDBACK, GAMEPLAY & SHORTCUTS" => "GETAR, GAMEPLAY & PINTASAN",
        "QUICK DESKTOP KEYS & CUSTOM INPUT" => "TOMBOL PC CEPAT & INPUT SENDIRI",
        "REAL-TIME 3D RESOLUTION & PERFORMANCE" => "RESOLUSI 3D REAL-TIME & PERFORMA",
        "Real-Time 3D Resolution Scale (Zero-Lag)" => "Skala resolusi 3D real-time (tanpa lag)",
        "Auto-Jump" => "Lompat otomatis",
        "Automatically jump when walking into 1-block ledges" => {
            "Lompat sendiri saat berjalan ke tepi setinggi 1 blok"
        }
        "UI vibration: ON" => "Getar UI: AKTIF",
        "UI vibration: OFF" => "Getar UI: MATI",
        "Gameplay vibration: ON" => "Getar gameplay: AKTIF",
        "Gameplay vibration: OFF" => "Getar gameplay: MATI",
        "Inventory Walk Controls" => "Kontrol jalan saat tas terbuka",
        "Keep movement controls active while inventory is open" => {
            "Kontrol gerak tetap aktif saat tas terbuka"
        }
        "In-Game Animations" => "Animasi dalam game",
        "Animated block textures, view bobbing, FOV transitions & menu motion" => {
            "Tekstur blok beranimasi, goyang kamera, transisi FOV & gerak menu"
        }
        "Apply Standard Menu Visibility" => "Terapkan tampilan menu standar",
        "Reset in-game vs in-menu visibility flags for active system" => {
            "Atur ulang tampilan di game dan di menu untuk sistem aktif"
        }
        "Authoritative toggle for MCPE and GoyControl menus" => {
            "Saklar utama untuk menu MCPE dan GoyControl"
        }
        "Off by default; enable for desktop pointer in menus & inventory" => {
            "Mati secara bawaan; nyalakan untuk kursor desktop di menu & tas"
        }
        "Tap to type" => "Ketuk untuk mengetik",
        "Tap a card to open that mod's page." => "Ketuk kartu untuk menyalakan atau mematikan.",
        "Touch controls and HUD mods in one place." => "Kontrol sentuh dan HUD dalam satu tempat.",
        // Mods tab.
        "FPS" => "FPS",
        "Keystrokes" => "Tombol ditekan",
        "Coordinates" => "Koordinat",
        "Effects" => "Efek",
        "Clock" => "Jam",
        "Memory" => "Memori",
        "Items" => "Item",
        "Speed" => "Kecepatan",
        "Position" => "Posisi",
        "Step" => "Langkah",
        "Tap a card to switch it. Tap the gear to move it." => {
            "Ketuk kartu untuk nyala/mati. Ketuk roda gigi untuk memindahkan."
        }
        "Arrows move the box on screen." => "Panah menggeser kotak di layar.",
        "Done" => "Selesai",
        "Singleplayer" => "Main sendiri",
        "Multiplayer" => "Multipemain",
        "Settings" => "Pengaturan",
        "Quit" => "Keluar",
        "Account" => "Akun",
        "LumiNyx Client v1.0" => "LumiNyx Client v1.0",
        "Side" => "Sisi",
        "Left" => "Kiri",
        "Middle" => "Tengah",
        "Right" => "Kanan",
        "HUD" => "HUD",
        // Common words.
        "Add" => "Tambah",
        "Delete Button" => "Hapus tombol",
        "Discard & Exit" => "Buang & keluar",
        "Confirm" => "Konfirmasi",
        "Button" => "Tombol",
        "Camera" => "Kamera",
        "Drop" => "Buang",
        "Attack" => "Serang",
        _ => return None,
    })
}

/// Kept for the old "edit HUD" action; the HUD is moved from the Mods tab now.
pub fn command(_name: &str) {}

/// A mod that comes with the APK: its id in `horizon-mods.txt`, its name, and its category
/// (1 Info, 2 Visual, 3 Gameplay).
pub const BUNDLED: [(&str, &str, u8); 14] = [
    ("jade", "Jade", 1),
    ("appleskin", "AppleSkin", 1),
    ("armorhud", "ArmorHUD", 1),
    ("smartf3", "SmartF3", 1),
    ("recipes", "Recipes", 1),
    ("zoom", "Zoom", 2),
    ("freelook", "Freelook", 2),
    ("freecam_plus", "Freecam+", 2),
    ("visuality_horizon", "Visuality", 2),
    ("eatinganimation", "EatingAnimation", 2),
    ("punchy", "Punchy", 3),
    ("veinminer", "VeinMiner", 3),
    ("liteminer", "LiteMiner", 3),
    ("rightharvest", "RightHarvest", 3),
];

static HAS_SETTINGS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// The game says which bundled mods have a settings page of their own (ids).
pub fn set_has_settings(ids: Vec<String>) {
    let mut now = HAS_SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    if *now != ids {
        *now = ids;
    }
}

/// Whether bundled mod `i` has a settings page to open.
pub fn has_settings(i: usize) -> bool {
    let Some((id, _, _)) = BUNDLED.get(i) else {
        return false;
    };
    HAS_SETTINGS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|m| m == id)
}

/// The category chips of the Mods tab: 0 all, 1 Info, 2 Visual, 3 Gameplay, 4 the HUD boxes.
pub const CHIPS: [&str; 6] = ["All", "Info", "Visual", "Gameplay", "HUD", "Settings"];

/// Game settings (Horizon's Extras) the Mods tab switches: the item, its English and its
/// Indonesian name. They come after the bundled mods in the list of entries.
pub const EXTRAS: [(crate::extras::Item, &str, &str); 9] = [
    (crate::extras::Item::Fullbright, "Fullbright", "Fullbright"),
    (crate::extras::Item::DynamicLights, "Dynamic Lights", "Cahaya Dinamis"),
    (crate::extras::Item::OwnNameTag, "Own Name Tag", "Nama Sendiri"),
    (crate::extras::Item::HideBlockParticles, "Hide Block Particles", "Sembunyi Partikel Blok"),
    (crate::extras::Item::MouseTweaks, "Mouse Tweaks", "Mouse Tweaks"),
    (crate::extras::Item::Sort, "Sort Inventory", "Urut Inventori"),
    (crate::extras::Item::ChatAnimation, "Chat Animation", "Animasi Chat"),
    (crate::extras::Item::ChatIndicator, "Chat Indicator", "Penanda Chat"),
    (crate::extras::Item::AutoReconnect, "Auto Reconnect", "Sambung Ulang Otomatis"),
];

static EXTRA_ON: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The game says which of [`EXTRAS`] are on (bit `k` is `EXTRAS[k]`).
pub fn set_extra_state(mask: u32) {
    EXTRA_ON.store(mask, Ordering::Relaxed);
}

/// Whether entry `i` of the Mods tab is a game setting and not a bundled mod.
pub fn is_extra(i: usize) -> bool {
    i >= BUNDLED.len()
}

/// The name of a non-HUD entry (a bundled mod or a game setting).
pub fn bundled_name(i: usize) -> &'static str {
    match BUNDLED.get(i) {
        Some(m) => m.1,
        None => EXTRAS
            .get(i - BUNDLED.len())
            .map_or("", |e| if is_indonesian() { e.2 } else { e.1 }),
    }
}

thread_local! {
    static CHIP: Cell<usize> = const { Cell::new(0) };
    static BUNDLED_ON: RefCell<(Option<Instant>, Vec<bool>)> =
        const { RefCell::new((None, Vec::new())) };
}

/// The category chip that is selected.
pub fn chip() -> usize {
    CHIP.with(Cell::get)
}

pub fn set_chip(k: usize) {
    CHIP.with(|c| c.set(k.min(CHIPS.len() - 1)));
}

static SEARCH: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
static SEARCH_FOCUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// What the player typed in the Mods tab's search field.
pub fn search() -> String {
    SEARCH.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn clear_search() {
    SEARCH.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// Whether typing goes to the search field.
pub fn search_focus() -> bool {
    SEARCH_FOCUS.load(Ordering::Relaxed)
}

pub fn set_search_focus(on: bool) {
    SEARCH_FOCUS.store(on, Ordering::Relaxed);
}

/// Applies keyboard `out` to the search field; false when it is not a search key.
pub fn search_typing(out: &crate::android_control_keyboard::Output) -> bool {
    use crate::android_control_keyboard::Output;
    use winit::keyboard::KeyCode;
    let mut text = SEARCH.lock().unwrap_or_else(|e| e.into_inner());
    match out {
        Output::Text(s) => {
            for ch in s.chars() {
                if !ch.is_control() && text.chars().count() < 24 {
                    text.push(ch);
                }
            }
        }
        Output::Backspace | Output::Key(KeyCode::Backspace) => {
            text.pop();
        }
        Output::Enter | Output::Close | Output::Key(KeyCode::Enter | KeyCode::Escape) => {
            SEARCH_FOCUS.store(false, Ordering::Relaxed);
        }
        Output::Key(_) => {}
    }
    true
}

/// What the Mods tab lists for the selected chip: `(true, i)` is a HUD box, `(false, i)` a bundled mod.
pub fn entries() -> Vec<(bool, usize)> {
    let chip = chip();
    let mut out = Vec::new();
    for (i, (_, _, cat)) in BUNDLED.iter().enumerate() {
        if chip == 0 || chip == *cat as usize {
            out.push((false, i));
        }
    }
    if chip == 0 || chip == 5 {
        out.extend((0..EXTRAS.len()).map(|k| (false, BUNDLED.len() + k)));
    }
    if chip == 0 || chip == 4 {
        out.extend((0..N).map(|i| (true, i)));
    }
    let query = search().trim().to_lowercase();
    if !query.is_empty() {
        out.retain(|(hud, i)| {
            let name = if *hud { FEATURES[*i].0 } else { bundled_name(*i) };
            name.to_lowercase().contains(&query)
        });
    }
    out
}

fn bundled_dir() -> PathBuf {
    crate::logging::player_dir()
}

/// Whether bundled mod `i` is on in `horizon-mods.txt` (re-read at most every half second).
pub fn bundled_is_on(i: usize) -> bool {
    if is_extra(i) {
        return EXTRA_ON.load(Ordering::Relaxed) >> (i - BUNDLED.len()) & 1 == 1;
    }
    BUNDLED_ON.with_borrow_mut(|c| {
        if c.0.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            let list = crate::mod_list::ModList::load(&bundled_dir());
            c.1 = BUNDLED
                .iter()
                .map(|(id, _, _)| list.enabled.contains(*id))
                .collect();
            c.0 = Some(Instant::now());
        }
        c.1.get(i).copied().unwrap_or(false)
    })
}

/// Flips bundled mod `i`; the game picks the change up when it starts again.
pub fn bundled_toggle(i: usize) {
    let Some((id, _, _)) = BUNDLED.get(i).copied() else {
        return;
    };
    let dir = bundled_dir();
    let mut list = crate::mod_list::ModList::load(&dir);
    if list.enabled.remove(id) {
        list.disabled.insert(id.to_owned());
    } else {
        list.disabled.remove(id);
        list.enabled.insert(id.to_owned());
    }
    list.save(&dir);
    BUNDLED_ON.with_borrow_mut(|c| c.0 = None);
}

/// How many entries of the Mods tab are on: `(on, all)`.
pub fn counts() -> (usize, usize) {
    let all = entries();
    let on = all
        .iter()
        .filter(|(hud, i)| if *hud { is_on(*i) } else { bundled_is_on(*i) })
        .count();
    (on, all.len())
}
