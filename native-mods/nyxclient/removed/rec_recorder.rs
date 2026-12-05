// NyxRecorder: records the finished game frame (world, HUD, menus, touch controls) to an
// MJPEG AVI. The render thread only queues a GPU copy; encoder threads compress the frames
// and a writer thread puts them in order. A "REC" timer is drawn after the copy, so it shows
// on screen but not in the video.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, channel, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use wgpu::util::DeviceExt;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const ID: &str = "nyxclient";
pub const NAME: &str = "NyxRecorder";
pub const VERSION: &str = "1.1.1";
pub const DESCRIPTION: &str = "Record the game screen to a video file (MJPEG AVI, no sound).";
pub const KEY: &str = "toggle";
pub const DEFAULT_KEY: &str = "key.keyboard.f9";

const HEIGHTS: [u32; 3] = [480, 720, 1080];
const RATES: [u32; 7] = [10, 15, 20, 30, 60, 90, 120];
const QUALITIES: [u32; 3] = [60, 75, 90];
/// Presented frames to wait before mapping a copy, so its commands are surely submitted.
const MAP_AFTER: u32 = 3;

#[derive(Clone, Copy)]
struct Settings {
    height: u32,
    fps: u32,
    quality: u32,
}

struct Job {
    buffer: wgpu::Buffer,
    size: (u32, u32),
    stride: u32,
    bgra: bool,
    /// Which frame of the video this is, counted from the start.
    slot: u64,
    /// The order the copies were handed to the encoders, without holes.
    sequence: u64,
}

/// A compressed frame on its way to the file.
struct Picture {
    sequence: u64,
    slot: u64,
    size: (u32, u32),
    jpeg: Vec<u8>,
}

/// The on-screen timer, rebuilt when what it shows changes.
struct Badge {
    /// (seconds, dot lit, scale, BGRA)
    shows: (u64, bool, u32, bool),
    buffer: wgpu::Buffer,
    size: (u32, u32),
    stride: u32,
}

struct Pending {
    job: Job,
    age: u32,
    mapped: Option<Receiver<bool>>,
}

struct Session {
    settings: Settings,
    jobs: Sender<Job>,
    returned: Receiver<wgpu::Buffer>,
    free: Vec<wgpu::Buffer>,
    pending: std::collections::VecDeque<Pending>,
    allocated: usize,
    /// GPU buffers in flight at most; a frame that finds none free is repeated in the video.
    max_buffers: usize,
    sent: u64,
    badge: Option<Badge>,
    told_no_badge: bool,
    device: Option<wgpu::Device>,
    started: Option<Instant>,
    next_slot: u64,
    stopping: bool,
}

