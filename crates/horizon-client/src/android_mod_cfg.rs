//! LumiNyx HUD switches: the hub's Mods tab flips them and the in-game HUD reads them.
//! They live in `lumihud.cfg` (key=value lines) in the player folder.
use std::{
    cell::RefCell,
    path::PathBuf,
    time::{Duration, Instant},
};

/// Card label and file key, in the order the HUD asks for them.
pub const FEATURES: [(&str, &str); 5] = [
    ("FPS", "fps"),
    ("CPS", "cps"),
    ("Keystrokes", "keys"),
    ("Coordinates", "coords"),
    ("Effects", "effects"),
];

fn path() -> PathBuf {
    crate::logging::player_dir().join("lumihud.cfg")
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
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    for (i, (_, key)) in FEATURES.iter().enumerate() {
        c.on[i] = read_key(&text, key).unwrap_or(false);
    }
    c.at = Some(Instant::now());
}

/// Whether switch `i` is on (re-read from the file at most every half second).
pub fn is_on(i: usize) -> bool {
    CACHE.with_borrow_mut(|c| {
        if c.at
            .is_none_or(|t| t.elapsed() > Duration::from_millis(500))
        {
            refresh(c);
        }
        c.on.get(i).copied().unwrap_or(false)
    })
}

/// Flips switch `i` and keeps every other line of the file as it was.
pub fn toggle(i: usize) {
    let Some((_, key)) = FEATURES.get(i).copied() else {
        return;
    };
    let p = path();
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let next = !read_key(&text, key).unwrap_or(false);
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

/// Kept for the old "edit HUD" button; the HUD editor is not part of the client yet.
pub fn command(_name: &str) {}
