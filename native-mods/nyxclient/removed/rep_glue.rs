// NyxReplay's side of the game. The replay only moves the camera: the player, and what a
// server sees, stay where they are.
use super::Game;
use super::nyxreplay::{self as replay, View};
use super::perspective::CameraType;
use horizon_client::extras::Corner;
use std::cell::Cell;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

pub(super) const KEYS: [(&str, &str, &str); 3] = [
    ("record", "Record start/stop", "key.keyboard.f8"),
    ("play", "Replay play/pause", "key.keyboard.f7"),
    ("keyframe", "Add camera point", "key.keyboard.f6"),
];

/// The player when a replay took the camera, to give it back if something happens to them.
#[derive(Clone, Copy)]
struct Watch {
    at: [f64; 3],
    health: f32,
    camera: CameraType,
}

thread_local! {
    static WATCH: Cell<Option<Watch>> = const { Cell::new(None) };
    static OUTSIDE: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

fn view(game: &Game<'_>) -> Option<View> {
    let p = game.player.as_ref()?;
    Some(View {
        at: [p.position.x, p.position.y + f64::from(game.eye), p.position.z],
        yaw: game.yaw,
        pitch: game.pitch,
    })
}

fn say(_game: &mut Game<'_>, message: &str) {
    super::nyxgui::toast("Replay", message);
}

/// Takes or gives back the camera mode as the replay starts and ends.
fn follow(game: &mut Game<'_>) {
    let showing = replay::state().showing();
    match WATCH.get() {
        None if showing => {
            let Some(p) = game.player.as_ref() else { return };
            let at = [p.position.x, p.position.y, p.position.z];
            WATCH.set(Some(Watch { at, health: p.health.health(), camera: game.camera_type }));
            // No first-person hand floating in the replay.
            game.camera_type = CameraType::ThirdPersonBack;
        }
        Some(watch) if !showing => {
            game.camera_type = watch.camera;
            WATCH.set(None);
        }
        _ => {}
    }
}

pub(super) fn tick(game: &mut Game<'_>) {
    // The server's own game ticks the mods too: only the window's counts.
    if !game.native_window() {
        return;
    }
    if !game.native_on(replay::ID) {
        let mut state = replay::state();
        if state.is_recording() {
            let message = state.stop_recording();
            drop(state);
            say(game, &message);
        } else {
            state.stop_playback();
            drop(state);
        }
        follow(game);
        return;
    }
    if let Some(now) = view(game) {
        let message = replay::state().record(now);
        if let Some(message) = message {
            say(game, &message);
        }
    }
    follow(game);
    let (Some(watch), Some(p)) = (WATCH.get(), game.player.as_ref()) else { return };
    let moved = [p.position.x, p.position.y, p.position.z].iter().zip(watch.at).any(|(a, b)| (a - b).abs() > 3.0);
    let health = p.health.health();
    let reason = if health < watch.health {
        Some("Kamu terkena damage: kamera dikembalikan.")
    } else if moved {
        Some("Pemain berpindah: kamera dikembalikan.")
    } else if replay::state().finished() {
        Some("Replay selesai.")
    } else {
        None
    };
    if let Some(reason) = reason {
        replay::state().stop_playback();
        follow(game);
        say(game, reason);
    } else {
        WATCH.set(Some(Watch { health, ..watch }));
        game.camera_type = CameraType::ThirdPersonBack;
    }
}

/// Every frame, in a world or not: leaving the world saves the recording.
pub(super) fn frame(game: &mut Game<'_>, elapsed: Duration) {
    if !game.native_window() {
        return;
    }
    if game.player.is_some() && game.title.is_none() {
        OUTSIDE.set(Duration::ZERO);
        return;
    }
    // A moment without a player (respawn, another dimension) is not leaving.
    let outside = OUTSIDE.get() + elapsed.min(Duration::from_millis(250));
    OUTSIDE.set(outside);
    if game.title.is_none() && outside < Duration::from_secs(10) {
        return;
    }
    let mut state = replay::state();
    state.stop_playback();
    let saved = state.is_recording().then(|| state.stop_recording());
    drop(state);
    follow(game);
    if let Some(message) = saved {
        say(game, &message);
    }
}

pub(super) fn camera(game: &Game<'_>) -> ControlFlow<Option<(glam::DVec3, f32, f32)>> {
    if !game.native_window() || !game.native_on(replay::ID) || game.player.is_none() {
        return ControlFlow::Continue(());
    }
    match replay::state().camera(Instant::now(), game.native_playing()) {
        Some(v) => ControlFlow::Break(Some((glam::DVec3::from_array(v.at), v.yaw, v.pitch))),
        None => ControlFlow::Continue(()),
    }
}

/// While a replay has the camera, dragging does not turn the player.
pub(super) fn turn(game: &Game<'_>) -> ControlFlow<()> {
    if game.native_on(replay::ID) && replay::state().showing() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
}

pub(super) fn body(game: &Game<'_>) -> ControlFlow<bool> {
    if !game.native_window() || !game.native_on(replay::ID) {
        return ControlFlow::Continue(());
    }
    let state = replay::state();
    if state.showing() { ControlFlow::Break(state.body) } else { ControlFlow::Continue(()) }
}

pub(super) fn key(game: &mut Game<'_>, key: &str, pressed: bool) {
    if !pressed || !game.native_on(replay::ID) || !game.native_playing() || game.player.is_none() {
        return;
    }
    let Some(which) = KEYS.iter().position(|k| key == game.native_mod_key(replay::ID, k.0, k.2)) else { return };
    let now = view(game);
    let mut state = replay::state();
    let message = match which {
        0 if state.is_recording() => state.stop_recording(),
        0 => state.start_recording(),
        1 => state.toggle_play(),
        _ => {
            let Some(now) = now else { return };
            state.add_key(now)
        }
    };
    drop(state);
    follow(game);
    say(game, &message);
}

pub(super) fn command(game: &mut Game<'_>, command: &str, ran: &mut bool) {
    if *ran || !game.native_on(replay::ID) {
        return;
    }
    let now = view(game);
    let message = replay::state().command(command, now);
    if let Some(message) = message {
        *ran = true;
        follow(game);
        say(game, &message);
    }
}

pub(super) fn commands(commands: &mut Vec<&'static str>) {
    for name in ["nr", "nyxreplay"] {
        if !commands.contains(&name) {
            commands.push(name);
        }
    }
}

pub(super) fn listed(mods: &mut Vec<super::native_hooks::NativeMod>) {
    mods.push(super::native_hooks::NativeMod {
        id: replay::ID.into(),
        title: format!("{} v{}", replay::NAME, replay::VERSION),
        description: replay::DESCRIPTION.into(),
        keys: KEYS.iter().map(|&(name, label, key)| [name.into(), label.into(), key.into()]).collect(),
    });
}

pub(super) fn settings(mod_id: &str, buttons: &mut Vec<String>) {
    if mod_id == replay::ID {
        buttons.extend(replay::state().buttons());
    }
}

pub(super) fn click(game: &mut Game<'_>, mod_id: &str, button: usize) {
    if mod_id != replay::ID || !game.native_on(replay::ID) {
        return;
    }
    let now = view(game);
    let message = replay::state().click(button, now);
    follow(game);
    say(game, &message);
}

/// The indicator at the top right, a little down so NyxRecorder's timer stays clear.
pub(super) fn hud(game: &Game<'_>, batch: &mut horizon_client::hud::HudBatch, corners: &mut horizon_client::extras_hud::Corners) {
    if !game.native_on(replay::ID) || !game.native_corner_shown(Corner::TopRight) {
        return;
    }
    let Some((recording, text)) = replay::state().badge() else { return };
    let dot = if recording { 10.0 } else { 0.0 };
    let width = game.native_text_width(&text) + 8.0 + dot;
    corners.place(Corner::TopRight, width, 20.0);
    let (x, y) = corners.place(Corner::TopRight, width, 14.0);
    game.native_fill(batch, [x, y, width, 14.0], 0xB0000000);
    if recording {
        game.native_fill(batch, [x + 5.0, y + 4.0, 6.0, 6.0], 0xFFEB2828);
        game.native_fill(batch, [x + 4.0, y + 5.0, 8.0, 4.0], 0xFFEB2828);
    }
    game.native_text(batch, &text, [x + 4.0 + dot + if recording { 2.0 } else { 0.0 }, y + 3.0], 0xFFFFFF, true);
}
