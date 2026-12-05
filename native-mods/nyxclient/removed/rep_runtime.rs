// NyxReplay's logic: recording the view, replay files, playback and camera paths.
// Pure std; the game side is in glue.rs.
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const ID: &str = "nyxclient";
pub const NAME: &str = "NyxReplay";
pub const VERSION: &str = "1.0.1";
pub const DESCRIPTION: &str = "Record your view, replay it with the camera, and fly smooth keyframe camera paths.";

const MAGIC: &[u8; 8] = b"NYXREPL2";
/// NyxReplayMod's files: feet positions, a version number after the magic.
const OLD_MAGIC: &[u8; 8] = b"NYXREPL1";
const OLD_EYE: f64 = 1.62;
const FRAME_BYTES: usize = 40;
/// One sample a game tick.
const TICK_MICROS: u64 = 50_000;
/// Six hours.
const MAX_RECORDED: usize = 20 * 3600 * 6;
const MAX_LOADED: usize = 5_000_000;
const PATH_RATE: u64 = 60;
const MAX_KEYS: usize = 100;
const SPEEDS: [f64; 6] = [0.25, 0.5, 1.0, 1.5, 2.0, 4.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// The eye's position.
    pub at: [f64; 3],
    pub yaw: f32,
    pub pitch: f32,
}