struct State {
    settings: Settings,
    session: Option<Session>,
    messages: Vec<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    settings: Settings { height: 720, fps: 20, quality: 75 },
    session: None,
    messages: Vec::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

/// Messages for the chat (the game takes them each tick).
pub fn take_messages() -> Vec<String> {
    std::mem::take(&mut state().messages)
}

fn say(text: String) {
    log::info!("{NAME}: {text}");
    state().messages.push(text);
}

pub fn is_recording() -> bool {
    state().session.as_ref().is_some_and(|s| !s.stopping)
}

pub fn start() -> String {
    let mut s = state();
    if s.session.is_some() {
        return "Masih merekam atau menyimpan. Coba lagi sebentar.".into();
    }
    let path = match new_file() {
        Ok(path) => path,
        Err(e) => return format!("Tidak bisa membuat folder rekaman: {e}"),
    };
    let settings = s.settings;
    let (jobs, worker_jobs) = channel();
    let (give_back, returned) = channel();
    let spawned = std::thread::Builder::new()
        .name("nyxrecorder".into())
        .spawn({
            let threads = encoder_threads(settings.fps);
            move || write_video(&path, settings, threads, worker_jobs, give_back)
        });
    if let Err(e) = spawned {
        return format!("Tidak bisa memulai perekam: {e}");
    }
    s.session = Some(Session {
        settings,
        jobs,
        returned,
        free: Vec::new(),
        pending: Default::default(),
        allocated: 0,
        max_buffers: MAP_AFTER as usize + encoder_threads(settings.fps) + 2,
        sent: 0,
        badge: None,
        told_no_badge: false,
        device: None,
        started: None,
        next_slot: 0,
        stopping: false,
    });
    format!("Mulai merekam ({}p, {} fps, kualitas {}).", settings.height, settings.fps, settings.quality)
}

pub fn stop() -> String {
    let mut state = state();
    let Some(s) = state.session.as_mut() else {
        return "Tidak sedang merekam.".into();
    };
    if s.stopping {
        return "Video sedang disimpan.".into();
    }
    s.stopping = true;
    // Nothing in flight: end now, even if no further frame reaches the recorder.
    if s.pending.is_empty() {
        state.session = None;
    }
    "Berhenti. Menyimpan video...".into()
}

pub fn toggle() -> String {
    if is_recording() { stop() } else { start() }
}

pub fn status() -> String {
    let s = state();
    let c = s.settings;
    let doing = match &s.session {
        Some(r) if r.stopping => "menyimpan".to_owned(),
        Some(r) => format!("MEREKAM {:.0} dtk", r.started.map_or(0.0, |t| t.elapsed().as_secs_f64())),
        None => "siap".to_owned(),
    };
    format!("{doing} | {}p {} fps q{}", c.height, c.fps, c.quality)
}

fn next(choices: &[u32], current: u32) -> u32 {
    let i = choices.iter().position(|&v| v == current).map_or(0, |i| (i + 1) % choices.len());
    choices[i]
}

/// The settings page's buttons.
pub fn buttons() -> Vec<String> {
    let c = state().settings;
    vec![
        if is_recording() { "Berhenti merekam".into() } else { "Mulai merekam".into() },
        format!("Resolusi maks: {}p", c.height),
        format!("FPS video: {}", c.fps),
        format!("Kualitas: {}", c.quality),
        format!("Status: {}", status()),
    ]
}

/// A click on button `button`; the answer is for the chat. Changes apply to the next recording.
pub fn click(button: usize) -> String {
    match button {
        0 => return toggle(),
        1..=3 => {
            let mut s = state();
            let c = &mut s.settings;
            match button {
                1 => c.height = next(&HEIGHTS, c.height),
                2 => c.fps = next(&RATES, c.fps),
                _ => c.quality = next(&QUALITIES, c.quality),
            }
        }
        _ => {}
    }
    status()
}

/// `nyxrec ...`, without the slash: `None` when it is another command.
pub fn command(line: &str) -> Option<String> {
    let mut words = line.trim().trim_start_matches('/').split_whitespace();
    if words.next()? != "nyxrec" {
        return None;
    }
    let action = words.next().unwrap_or("help");
    let value = words.next().and_then(|v| v.parse::<u32>().ok());
    Some(match (action, value) {
        ("start", _) => start(),
        ("stop", _) => stop(),
        ("status", _) => status(),
        ("res", Some(v)) if HEIGHTS.contains(&v) => {
            state().settings.height = v;
            status()
        }
        ("fps", Some(v)) if RATES.contains(&v) => {
            state().settings.fps = v;
            status()
        }
        ("quality", Some(v)) if (30..=95).contains(&v) => {
            state().settings.quality = v;
            status()
        }
        _ => "Perintah: /nyxrec start | stop | status | res 480/720/1080 | fps 10/15/20/30/60/90/120 | quality 30-95".into(),
    })
}

/// Called on the render thread once the frame is complete, before it is presented.
pub fn capture(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, surface: &wgpu::Texture) {
    let mut guard = state();
    let State { session, messages, .. } = &mut *guard;
    let Some(s) = session.as_mut() else { return };

    // A new GPU device: the old one's buffers can't be used with it.
    if s.device.as_ref() != Some(device) {
        s.free.clear();
        s.pending.clear();
        while s.returned.try_recv().is_ok() {}
        s.allocated = 0;
        s.badge = None;
        s.device = Some(device.clone());
    }
    loop {
        match s.returned.try_recv() {
            Ok(buffer) => s.free.push(buffer),
            Err(TryRecvError::Empty) => break,
            Err(TryRecvError::Disconnected) => {
                // The worker gave up and has said why.
                *session = None;
                return;
            }
        }
    }

    if !s.pending.is_empty() {
        let _ = device.poll(wgpu::PollType::Poll);
    }
    for p in &mut s.pending {
        p.age += 1;
        if p.age >= MAP_AFTER && p.mapped.is_none() {
            let (done, mapped) = channel();
            p.job.buffer.map_async(wgpu::MapMode::Read, .., move |r| {
                let _ = done.send(r.is_ok());
            });
            p.mapped = Some(mapped);
        }
    }
    // In order: only the oldest may leave.
    while let Some(ok) = s.pending.front().and_then(|p| p.mapped.as_ref()).and_then(|m| m.try_recv().ok()) {
        let Some(mut p) = s.pending.pop_front() else { break };
        p.job.sequence = s.sent;
        if ok && s.jobs.send(p.job).is_ok() {
            s.sent += 1;
        } else {
            s.allocated = s.allocated.saturating_sub(1);
        }
    }

    if s.stopping {
        // Dropping the session closes the channel: the worker then finishes the file.
        if s.pending.is_empty() {
            *session = None;
        }
        return;
    }

    let started = *s.started.get_or_insert_with(Instant::now);
    grab(s, messages, device, encoder, surface, started);
    // After the copy in the same command buffer: on screen, not in the video.
    if !s.stopping {
        draw_badge(s, messages, device, encoder, surface, started.elapsed());
    }
}

/// Queues a copy of this frame when the video is due one.
fn grab(
    s: &mut Session,
    messages: &mut Vec<String>,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    surface: &wgpu::Texture,
    started: Instant,
) {
    let slot = (started.elapsed().as_secs_f64() * f64::from(s.settings.fps)) as u64;
    if slot < s.next_slot {
        return;
    }
    let format = surface.format().remove_srgb_suffix();
    let bgra = format == wgpu::TextureFormat::Bgra8Unorm;
    if !(bgra || format == wgpu::TextureFormat::Rgba8Unorm)
        || !surface.usage().contains(wgpu::TextureUsages::COPY_SRC)
    {
        messages.push(format!(
            "Layar tidak bisa direkam ({format:?}). Matikan HDR dan pakai renderer Vulkan."
        ));
        s.stopping = true;
        return;
    }
    let size = (surface.width(), surface.height());
    let stride = (size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let bytes = u64::from(stride) * u64::from(size.1);
    // Buffers of another size (the screen changed) are let go.
    let before = s.free.len();
    s.free.retain(|b| b.size() == bytes);
    s.allocated = s.allocated.saturating_sub(before - s.free.len());
    let buffer = match s.free.pop() {
        Some(buffer) => buffer,
        None if s.allocated < s.max_buffers => {
            s.allocated += 1;
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("NyxRecorder frame"),
                size: bytes,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        }
        None => return,
    };
    encoder.copy_texture_to_buffer(
        surface.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
        },
        wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
    );
    s.pending.push_back(Pending { job: Job { buffer, size, stride, bgra, slot, sequence: 0 }, age: 0, mapped: None });
    s.next_slot = slot + 1;
}

/// Copies the timer into the top right corner of the frame.
fn draw_badge(
    s: &mut Session,
    messages: &mut Vec<String>,
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    surface: &wgpu::Texture,
    elapsed: std::time::Duration,
) {
    if !surface.usage().contains(wgpu::TextureUsages::COPY_DST) {
        if !s.told_no_badge {
            s.told_no_badge = true;
            messages.push("Indikator REC tidak didukung layar ini; rekaman tetap jalan.".into());
        }
        return;
    }
    let bgra = surface.format().remove_srgb_suffix() == wgpu::TextureFormat::Bgra8Unorm;
    let scale = (surface.height() / 270).max(2);
    let shows = (elapsed.as_secs(), elapsed.subsec_millis() < 500, scale, bgra);
    if s.badge.as_ref().is_none_or(|b| b.shows != shows) {
        let (pixels, size, stride) = badge::paint(shows.0, shows.1, scale, bgra);
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("NyxRecorder badge"),
            contents: &pixels,
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        s.badge = Some(Badge { shows, buffer, size, stride });
    }
    let Some(b) = &s.badge else { return };
    let margin = scale * 4;
    if surface.width() < b.size.0 + margin || surface.height() < b.size.1 + margin {
        return;
    }
    encoder.copy_buffer_to_texture(
        wgpu::TexelCopyBufferInfo {
            buffer: &b.buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(b.stride), rows_per_image: None },
        },
        wgpu::TexelCopyTextureInfo {
            texture: surface,
            mip_level: 0,
            origin: wgpu::Origin3d { x: surface.width() - b.size.0 - margin, y: margin, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d { width: b.size.0, height: b.size.1, depth_or_array_layers: 1 },
    );
}

fn new_file() -> std::io::Result<PathBuf> {
    let dir = crate::logging::player_dir().join("screenshots").join(NAME);
    std::fs::create_dir_all(&dir)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
    Ok(dir.join(format!("rekaman-{stamp}.avi")))
}

/// How many threads compress frames: more for high frame rates, leaving cores for the game.
fn encoder_threads(fps: u32) -> usize {
    let half = std::thread::available_parallelism().map_or(2, |n| n.get()) / 2;
    half.clamp(1, if fps > 30 { 4 } else { 2 })
}

/// The writer thread: ends when the session is dropped, or on the first write error.
fn write_video(
    path: &Path,
    settings: Settings,
    threads: usize,
    jobs: Receiver<Job>,
    give_back: Sender<wgpu::Buffer>,
) {
    match encode_all(path, settings, threads, jobs, give_back) {
        Ok(Some(done)) => {
            let seconds = done.frames as f64 / f64::from(settings.fps);
            say(format!(
                "Tersimpan: {} ({seconds:.1} dtk, {} MB, fps asli rata-rata {:.0} dari {})",
                path.display(),
                done.bytes / 1_000_000,
                done.pictures as f64 / seconds,
                settings.fps
            ))
        }
        Ok(None) => say("Tidak ada gambar yang terekam.".into()),
        Err(e) => say(format!("Rekaman gagal: {e}")),
    }
}

/// One encoder thread: takes copies until the session or the writer is gone.
fn compress(
    settings: Settings,
    jobs: &Mutex<Receiver<Job>>,
    give_back: Sender<wgpu::Buffer>,
    pictures: SyncSender<Result<Picture, String>>,
) {
    let jpeg = video::Jpeg::new(settings.quality);
    let (mut raw, mut rgb) = (Vec::new(), Vec::new());
    loop {
        // The lock is held only while waiting for the next copy.
        let next = jobs.lock().unwrap_or_else(|p| p.into_inner()).recv();
        let Ok(job) = next else { return };
        // A plain copy first: reading mapped GPU memory out of order is slow on phones.
        raw.clear();
        match job.buffer.get_mapped_range(..) {
            Ok(view) => raw.extend_from_slice(&view),
            Err(e) => {
                let _ = pictures.send(Err(e.to_string()));
                return;
            }
        }
        job.buffer.unmap();
        let _ = give_back.send(job.buffer.clone());

        let size = video::output_size(job.size.0, job.size.1, settings.height);
        video::downscale(&raw, job.stride as usize, job.size, size, job.bgra, &mut rgb);
        let mut picture = Vec::new();
        jpeg.encode(&rgb, size.0, size.1, &mut picture);
        let done = Picture { sequence: job.sequence, slot: job.slot, size, jpeg: picture };
        if pictures.send(Ok(done)).is_err() {
            return;
        }
    }
}

struct Written {
    frames: usize,
    /// Frames that are pictures of their own, not repeats.
    pictures: usize,
    bytes: u64,
}

fn encode_all(
    path: &Path,
    settings: Settings,
    threads: usize,
    jobs: Receiver<Job>,
    give_back: Sender<wgpu::Buffer>,
) -> std::io::Result<Option<Written>> {
    let jobs = Arc::new(Mutex::new(jobs));
    // Bounded, so a slow disk slows the encoders instead of filling memory.
    let (done, pictures) = sync_channel(threads * 2);
    for _ in 0..threads {
        let (jobs, give_back, done) = (jobs.clone(), give_back.clone(), done.clone());
        std::thread::Builder::new()
            .name("nyxrecorder-jpeg".into())
            .spawn(move || compress(settings, &jobs, give_back, done))?;
    }
    drop((jobs, give_back, done));

    let mut video = Video { path, fps: settings.fps, file: None, size: (0, 0), skipped: 0, pictures: 0 };
    // Frames that finished before an earlier one did.
    let mut early = BTreeMap::new();
    let mut next = 0u64;
    let mut checkpoint = Instant::now();
    for picture in pictures {
        let picture = picture.map_err(std::io::Error::other)?;
        early.insert(picture.sequence, picture);
        while let Some(picture) = early.remove(&next) {
            next += 1;
            video.add(settings, picture)?;
        }
        if let Some(file) = &mut video.file {
            if checkpoint.elapsed().as_secs() >= 2 {
                file.checkpoint()?;
                checkpoint = Instant::now();
            }
            if file.bytes() >= video::MAX_BYTES {
                say("Batas ukuran file (1,9 GB) tercapai.".into());
                break;
            }
        }
    }
    let Some(file) = video.file else { return Ok(None) };
    let written = Written { frames: file.frames(), pictures: video.pictures, bytes: file.bytes() };
    file.finish()?;
    Ok(Some(written))
}

struct Video<'a> {
    path: &'a Path,
    fps: u32,
    file: Option<video::Avi>,
    size: (u32, u32),
    /// Frame times skipped over after long pauses (the app in the background).
    skipped: u64,
    pictures: usize,
}

impl Video<'_> {
    fn add(&mut self, settings: Settings, mut picture: Picture) -> std::io::Result<()> {
        let file = match &mut self.file {
            Some(file) => file,
            None => {
                self.size = picture.size;
                self.file.insert(video::Avi::create(self.path, self.size.0, self.size.1, self.fps)?)
            }
        };
        // The screen changed shape: an AVI has one size, so the old picture stays.
        if picture.size != self.size {
            picture.jpeg.clear();
        }
        // Keep real time: repeat the last picture over the frames that were missed.
        let gap = picture.slot.saturating_sub(file.frames() as u64 + self.skipped);
        let fill = gap.min(u64::from(settings.fps) * 5);
        self.skipped += gap - fill;
        for _ in 0..fill {
            file.repeat()?;
        }
        if picture.jpeg.is_empty() {
            return file.repeat();
        }
        self.pictures += 1;
        file.push(&picture.jpeg)
    }
}

