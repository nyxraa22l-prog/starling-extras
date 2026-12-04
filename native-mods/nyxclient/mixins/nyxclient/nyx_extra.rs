// NyxClient 1.6.6: extra HUD boxes (armor, potion effects, items and cooldowns, info, PvP,
// pickups), their notices, and a simple Tab list. The game data is read the way the
// Basic HUD 0.5.0 mod reads it. Data is gathered once every 100 ms; drawing only reads it.
use super::Game;
use horizon_client::hud::HudBatch;
use horizon_client::{items::ItemStack, lang};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

/// Armor, effects, items, info, PvP, pickups. They are HUD editor boxes 5 to 10.
pub(super) const BOXES: usize = 6;
pub(super) const NAMES: [&str; BOXES] = ["Armor", "Efek potion", "Item", "Info", "PvP", "Item baru"];
const COLORS: [(&str, u32); 5] = [("Putih", 0xFFFFFF), ("Cyan", 0x55FFFF), ("Hijau", 0x55FF55), ("Kuning", 0xFFE066), ("Ungu", 0xB48CFF)];
/// Background mode opacity: the first is the old look.
const ALPHAS: [(&str, u32); 4] = [("69%", 0xB0), ("100%", 0xFF), ("40%", 0x66), ("0%", 0)];
const GOOD: u32 = 0x7CE07C;
const WARNING: u32 = 0xFFC840;
const BAD: u32 = 0xFF7070;
const TOTEM: &str = "minecraft:totem_of_undying";
const FEED_LIFE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
pub(super) struct Flags {
    pub armor: bool,
    pub dura: bool,
    pub effects: bool,
    pub items: bool,
    pub cool: bool,
    pub ping: bool,
    pub speed: bool,
    pub clock: bool,
    pub totem: bool,
    pub target: bool,
    pub pickup: bool,
    pub tab: bool,
    pub icons: bool,
    pub compact: bool,
    pub shadow: bool,
    pub color: u8,
    pub alpha: u8,
}

const DEFAULTS: Flags = Flags {
    armor: false, dura: false, effects: false, items: false, cool: false, ping: false, speed: false, clock: false,
    totem: false, target: false, pickup: false, tab: false, icons: true, compact: false, shadow: true, color: 0, alpha: 0,
};

const KEYS: [&str; 17] = ["armor", "dura", "effects", "items", "cool", "ping", "speed", "clock", "totem", "target", "pickup", "tab", "icons", "compact", "shadow", "color", "alpha"];

fn get(f: &Flags, n: usize) -> u8 {
    let b = u8::from;
    match n {
        0 => b(f.armor), 1 => b(f.dura), 2 => b(f.effects), 3 => b(f.items), 4 => b(f.cool), 5 => b(f.ping),
        6 => b(f.speed), 7 => b(f.clock), 8 => b(f.totem), 9 => b(f.target), 10 => b(f.pickup), 11 => b(f.tab),
        12 => b(f.icons), 13 => b(f.compact), 14 => b(f.shadow), 15 => f.color, _ => f.alpha,
    }
}

fn put_value(f: &mut Flags, n: usize, v: u8) {
    let on = v != 0;
    match n {
        0 => f.armor = on, 1 => f.dura = on, 2 => f.effects = on, 3 => f.items = on, 4 => f.cool = on,
        5 => f.ping = on, 6 => f.speed = on, 7 => f.clock = on, 8 => f.totem = on, 9 => f.target = on,
        10 => f.pickup = on, 11 => f.tab = on, 12 => f.icons = on, 13 => f.compact = on, 14 => f.shadow = on,
        15 => f.color = v % COLORS.len() as u8,
        _ => f.alpha = v % ALPHAS.len() as u8,
    }
}

#[derive(Clone)]
enum Icon {
    None,
    Item(ItemStack),
    Effect(String),
}

#[derive(Clone)]
struct Row {
    icon: Icon,
    text: String,
    color: Option<u32>,
}

fn row(icon: Icon, text: String, color: Option<u32>) -> Row {
    Row { icon, text, color }
}