impl View {
    fn finite(&self) -> bool {
        self.at.iter().all(|v| v.is_finite()) && self.yaw.is_finite() && self.pitch.is_finite()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub micros: u64,
    pub view: View,
}

struct Playback {
    frames: Vec<Frame>,
    name: String,
    micros: f64,
    playing: bool,
    /// The camera follows the replay (playing or paused), until stopped.
    showing: bool,
    last: Option<Instant>,
}

pub struct State {
    recording: Option<Vec<Frame>>,
    playback: Option<Playback>,
    keys: Vec<View>,
    speed: f64,
    looping: bool,
    pub hud: bool,
    pub body: bool,
    /// Which file the "next recording" button took last.
    browse: usize,
}

impl State {
    pub const fn new() -> Self {
        Self { recording: None, playback: None, keys: Vec::new(), speed: 1.0, looping: false, hud: true, body: true, browse: 0 }
    }
}

static STATE: Mutex<State> = Mutex::new(State::new());

pub fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn clock(micros: u64) -> String {
    let s = micros / 1_000_000;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// The shortest way from angle `a` to `b`, in degrees.
fn turn(a: f32, b: f32) -> f32 {
    (b - a + 180.0).rem_euclid(360.0) - 180.0
}

fn between(a: View, b: View, t: f64) -> View {
    View {
        at: std::array::from_fn(|i| a.at[i] + (b.at[i] - a.at[i]) * t),
        yaw: a.yaw + turn(a.yaw, b.yaw) * t as f32,
        pitch: a.pitch + (b.pitch - a.pitch) * t as f32,
    }
}

/// The view at `micros` of a track in time order (never empty).
pub fn sample(frames: &[Frame], micros: u64) -> View {
    let next = frames.partition_point(|f| f.micros <= micros);
    if next == 0 {
        return frames[0].view;
    }
    let a = frames[next - 1];
    let Some(b) = frames.get(next) else { return a.view };
    let span = b.micros - a.micros;
    // A teleport: jump, don't sweep through the world.
    let far = (0..3).any(|i| (b.view.at[i] - a.view.at[i]).abs() > 16.0);
    if span == 0 || (far && span <= TICK_MICROS) {
        return a.view;
    }
    between(a.view, b.view, (micros - a.micros) as f64 / span as f64)
}

fn catmull(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    0.5 * (2.0 * p1
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t * t
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t * t * t)
}

/// A smooth track through `keys` (at least two), `seconds` long, equal time per leg.
pub fn spline(keys: &[View], seconds: f64) -> Vec<Frame> {
    // Yaw without jumps, so the curve turns the short way.
    let mut yaws = vec![f64::from(keys[0].yaw)];
    for pair in keys.windows(2) {
        let last = yaws[yaws.len() - 1];
        yaws.push(last + f64::from(turn(pair[0].yaw, pair[1].yaw)));
    }
    let legs = keys.len() - 1;
    let end = (seconds * 1_000_000.0) as u64;
    let steps = (end * PATH_RATE / 1_000_000).max(1);
    (0..=steps)
        .map(|step| {
            let along = step as f64 / steps as f64 * legs as f64;
            let leg = (along as usize).min(legs - 1);
            let t = along - leg as f64;
            let i = [leg.saturating_sub(1), leg, leg + 1, (leg + 2).min(legs)];
            let curve = |value: &dyn Fn(usize) -> f64| catmull(value(i[0]), value(i[1]), value(i[2]), value(i[3]), t);
            let view = View {
                at: std::array::from_fn(|axis| curve(&|k| keys[k].at[axis])),
                yaw: curve(&|k| yaws[k]) as f32,
                pitch: (curve(&|k| f64::from(keys[k].pitch)) as f32).clamp(-90.0, 90.0),
            };
            Frame { micros: step * end / steps, view }
        })
        .collect()
}

fn folder() -> PathBuf {
    horizon_client::logging::player_dir().join("nyxreplays")
}

pub fn write_file(path: &Path, frames: &[Frame]) -> io::Result<()> {
    let mut bytes = Vec::with_capacity(16 + frames.len() * FRAME_BYTES);
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&(frames.len() as u64).to_le_bytes());
    for f in frames {
        bytes.extend_from_slice(&f.micros.to_le_bytes());
        for v in f.view.at {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        bytes.extend_from_slice(&f.view.yaw.to_le_bytes());
        bytes.extend_from_slice(&f.view.pitch.to_le_bytes());
    }
    // Complete or not at all.
    let temp = path.with_extension("tmp");
    File::create(&temp)?.write_all(&bytes)?;
    fs::rename(temp, path)
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Frame>, String> {
    let (start, lift) = match bytes.get(..8) {
        Some(m) if m == MAGIC && bytes.len() >= 16 => (16, 0.0),
        Some(m) if m == OLD_MAGIC && bytes.len() >= 20 && bytes[8..12] == 1u32.to_le_bytes() => (20, OLD_EYE),
        _ => return Err("Bukan file replay NyxReplay.".into()),
    };
    let u64_at = |b: &[u8], p: usize| u64::from_le_bytes(std::array::from_fn(|i| b[p + i]));
    let f32_at = |b: &[u8], p: usize| f32::from_le_bytes(std::array::from_fn(|i| b[p + i]));
    let count = u64_at(bytes, start - 8);
    let body = &bytes[start..];
    if count == 0 || count > MAX_LOADED as u64 || body.len() as u64 != count * FRAME_BYTES as u64 {
        return Err("File replay kosong, terpotong, atau terlalu besar.".into());
    }
    let mut frames: Vec<Frame> = Vec::with_capacity(count as usize);
    for b in body.chunks_exact(FRAME_BYTES) {
        let mut at: [f64; 3] = std::array::from_fn(|i| f64::from_bits(u64_at(b, 8 + i * 8)));
        at[1] += lift;
        let frame = Frame { micros: u64_at(b, 0), view: View { at, yaw: f32_at(b, 32), pitch: f32_at(b, 36) } };
        if !frame.view.finite() || frames.last().is_some_and(|p| frame.micros < p.micros) {
            return Err("Isi file replay rusak.".into());
        }
        frames.push(frame);
    }
    Ok(frames)
}

fn save_new(prefix: &str, frames: &[Frame]) -> Result<String, String> {
    let dir = folder();
    fs::create_dir_all(&dir).map_err(|e| format!("Folder replay tidak bisa dibuat: {e}"))?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    let name = format!("{prefix}-{stamp}.nyxreplay");
    write_file(&dir.join(&name), frames).map_err(|e| format!("Gagal menyimpan: {e}"))?;
    Ok(name)
}

/// The replay files, newest first.
fn files() -> Vec<PathBuf> {
    let mut found: Vec<(SystemTime, PathBuf)> = fs::read_dir(folder())
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "nyxreplay"))
        .map(|e| (e.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), e.path()))
        .collect();
    found.sort_by(|a, b| b.cmp(a));
    found.into_iter().map(|f| f.1).collect()
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl State {
    pub fn is_recording(&self) -> bool {
        self.recording.is_some()
    }
    /// The camera belongs to the replay.
    pub fn showing(&self) -> bool {
        self.playback.as_ref().is_some_and(|p| p.showing)
    }

    pub fn start_recording(&mut self) -> String {
        if self.recording.is_some() {
            return "Sudah merekam.".into();
        }
        if self.showing() {
            return "Hentikan pemutaran dulu (/nr stop).".into();
        }
        self.recording = Some(Vec::new());
        "Mulai merekam.".into()
    }
    /// One game tick's view; saves by itself when full.
    pub fn record(&mut self, view: View) -> Option<String> {
        let frames = self.recording.as_mut()?;
        if view.finite() {
            frames.push(Frame { micros: frames.len() as u64 * TICK_MICROS, view });
        }
        (frames.len() >= MAX_RECORDED).then(|| self.stop_recording())
    }
    /// Saves and loads the recording. Kept in memory when saving fails.
    pub fn stop_recording(&mut self) -> String {
        let Some(frames) = self.recording.take() else { return "Tidak sedang merekam.".into() };
        if frames.is_empty() {
            return "Tidak ada yang terekam.".into();
        }
        let length = clock(frames[frames.len() - 1].micros);
        match save_new("rekaman", &frames) {
            Ok(name) => {
                self.put(frames, name.clone());
                format!("Tersimpan: {name} ({length}). Ketik /nr play untuk memutar.")
            }
            Err(e) => {
                self.put(frames, "belum-disimpan".into());
                format!("{e} Rekaman masih dimuat: coba /nr save.")
            }
        }
    }

    fn put(&mut self, frames: Vec<Frame>, name: String) {
        self.playback = Some(Playback { frames, name, micros: 0.0, playing: false, showing: false, last: None });
    }
    pub fn save_loaded(&mut self) -> String {
        let Some(p) = self.playback.as_mut() else { return "Belum ada replay yang dimuat.".into() };
        match save_new("simpan", &p.frames) {
            Ok(name) => {
                p.name = name.clone();
                format!("Tersimpan: {name}")
            }
            Err(e) => e,
        }
    }
    /// `which`: nothing (the newest), a number from `list`, a file name or a full path.
    pub fn load(&mut self, which: &str) -> String {
        if self.recording.is_some() {
            return "Hentikan rekaman dulu.".into();
        }
        let path = match which.parse::<usize>() {
            _ if which.is_empty() => files().into_iter().next(),
            Ok(n) => n.checked_sub(1).and_then(|i| files().into_iter().nth(i)),
            Err(_) if Path::new(which).is_absolute() => Some(PathBuf::from(which)),
            Err(_) => Some(folder().join(which)),
        };
        let Some(path) = path else { return "Rekaman tidak ditemukan. Lihat /nr list.".into() };
        let limit = (20 + MAX_LOADED * FRAME_BYTES + 1) as u64;
        let mut bytes = Vec::new();
        if let Err(e) = File::open(&path).and_then(|f| f.take(limit).read_to_end(&mut bytes)) {
            return format!("Tidak bisa membuka replay: {e}");
        }
        match parse(&bytes) {
            Ok(frames) => {
                let length = clock(frames[frames.len() - 1].micros);
                let name = file_name(&path);
                self.put(frames, name.clone());
                format!("Dimuat: {name} ({length})")
            }
            Err(e) => e,
        }
    }
    pub fn load_next(&mut self) -> String {
        let count = files().len();
        if count == 0 {
            return "Belum ada rekaman.".into();
        }
        let which = self.browse % count + 1;
        self.browse = which;
        format!("[{which}/{count}] {}", self.load(&which.to_string()))
    }
    pub fn list(&self) -> String {
        let found = files();
        if found.is_empty() {
            return "Belum ada rekaman.".into();
        }
        let shown: Vec<String> = found.iter().take(8).enumerate().map(|(i, p)| format!("{}. {}", i + 1, file_name(p))).collect();
        format!("{} rekaman (terbaru dulu): {}", found.len(), shown.join(" | "))
    }

    pub fn play(&mut self) -> String {
        if self.recording.is_some() {
            return "Hentikan rekaman dulu.".into();
        }
        if self.playback.is_none() {
            let loaded = self.load("");
            if self.playback.is_none() {
                return loaded;
            }
        }
        let Some(p) = self.playback.as_mut() else { return String::new() };
        if p.micros >= p.frames[p.frames.len() - 1].micros as f64 {
            p.micros = 0.0;
        }
        (p.playing, p.showing, p.last) = (true, true, None);
        format!("Memutar {}. Tutup menu atau chat agar berjalan.", p.name)
    }
    pub fn pause(&mut self) -> String {
        match self.playback.as_mut() {
            Some(p) if p.showing => {
                p.playing = false;
                format!("Dijeda di {}.", clock(p.micros as u64))
            }
            _ => "Tidak sedang memutar.".into(),
        }
    }
    pub fn toggle_play(&mut self) -> String {
        if self.playback.as_ref().is_some_and(|p| p.playing) { self.pause() } else { self.play() }
    }
    /// Gives the camera back to the player.
    pub fn stop_playback(&mut self) -> String {
        match self.playback.as_mut() {
            Some(p) if p.showing => {
                (p.playing, p.showing, p.micros) = (false, false, 0.0);
                "Pemutaran dihentikan.".into()
            }
            _ => "Tidak sedang memutar.".into(),
        }
    }
    pub fn seek(&mut self, seconds: f64) -> String {
        let Some(p) = self.playback.as_mut() else { return "Belum ada replay yang dimuat.".into() };
        if !seconds.is_finite() || seconds < 0.0 {
            return "Waktu harus angka detik, 0 atau lebih.".into();
        }
        p.micros = (seconds * 1e6).min(p.frames[p.frames.len() - 1].micros as f64);
        format!("Pindah ke {}.", clock(p.micros as u64))
    }
    /// The camera for this frame. Time passes only while `running` (no menu or chat open).
    pub fn camera(&mut self, now: Instant, running: bool) -> Option<View> {
        let (speed, looping) = (self.speed, self.looping);
        let p = self.playback.as_mut().filter(|p| p.showing)?;
        let passed = p.last.replace(now).map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f64().min(0.25));
        if p.playing && running {
            let end = p.frames[p.frames.len() - 1].micros as f64;
            p.micros += passed * speed * 1e6;
            if p.micros >= end {
                if looping && end > 0.0 {
                    p.micros %= end;
                } else {
                    p.micros = end;
                    p.playing = false;
                }
            }
        }
        Some(sample(&p.frames, p.micros as u64))
    }
    /// Played to the end: time to give the camera back.
    pub fn finished(&self) -> bool {
        self.playback.as_ref().is_some_and(|p| p.showing && !p.playing && p.micros >= p.frames[p.frames.len() - 1].micros as f64)
    }

