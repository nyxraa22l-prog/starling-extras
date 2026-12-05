//! Bridge between the hub's Mods tab and the LumiNyx mod: the mod keeps its switches in two
//! key=value files in the player folder, and the mod re-reads them about once a second.
use std::{cell::RefCell, path::PathBuf, time::{Duration, Instant}};

/// One switch card: label, file (0 = nyxclient.cfg, 1 = nyxextra.cfg) and key.
pub const FEATURES: [(&str, u8, &str); 9] = [
    ("Keystrokes", 0, "keys"),
    ("CPS", 0, "cps"),
    ("FPS", 0, "fps"),
    ("Memory", 0, "mem"),
    ("Coordinates", 0, "coords"),
    ("Crosshair", 0, "cross"),
    ("Low health", 0, "warn"),
    ("Armor", 1, "armor"),
    ("Effects", 1, "effects"),
];

/// Values the mod uses when the key is not in the file yet.
fn default_on(file: u8, key: &str) -> bool {
    matches!((file, key), (0, "fps") | (1, "armor") | (1, "effects"))
}

fn path(file: u8) -> PathBuf {
    crate::logging::player_dir().join(if file == 0 { "nyxclient.cfg" } else { "nyxextra.cfg" })
}

struct Cache {
    at: Option<Instant>,
    on: [bool; FEATURES.len()],
}

thread_local! {
    static CACHE: RefCell<Cache> = const { RefCell::new(Cache { at: None, on: [false; FEATURES.len()] }) };
}

fn read_key(text: &str, key: &str) -> Option<bool> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == key).then(|| v.trim() != "0")
    })
}

fn refresh(c: &mut Cache) {
    let texts = [std::fs::read_to_string(path(0)).unwrap_or_default(), std::fs::read_to_string(path(1)).unwrap_or_default()];
    for (i, (_, file, key)) in FEATURES.iter().enumerate() {
        c.on[i] = read_key(&texts[usize::from(*file)], key).unwrap_or_else(|| default_on(*file, key));
    }
    c.at = Some(Instant::now());
}

/// Whether switch `i` is on (re-read from the files at most every half second).
pub fn is_on(i: usize) -> bool {
    CACHE.with_borrow_mut(|c| {
        if c.at.is_none_or(|t| t.elapsed() > Duration::from_millis(500)) {
            refresh(c);
        }
        c.on.get(i).copied().unwrap_or(false)
    })
}

/// Flips switch `i` in its file and keeps every other line as it was.
pub fn toggle(i: usize) {
    let Some((_, file, key)) = FEATURES.get(i).copied() else { return };
    let p = path(file);
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let next = !read_key(&text, key).unwrap_or_else(|| default_on(file, key));
    let line = format!("{key}={}", u8::from(next));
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

/// Asks the mod for something (`edit` opens the HUD editor): the mod reads and removes the file.
pub fn command(name: &str) {
    let p = crate::logging::player_dir().join("nyxcmd.txt");
    let _ = std::fs::write(p, format!("{name}\n"));
}