/// The timer's pixels: a dark box, a red dot, "REC" and the time, in a 5x7 font.
mod badge {
    const GLYPHS: [(char, [u8; 7]); 14] = [
        ('0', [14, 17, 19, 21, 25, 17, 14]),
        ('1', [4, 12, 4, 4, 4, 4, 14]),
        ('2', [14, 17, 1, 2, 4, 8, 31]),
        ('3', [31, 2, 4, 2, 1, 17, 14]),
        ('4', [2, 6, 10, 18, 31, 2, 2]),
        ('5', [31, 16, 30, 1, 1, 17, 14]),
        ('6', [6, 8, 16, 30, 17, 17, 14]),
        ('7', [31, 1, 2, 4, 8, 8, 8]),
        ('8', [14, 17, 17, 14, 17, 17, 14]),
        ('9', [14, 17, 17, 15, 1, 2, 12]),
        (':', [0, 4, 4, 0, 4, 4, 0]),
        ('R', [30, 17, 17, 30, 20, 18, 17]),
        ('E', [31, 16, 16, 30, 16, 16, 31]),
        ('C', [14, 17, 16, 16, 16, 17, 14]),
    ];

    pub fn clock(seconds: u64) -> String {
        let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
        if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m:02}:{s:02}") }
    }

    /// The pixels (rows padded for a GPU copy), the size and the bytes per row.
    pub fn paint(seconds: u64, lit: bool, scale: u32, bgra: bool) -> (Vec<u8>, (u32, u32), u32) {
        let text = format!("REC {}", clock(seconds));
        // In font pixels: 3 of padding, a 7 wide dot, 3 of space, then 6 per letter.
        let width = (3 + 7 + 3 + text.len() as u32 * 6 + 2) * scale;
        let height = 13 * scale;
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let mut pixels = vec![0u8; (stride * height) as usize];
        let mut fill = |x: u32, y: u32, w: u32, h: u32, [r, g, b]: [u8; 3]| {
            let colour = if bgra { [b, g, r, 255] } else { [r, g, b, 255] };
            for row in y..y + h {
                for column in x..x + w {
                    let at = (row * stride + column * 4) as usize;
                    pixels[at..at + 4].copy_from_slice(&colour);
                }
            }
        };
        fill(0, 0, width, height, [20, 20, 20]);
        if lit {
            for (row, &(from, wide)) in [(2, 3), (1, 5), (0, 7), (0, 7), (0, 7), (1, 5), (2, 3)].iter().enumerate() {
                fill((3 + from) * scale, (3 + row as u32) * scale, wide * scale, scale, [235, 40, 40]);
            }
        }
        for (i, letter) in text.chars().enumerate() {
            let Some((_, rows)) = GLYPHS.iter().find(|g| g.0 == letter) else { continue };
            for (row, bits) in rows.iter().enumerate() {
                for column in 0..5 {
                    if bits & (16 >> column) != 0 {
                        let x = (13 + i as u32 * 6 + column) * scale;
                        fill(x, (3 + row as u32) * scale, scale, scale, [255, 255, 255]);
                    }
                }
            }
        }
        (pixels, (width, height), stride)
    }
}