    pub fn add_key(&mut self, view: View) -> String {
        if self.keys.len() >= MAX_KEYS || !view.finite() {
            return "Titik kamera tidak bisa ditambah.".into();
        }
        self.keys.push(view);
        format!("Titik kamera {} disimpan.", self.keys.len())
    }
    pub fn clear_keys(&mut self) -> String {
        self.keys.clear();
        "Semua titik kamera dihapus.".into()
    }
    pub fn undo_key(&mut self) -> String {
        self.keys.pop();
        format!("Sisa {} titik kamera.", self.keys.len())
    }
    /// Plays a smooth path through the keys; three seconds a leg unless told.
    pub fn play_path(&mut self, seconds: Option<f64>) -> String {
        if self.recording.is_some() {
            return "Hentikan rekaman dulu.".into();
        }
        if self.keys.len() < 2 {
            return "Butuh minimal 2 titik kamera (/nr key add).".into();
        }
        let seconds = seconds.unwrap_or((self.keys.len() - 1) as f64 * 3.0);
        if !(1.0..=600.0).contains(&seconds) {
            return "Durasi jalur 1 sampai 600 detik.".into();
        }
        let frames = spline(&self.keys, seconds);
        self.put(frames, "jalur-kamera".into());
        self.play();
        format!("Jalur kamera {seconds:.0} detik. Tutup menu atau chat agar berjalan. /nr save untuk menyimpan.")
    }