#[derive(Default)]
struct State {
    rows: [Vec<Row>; BOXES],
    sampled: Option<Instant>,
    /// Pieces already warned about.
    warned: HashSet<String>,
    /// Totems used, by player name.
    pops: HashMap<String, u32>,
    /// Health seen in packets, by entity id, with the player's name.
    health: HashMap<u32, (String, f32)>,
    /// Item counts at the last sample, for the pickup feed.
    carried: Option<HashMap<String, u32>>,
    feed: VecDeque<(String, u32, ItemStack, Instant)>,
    last_pos: Option<[f64; 2]>,
    moved: f64,
    moved_secs: f64,
    speed: f64,
}

thread_local! {
    static FLAGS: Cell<Flags> = const { Cell::new(DEFAULTS) };
    static LOADED: Cell<bool> = const { Cell::new(false) };
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn path() -> std::path::PathBuf {
    horizon_client::logging::player_dir().join("nyxextra.cfg")
}

fn load_file() {
    if let Ok(text) = std::fs::read_to_string(path()) {
        let mut f = DEFAULTS;
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            if let (Some(n), Ok(v)) = (KEYS.iter().position(|k| *k == key.trim()), value.trim().parse::<u8>()) {
                put_value(&mut f, n, v);
            }
        }
        FLAGS.set(f);
    }
}

pub(super) fn flags() -> Flags {
    if !LOADED.get() {
        LOADED.set(true);
        load_file();
    }
    FLAGS.get()
}

thread_local! {
    static STAMP: Cell<Option<std::time::SystemTime>> = const { Cell::new(None) };
}

/// Re-reads the file when it changed on disk (called about once a second).
pub(super) fn reload_if_changed() {
    let stamp = std::fs::metadata(path()).and_then(|m| m.modified()).ok();
    if STAMP.get() != stamp {
        let first = STAMP.get().is_none();
        STAMP.set(stamp);
        if !first {
            LOADED.set(true);
            load_file();
        }
    }
}

fn save(f: Flags) {
    FLAGS.set(f);
    let text: String = KEYS.iter().enumerate().map(|(n, key)| format!("{key}={}\n", get(&f, n))).collect();
    let _ = std::fs::write(path(), text);
}

/// Flips switch `n` (its place in `KEYS`), or steps the color or opacity.
pub(super) fn toggle(n: u8) {
    let n = usize::from(n);
    let mut f = flags();
    let v = get(&f, n);
    let next = if n >= 15 { v + 1 } else { u8::from(v == 0) };
    put_value(&mut f, n, next);
    save(f);
    STATE.with_borrow_mut(|s| {
        s.sampled = None;
        s.carried = None;
    });
}

pub(super) fn reset() {
    LOADED.set(true);
    save(DEFAULTS);
}

pub(super) fn color_name() -> &'static str {
    COLORS[usize::from(flags().color) % COLORS.len()].0
}

pub(super) fn alpha_name() -> &'static str {
    ALPHAS[usize::from(flags().alpha) % ALPHAS.len()].0
}

/// The text color, shadow and Background mode fill, also used by the older HUD boxes.
pub(super) fn look() -> (u32, bool, u32) {
    let f = flags();
    (COLORS[usize::from(f.color) % COLORS.len()].1, f.shadow, ALPHAS[usize::from(f.alpha) % ALPHAS.len()].1 << 24)
}

pub(super) fn enabled(i: usize) -> bool {
    let f = flags();
    match i {
        0 => f.armor,
        1 => f.effects,
        2 => f.items || f.cool,
        3 => f.ping || f.speed || f.clock,
        4 => f.totem || f.target,
        _ => f.pickup,
    }
}

// ---- Gathering ----

fn durability(game: &Game<'_>, stack: &ItemStack) -> Option<(u32, u32)> {
    let base = game.res.items().get(&stack.item).map_or(0, |item| item.max_damage);
    let max = match stack.extra.as_ref().and_then(|e| e.other("minecraft:max_damage")) {
        Some(horizon_world::nbt::Tag::Int(value)) => (*value).max(0) as u32,
        _ => base,
    };
    (max > 0).then_some((max.saturating_sub(stack.damage), max))
}

fn item_name(game: &Game<'_>, stack: &ItemStack) -> String {
    game.stack_display_name(stack).plain().trim_matches(['[', ']']).to_string()
}

/// Time left as `m:ss`; a negative duration is an endless effect.
fn clock_text(ticks: i32) -> String {
    if ticks < 0 {
        return "**:**".to_string();
    }
    let secs = (i64::from(ticks) + 19) / 20;
    format!("{}:{:02}", secs / 60, secs % 60)
}

