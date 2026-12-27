use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

pub const WIDTH: u32 = 960;
pub const HEIGHT: u32 = 540;

pub const RATES: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

const AHEAD: usize = 4;

fn epoch() -> Instant {
    static EPOCH: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    *EPOCH.get_or_init(Instant::now)
}

fn micros(at: Instant) -> i64 {
    at.saturating_duration_since(epoch()).as_micros() as i64
}

mod clock;
pub use clock::Pace;

#[derive(Debug)]
struct Heard {
    seq: AtomicU64,
    at_us: AtomicI64,
    stamp_us: AtomicI64,
}

const NOT_YET: i64 = -1;
const OVER: i64 = -2;

impl Heard {
    fn new() -> Self {
        Self {
            seq: AtomicU64::new(0),
            at_us: AtomicI64::new(NOT_YET),
            stamp_us: AtomicI64::new(0),
        }
    }

    fn record(&self, at: i64, stamp: i64) {
        self.seq.fetch_add(1, Ordering::AcqRel);
        self.stamp_us.store(stamp, Ordering::Relaxed);
        self.at_us.store(at, Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::Release);
    }

    fn finish(&self) {
        self.seq.fetch_add(1, Ordering::AcqRel);
        self.at_us.store(OVER, Ordering::Relaxed);
        self.seq.fetch_add(1, Ordering::Release);
    }

    fn is_over(&self) -> bool {
        self.at_us.load(Ordering::Acquire) == OVER
    }

    fn said(&self) -> Option<(f64, Instant)> {
        for _ in 0..64 {
            let s1 = self.seq.load(Ordering::Acquire);
            if s1 & 1 != 0 {
                std::hint::spin_loop();
                continue;
            }
            let at = self.at_us.load(Ordering::Acquire);
            let stamp = self.stamp_us.load(Ordering::Acquire);
            std::sync::atomic::fence(Ordering::Acquire);
            let s2 = self.seq.load(Ordering::Acquire);
            if s1 == s2 {
                return (at >= 0).then(|| (at as f64 / 1000.0, epoch() + Duration::from_micros(stamp.max(0) as u64)));
            }
        }
        let at = self.at_us.load(Ordering::Acquire);
        (at >= 0).then(|| (at as f64 / 1000.0, epoch() + Duration::from_micros(self.stamp_us.load(Ordering::Acquire).max(0) as u64)))
    }
}

fn drain_pcm_frames(buf: &mut [u8], filled: &mut usize, frame_bytes: usize) -> Vec<f32> {
    let step = frame_bytes.max(4);
    let usable = *filled - (*filled % step);
    let samples: Vec<f32> = buf[..usable]
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let rem = *filled - usable;
    if rem > 0 {
        buf.copy_within(usable..*filled, 0);
    }
    *filled = rem;
    samples
}

#[derive(Debug, Clone, Copy)]
pub struct Manner {
    pub level: f32,
    pub muted: bool,
    pub rate: f32,
}

impl Default for Manner {
    fn default() -> Manner {
        Manner { level: 1.0, muted: false, rate: 1.0 }
    }
}

pub struct Player {
    pub path: PathBuf,
    pub length_ms: i64,
    pub frame: Option<crate::film::Frame>,
    reel: u64,
    pub paused: bool,
    level: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
    rate: f32,
    at_ms: Arc<AtomicI64>,
    stop: Arc<AtomicBool>,
    frames: Receiver<(i64, Vec<u8>)>,
    next: Option<(i64, Vec<u8>)>,
    pace: Pace,
    fresh: bool,
    ffmpeg: PathBuf,
    fps: f64,
    source_size: (u32, u32),
    size: (u32, u32),
    sound: Option<Sound>,
    procs: Arc<Mutex<Vec<Child>>>,
    ended: bool,
    wake: Option<crate::playback_wake::PlaybackWake>,
}

#[derive(Clone)]
pub struct Prepared(pub Arc<Mutex<Option<Player>>>);

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Prepared video") }
}

struct SoundFinished(Arc<Heard>);

impl Drop for SoundFinished {
    fn drop(&mut self) {
        self.0.finish();
    }
}

struct Sound {
    commands: std::sync::mpsc::Sender<bool>,
    heard: Arc<Heard>,
}

