// NyxMusic (stub): the built-in song is NOT included in this build (copyright, public repository).
// Same public API as the real module, so gui_panel.rs compiles unchanged. It never plays audio and
// needs neither cpal nor symphonia.
use std::sync::Mutex;

pub const TITLE: &str = "Lagu (tidak disertakan)";
pub const LENGTH: f32 = 0.0;

static FAILED: Mutex<Option<String>> = Mutex::new(None);

pub fn active() -> bool {
    false
}

pub fn playing() -> bool {
    false
}

pub fn position() -> f32 {
    0.0
}

pub fn volume() -> u32 {
    0
}

pub fn change_volume(_step: i32) {}

pub fn take_error() -> Option<String> {
    FAILED.lock().ok().and_then(|mut e| e.take())
}

pub fn stop() {}

pub fn toggle() {
    if let Ok(mut e) = FAILED.lock() {
        *e = Some("Lagu tidak disertakan di versi ini".to_string());
    }
}