/// World time (0 = 6 in the morning) as hours and minutes.
fn day_clock(ticks: i64) -> (i64, i64) {
    let day = ticks.rem_euclid(24000);
    ((day / 1000 + 6) % 24, (day % 1000) * 60 / 1000)
}

/// Worn pieces, then the main hand and off hand, with a slot name for each.
fn gear(game: &Game<'_>) -> Vec<(String, ItemStack)> {
    let mut out = Vec::new();
    for (i, s) in game.armor.iter().enumerate() {
        if let Some(s) = s {
            out.push((format!("armor{i}"), s.clone()));
        }
    }
    if let Some(s) = game.held() {
        out.push(("hand".to_string(), s.clone()));
    }
    if let Some(s) = game.offhand.as_ref() {
        out.push(("off".to_string(), s.clone()));
    }
    out
}

fn gear_rows(game: &Game<'_>, f: Flags) -> (Vec<Row>, Vec<String>) {
    let mut rows = Vec::new();
    let mut notices = Vec::new();
    for (slot, stack) in gear(game) {
        let Some((left, max)) = durability(game, &stack) else { continue };
        let percent = u64::from(left) * 100 / u64::from(max);
        let color = if percent <= 10 { BAD } else if percent <= 30 { WARNING } else { GOOD };
        let text = if f.compact { format!("{percent}%") } else { format!("{left}/{max}") };
        let key = format!("{slot}:{}", item_name(game, &stack));
        STATE.with_borrow_mut(|s| {
            if percent > 10 {
                s.warned.remove(&key);
            } else if f.dura && s.warned.insert(key.clone()) {
                notices.push(format!("{} hampir rusak!", item_name(game, &stack)));
            }
        });
        rows.push(row(Icon::Item(stack), text, Some(color)));
    }
    (rows, notices)
}

fn effect_rows(game: &Game<'_>, f: Flags) -> Vec<Row> {
    let mut rows = Vec::new();
    for e in &game.potions.effects.list {
        let id: &str = e.id;
        let short = id.rsplit(':').next().unwrap_or(id);
        let time = clock_text(e.duration);
        let text = if f.compact {
            time
        } else {
            let mut name = lang::get(&format!("effect.minecraft.{short}"));
            if e.amplifier > 0 {
                name = format!("{name} {}", lang::get(&format!("potion.potency.{}", e.amplifier)));
            }
            format!("{name} {time}")
        };
        // The last 10 seconds show in the warning color.
        let color = if (0..200).contains(&e.duration) { Some(WARNING) } else { None };
        rows.push(row(Icon::Effect(format!("mob_effect/{short}")), text, color));
    }
    rows
}

fn item_rows(game: &Game<'_>, f: Flags) -> Vec<Row> {
    let mut rows = Vec::new();
    if f.items {
        let mut tally: Vec<(ItemStack, u32)> = Vec::new();
        for s in game.inventory.iter().take(36).flatten().chain(game.offhand.as_ref()) {
            let id: &str = &s.item;
            let wanted = id.ends_with("potion")
                || id.ends_with("arrow")
                || [TOTEM, "minecraft:golden_apple", "minecraft:enchanted_golden_apple", "minecraft:ender_pearl"].contains(&id);
            if !wanted {
                continue;
            }
            let mut one = s.clone();
            one.count = 1;
            match tally.iter_mut().find(|(k, _)| k.item == one.item && k.potion() == one.potion()) {
                Some((_, n)) => *n += s.count,
                None => tally.push((one, s.count)),
            }
        }
        for (stack, count) in tally {
            let text = if f.compact { format!("x{count}") } else { format!("{} x{count}", item_name(game, &stack)) };
            rows.push(row(Icon::Item(stack), text, None));
        }
    }
    if f.cool {
        let tick = game.cooldowns.tick_count();
        let mut running: Vec<(String, i32)> = Vec::new();
        for (group, &(start, end)) in game.cooldowns.entries().iter() {
            let id: &str = group.as_ref();
            let left = end.wrapping_sub(tick);
            if left > 0 && end.wrapping_sub(start) > 0 {
                running.push((id.to_string(), left));
            }
        }
        running.sort();
        for (id, left) in running {
            let name = id.rsplit(':').next().unwrap_or(&id).replace('_', " ");
            rows.push(row(Icon::None, format!("CD {name} {:.1}s", left as f32 / 20.0), Some(WARNING)));
        }
    }
    rows
}