impl Player {
    pub fn open(ffmpeg: &Path, path: &Path, media: crate::videos::Probe, manner: Manner) -> Player {
        let mut player = Player {
            path: path.to_path_buf(),
            length_ms: media.length_ms,
            frame: None,
            reel: crate::film::reel(),
            paused: false,
            level: Arc::new(AtomicU32::new(manner.level.clamp(0.0, 1.0).to_bits())),
            muted: Arc::new(AtomicBool::new(manner.muted)),
            rate: steady(manner.rate),
            at_ms: Arc::new(AtomicI64::new(0)),
            stop: Arc::new(AtomicBool::new(false)),
            frames: sync_channel(1).1,
            next: None,
            pace: Pace::default(),
            fresh: true,
            ffmpeg: ffmpeg.to_path_buf(),
            fps: media.fps.max(1.0),
            source_size: (media.width.max(1), media.height.max(1)),
            size: display_size(media.width, media.height),
            sound: None,
            procs: Arc::new(Mutex::new(Vec::new())),
            ended: false,
            wake: Some(crate::playback_wake::PlaybackWake::new()),
        };
        player.start(0, false);
        player
    }

    pub fn still(path: &Path, length_ms: i64, at_ms: i64) -> Player {
        Player {
            path: path.to_path_buf(),
            length_ms,
            frame: None,
            reel: crate::film::reel(),
            paused: true,
            level: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            muted: Arc::new(AtomicBool::new(false)),
            rate: 1.0,
            at_ms: Arc::new(AtomicI64::new(at_ms)),
            stop: Arc::new(AtomicBool::new(true)),
            frames: sync_channel(1).1,
            next: None,
            pace: Pace::default(),
            fresh: false,
            ffmpeg: PathBuf::new(),
            fps: 60.0,
            source_size: (WIDTH, HEIGHT),
            size: (WIDTH, HEIGHT),
            sound: None,
            procs: Arc::new(Mutex::new(Vec::new())),
            ended: false,
            wake: None,
        }
    }

    pub fn at_ms(&self) -> i64 {
        self.at_ms.load(Ordering::Relaxed).clamp(0, self.length_ms.max(0))
    }

    pub fn fraction(&self) -> f32 {
        if self.length_ms <= 0 {
            return 0.0;
        }
        (self.at_ms() as f32 / self.length_ms as f32).clamp(0.0, 1.0)
    }

    pub fn ended(&self) -> bool {
        self.ended
    }

    pub fn ready(&self) -> bool {
        self.frame.is_some()
    }

    pub fn level(&self) -> f32 {
        f32::from_bits(self.level.load(Ordering::Relaxed))
    }

    pub fn set_level(&mut self, level: f32) {
        self.level.store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
        if level > 0.0 {
            self.muted.store(false, Ordering::Relaxed);
        }
    }

    pub fn muted(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
    }

    pub fn set_muted(&mut self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
    }

    pub fn rate(&self) -> f32 {
        self.rate
    }

    fn shown_fps(&self) -> f64 {
        self.fps.min(60.0).min(60.0 / self.rate as f64)
    }

    pub fn set_rate(&mut self, rate: f32) {
        let rate = steady(rate);
        if (rate - self.rate).abs() < 0.001 {
            return;
        }
        let at = self.at_ms();
        let held = self.paused;
        self.rate = rate;
        self.stop_streams();
        self.start(at, held);
    }