/// Pure std: scaling, JPEG and the AVI file.
mod video {
    // Pure std video pipeline: downscale, baseline JPEG (4:2:0) and an MJPEG AVI writer.
    use std::fs::File;
    use std::io::{self, BufWriter, Seek, SeekFrom, Write};
    use std::path::Path;

    /// Output size: height capped at `max_height`, both sides even and at least 16.
    pub fn output_size(width: u32, height: u32, max_height: u32) -> (u32, u32) {
        let out_h = height.min(max_height);
        let out_w = (u64::from(width) * u64::from(out_h) / u64::from(height.max(1))) as u32;
        ((out_w & !1).max(16), (out_h & !1).max(16))
    }

    /// Box-filter `src` (4 bytes per pixel, `stride` bytes per row) into tightly packed RGB.
    pub fn downscale(src: &[u8], stride: usize, (sw, sh): (u32, u32), (dw, dh): (u32, u32), bgra: bool, out: &mut Vec<u8>) {
        let (sw, sh, dw, dh) = (sw as usize, sh as usize, dw as usize, dh as usize);
        out.clear();
        out.reserve(dw * dh * 3);
        let (ri, bi) = if bgra { (2, 0) } else { (0, 2) };
        let columns: Vec<(usize, usize)> = (0..dw)
            .map(|x| {
                let x0 = (x * sw / dw).min(sw - 1);
                (x0, ((x + 1) * sw / dw).clamp(x0 + 1, sw))
            })
            .collect();
        for y in 0..dh {
            let y0 = (y * sh / dh).min(sh - 1);
            let y1 = ((y + 1) * sh / dh).clamp(y0 + 1, sh);
            for &(x0, x1) in &columns {
                let (mut r, mut g, mut b) = (0u32, 0u32, 0u32);
                for sy in y0..y1 {
                    for p in src[sy * stride + x0 * 4..sy * stride + x1 * 4].chunks_exact(4) {
                        r += u32::from(p[ri]);
                        g += u32::from(p[1]);
                        b += u32::from(p[bi]);
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                out.extend_from_slice(&[(r / n) as u8, (g / n) as u8, (b / n) as u8]);
            }
        }
    }

    const ZIGZAG: [usize; 64] = [
        0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21,
        28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54,
        47, 55, 62, 63,
    ];
    // ITU-T T.81 Annex K tables.
    const LUMA_Q: [u16; 64] = [
        16, 11, 10, 16, 24, 40, 51, 61, 12, 12, 14, 19, 26, 58, 60, 55, 14, 13, 16, 24, 40, 57, 69, 56, 14, 17, 22, 29,
        51, 87, 80, 62, 18, 22, 37, 56, 68, 109, 103, 77, 24, 35, 55, 64, 81, 104, 113, 92, 49, 64, 78, 87, 103, 121, 120,
        101, 72, 92, 95, 98, 112, 100, 103, 99,
    ];
    const CHROMA_Q: [u16; 64] = [
        17, 18, 24, 47, 99, 99, 99, 99, 18, 21, 26, 66, 99, 99, 99, 99, 24, 26, 56, 99, 99, 99, 99, 99, 47, 66, 99, 99, 99,
        99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99, 99,
        99, 99, 99, 99, 99, 99,
    ];
    const DC_LUMA_BITS: [u8; 16] = [0, 1, 5, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
    const DC_CHROMA_BITS: [u8; 16] = [0, 3, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0];
    const DC_VALUES: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
    const AC_LUMA_BITS: [u8; 16] = [0, 2, 1, 3, 3, 2, 4, 3, 5, 5, 4, 4, 0, 0, 1, 0x7d];
    const AC_LUMA_VALUES: [u8; 162] = [
        0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14,
        0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09,
        0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a,
        0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65,
        0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
        0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9,
        0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca,
        0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea,
        0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ];
    const AC_CHROMA_BITS: [u8; 16] = [0, 2, 1, 2, 4, 4, 3, 4, 7, 5, 4, 4, 0, 1, 2, 0x77];
    const AC_CHROMA_VALUES: [u8; 162] = [
        0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32,
        0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16,
        0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39,
        0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64,
        0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86,
        0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7,
        0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8,
        0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9,
        0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa,
    ];

    type Codes = [(u16, u8); 256];

    fn codes(bits: &[u8; 16], values: &[u8]) -> Codes {
        let mut table = [(0u16, 0u8); 256];
        let (mut code, mut k) = (0u16, 0usize);
        for (i, &count) in bits.iter().enumerate() {
            for _ in 0..count {
                table[values[k] as usize] = (code, i as u8 + 1);
                code = code.wrapping_add(1);
                k += 1;
            }
            code <<= 1;
        }
        table
    }

    struct Bits<'a> {
        out: &'a mut Vec<u8>,
        acc: u32,
        count: u32,
    }
    impl Bits<'_> {
        fn put(&mut self, value: u32, length: u32) {
            self.acc = (self.acc << length) | (value & ((1u32 << length) - 1));
            self.count += length;
            while self.count >= 8 {
                let byte = (self.acc >> (self.count - 8)) as u8;
                self.out.push(byte);
                if byte == 0xff {
                    self.out.push(0);
                }
                self.count -= 8;
            }
            self.acc &= (1u32 << self.count) - 1;
        }
        fn code(&mut self, (code, length): (u16, u8)) {
            self.put(u32::from(code), u32::from(length));
        }
    }

    pub struct Jpeg {
        quant: [[u8; 64]; 2],
        divisor: [[f32; 64]; 2],
        dc: [Codes; 2],
        ac: [Codes; 2],
    }

    impl Jpeg {
        pub fn new(quality: u32) -> Self {
            let q = quality.clamp(1, 100);
            let scale = if q < 50 { 5000 / q } else { 200 - q * 2 };
            let aan: [f32; 8] = [
                1.0, 1.387_039_8, 1.306_563, 1.175_875_6, 1.0, 0.785_694_96, 0.541_196_1, 0.275_899_38,
            ];
            let mut quant = [[0u8; 64]; 2];
            let mut divisor = [[0f32; 64]; 2];
            for (t, base) in [LUMA_Q, CHROMA_Q].iter().enumerate() {
                for i in 0..64 {
                    quant[t][i] = ((u32::from(base[i]) * scale + 50) / 100).clamp(1, 255) as u8;
                    divisor[t][i] = 1.0 / (f32::from(quant[t][i]) * aan[i / 8] * aan[i % 8] * 8.0);
                }
            }
            Self {
                quant,
                divisor,
                dc: [codes(&DC_LUMA_BITS, &DC_VALUES), codes(&DC_CHROMA_BITS, &DC_VALUES)],
                ac: [codes(&AC_LUMA_BITS, &AC_LUMA_VALUES), codes(&AC_CHROMA_BITS, &AC_CHROMA_VALUES)],
            }
        }

        pub fn encode(&self, rgb: &[u8], width: u32, height: u32, out: &mut Vec<u8>) {
            out.clear();
            out.extend_from_slice(&[0xff, 0xd8, 0xff, 0xe0, 0, 16]);
            out.extend_from_slice(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
            for t in 0..2 {
                out.extend_from_slice(&[0xff, 0xdb, 0, 67, t as u8]);
                out.extend(ZIGZAG.iter().map(|&i| self.quant[t][i]));
            }
            let [h0, h1] = (height as u16).to_be_bytes();
            let [w0, w1] = (width as u16).to_be_bytes();
            out.extend_from_slice(&[0xff, 0xc0, 0, 17, 8, h0, h1, w0, w1, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1]);
            let tables: [(u8, &[u8; 16], &[u8]); 4] = [
                (0x00, &DC_LUMA_BITS, &DC_VALUES),
                (0x10, &AC_LUMA_BITS, &AC_LUMA_VALUES),
                (0x01, &DC_CHROMA_BITS, &DC_VALUES),
                (0x11, &AC_CHROMA_BITS, &AC_CHROMA_VALUES),
            ];
            for (class, bits, values) in tables {
                out.extend_from_slice(&[0xff, 0xc4]);
                out.extend_from_slice(&(19 + values.len() as u16).to_be_bytes());
                out.push(class);
                out.extend_from_slice(bits);
                out.extend_from_slice(values);
            }
            out.extend_from_slice(&[0xff, 0xda, 0, 12, 3, 1, 0x00, 2, 0x11, 3, 0x11, 0, 63, 0]);

            let (w, h) = (width as usize, height as usize);
            let mut bits = Bits { out, acc: 0, count: 0 };
            let mut previous = [0i32; 3];
            for my in (0..h).step_by(16) {
                for mx in (0..w).step_by(16) {
                    let mut luma = [[0f32; 64]; 4];
                    let mut cb = [0f32; 64];
                    let mut cr = [0f32; 64];
                    for y in 0..16 {
                        let row = (my + y).min(h - 1) * w;
                        for x in 0..16 {
                            let p = (row + (mx + x).min(w - 1)) * 3;
                            let (r, g, b) = (f32::from(rgb[p]), f32::from(rgb[p + 1]), f32::from(rgb[p + 2]));
                            luma[(y / 8) * 2 + x / 8][(y % 8) * 8 + x % 8] = 0.299 * r + 0.587 * g + 0.114 * b - 128.0;
                            let c = (y / 2) * 8 + x / 2;
                            cb[c] += (-0.168_736 * r - 0.331_264 * g + 0.5 * b) * 0.25;
                            cr[c] += (0.5 * r - 0.418_688 * g - 0.081_312 * b) * 0.25;
                        }
                    }
                    for block in &mut luma {
                        self.block(&mut bits, block, 0, &mut previous[0]);
                    }
                    self.block(&mut bits, &mut cb, 1, &mut previous[1]);
                    self.block(&mut bits, &mut cr, 1, &mut previous[2]);
                }
            }
            // Pad the last byte with ones.
            if bits.count > 0 {
                let pad = 8 - bits.count;
                bits.put((1 << pad) - 1, pad);
            }
            out.extend_from_slice(&[0xff, 0xd9]);
        }

        fn block(&self, bits: &mut Bits<'_>, data: &mut [f32; 64], table: usize, previous: &mut i32) {
            for row in 0..8 {
                dct(data, row * 8, 1);
            }
            for column in 0..8 {
                dct(data, column, 8);
            }
            let mut q = [0i32; 64];
            for (k, &i) in ZIGZAG.iter().enumerate() {
                q[k] = (data[i] * self.divisor[table][i]).round() as i32;
                if k > 0 {
                    q[k] = q[k].clamp(-1023, 1023);
                }
            }
            let diff = q[0] - *previous;
            *previous = q[0];
            let (size, value) = magnitude(diff);
            bits.code(self.dc[table][size as usize]);
            bits.put(value, size);
            let mut run = 0u32;
            for &c in &q[1..] {
                if c == 0 {
                    run += 1;
                    continue;
                }
                while run > 15 {
                    bits.code(self.ac[table][0xf0]);
                    run -= 16;
                }
                let (size, value) = magnitude(c);
                bits.code(self.ac[table][((run << 4) | size) as usize]);
                bits.put(value, size);
                run = 0;
            }
            if run > 0 {
                bits.code(self.ac[table][0]);
            }
        }
    }

    fn magnitude(v: i32) -> (u32, u32) {
        let size = 32 - v.unsigned_abs().leading_zeros();
        let value = if v < 0 { v - 1 } else { v };
        (size, value as u32)
    }

    /// AAN forward DCT of the 8 values at `start`, `step` apart (as libjpeg's jfdctflt).
    fn dct(d: &mut [f32; 64], start: usize, step: usize) {
        let at = |i: usize| start + i * step;
        let v: [f32; 8] = std::array::from_fn(|i| d[at(i)]);
        let (t0, t7) = (v[0] + v[7], v[0] - v[7]);
        let (t1, t6) = (v[1] + v[6], v[1] - v[6]);
        let (t2, t5) = (v[2] + v[5], v[2] - v[5]);
        let (t3, t4) = (v[3] + v[4], v[3] - v[4]);
        let (a, b) = (t0 + t3, t0 - t3);
        let (c, e) = (t1 + t2, t1 - t2);
        d[at(0)] = a + c;
        d[at(4)] = a - c;
        let z1 = (e + b) * std::f32::consts::FRAC_1_SQRT_2;
        d[at(2)] = b + z1;
        d[at(6)] = b - z1;
        let (a, c, e) = (t4 + t5, t5 + t6, t6 + t7);
        let z5 = (a - e) * 0.382_683_43;
        let z2 = 0.541_196_1 * a + z5;
        let z4 = 1.306_563 * e + z5;
        let z3 = c * std::f32::consts::FRAC_1_SQRT_2;
        let (z11, z13) = (t7 + z3, t7 - z3);
        d[at(5)] = z13 + z2;
        d[at(3)] = z13 - z2;
        d[at(1)] = z11 + z4;
        d[at(7)] = z11 - z4;
    }

    /// Byte offset of the `movi` list's fourcc in the header below.
    const MOVI: u64 = 220;
    /// Stop before 32-bit sizes (and some players) give out.
    pub const MAX_BYTES: u64 = 1_900_000_000;

    /// A constant frame rate MJPEG AVI. A repeated frame is an index entry pointing at the
    /// previous picture, so it costs 16 bytes.
    pub struct Avi {
        file: BufWriter<File>,
        width: u32,
        height: u32,
        fps: u32,
        /// (offset from `movi`, length) of every frame.
        index: Vec<(u32, u32)>,
        end: u64,
        largest: u32,
    }

    impl Avi {
        pub fn create(path: &Path, width: u32, height: u32, fps: u32) -> io::Result<Self> {
            let file = BufWriter::new(File::options().write(true).create_new(true).open(path)?);
            let mut avi = Self { file, width, height, fps, index: Vec::new(), end: MOVI + 4, largest: 0 };
            let header = avi.header(0);
            avi.file.write_all(&header)?;
            Ok(avi)
        }
        pub fn frames(&self) -> usize {
            self.index.len()
        }
        pub fn bytes(&self) -> u64 {
            self.end
        }
        pub fn push(&mut self, jpeg: &[u8]) -> io::Result<()> {
            let length = jpeg.len() as u32;
            self.file.write_all(b"00dc")?;
            self.file.write_all(&length.to_le_bytes())?;
            self.file.write_all(jpeg)?;
            if length % 2 == 1 {
                self.file.write_all(&[0])?;
            }
            self.index.push(((self.end - MOVI) as u32, length));
            self.end += 8 + u64::from(length + length % 2);
            self.largest = self.largest.max(length);
            Ok(())
        }
        /// Shows the last picture for one more frame time: an empty chunk.
        pub fn repeat(&mut self) -> io::Result<()> {
            if self.index.is_empty() {
                return Ok(());
            }
            self.push(&[])
        }
        /// Writes the header's counts, so a file cut short by a closed game still plays.
        pub fn checkpoint(&mut self) -> io::Result<()> {
            let header = self.header(0);
            self.file.seek(SeekFrom::Start(0))?;
            self.file.write_all(&header)?;
            self.file.seek(SeekFrom::Start(self.end))?;
            self.file.flush()
        }
        pub fn finish(mut self) -> io::Result<()> {
            let size = self.index.len() as u32 * 16;
            self.file.write_all(b"idx1")?;
            self.file.write_all(&size.to_le_bytes())?;
            for &(offset, length) in &self.index {
                self.file.write_all(b"00dc")?;
                let flags: u32 = if length > 0 { 0x10 } else { 0 };
                for v in [flags, offset, length] {
                    self.file.write_all(&v.to_le_bytes())?;
                }
            }
            let header = self.header(8 + u64::from(size));
            self.file.seek(SeekFrom::Start(0))?;
            self.file.write_all(&header)?;
            self.file.flush()
        }
        fn header(&self, index_bytes: u64) -> Vec<u8> {
            let frames = self.index.len() as u32;
            let mut h = Vec::with_capacity(MOVI as usize + 4);
            let tag = |h: &mut Vec<u8>, t: &[u8; 4]| h.extend_from_slice(t);
            let num = |h: &mut Vec<u8>, values: &[u32]| values.iter().for_each(|v| h.extend_from_slice(&v.to_le_bytes()));
            tag(&mut h, b"RIFF");
            num(&mut h, &[(self.end + index_bytes - 8) as u32]);
            tag(&mut h, b"AVI ");
            tag(&mut h, b"LIST");
            num(&mut h, &[192]);
            tag(&mut h, b"hdrl");
            tag(&mut h, b"avih");
            let per_second = self.largest.saturating_mul(self.fps);
            num(&mut h, &[56, 1_000_000 / self.fps, per_second, 0, 0x10, frames, 0, 1, self.largest, self.width, self.height, 0, 0, 0, 0]);
            tag(&mut h, b"LIST");
            num(&mut h, &[116]);
            tag(&mut h, b"strl");
            tag(&mut h, b"strh");
            num(&mut h, &[56]);
            tag(&mut h, b"vids");
            tag(&mut h, b"MJPG");
            num(&mut h, &[0, 0, 0, 1, self.fps, 0, frames, self.largest, u32::MAX, 0, 0]);
            h.extend_from_slice(&(self.width as u16).to_le_bytes());
            h.extend_from_slice(&(self.height as u16).to_le_bytes());
            tag(&mut h, b"strf");
            num(&mut h, &[40, 40, self.width, self.height]);
            h.extend_from_slice(&1u16.to_le_bytes());
            h.extend_from_slice(&24u16.to_le_bytes());
            tag(&mut h, b"MJPG");
            num(&mut h, &[self.width * self.height * 3, 0, 0, 0, 0]);
            tag(&mut h, b"LIST");
            num(&mut h, &[(self.end - MOVI) as u32]);
            tag(&mut h, b"movi");
            h
        }
    }
}