fn info_rows(game: &mut Game<'_>, f: Flags) -> Vec<Row> {
    let mut rows = Vec::new();
    if f.ping {
        let text = if game.has_singleplayer_server() {
            "Ping: lokal".to_string()
        } else {
            let own = game.own_profile_name();
            let latency = game
                .remote_tab_players()
                .and_then(|(players, _, _)| players.iter().find(|p| p.name == own).map(|p| p.latency));
            match latency {
                Some(ms) if ms >= 0 => format!("Ping: {ms} ms"),
                _ => "Ping: -".to_string(),
            }
        };
        rows.push(row(Icon::None, text, None));
    }
    if f.speed {
        let speed = STATE.with_borrow(|s| s.speed);
        rows.push(row(Icon::None, format!("Speed: {speed:.1} blok/dtk"), None));
    }
    if f.clock {
        let (h, m) = day_clock(game.world.day_time as i64);
        rows.push(row(Icon::None, format!("Jam: {h:02}:{m:02}"), None));
    }
    rows
}

/// Other players this window knows of: id, name and position.
fn others(game: &Game<'_>) -> Vec<(u32, String, [f64; 3])> {
    let mut out = Vec::new();
    if let Some(host) = &game.lan {
        for g in host.hub.guests.iter().filter(|g| host.hub.here(g) && g.loaded && !g.dead) {
            out.push((g.entity_id as u32, g.name.clone(), g.position));
        }
    }
    for (id, name) in game.remote_player_names() {
        if let Some(m) = game.mobs.iter().find(|m| m.id == id) {
            out.push((id, name, [m.position.x, m.position.y, m.position.z]));
        }
    }
    out
}

/// The health of the player in the crosshair. Only a player whose name tag the game itself
/// shows counts, so hidden players are not given away.
fn target_row(game: &mut Game<'_>) -> Option<Row> {
    let mob_hit = game.mob_hit().filter(|(_, distance)| game.before_block(*distance));
    let guest = game
        .guest_hit()
        .filter(|(_, d)| game.before_block(*d) && !mob_hit.is_some_and(|(_, other)| other < *d));
    let (id, name, guest_health) = if let Some((conn, _)) = guest {
        let g = game.lan.as_ref()?.hub.guest(conn)?;
        (g.entity_id as u32, g.name.clone(), Some(g.health))
    } else {
        let (index, _) = mob_hit?;
        let model_id = game.mobs.get(index)?.id;
        let (id, name) = game.remote_player_names().into_iter().find(|(id, _)| *id == model_id)?;
        (id, name, None)
    };
    let eye = game.player.as_ref().map(|p| {
        glam::DVec3::new(p.position.x, p.position.y + p.dimensions.eye_height as f64, p.position.z)
    })?;
    let expected = game
        .score
        .board
        .players_team(&name)
        .map(|t| t.formatted_name(horizon_client::text::Text::literal(&name)).resolve_legacy().plain())
        .unwrap_or_else(|| name.clone());
    if !game.shown_name_tags(eye).iter().any(|t| t == &expected) {
        return None;
    }
    let health = guest_health.or_else(|| {
        STATE.with_borrow(|s| s.health.get(&id).filter(|(seen, _)| *seen == name).map(|(_, hp)| *hp))
    });
    let text = match health {
        Some(hp) => format!("{name}: {hp:.1} HP"),
        None => format!("{name}: HP ?"),
    };
    Some(row(Icon::None, text, None))
}

fn pvp_rows(game: &mut Game<'_>, f: Flags) -> Vec<Row> {
    let mut rows = Vec::new();
    if f.target {
        rows.extend(target_row(game));
    }
    if f.totem {
        let mut pops: Vec<(String, u32)> = STATE.with_borrow(|s| s.pops.iter().map(|(n, c)| (n.clone(), *c)).collect());
        pops.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (name, count) in pops.into_iter().take(5) {
            rows.push(row(Icon::Item(ItemStack::new(TOTEM, 1)), format!("{name}: {count}"), Some(WARNING)));
        }
    }
    rows
}