    pub fn pull(&mut self, now: Instant) -> bool {
        let heard = self.sound.as_ref().and_then(|sound| sound.heard.said());
        if self.next.is_none() {
            self.next = self.frames.try_recv().ok();
        }
        let sound_pending = self.sound.as_ref().is_some_and(|sound| !sound.heard.is_over());
        let at = self.pace.at(now, heard, sound_pending, self.next.is_some() || !self.fresh);
        let mut latest: Option<(i64, Vec<u8>)> = None;
        loop {
            if self.next.is_none() {
                match self.frames.try_recv() {
                    Ok(frame) => self.next = Some(frame),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        if latest.is_none() {
                            self.over();
                        }
                        break;
                    }
                }
            }
            let due = self.next.as_ref().is_some_and(|(frame_at, _)| (self.fresh && latest.is_none() && (self.paused || at.is_some())) || at.is_some_and(|at| *frame_at as f64 <= at));
            if !due || (self.paused && !self.fresh) {
                break;
            }
            latest = self.next.take();
            self.fresh = false;
        }
        if crate::frames::on() {
            let heard_said = heard.map(|(heard_at, stamp)| format!("{:.1}/{:.1}", heard_at, now.saturating_duration_since(stamp).as_secs_f64() * 1000.0)).unwrap_or_default();
            crate::frames::mark("pace", now, &format!("at={:.1} offset={:.2} bias={:.2} heard={heard_said} took={:?} waiting={}", at.unwrap_or(-1.0), self.pace.offset, self.pace.bias, latest.as_ref().map(|(frame_at, _)| *frame_at), self.next.is_some()));
        }
        let Some((frame_at, rgba)) = latest else {
            return false;
        };
        if let Some(at) = at {
            self.pace.shown(at, frame_at as f64);
        }
        self.at_ms.store(frame_at, Ordering::Relaxed);
        self.frame = Some(crate::film::Frame::new(self.reel, self.size.0, self.size.1, rgba));
        true
    }

    pub fn failed_to_start(&self) -> bool {
        self.ended && self.frame.is_none()
    }

    fn over(&mut self) {
        self.keep_awake(false);
        if self.fresh && self.frame.is_none() && !self.stop.load(Ordering::Relaxed) {
            self.ended = true;
            self.paused = true;
            self.stop_streams();
            return;
        }
        if !self.paused && self.frame.is_some() {
            self.ended = true;
            self.paused = true;
            self.pace.pause(Instant::now());
            if let Some(sound) = &self.sound {
                let _ = sound.commands.send(true);
            }
        }
    }

    pub fn toggle(&mut self) {
        crate::frames::mark("player", Instant::now(), if self.ended { "again" } else if self.paused { "play" } else { "pause" });
        if self.ended {
            self.go(0, false);
            return;
        }
        self.paused = !self.paused;
        match self.paused {
            true => self.pace.pause(Instant::now()),
            false => self.pace.resume(Instant::now()),
        }
        self.keep_awake(!self.paused);
        if let Some(sound) = &self.sound {
            if self.paused {
                let _ = sound.commands.send(true);
            } else {
                let _ = sound.commands.send(false);
            }
        }
    }

    pub fn seek(&mut self, to_ms: i64) {
        self.go(to_ms, self.paused && !self.ended);
    }

    pub fn seek_by(&mut self, delta_ms: i64) {
        self.seek(self.at_ms() + delta_ms);
    }

    pub fn step(&mut self, frames: i64) {
        let frame = (self.at_ms() as f64 * self.fps / 1000.0).round() + frames as f64;
        self.go((frame * 1000.0 / self.fps).round() as i64, true);
    }

    fn go(&mut self, to_ms: i64, held: bool) {
        crate::frames::mark("player", Instant::now(), &format!("go {to_ms}"));
        let to = to_ms.clamp(0, self.length_ms.max(0));
        self.stop_streams();
        self.ended = false;
        self.at_ms.store(to, Ordering::Relaxed);
        self.start(to, held);
    }

    pub fn close(&mut self) {
        self.keep_awake(false);
        self.stop_streams();
    }

    fn keep_awake(&mut self, playing: bool) {
        if let Some(wake) = &mut self.wake { wake.playing(playing); }
    }

    fn stop_streams(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.sound = None;
        self.next = None;
        if let Ok(mut procs) = self.procs.lock() {
            for child in procs.iter_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
            procs.clear();
        }
    }

    fn start(&mut self, from_ms: i64, held: bool) {
        self.stop = Arc::new(AtomicBool::new(false));
        self.paused = held;
        self.keep_awake(!held);
        let (tx, rx) = sync_channel(AHEAD);
        self.frames = rx;
        self.next = None;
        self.fresh = true;
        self.pace = Pace::new(from_ms, self.rate, self.shown_fps(), held, Instant::now());
        self.sound = self.spawn_sound(from_ms, held);
        self.spawn_video(from_ms, tx);
    }

    fn spawn_video(&self, from_ms: i64, tx: SyncSender<(i64, Vec<u8>)>) {
        let shown = self.shown_fps();
        let (width, height) = self.size;
        let mut filters: Vec<String> = Vec::new();
        if (width, height) != self.source_size {
            filters.push(format!("scale={width}:{height}:flags=lanczos+accurate_rnd+full_chroma_int"));
        }
        if (self.fps - shown).abs() > 0.01 {
            filters.push(format!("fps={shown:.6}"));
        }
        let mut command = crate::checks::quiet(&self.ffmpeg);
        command
            .args(["-hide_banner", "-loglevel", "error", "-ss", &seconds(from_ms), "-i"])
            .arg(&self.path)
            .args(["-an", "-sws_flags", "lanczos+accurate_rnd+full_chroma_int"]);
        if !filters.is_empty() {
            command.args(["-vf", &filters.join(",")]);
        }
        let mut child = match command
            .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
        {
            Ok(child) => child,
            Err(_) => return,
        };
        let Some(mut out) = child.stdout.take() else {
            return;
        };
        if let Ok(mut procs) = self.procs.lock() {
            procs.push(child);
        }
        let stop = self.stop.clone();
        thread::spawn(move || {
            let mut index: u64 = 0;
            while !stop.load(Ordering::Relaxed) {
                // Closing the sender uses the same cleanup path as a decoder failure.
                let Some(mut buffer) = frame_buffer(width, height) else { return; };
                if stop.load(Ordering::Relaxed) || out.read_exact(&mut buffer).is_err() {
                    return;
                }
                let mut ready = (from_ms + (index as f64 * 1000.0 / shown) as i64, buffer);
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    match tx.try_send(ready) {
                        Ok(()) => break,
                        Err(TrySendError::Full(back)) => {
                            ready = back;
                            thread::sleep(Duration::from_millis(2));
                        }
                        Err(TrySendError::Disconnected(_)) => return,
                    }
                }
                index += 1;
            }
        });
    }

    fn spawn_sound(&self, from_ms: i64, held: bool) -> Option<Sound> {
        Some(AudioSource {
            ffmpeg: self.ffmpeg.clone(), path: self.path.clone(), level: self.level.clone(),
            muted: self.muted.clone(), rate: self.rate, pitch: false, procs: self.procs.clone(), stop: self.stop.clone(),
        }.play(from_ms, held))
    }
}