    pub fn next_speed(&mut self) -> String {
        let i = SPEEDS.iter().position(|&s| s > self.speed).unwrap_or(0);
        self.speed = SPEEDS[i];
        format!("Kecepatan x{}", self.speed)
    }

    pub fn status(&self) -> String {
        let doing = match (&self.recording, &self.playback) {
            (Some(f), _) => format!("MEREKAM {}", clock(f.len() as u64 * TICK_MICROS)),
            (None, Some(p)) => {
                let mode = if p.playing { "MEMUTAR" } else if p.showing { "JEDA" } else { "dimuat" };
                format!("{mode} {} {}/{}", p.name, clock(p.micros as u64), clock(p.frames[p.frames.len() - 1].micros))
            }
            (None, None) => "siap".into(),
        };
        format!("{doing} | x{} | loop {} | titik {}", self.speed, on(self.looping), self.keys.len())
    }
    /// The on-screen line: (recording, text), when there is something to show.
    pub fn badge(&self) -> Option<(bool, String)> {
        if !self.hud {
            return None;
        }
        if let Some(f) = &self.recording {
            return Some((true, format!("REC {}", clock(f.len() as u64 * TICK_MICROS))));
        }
        let p = self.playback.as_ref().filter(|p| p.showing)?;
        let mode = if p.playing { ">" } else { "||" };
        Some((false, format!("{mode} {} / {} x{}", clock(p.micros as u64), clock(p.frames[p.frames.len() - 1].micros), self.speed)))
    }