/// What came into the inventory since the last sample. Only samples taken while playing are
/// compared, so moving things around in a screen does not count.
fn pickup_rows(game: &Game<'_>) -> Vec<Row> {
    let mut now_counts: HashMap<String, u32> = HashMap::new();
    let mut stacks: HashMap<String, ItemStack> = HashMap::new();
    let all = game
        .inventory
        .iter()
        .take(36)
        .flatten()
        .chain(game.offhand.as_ref())
        .chain(game.armor.iter().flatten());
    for s in all {
        let key = item_name(game, s);
        *now_counts.entry(key.clone()).or_default() += s.count;
        stacks.entry(key).or_insert_with(|| s.clone());
    }
    STATE.with_borrow_mut(|s| {
        if let Some(before) = &s.carried {
            for (name, count) in &now_counts {
                let gained = count.saturating_sub(before.get(name).copied().unwrap_or(0));
                if gained == 0 {
                    continue;
                }
                let old = s.feed.iter().position(|e| e.0 == *name).and_then(|i| s.feed.remove(i));
                let total = gained + old.map_or(0, |e| e.1);
                s.feed.push_front((name.clone(), total, stacks[name].clone(), Instant::now()));
            }
        }
        s.carried = Some(now_counts);
        s.feed.retain(|e| e.3.elapsed() < FEED_LIFE);
        s.feed.truncate(5);
        s.feed.iter().map(|e| row(Icon::Item(e.2.clone()), format!("+{} {}", e.1, e.0), None)).collect()
    })
}

fn leave_play() {
    STATE.with_borrow_mut(|s| {
        s.carried = None;
        s.last_pos = None;
        (s.moved, s.moved_secs, s.speed) = (0.0, 0.0, 0.0);
    });
}

fn track_speed(x: f64, z: f64, dt: f64) {
    STATE.with_borrow_mut(|s| {
        if let Some([lx, lz]) = s.last_pos {
            let step = ((x - lx).powi(2) + (z - lz).powi(2)).sqrt();
            // A teleport is not speed.
            if step > 16.0 {
                (s.moved, s.moved_secs) = (0.0, 0.0);
            } else {
                s.moved += step;
                s.moved_secs += dt;
                if s.moved_secs >= 0.5 {
                    s.speed = s.moved / s.moved_secs;
                    (s.moved, s.moved_secs) = (0.0, 0.0);
                }
            }
        }
        s.last_pos = Some([x, z]);
    });
}

/// Every frame of the window's game. `on` is false while NyxClient is switched off.
pub(super) fn frame(game: &mut Game<'_>, elapsed: Duration, on: bool) {
    if game.title.is_some() {
        // Left the world: nothing carries over.
        STATE.with_borrow_mut(|s| *s = State::default());
        return;
    }
    if game.player.as_ref().is_some_and(|p| p.health.dead_or_dying()) {
        let own = game.own_profile_name();
        STATE.with_borrow_mut(|s| {
            s.pops.remove(&own);
        });
    }
    if !on || game.player.is_none() || !game.native_playing() {
        leave_play();
        return;
    }
    let f = flags();
    let Some((x, z)) = game.player.as_ref().map(|p| (p.position.x, p.position.z)) else { return };
    if f.speed {
        track_speed(x, z, elapsed.as_secs_f64());
    }
    let due = STATE.with_borrow(|s| s.sampled.is_none_or(|at| at.elapsed() >= Duration::from_millis(100)));
    if !due {
        return;
    }
    // A player's count ends with their life.
    if f.totem {
        let mut gone: Vec<String> = Vec::new();
        for (id, name) in game.remote_player_names() {
            if game.mobs.iter().any(|m| m.id == id && !m.alive()) {
                gone.push(name);
            }
        }
        STATE.with_borrow_mut(|s| gone.iter().for_each(|n| {
            s.pops.remove(n);
        }));
    }
    let (armor, notices) = if f.armor || f.dura { gear_rows(game, f) } else { (Vec::new(), Vec::new()) };
    let effects = if f.effects { effect_rows(game, f) } else { Vec::new() };
    let items = item_rows(game, f);
    let info = info_rows(game, f);
    let pvp = pvp_rows(game, f);
    let pickups = if f.pickup { pickup_rows(game) } else { Vec::new() };
    STATE.with_borrow_mut(|s| {
        s.rows = [if f.armor { armor } else { Vec::new() }, effects, items, info, pvp, pickups];
        s.sampled = Some(Instant::now());
    });
    for message in notices {
        super::nyxgui::toast("LumiNyx Client", &message);
    }
}