struct AudioSource {
    ffmpeg: PathBuf,
    path: PathBuf,
    level: Arc<AtomicU32>,
    muted: Arc<AtomicBool>,
    rate: f32,
    pitch: bool,
    procs: Arc<Mutex<Vec<Child>>>,
    stop: Arc<AtomicBool>,
}

pub(crate) struct Song {
    sound: Sound,
    level: Arc<AtomicU32>,
    stop: Arc<AtomicBool>,
    procs: Arc<Mutex<Vec<Child>>>,
}

impl Song {
    pub fn start(ffmpeg: &Path, path: &Path, from_ms: i64, rate: f32, pitch: bool, level: f32) -> Self {
        let procs = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let level = Arc::new(AtomicU32::new(level.clamp(0.0, 1.0).to_bits()));
        let source = AudioSource {
            ffmpeg: ffmpeg.into(), path: path.into(), rate, pitch, procs: procs.clone(), stop: stop.clone(),
            level: level.clone(), muted: Arc::new(AtomicBool::new(false)),
        };
        Self { sound: source.play(from_ms, false), level, stop, procs }
    }

    pub fn set_level(&self, level: f32) {
        self.level.store(level.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn at(&self) -> Option<f64> {
        self.sound.heard.said().map(|(at, _)| at)
    }
}

impl Drop for Song {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Ok(mut children) = self.procs.lock() {
            for child in children.iter_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }
}

impl AudioSource {
    fn play(self, from_ms: i64, held: bool) -> Sound {
        let (commands, receiver) = std::sync::mpsc::channel();
        let heard = Arc::new(Heard::new());
        let sound = Sound { commands, heard: heard.clone() };
        let Self { ffmpeg, path, level: level_setting, muted: muted_setting, rate: speed_setting, pitch, procs, stop: stop_flag } = self;
        thread::spawn(move || {
            let _finished = SoundFinished(heard.clone());
            let host = cpal::default_host();
            let device = host.default_output_device()?;
            let config = device.default_output_config().ok()?;
            let rate = config.sample_rate();
            let channels = config.channels() as usize;
            let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error", "-ss"].iter().map(|s| s.to_string()).collect();
            args.push(seconds(from_ms));
            args.push("-i".to_owned());
            args.push(path.to_string_lossy().into_owned());
            if (speed_setting - 1.0).abs() > 0.001 {
                args.push("-af".to_owned());
                args.push(if pitch { format!("aresample=44100,asetrate={},aresample={}", (44100.0 * speed_setting).round(), rate.0) } else { format!("atempo={speed_setting:.3}") });
            }
            for part in ["-vn", "-f", "f32le", "-acodec", "pcm_f32le", "-ac"] {
                args.push(part.to_owned());
            }
            args.push(channels.to_string());
            args.push("-ar".to_owned());
            args.push(rate.0.to_string());
            args.push("-".to_owned());
            let mut child = crate::checks::quiet(&ffmpeg)
                .args(&args)
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .stdin(Stdio::null())
                .spawn()
                .ok()?;
            let mut out = child.stdout.take()?;
            if let Ok(mut procs) = procs.lock() {
                if stop_flag.load(Ordering::Relaxed) { let _ = child.kill(); let _ = child.wait(); return None; }
                procs.push(child);
            }
            let (tx, rx) = sync_channel::<Vec<f32>>(16);
            let stop = stop_flag.clone();
            let frame_bytes = 4 * channels.max(1);
            thread::spawn(move || {
                let mut bytes = vec![0u8; 4096 * frame_bytes];
                let mut filled = 0usize;
                loop {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let read = match out.read(&mut bytes[filled..]) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => n,
                    };
                    filled += read;
                    let samples = drain_pcm_frames(&mut bytes, &mut filled, frame_bytes);
                    if !samples.is_empty() && tx.send(samples).is_err() {
                        return;
                    }
                }
            });
            let leftover: Arc<Mutex<(Vec<f32>, usize)>> = Arc::new(Mutex::new((Vec::new(), 0)));
            let rx = Mutex::new(rx);
            let level = level_setting.clone();
            let muted = muted_setting.clone();
            let output_clock = heard.clone();
            let error_clock = heard.clone();
            let speed = speed_setting as f64;
            let mut rendered_samples = 0i64;
            let stream = device
                .build_output_stream(
                    &config.into(),
                    move |data: &mut [f32], _| {
                        let gain = if muted.load(Ordering::Relaxed) { 0.0 } else { f32::from_bits(level.load(Ordering::Relaxed)) };
                        let mut left = leftover.lock().unwrap();
                        let rx = rx.lock().unwrap();
                        for sample in data.iter_mut() {
                            if left.1 >= left.0.len() {
                                match rx.try_recv() {
                                    Ok(chunk) => {
                                        left.0 = chunk;
                                        left.1 = 0;
                                    }
                                    Err(TryRecvError::Disconnected) => {
                                        output_clock.finish();
                                        *sample = 0.0;
                                        continue;
                                    }
                                    Err(TryRecvError::Empty) => {
                                        *sample = 0.0;
                                        continue;
                                    }
                                }
                            }
                            *sample = left.0[left.1] * gain;
                            left.1 += 1;
                            rendered_samples += 1;
                        }
                        if rendered_samples > 0 && !output_clock.is_over() {
                            let before = (data.len() / channels.max(1)) as f64 / rate.0 as f64;
                            let at = from_ms as f64 + (rendered_samples as f64 / channels as f64 / rate.0 as f64 - before).max(0.0) * speed * 1000.0;
                            output_clock.record((at * 1000.0) as i64, micros(Instant::now()));
                        }
                    },
                    move |_| { error_clock.finish(); },
                    None,
                )
                .ok()?;
            match held {
                true => stream.pause().ok()?,
                false => stream.play().ok()?,
            }
            while let Ok(paused) = receiver.recv() {
                if paused { let _ = stream.pause(); } else { let _ = stream.play(); }
            }
            Some(())
        });
        sound
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.stop_streams();
    }
}

fn steady(rate: f32) -> f32 {
    RATES
        .iter()
        .copied()
        .min_by(|a, b| (a - rate).abs().total_cmp(&(b - rate).abs()))
        .unwrap_or(1.0)
}

fn frame_buffer(width: u32, height: u32) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || width > 1920 || height > 1080 {
        return None;
    }
    let len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    let mut buffer = Vec::new();
    buffer.try_reserve_exact(len).ok()?;
    buffer.resize(len, 0);
    Some(buffer)
}