    pub fn buttons(&self) -> Vec<String> {
        vec![
            if self.recording.is_some() { "Berhenti merekam".into() } else { "Mulai merekam".into() },
            "Putar / jeda".into(),
            "Hentikan pemutaran".into(),
            "Muat rekaman berikutnya".into(),
            format!("Kecepatan: x{}", self.speed),
            format!("Loop: {}", on(self.looping)),
            format!("Tambah titik kamera ({})", self.keys.len()),
            "Putar jalur kamera".into(),
            "Hapus titik kamera".into(),
            format!("Indikator: {}", on(self.hud)),
            format!("Badan pemain saat replay: {}", if self.body { "tampil" } else { "sembunyi" }),
        ]
    }
    /// A settings button; `view` is the player's, in a world.
    pub fn click(&mut self, button: usize, view: Option<View>) -> String {
        match button {
            0 if self.recording.is_some() => self.stop_recording(),
            0 if view.is_none() => "Masuk ke dunia dulu.".into(),
            0 => self.start_recording(),
            1 | 7 if view.is_none() => "Masuk ke dunia dulu.".into(),
            1 => self.toggle_play(),
            2 => self.stop_playback(),
            3 => self.load_next(),
            4 => self.next_speed(),
            5 => {
                self.looping = !self.looping;
                format!("Loop {}", on(self.looping))
            }
            6 => view.map_or("Masuk ke dunia dulu.".into(), |v| self.add_key(v)),
            7 => self.play_path(None),
            8 => self.clear_keys(),
            9 => {
                self.hud = !self.hud;
                format!("Indikator {}", on(self.hud))
            }
            10 => {
                self.body = !self.body;
                self.status()
            }
            _ => self.status(),
        }
    }

    /// `nyxreplay ...` or `nr ...`, without the slash: `None` when it is another command.
    pub fn command(&mut self, line: &str, view: Option<View>) -> Option<String> {
        let line = line.trim().trim_start_matches('/');
        let (name, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if name != "nr" && name != "nyxreplay" {
            return None;
        }
        let rest = rest.trim();
        let (action, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let value = value.trim();
        let switch = |v: &str, now: bool| match v {
            "on" => true,
            "off" => false,
            _ => !now,
        };
        Some(match action {
            "record" | "rec" | "start" if view.is_some() => self.start_recording(),
            "record" | "rec" | "start" | "play" | "path" if view.is_none() => "Masuk ke dunia dulu.".into(),
            // While replaying, "stop" ends the replay; otherwise the recording.
            "stop" if self.recording.is_some() => self.stop_recording(),
            "stop" => self.stop_playback(),
            "play" => self.play(),
            "pause" => self.pause(),
            "load" => self.load(value),
            "list" => self.list(),
            "save" => self.save_loaded(),
            "seek" => value.parse().map_or("Contoh: /nr seek 12".into(), |s| self.seek(s)),
            "speed" => match value.parse::<f64>() {
                Ok(v) if (0.1..=8.0).contains(&v) => {
                    self.speed = v;
                    format!("Kecepatan x{v}")
                }
                _ => "Kecepatan 0.1 sampai 8. Contoh: /nr speed 0.5".into(),
            },
            "loop" => {
                self.looping = switch(value, self.looping);
                format!("Loop {}", on(self.looping))
            }
            "hud" => {
                self.hud = switch(value, self.hud);
                format!("Indikator {}", on(self.hud))
            }
            "body" => {
                self.body = switch(value, self.body);
                format!("Badan pemain saat replay: {}", on(self.body))
            }
            "key" => match value {
                "add" | "" => view.map_or("Masuk ke dunia dulu.".into(), |v| self.add_key(v)),
                "undo" => self.undo_key(),
                "clear" => self.clear_keys(),
                _ => "/nr key add | undo | clear".into(),
            },
            "path" if value.is_empty() => self.play_path(None),
            "path" => value.parse().map_or("Contoh: /nr path 10".into(), |s| self.play_path(Some(s))),
            "status" => self.status(),
            _ => "/nr record | stop | play | pause | seek 10 | speed 0.5 | loop | list | load 1 | save | key add/undo/clear | path 10 | hud | body | status".into(),
        })
    }
}

fn on(value: bool) -> &'static str {
    if value { "on" } else { "off" }
}