/// A totem was used (entity event 35). `own` is this player.
pub(super) fn totem(game: &mut Game<'_>, at: [f64; 3], own: bool) {
    if !game.native_on(super::nyxgui::ID) || !game.native_window() || !flags().totem {
        return;
    }
    let name = if own {
        Some(game.own_profile_name())
    } else {
        let reach = if game.lan.is_some() { 9.0 } else { 0.01 };
        others(game)
            .into_iter()
            .map(|(_, name, p)| ((0..3).map(|a| (p[a] - at[a]).powi(2)).sum::<f64>(), name))
            .filter(|(d, _)| *d < reach)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, name)| name)
    };
    if let Some(name) = name {
        STATE.with_borrow_mut(|s| *s.pops.entry(name).or_default() += 1);
    }
}

/// Remembers a player's health from their entity data (index 9).
pub(super) fn health_packet(game: &mut Game<'_>, id: i32, values: &[(u8, i32, horizon_protocol::entity_data::Value)]) {
    let id = id as u32;
    for (index, _, value) in values {
        if let (9, horizon_protocol::entity_data::Value::Float(hp)) = (*index, value) {
            if !hp.is_finite() || *hp < 0.0 {
                continue;
            }
            if let Some((_, name)) = game.remote_player_names().into_iter().find(|(pid, _)| *pid == id) {
                STATE.with_borrow_mut(|s| {
                    s.health.insert(id, (name, *hp));
                });
            }
        }
    }
}

// ---- Drawing ----

fn sample_rows(i: usize) -> Vec<Row> {
    let texts: &[&str] = match i {
        0 => &["363/363", "528/528"],
        1 => &["Speed II 1:30", "Strength 0:08"],
        2 => &["Totem x2", "Panah x64"],
        3 => &["Ping: 35 ms", "Speed: 5.6 blok/dtk", "Jam: 12:00"],
        4 => &["Steve: 20.0 HP", "Alex: 1"],
        _ => &["+3 Golden Apple"],
    };
    texts.iter().map(|t| row(Icon::None, t.to_string(), None)).collect()
}

fn rows_of(i: usize, sample: bool) -> Vec<Row> {
    let rows = STATE.with_borrow(|s| s.rows[i].clone());
    if sample && rows.is_empty() { sample_rows(i) } else { rows }
}

/// The width of the icon column: boxes with no icon rows have none.
fn lead(rows: &[Row]) -> f32 {
    if flags().icons && rows.iter().any(|r| !matches!(r.icon, Icon::None)) { 14.0 } else { 0.0 }
}

fn measure(game: &Game<'_>, rows: &[Row]) -> [f32; 2] {
    let text = rows.iter().map(|r| game.native_text_width(&r.text)).fold(0.0_f32, f32::max);
    [text + 8.0 + lead(rows), (rows.len() as f32 * 15.0 - 1.0).max(0.0)]
}

pub(super) fn size(game: &Game<'_>, i: usize, sample: bool) -> [f32; 2] {
    measure(game, &rows_of(i, sample))
}

/// Where box `i` sits until it is dragged.
pub(super) fn home(i: usize, size: [f32; 2], sw: f32, sh: f32) -> [f32; 2] {
    let right = sw - size[0] - 4.0;
    let [x, y] = match i {
        0 => [sw / 2.0 + 96.0, sh - size[1] - 4.0],
        1 => [4.0, sh * 0.22],
        2 => [4.0, sh * 0.48],
        3 => [right, sh * 0.30],
        4 => [(sw - size[0]) / 2.0, sh * 0.62],
        _ => [right, sh * 0.52],
    };
    [x.clamp(0.0, (sw - size[0]).max(0.0)), y.clamp(0.0, (sh - size[1]).max(0.0))]
}

/// The panels and texts of box `i` with its top left at (x, y).
fn paint(game: &Game<'_>, batch: &mut HudBatch, rows: &[Row], x: f32, y: f32) {
    let [w, _] = measure(game, rows);
    let (color, shadow, _) = look();
    let hot = super::nyxgui::hotbar_style();
    for (n, r) in rows.iter().enumerate() {
        let ly = y + n as f32 * 15.0;
        super::nyxgui::hud_panel(game, batch, [x, ly, w, 14.0], hot);
        game.native_text(batch, &r.text, [x + 4.0 + lead(rows), ly + 3.0], r.color.unwrap_or(color), shadow);
    }
}