fn display_size(width: u32, height: u32) -> (u32, u32) {
    let width = width.max(1);
    let height = height.max(1);
    let scale = (1920.0 / width as f64).min(1080.0 / height as f64).min(1.0);
    let even = |side: u32| ((side as f64 * scale).round() as u32).max(2) & !1;
    (even(width), even(height))
}

pub fn next_rate(rate: f32, by: i32) -> f32 {
    let many = RATES.len() as i32;
    let at = RATES.iter().position(|r| (r - steady(rate)).abs() < 0.001).unwrap_or(2) as i32;
    RATES[(at + by).rem_euclid(many) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_frame_sizes_stop_the_decoder_before_allocating() {
        assert!(frame_buffer(0, 720).is_none());
        assert!(frame_buffer(u32::MAX, u32::MAX).is_none());
        assert!(frame_buffer(1920, 1081).is_none());
        assert_eq!(frame_buffer(1920, 1080).unwrap().len(), 8_294_400);
    }

    #[test]
    fn first_frame_waits_for_delayed_audio_but_paused_seek_can_preview() {
        let now = Instant::now();
        let mut player = Player::still(Path::new("pending.mp4"), 10_000, 0);
        player.paused = false;
        player.fresh = true;
        player.size = (1, 1);
        player.pace = Pace::new(0, 1.0, 60.0, false, now);
        let (tx, rx) = sync_channel(2);
        player.frames = rx;
        tx.send((0, vec![0; 4])).unwrap();
        let heard = Arc::new(Heard::new());
        player.sound = Some(Sound { commands: std::sync::mpsc::channel().0, heard: heard.clone() });
        assert!(!player.pull(now));
        assert!(!player.pull(now + Duration::from_secs(3)));
        assert!(player.frame.is_none());
        heard.stamp_us.store(micros(now + Duration::from_secs(3)), Ordering::Relaxed);
        heard.at_us.store(0, Ordering::Relaxed);
        assert!(player.pull(now + Duration::from_secs(3)));
        assert_eq!(player.at_ms(), 0);

        player.paused = true;
        player.fresh = true;
        player.pace = Pace::new(800, 1.0, 60.0, true, now);
        heard.at_us.store(NOT_YET, Ordering::Relaxed);
        tx.send((800, vec![0; 4])).unwrap();
        assert!(player.pull(now));
        assert_eq!(player.at_ms(), 800);
    }

    #[test]
    fn disconnected_decoder_before_first_frame_reports_failure() {
        let mut player = Player::still(Path::new("broken.mp4"), 1000, 0);
        player.stop.store(false, Ordering::Relaxed);
        player.fresh = true;
        player.paused = false;
        assert!(!player.pull(Instant::now()));
        assert!(player.failed_to_start());
    }

    #[test]
    fn audio_worker_failure_releases_pending_video() {
        let heard = Arc::new(Heard::new());
        {
            let _worker = SoundFinished(heard.clone());
            assert_eq!(heard.at_us.load(Ordering::Relaxed), NOT_YET);
        }
        assert_eq!(heard.at_us.load(Ordering::Relaxed), OVER);
        assert!(heard.said().is_none());
    }

    #[test]
    fn pcm_pipe_preserves_alignment_across_unaligned_reads() {
        let expected = [0.25_f32, -0.5, 0.75, -1.0, 0.125, 0.5];
        let mut raw = Vec::new();
        for s in expected {
            raw.extend_from_slice(&s.to_le_bytes());
        }
        let mut buf = vec![0u8; 64];
        let mut filled = 0usize;
        let mut out = Vec::new();
        // Feed odd-sized chunks (3, 2, 5, 7, 1, 6 bytes) for stereo (8-byte frames).
        let mut cursor = 0usize;
        for chunk_len in [3, 2, 5, 7, 1, 6] {
            let take = chunk_len.min(raw.len() - cursor);
            buf[filled..filled + take].copy_from_slice(&raw[cursor..cursor + take]);
            filled += take;
            cursor += take;
            out.extend(drain_pcm_frames(&mut buf, &mut filled, 8));
        }
        assert_eq!(filled, 0);
        assert_eq!(out, expected);
    }

    #[test]
    #[ignore = "requires ffmpeg and an audio device"]
    fn background_open_can_play_pause_seek_and_close() {
        let ffmpeg = crate::checks::ffmpeg_on_path().expect("ffmpeg installed");
        let path = std::env::temp_dir().join(format!("dossier-player-async-{}.mp4", std::process::id()));
        assert!(crate::checks::quiet(&ffmpeg).args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=320x180:rate=60", "-f", "lavfi", "-i", "sine=frequency=440", "-t", "2", "-c:v", "libx264", "-preset", "ultrafast", "-c:a", "aac"]).arg(&path).status().unwrap().success());
        let source = path.clone();
        let mut player = thread::spawn(move || {
            let media = crate::videos::probe(&ffmpeg, &source).unwrap();
            Player::open(&ffmpeg, &source, media, Manner { muted: true, ..Manner::default() })
        }).join().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while player.frame.is_none() && Instant::now() < deadline {
            player.pull(Instant::now());
            thread::sleep(Duration::from_millis(10));
        }
        assert!(player.frame.is_some());
        player.toggle();
        assert!(player.paused);
        let at = player.at_ms();
        thread::sleep(Duration::from_millis(30));
        player.pull(Instant::now());
        assert_eq!(player.at_ms(), at);
        player.seek(800);
        assert!(player.paused);
        player.toggle();
        assert!(!player.paused);
        player.close();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "requires ffmpeg with the libx264 encoder"]
    fn decoded_frames_keep_the_playback_resolution_and_cadence() {
        let ffmpeg = crate::checks::ffmpeg_on_path().expect("ffmpeg installed");
        let path = std::env::temp_dir().join(format!("dossier-player-{}.mp4", std::process::id()));
        let status = crate::checks::quiet(&ffmpeg)
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=size=1200x800:rate=120", "-t", "0.2", "-c:v", "libx264", "-preset", "ultrafast"])
            .arg(&path).status().unwrap();
        assert!(status.success());
        let media = crate::videos::probe(&ffmpeg, &path).unwrap();
        assert_eq!((media.width, media.height, media.fps), (1200, 800, 120.0));
        let mut player = Player::still(&path, media.length_ms, 0);
        player.ffmpeg = ffmpeg;
        player.source_size = (media.width, media.height);
        player.size = display_size(media.width, media.height);
        player.fps = media.fps;
        player.stop.store(false, Ordering::Relaxed);
        let (tx, rx) = sync_channel(2);
        player.spawn_video(0, tx);
        let frames: Vec<_> = rx.into_iter().collect();
        assert_eq!(frames.len(), 12, "the reader waits for room and loses no frame");
        assert!(frames.iter().all(|(_, rgba)| rgba.len() == 1200 * 800 * 4));
        assert_eq!(frames[1].0, 16);
        assert_eq!(frames.last().unwrap().0, 183);
        player.close();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_burst_from_the_sound_device_does_not_throw_the_picture_ahead() {
        let began = Instant::now();
        let ms = |at: f64| began + Duration::from_secs_f64(at / 1000.0);
        let mut pace = Pace::new(0, 1.0, 60.0, false, began);
        let heard = |wall: f64| -> (f64, Instant) {
            let step = 10.667;
            let told = if (3000.0..3352.0).contains(&wall) { 3352.0 } else { (wall / step).floor() * step };
            let stamp = if (3000.0..3352.0).contains(&wall) { wall } else { (wall / step).floor() * step };
            (told, ms(stamp))
        };
        let mut worst: f64 = 0.0;
        for tick in 0..720 {
            let wall = tick as f64 * 1000.0 / 120.0;
            let at = pace.at(ms(wall), Some(heard(wall)), true, true).unwrap();
            if wall > 500.0 {
                worst = worst.max((at - wall).abs());
            }
        }
        assert!(worst < 20.0, "the picture left the wall clock by {worst:.1} ms when the sound device took a third of a second at once");
        let mut moved = Pace::new(0, 1.0, 60.0, false, began);
        let mut last = 0.0;
        for tick in 0..480 {
            let wall = tick as f64 * 1000.0 / 120.0;
            let told = if wall < 1000.0 { wall } else { wall + 900.0 };
            last = moved.at(ms(wall), Some((told, ms(wall))), true, true).unwrap() - wall;
        }
        assert!((last - 900.0).abs() < 30.0, "a sound that really moved was not followed: {last:.1}");
    }

    #[test]
    fn a_screen_that_changes_its_rate_costs_the_picture_a_frame_or_two_and_no_more() {
        let began = Instant::now();
        let mut pace = Pace::new(0, 1.0, 60.0, false, began);
        let frame_ms = 1000.0 / 60.0;
        let (mut wall, mut shown, mut last_wall, mut odd, mut seen) = (0.0f64, -1i64, 0.0f64, 0usize, 0usize);
        for tick in 0..2_400 {
            let slow = (600..1_200).contains(&tick) || tick >= 1_800;
            wall += if slow { 1000.0 / 60.0 } else { 1000.0 / 120.0 };
            let now = began + Duration::from_secs_f64(wall / 1000.0);
            let at = pace.at(now, None, false, true).unwrap();
            let due = (at / frame_ms).floor() as i64;
            if due > shown {
                pace.shown(at, due as f64 * frame_ms);
                if shown >= 0 && tick > 60 {
                    seen += 1;
                    if due - shown != 1 || (wall - last_wall - frame_ms).abs() > 1.0 {
                        odd += 1;
                    }
                }
                shown = due;
                last_wall = wall;
            }
        }
        assert!(seen > 1_500 && odd <= 8, "{odd} of {seen} frames were skipped or held when the screen went between 120 and 60 refreshes a second");
    }

    fn played(rate: f32, shown_fps: f64, tick_ms: f64, sound_every_ms: Option<f64>, ticks: usize) -> Vec<usize> {
        let began = Instant::now();
        let mut pace = Pace::new(0, rate, shown_fps, false, began);
        let frame_ms = 1000.0 / shown_fps;
        let (mut shown, mut gaps, mut last_tick) = (-1i64, Vec::new(), 0usize);
        let mut seed = 7u64;
        for tick in 0..ticks {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let shake = ((seed >> 33) % 800) as f64 / 1000.0 - 0.4;
            let wall = tick as f64 * tick_ms + 1.0 + shake;
            let now = began + Duration::from_secs_f64(wall / 1000.0);
            let heard = sound_every_ms.map(|every| {
                let calls = ((wall - 0.7) / every).floor().max(0.0);
                (calls * every * rate as f64 * 1.000_03, began + Duration::from_secs_f64((calls * every + 0.7) / 1000.0))
            });
            let Some(at) = pace.at(now, heard, sound_every_ms.is_some(), true) else {
                continue;
            };
            let due = (at / frame_ms).floor() as i64;
            if due > shown {
                pace.shown(at, due as f64 * frame_ms);
                if shown >= 0 && tick > ticks / 10 {
                    gaps.push(tick - last_tick);
                }
                shown = due;
                last_tick = tick;
            }
        }
        gaps
    }

    #[test]
    fn every_frame_stays_on_screen_for_the_same_number_of_refreshes() {
        for (rate, shown, tick, sound, each) in [(1.0, 60.0, 1000.0 / 120.0, Some(10.667), 2), (1.0, 60.0, 1000.0 / 120.0, Some(85.33), 2), (1.0, 60.0, 1000.0 / 120.0, None, 2), (1.0, 60.0, 1000.0 / 60.0, Some(10.667), 1), (2.0, 30.0, 1000.0 / 120.0, Some(10.667), 2), (0.5, 60.0, 1000.0 / 120.0, Some(10.667), 4), (1.0, 30.0, 1000.0 / 120.0, Some(21.33), 4)] {
            let gaps = played(rate, shown, tick, sound, 3_600);
            let odd = gaps.iter().filter(|gap| **gap != each).count();
            assert!(gaps.len() > 500 && odd <= 2, "rate {rate}, {shown} fps, tick {tick:.2}, sound {sound:?}: {odd} of {} frames stayed for another number of refreshes", gaps.len());
        }
    }

    #[test]
    fn a_pause_holds_the_picture_and_playing_goes_on_from_the_same_place() {
        let began = Instant::now();
        let ms = |at: f64| began + Duration::from_secs_f64(at / 1000.0);
        let mut pace = Pace::new(5_000, 1.0, 60.0, false, began);
        assert_eq!(pace.at(ms(0.0), None, true, false), None, "nothing is shown before the first frame");
        assert_eq!(pace.at(ms(10.0), None, true, true), None, "the picture waits for the sound to begin");
        let first = pace.at(ms(20.0), Some((5_000.0, ms(20.0))), true, true).unwrap();
        assert!((first - 5_000.0).abs() < 0.01);
        let later = pace.at(ms(120.0), Some((5_096.0, ms(116.0))), true, true).unwrap();
        assert!((later - 5_100.0).abs() < 1.0, "{later}");
        pace.pause(ms(130.0));
        let held = pace.at(ms(900.0), Some((5_096.0, ms(116.0))), true, true).unwrap();
        assert!((held - 5_110.0).abs() < 1.0, "{held}");
        pace.resume(ms(1_000.0));
        let on = pace.at(ms(1_050.0), Some((5_096.0, ms(116.0))), true, true).unwrap();
        assert!((on - 5_160.0).abs() < 1.0, "a stale word from the sound moved the picture: {on}");
        let silent = Pace::new(0, 1.0, 60.0, false, began).at(ms(0.0), None, false, true);
        assert_eq!(silent, Some(0.0), "a video without sound starts at once");
        let mut deaf = Pace::new(0, 1.0, 60.0, false, began);
        assert_eq!(deaf.at(ms(0.0), None, true, true), None);
        assert_eq!(deaf.at(ms(600.0), None, true, true), None);
        assert_eq!(deaf.at(ms(5_000.0), None, true, true), None);
        assert_eq!(deaf.at(ms(5_010.0), None, false, true), Some(0.0), "an unavailable audio stream releases the video clock");
        let mut still = Pace::new(700, 1.0, 60.0, true, began);
        assert_eq!(still.at(ms(50.0), None, true, true), None, "a video opened paused does not run");
    }

    #[test]
    fn a_speed_settles_on_one_of_the_steps() {
        assert_eq!(steady(1.1), 1.0);
        assert_eq!(steady(1.9), 2.0);
        assert_eq!(steady(0.1), 0.5);
    }

    #[test]
    fn high_frame_rate_video_stays_within_the_display_budget_at_double_speed() {
        let mut player = Player::still(Path::new("sample.mp4"), 1_000, 0);
        player.fps = 120.0;
        player.rate = 2.0;
        assert_eq!(player.shown_fps(), 30.0);
        assert_eq!(display_size(1920, 1080), (1920, 1080));
        assert_eq!(display_size(2560, 1440), (1920, 1080));
        assert_eq!(display_size(640, 480), (640, 480));
    }

    #[test]
    fn the_speed_walks_the_steps_and_comes_round_again() {
        assert_eq!(next_rate(1.0, 1), 1.25);
        assert_eq!(next_rate(1.0, -1), 0.75);
        assert_eq!(next_rate(2.0, 1), 0.5, "the last step leads back to the first");
        assert_eq!(next_rate(0.5, -1), 2.0);
    }
}

fn seconds(ms: i64) -> String {
    format!("{:.3}", ms.max(0) as f64 / 1000.0)
}