/// Box `i` in the HUD editor (no item pictures there), unscaled.
pub(super) fn draw_box(game: &Game<'_>, batch: &mut HudBatch, i: usize, x: f32, y: f32) {
    paint(game, batch, &rows_of(i, true), x, y);
}

/// Every enabled box on the HUD, with item and effect pictures.
pub(super) fn hud(game: &mut Game<'_>, batch: &mut HudBatch) {
    if !game.native_on(super::nyxgui::ID) || !game.native_window() || !game.native_playing() {
        return;
    }
    let size_now = game.gui_size();
    let (sw, sh) = (size_now.0, size_now.1);
    for i in 0..BOXES {
        if !enabled(i) {
            continue;
        }
        let rows = rows_of(i, false);
        if rows.is_empty() {
            continue;
        }
        let base = measure(game, &rows);
        let Some(([x, y], k)) = super::nyxgui::extra_place(i, base, sw, sh) else { continue };
        let start = batch.vertices.len();
        paint(game, batch, &rows, x, y);
        if lead(&rows) > 0.0 {
            for (n, r) in rows.iter().enumerate() {
                let (ix, iy) = (x + 3.0, y + n as f32 * 15.0 + 1.0);
                match &r.icon {
                    Icon::Item(stack) => {
                        let first = batch.vertices.len();
                        game.draw_item_model(batch, stack, ix, iy);
                        batch.scale_since(first, ix, iy, 0.75, 0.75);
                    }
                    Icon::Effect(sprite) => {
                        if let Some([w, h]) = game.native_sprite_size(sprite) {
                            game.native_sprite(batch, sprite, [0.0, 0.0, w, h], [ix, iy, 12.0, 12.0]);
                        }
                    }
                    Icon::None => {}
                }
            }
        }
        if (k - 1.0).abs() > 0.001 {
            batch.scale_since(start, x, y, k, k);
        }
    }
}

/// A simple Tab list: player count, names (yours in yellow) and ping. True when it drew,
/// so the game's own list is skipped.
pub(super) fn tab_list(game: &mut Game<'_>, batch: &mut HudBatch) -> bool {
    if !game.native_on(super::nyxgui::ID) || !flags().tab {
        return false;
    }
    let held = game.screen == super::Screen::Playing && game.keys.contains(&winit::keyboard::KeyCode::Tab);
    if !held {
        return false;
    }
    let Some((players, _, _)) = game.remote_tab_players() else { return false };
    let own = game.own_profile_name();
    let mut list: Vec<(String, i32)> = players.iter().map(|p| (p.name.clone(), p.latency)).collect();
    list.sort_by_key(|p| p.0.to_lowercase());
    let total = list.len();
    let per = 15;
    let columns = total.min(60).div_ceil(per).max(1);
    let size_now = game.gui_size();
    let width = ((size_now.0 - 8.0) / columns as f32).min(120.0);
    let x0 = (size_now.0 - width * columns as f32) / 2.0;
    let (color, shadow, _) = look();
    let hot = super::nyxgui::hotbar_style();
    let title = format!("Pemain: {total}");
    super::nyxgui::hud_panel(game, batch, [x0, 12.0, width * columns as f32, 14.0], hot);
    game.native_text(batch, &title, [x0 + 4.0, 15.0], color, shadow);
    for (n, (name, ms)) in list.into_iter().take(60).enumerate() {
        let x = x0 + (n / per) as f32 * width;
        let y = 27.0 + (n % per) as f32 * 13.0;
        super::nyxgui::hud_panel(game, batch, [x, y, width - 1.0, 14.0], hot);
        let ping = if ms < 0 { "-".to_string() } else { format!("{ms}ms") };
        let ping_color = if ms < 0 { 0xAAAAAA } else if ms < 80 { GOOD } else if ms < 150 { WARNING } else { BAD };
        let ping_width = game.native_text_width(&ping);
        let start = batch.vertices.len();
        game.native_text(batch, &name, [x + 4.0, y + 3.0], if name == own { 0xFFE066 } else { color }, shadow);
        // A long name shrinks so it stays clear of the ping.
        let room = width - ping_width - 13.0;
        let wide = game.native_text_width(&name);
        if wide > room && room > 0.0 {
            batch.scale_since(start, x + 4.0, y + 7.0, room / wide, room / wide);
        }
        game.native_text(batch, &ping, [x + width - ping_width - 5.0, y + 3.0], ping_color, shadow);
    }
    true
}
