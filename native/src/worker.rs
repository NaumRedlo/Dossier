use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::bot;
use crate::render;

pub mod journal;

#[derive(Clone)]
pub struct Setup {
    pub server: String,
    pub token: String,
    pub name: String,
    pub ffmpeg: PathBuf,
    pub songs: Vec<PathBuf>,
    pub own_songs: PathBuf,
    pub gpu: bool,
    pub cache_limit_mb: u32,
}

impl std::fmt::Debug for Setup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup").field("gpu", &self.gpu).field("cache_limit_mb", &self.cache_limit_mb).finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Getting {
    Replay,
    Map,
    Skin,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Waiting { waiting: u32 },
    Resting,
    Taken { title: String },
    Getting { title: String, what: Getting },
    Stage { title: String, key: &'static str },
    Detail { title: String, key: &'static str, detail: String, progress: Option<(u64, u64)> },
    Drawing { title: String, done: u64, of: u64, left_seconds: f64, fps: f64 },
    Polishing { title: String },
    Sending { title: String, done: u64, of: u64 },
    Delivered { title: String },
    HandedBack { title: String, reason: String },
    Offline(String),
    Stopped,
}

static ACTIVE_RUN: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static DRAWING: AtomicBool = AtomicBool::new(false);
static HOLDING: AtomicBool = AtomicBool::new(false);
static PREFETCHING: AtomicBool = AtomicBool::new(false);
static CACHE_LIMIT_MB: AtomicU32 = AtomicU32::new(512);
static MAP_CACHE: Mutex<Option<MapCache>> = Mutex::new(None);
static SONGS_LOOKUP: Mutex<SongsLookup> = Mutex::new(SongsLookup::empty());

const RESTING: Duration = Duration::from_secs(8);
const QUIET: Duration = Duration::from_secs(20);
const BEAT: Duration = Duration::from_secs(5);
pub const CLAIM_LOST: &str = "the server no longer assigns this job to this worker";
const CLAIM_WAIT: Duration = Duration::from_secs(15);
const SONGS_REFRESH: Duration = Duration::from_secs(300);
const PREFETCH_BATCH: usize = 3;

fn start_run_token() -> Arc<AtomicBool> {
    let token = Arc::new(AtomicBool::new(true));
    let mut active = ACTIVE_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(prev) = active.replace(token.clone()) {
        prev.store(false, Ordering::SeqCst);
    }
    token
}

pub fn stop() {
    let mut active = ACTIVE_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(flag) = active.take() {
        flag.store(false, Ordering::SeqCst);
    }
}

pub fn set_cache_limit_mb(mb: u32) {
    CACHE_LIMIT_MB.store(mb.clamp(64, 16_384), Ordering::SeqCst);
}

pub fn cache_limit_bytes() -> u64 {
    u64::from(CACHE_LIMIT_MB.load(Ordering::SeqCst).max(64)) * 1024 * 1024
}

pub fn map_cache_dir() -> PathBuf {
    crate::sources::own_root().join("cache").join("farm-maps")
}

pub fn trim_cache(limit_mb: u32) {
    set_cache_limit_mb(limit_mb);
    let limit = cache_limit_bytes();
    with_map_cache(|cache| {
        cache.trim(limit, None);
        cache.save();
    });
}

pub fn drawing() -> bool {
    DRAWING.load(Ordering::SeqCst)
}

pub fn holding() -> bool {
    HOLDING.load(Ordering::SeqCst)
}

pub fn run(setup: Setup) -> iced::Task<(Instant, Step)> {
    let token = start_run_token();
    crate::ui::streamed(move |push| work(&setup, &token, &mut |step| push((Instant::now(), step))))
}

fn nap(for_how_long: Duration, run: &AtomicBool) -> bool {
    let until = Instant::now() + for_how_long;
    while Instant::now() < until {
        if !run.load(Ordering::SeqCst) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    run.load(Ordering::SeqCst)
}

fn work(setup: &Setup, run: &Arc<AtomicBool>, push: &mut dyn FnMut(Step) -> bool) {
    set_cache_limit_mb(setup.cache_limit_mb);
    while run.load(Ordering::SeqCst) {
        if render::busy() {
            let _ = bot::claim(&setup.server, &setup.token, &setup.name, false, Duration::ZERO);
            if let Ok(hello) = bot::hello(&setup.server, &setup.token, &setup.name) {
                prefetch_upcoming(setup.songs.clone(), hello.upcoming, run.clone());
            }
            if !push(Step::Resting) || !nap(RESTING, run) {
                break;
            }
            continue;
        }
        let asked = Instant::now();
        match bot::claim(&setup.server, &setup.token, &setup.name, true, CLAIM_WAIT) {
            Ok(Some(job)) => {
                HOLDING.store(true, Ordering::SeqCst);
                let title = job.title.clone();
                if !push(Step::Taken { title: title.clone() }) {
                    let _ = bot::give_back(&setup.server, &setup.token, &setup.name, &job.id, "the application closed");
                    HOLDING.store(false, Ordering::SeqCst);
                    break;
                }
                let outcome = one(setup, &job, run, push);
                HOLDING.store(false, Ordering::SeqCst);
                match outcome {
                    Ok(()) => {
                        if !push(Step::Delivered { title }) {
                            break;
                        }
                    }
                    Err(reason) => {
                        let _ = bot::give_back(&setup.server, &setup.token, &setup.name, &job.id, &reason);
                        if !push(Step::HandedBack { title, reason }) {
                            break;
                        }
                    }
                }
            }
            Ok(None) => {
                let hello = bot::hello(&setup.server, &setup.token, &setup.name).ok();
                let waiting = hello.as_ref().map_or(0, |h| h.waiting);
                if let Some(hello) = hello {
                    prefetch_upcoming(setup.songs.clone(), hello.upcoming, run.clone());
                }
                let rest = if asked.elapsed() >= CLAIM_WAIT / 2 { Duration::ZERO } else { RESTING };
                if !push(Step::Waiting { waiting }) || !nap(rest, run) {
                    break;
                }
            }
            Err(why) => {
                if !push(Step::Offline(why.to_string())) || !nap(QUIET, run) {
                    break;
                }
            }
        }
    }
    let _ = bot::claim(&setup.server, &setup.token, &setup.name, false, Duration::ZERO);
    run.store(false, Ordering::SeqCst);
    let mut active = ACTIVE_RUN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if active.as_ref().is_some_and(|cur| Arc::ptr_eq(cur, run)) {
        *active = None;
    }
    drop(active);
    push(Step::Stopped);
}

fn place() -> PathBuf {
    crate::sources::own_root().join("cache").join("farm")
}

fn one(setup: &Setup, job: &bot::Job, run: &Arc<AtomicBool>, push: &mut dyn FnMut(Step) -> bool) -> Result<(), String> {
    bot::check_job_id(&job.id).map_err(|e| e.to_string())?;
    let root = place();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let folder = tempfile::Builder::new().prefix("render-").tempdir_in(root).map_err(|e| e.to_string())?;
    draw_and_send(setup, job, folder.path(), run, push)
}

fn render_size(width: u32, height: u32) -> (u32, u32) {
    (width.clamp(640, 3840), height.clamp(360, 2160))
}

fn record_job(id: &str, stage: &str, event: &str) {
    let path = crate::sources::own_root().join("worker-events.log");
    let line = format!("{} job={:?} stage={} {}\n", jiff::Timestamp::now(), id, stage, event);
    crate::crash::append_stream(&path, line.as_bytes());
}

// The server releases the claim before replying to the upload. A concurrent
// heartbeat can therefore report 409 even when the video was accepted.
fn job_outcome(outcome: Result<(), String>, lost: bool, stage: &str) -> Result<(), String> {
    if lost && outcome.is_err() && stage != "sending" {
        return Err(CLAIM_LOST.to_owned());
    }
    outcome
}

fn draw_and_send(setup: &Setup, job: &bot::Job, folder: &Path, run: &Arc<AtomicBool>, push: &mut dyn FnMut(Step) -> bool) -> Result<(), String> {
    let title = job.title.clone();
    let progress = Arc::new(Mutex::new(serde_json::json!({"stage": "getting"})));
    let lost = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let beating = {
        let (server, token, name, id) = (setup.server.clone(), setup.token.clone(), setup.name.clone(), job.id.clone());
        let (progress, lost, finished) = (progress.clone(), lost.clone(), finished.clone());
        std::thread::spawn(move || {
            let mut last = Instant::now();
            let mut told = String::new();
            while !finished.load(Ordering::SeqCst) {
                let said = progress.lock().map(|p| p.clone()).unwrap_or_default();
                let stage = said.get("stage").and_then(|stage| stage.as_str()).unwrap_or_default().to_owned();
                if last.elapsed() >= BEAT || stage != told {
                    last = Instant::now();
                    told = stage;
                    match bot::heartbeat(&server, &token, &name, &id, &said) {
                        Ok(true) => {}
                        Ok(false) => {
                            lost.store(true, Ordering::SeqCst);
                            record_job(&id, &told, "heartbeat 409");
                            return;
                        }
                        Err(bot::Refused::Said(code)) => record_job(&id, &told, &format!("heartbeat {code}")),
                        Err(_) => record_job(&id, &told, "heartbeat connection error"),
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        })
    };
    let outcome = steps(setup, job, folder, &title, &progress, &lost, run, push);
    finished.store(true, Ordering::SeqCst);
    let _ = beating.join();
    let progress = progress.lock().unwrap_or_else(|e| e.into_inner());
    let stage = progress["stage"].as_str().unwrap_or("unknown");
    let outcome = job_outcome(outcome, lost.load(Ordering::SeqCst), stage);
    record_job(&job.id, stage, match &outcome {
        Ok(()) => "accepted",
        Err(reason) if reason == CLAIM_LOST => "claim lost",
        Err(_) => "failed",
    });
    outcome
}

fn steps(
    setup: &Setup,
    job: &bot::Job,
    folder: &Path,
    title: &str,
    progress: &Arc<Mutex<serde_json::Value>>,
    lost: &Arc<AtomicBool>,
    run: &Arc<AtomicBool>,
    push: &mut dyn FnMut(Step) -> bool,
) -> Result<(), String> {
    let gone = |push: &mut dyn FnMut(Step) -> bool, step: Step| -> Result<(), String> {
        if lost.load(Ordering::SeqCst) {
            return Err(CLAIM_LOST.to_owned());
        }
        if !push(step) || !run.load(Ordering::SeqCst) {
            return Err("the worker was switched off".to_owned());
        }
        Ok(())
    };
    let stage = |key| Step::Stage { title: title.to_owned(), key };
    gone(push, Step::Getting { title: title.to_owned(), what: Getting::Replay })?;
    let replay = folder.join("replay.osr");
    let replay_bytes = bot::job_file(&setup.server, &setup.token, &setup.name, &job.id, "replay", &replay)
        .map_err(|e| format!("the replay: {e}"))?;
    gone(push, Step::Detail { title: title.into(), key: "worker-getting-replay", detail: format!("{} KiB", replay_bytes.div_ceil(1024)), progress: None })?;
    let map = map_for(setup, &job.beatmap_md5, job.beatmapset_id, title, lost, run, push)?;
    let _active_map_pin = pin_active_map(&map);
    if !job.upcoming.is_empty() {
        prefetch_upcoming(setup.songs.clone(), job.upcoming.clone(), run.clone());
    }
    let skin = match &job.skin {
        Some(skin) => {
            gone(push, stage("worker-skin-cache"))?;
            Some(skin_for(setup, job, skin, push)?)
        }
        None => None,
    };
    let raw = folder.join("drawn.mp4");
    let play = job_play(&job.settings);
    let rivals = if play.hud && play.leaderboard && !job.leaderboard.is_empty() {
        gone(push, stage("worker-avatars"))?;
        rivals_of(&job.leaderboard)
    } else {
        Vec::new()
    };
    let ask = render::Ask {
        replay: replay.clone(),
        map,
        map_hash: job.beatmap_md5.clone(),
        ffmpeg: setup.ffmpeg.clone(),
        out: raw.clone(),
        size: render_size(job.settings.width, job.settings.height),
        fps: job.settings.fps.clamp(24, 240),
        crf: 20,
        max_bytes: Some(crate::telegram_video::limit(job.most)),
        skin,
        music_level: job.settings.music,
        duck_music: false,
        hitsound_level: job.settings.hitsounds,
        play,
        rivals,
        rivals_from: None,
        gpu: setup.gpu,
    };
    if lost.load(Ordering::SeqCst) {
        return Err(CLAIM_LOST.to_owned());
    }
    gone(push, stage("worker-render-profile"))?;
    let encoder = render::encoder_for(&ask.ffmpeg.display().to_string(), ask.gpu);
    gone(push, Step::Detail {
        title: title.into(), key: "worker-render-profile",
        detail: format!("CPU · {} · {}×{} · {} FPS", encoder.name(), ask.size.0, ask.size.1, ask.fps),
        progress: None,
    })?;
    gone(push, stage("worker-read-replay"))?;
    struct DrawingGuard;
    impl Drop for DrawingGuard {
        fn drop(&mut self) {
            DRAWING.store(false, Ordering::SeqCst);
        }
    }
    DRAWING.store(true, Ordering::SeqCst);
    let _drawing_guard = DrawingGuard;
    let started = Instant::now();
    let mut last: Option<render::Step> = None;
    let ran = render::try_perform(ask, &mut |step| {
        let next = match &step {
            render::Step::ReplayRead => Some("worker-read-map"),
            render::Step::MapOnDisk => Some("worker-judge"),
            render::Step::Judged => Some("worker-prepare"),
            render::Step::Encoded => Some("worker-check-render"),
            _ => None,
        };
        if let Some(key) = next {
            if gone(push, stage(key)).is_err() {
                render::stop();
            }
        }
        if let render::Step::Drawing { frames, of, left_seconds } = &step {
            let fps = *frames as f64 / started.elapsed().as_secs_f64().max(0.001);
            if let Ok(mut said) = progress.lock() {
                *said = serde_json::json!({"stage": "drawing", "done": frames, "total": of, "seconds_left": left_seconds, "fps": fps});
            }
            let keep = push(Step::Drawing { title: title.to_owned(), done: *frames, of: *of, left_seconds: *left_seconds, fps });
            if !keep || !run.load(Ordering::SeqCst) || lost.load(Ordering::SeqCst) {
                render::stop();
            }
        }
        last = Some(step);
        true
    });
    drop(_drawing_guard);
    if !ran {
        return Err("local render started".to_owned());
    }
    let (raw, drawn_media) = match last {
        Some(render::Step::Saved(path, media)) => (path, media),
        Some(render::Step::Failed(why)) => return Err(why),
        _ => return Err("the render was stopped".to_owned()),
    };
    gone(push, Step::Polishing { title: title.to_owned() })?;
    if let Ok(mut said) = progress.lock() {
        *said = serde_json::json!({"stage": "polishing"});
    }
    let limit = crate::telegram_video::limit(job.most);
    if std::fs::metadata(&raw).map_err(|e| e.to_string())?.len() > limit {
        gone(push, stage("worker-fit"))?;
    }
    let video = crate::telegram_video::prepare(&raw, Some(&setup.ffmpeg), limit)?;
    let sent = &video.path;
    gone(push, stage("worker-verify"))?;
    let sent_media = crate::videos::probe(&setup.ffmpeg, sent)
        .ok_or_else(|| "could not read the final video's duration".to_owned())?;
    verify_video_length(replay_real_duration(&replay), drawn_media.length_ms, sent_media.length_ms)?;
    if let Ok(mut said) = progress.lock() {
        *said = serde_json::json!({"stage": "sending"});
    }
    let size = video.bytes;
    gone(push, Step::Sending { title: title.to_owned(), done: 0, of: size })?;
    let meta = serde_json::json!({"duration": sent_media.length_ms.max(0) / 1000, "width": sent_media.width, "height": sent_media.height});
    upload_with_progress(size, title, push, |tell| {
        bot::deliver(&setup.server, &setup.token, &setup.name, job, sent, &meta, tell)
    }).map_err(|e| {
        match &e {
            bot::Refused::Said(code) => record_job(&job.id, "sending", &format!("upload {code}")),
            _ => record_job(&job.id, "sending", "upload connection error"),
        }
        format!("sending: {e}")
    })
}

// reqwest reads the body on its own thread. Keep UI updates off that thread
// and wait for the HTTP response even after the last byte has been read.
fn upload_with_progress(
    size: u64,
    title: &str,
    push: &mut dyn FnMut(Step) -> bool,
    upload: impl FnOnce(Box<dyn FnMut(u64) + Send>) -> Result<(), bot::Refused> + Send,
) -> Result<(), bot::Refused> {
    std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::channel();
        let thread = scope.spawn(move || {
            let interval = Duration::from_millis(200);
            let mut last = Instant::now() - interval;
            let mut complete = false;
            upload(Box::new(move |done| {
                if !complete && done > 0 && (done >= size || last.elapsed() >= interval) {
                    last = Instant::now();
                    complete = done >= size;
                    let _ = tx.send(done.min(size));
                }
            }))
        });
        for done in rx {
            if !push(Step::Sending { title: title.into(), done, of: size }) {
                break;
            }
            if done == size {
                push(Step::Stage { title: title.into(), key: "worker-confirm" });
                break;
            }
        }
        thread.join().unwrap_or_else(|_| Err(bot::Refused::Network("upload interrupted".into())))
    })
}

pub(crate) fn job_play(look: &bot::JobLook) -> render::Play {
    let mut play = look.play.unwrap_or(render::Play { map_sounds: false, ..render::Play::default() });
    if let Some(on) = look.pp_counter {
        play.pp_counter = on;
    }
    if let Some(on) = look.strain_graph {
        play.strain_graph = on;
    }
    if let Some(on) = look.leaderboard {
        play.leaderboard = on;
    }
    play
}

const AVATARS_AT_ONCE: usize = 25;

pub(crate) fn rivals_of(board: &[bot::JobRival]) -> Vec<dossier_render::Entry> {
    let faces: Vec<Option<PathBuf>> = board
        .chunks(AVATARS_AT_ONCE)
        .flat_map(|chunk| {
            std::thread::scope(|scope| {
                let asked: Vec<_> = chunk.iter().map(|rival| scope.spawn(move || avatar_of(&rival.avatar))).collect();
                asked.into_iter().map(|asked| asked.join().ok().flatten()).collect::<Vec<_>>()
            })
        })
        .collect();
    board
        .iter()
        .zip(faces)
        .map(|(rival, avatar)| dossier_render::Entry { name: rival.name.clone(), score: rival.score, stable: rival.stable, standard: rival.standard, accuracy: rival.accuracy, mods: rival.mods.clone(), avatar, cover: None })
        .collect()
}

pub(crate) fn avatar_of(url: &str) -> Option<PathBuf> {
    if !url.starts_with("https://a.ppy.sh/") {
        return None;
    }
    let face = crate::news::picture_path(url).with_extension("face8.png");
    if face.is_file() {
        return Some(face);
    }
    let bytes = crate::news::picture(url)?;
    let picture = {
        let _guard = crate::ui::media::thumbnail::decode_guard();
        let source = crate::ui::media::read_picture(std::io::Cursor::new(bytes))?;
        crate::ui::media::thumbnail::resize(&source, 128, 128)?
    };
    picture.save_with_format(&face, image::ImageFormat::Png).ok()?;
    Some(face)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct MapCacheManifest {
    #[serde(default)]
    sets: Vec<CachedSet>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct CachedSet {
    folder: String,
    bytes: u64,
    #[serde(default)]
    hits: u32,
    #[serde(default)]
    last_used: i64,
    #[serde(default)]
    hashes: HashMap<String, String>,
}

impl CachedSet {
    fn retention(&self) -> i64 {
        let boost = (self.hits.saturating_sub(1).min(24) as i64) * 3600;
        self.last_used.saturating_add(boost)
    }
}

struct MapCache {
    root: PathBuf,
    manifest: MapCacheManifest,
    pinned: HashMap<String, usize>,
}

impl MapCache {
    fn open(root: PathBuf) -> MapCache {
        let manifest = std::fs::read_to_string(root.join("manifest.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        MapCache { root, manifest, pinned: HashMap::new() }
    }

    fn folder_name_of(&self, path: &Path) -> Option<String> {
        let relative = path.strip_prefix(&self.root).ok()?;
        let first = relative.components().next()?;
        Some(first.as_os_str().to_string_lossy().into_owned())
    }

    fn pin(&mut self, folder: &str) {
        *self.pinned.entry(folder.to_owned()).or_insert(0) += 1;
    }

    fn unpin(&mut self, folder: &str) {
        if let Some(count) = self.pinned.get_mut(folder) {
            if *count <= 1 {
                self.pinned.remove(folder);
            } else {
                *count -= 1;
            }
        }
    }

    fn is_pinned(&self, folder: &str) -> bool {
        self.pinned.get(folder).is_some_and(|c| *c > 0)
    }

    fn save(&self) {
        if std::fs::create_dir_all(&self.root).is_err() {
            return;
        }
        if let Ok(text) = serde_json::to_string(&self.manifest) {
            let part = self.root.join("manifest.json.part");
            if std::fs::write(&part, text).is_ok() {
                let _ = std::fs::rename(&part, self.root.join("manifest.json"));
            }
        }
    }

    fn has(&self, hash: &str) -> bool {
        let clean = hash.trim().to_ascii_lowercase();
        self.manifest.sets.iter().any(|set| {
            set.hashes
                .get(&clean)
                .is_some_and(|rel| self.root.join(&set.folder).join(rel).is_file())
        })
    }

    fn lookup(&mut self, hash: &str, now: i64) -> Option<PathBuf> {
        let clean = hash.trim().to_ascii_lowercase();
        let mut stale = false;
        let mut found = None;
        for set in &mut self.manifest.sets {
            if let Some(rel) = set.hashes.get(&clean).cloned() {
                let path = self.root.join(&set.folder).join(&rel);
                if path.is_file() {
                    set.hits = set.hits.saturating_add(1);
                    set.last_used = now;
                    found = Some(path);
                    break;
                }
                set.hashes.remove(&clean);
                stale = true;
            }
        }
        if stale {
            self.manifest.sets.retain(|set| !set.hashes.is_empty());
        }
        if found.is_some() || stale {
            self.save();
        }
        found
    }

    fn record_folder(&mut self, folder: &Path, now: i64, limit_bytes: u64, count_hit: bool) {
        let Ok(relative) = folder.strip_prefix(&self.root) else {
            return;
        };
        let Some(first) = relative.components().next() else {
            return;
        };
        let folder_name = first.as_os_str().to_string_lossy().into_owned();
        let set_dir = self.root.join(&folder_name);
        let (bytes, hashes) = scan_set_folder(&set_dir);
        if hashes.is_empty() {
            return;
        }
        if let Some(existing) = self.manifest.sets.iter_mut().find(|set| set.folder == folder_name) {
            existing.bytes = bytes;
            existing.hashes = hashes;
            if count_hit {
                existing.hits = existing.hits.saturating_add(1);
            }
            existing.last_used = now;
        } else {
            self.manifest.sets.push(CachedSet {
                folder: folder_name.clone(),
                bytes,
                hits: u32::from(count_hit),
                last_used: now,
                hashes,
            });
        }
        self.trim(limit_bytes, Some(&folder_name));
        self.save();
    }

    fn trim(&mut self, limit_bytes: u64, keep: Option<&str>) {
        self.manifest.sets.retain(|set| self.root.join(&set.folder).is_dir());
        let mut total: u64 = self.manifest.sets.iter().map(|set| set.bytes).sum();
        while total > limit_bytes {
            let victim = self
                .manifest
                .sets
                .iter()
                .enumerate()
                .filter(|(_, set)| Some(set.folder.as_str()) != keep && !self.is_pinned(&set.folder))
                .min_by_key(|(_, set)| (set.retention(), set.last_used, set.hits))
                .map(|(idx, _)| idx);
            let Some(idx) = victim else {
                break;
            };
            let removed = self.manifest.sets.remove(idx);
            let _ = std::fs::remove_dir_all(self.root.join(&removed.folder));
            total = total.saturating_sub(removed.bytes);
        }
    }
}

fn scan_set_folder(root: &Path) -> (u64, HashMap<String, String>) {
    let mut bytes = 0u64;
    let mut hashes = HashMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(path);
                continue;
            }
            bytes = bytes.saturating_add(entry.metadata().map(|m| m.len()).unwrap_or(0));
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osu")) {
                if let Some((hash, _)) = crate::library::describe(&path) {
                    if let Ok(rel) = path.strip_prefix(root) {
                        hashes.insert(hash, rel.to_string_lossy().into_owned());
                    }
                }
            }
        }
    }
    (bytes, hashes)
}

fn with_map_cache<R>(f: impl FnOnce(&mut MapCache) -> R) -> R {
    let mut guard = MAP_CACHE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let cache = guard.get_or_insert_with(|| MapCache::open(map_cache_dir()));
    f(cache)
}

struct SongsLookup {
    roots: Vec<PathBuf>,
    index: Option<crate::library::Index>,
    loaded_at: Option<Instant>,
}

impl SongsLookup {
    const fn empty() -> SongsLookup {
        SongsLookup { roots: Vec::new(), index: None, loaded_at: None }
    }

    fn find(&mut self, songs: &[PathBuf], hash: &str) -> Option<PathBuf> {
        let clean = hash.trim().to_ascii_lowercase();
        let roots_changed = self.roots != songs;
        if self.index.is_none() || roots_changed {
            self.roots = songs.to_vec();
            self.index = Some(crate::library::Index::load(songs));
            self.loaded_at = Some(Instant::now());
        }
        if let Some(path) = self.index.as_ref().and_then(|idx| idx.by_hash.get(&clean)).map(|m| m.file.clone()).filter(|p| p.is_file()) {
            return Some(path);
        }
        if self.loaded_at.is_none_or(|at| at.elapsed() >= SONGS_REFRESH) {
            self.index = Some(crate::library::Index::load(songs));
            self.loaded_at = Some(Instant::now());
            return self.index.as_ref().and_then(|idx| idx.by_hash.get(&clean)).map(|m| m.file.clone()).filter(|p| p.is_file());
        }
        None
    }
}

fn find_local_song(songs: &[PathBuf], hash: &str) -> Option<PathBuf> {
    SONGS_LOOKUP.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).find(songs, hash)
}

struct MapPin(Option<String>);

impl Drop for MapPin {
    fn drop(&mut self) {
        if let Some(folder) = self.0.take() {
            with_map_cache(|cache| cache.unpin(&folder));
        }
    }
}

fn pin_active_map(map_path: &Path) -> MapPin {
    let name = with_map_cache(|cache| {
        let folder = cache.folder_name_of(map_path)?;
        cache.pin(&folder);
        Some(folder)
    });
    MapPin(name)
}

fn prefetch_upcoming(songs: Vec<PathBuf>, upcoming: Vec<bot::QueuedMap>, run: Arc<AtomicBool>) {
    if upcoming.is_empty() || !run.load(Ordering::SeqCst) {
        return;
    }
    if PREFETCHING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    std::thread::spawn(move || {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                PREFETCHING.store(false, Ordering::SeqCst);
            }
        }
        let _guard = Guard;
        let cache_root = map_cache_dir();
        for item in upcoming.into_iter().take(PREFETCH_BATCH) {
            if !run.load(Ordering::SeqCst) {
                break;
            }
            let already_cached = with_map_cache(|cache| cache.has(&item.beatmap_md5));
            if already_cached || find_local_song(&songs, &item.beatmap_md5).is_some() {
                continue;
            }
            if let crate::maps::Step::Done(map) = crate::maps::bring_from(
                &item.beatmap_md5,
                item.beatmapset_id,
                &cache_root,
                &AtomicBool::new(false),
                &mut |_| run.load(Ordering::SeqCst),
            ) {
                if let Some(folder) = map.file.parent() {
                    let limit = cache_limit_bytes();
                    with_map_cache(|cache| cache.record_folder(folder, unix_now(), limit, false));
                }
            }
        }
    });
}

fn map_event(title: &str, event: crate::maps::Trace) -> Option<Step> {
    use crate::maps::{Step as M, Trace};
    let key = match event {
        Trace::Progress(M::Looking) => "worker-map-api",
        Trace::Waiting => "worker-map-wait",
        Trace::Existing => "worker-map-existing",
        Trace::Connecting(from) => return Some(Step::Detail {
            title: title.into(), key: "worker-map-connect", detail: from.into(), progress: None,
        }),
        Trace::Progress(M::Downloading { from, done, total }) => return Some(Step::Detail {
            title: title.into(), key: "worker-map-download", detail: from.into(), progress: Some((done, total.unwrap_or(0))),
        }),
        Trace::Progress(M::Unpacking) => "worker-map-unpack",
        Trace::Progress(M::Checking) => "worker-map-check",
        Trace::Retry(reason) => reason,
        _ => return None,
    };
    Some(Step::Stage { title: title.into(), key })
}

fn map_for(setup: &Setup, hash: &str, set: Option<u64>, title: &str, lost: &AtomicBool, run: &AtomicBool, push: &mut dyn FnMut(Step) -> bool) -> Result<PathBuf, String> {
    let stage = |key| Step::Stage { title: title.to_owned(), key };
    if !push(stage("worker-map-cache")) { return Err("worker stopped".into()); }
    if let Some(cached) = with_map_cache(|cache| cache.lookup(hash, unix_now())) {
        push(stage("worker-map-hit"));
        return Ok(cached);
    }
    if !push(stage("worker-map-local")) { return Err("worker stopped".into()); }
    if let Some(local) = find_local_song(&setup.songs, hash) {
        push(stage("worker-map-local-hit"));
        return Ok(local);
    }
    let cache_root = map_cache_dir();
    match crate::maps::bring_traced(hash, set, &cache_root, lost, &mut |event| {
        run.load(Ordering::SeqCst) && map_event(title, event).is_none_or(&mut *push)
    }) {
        crate::maps::Step::Done(map) => {
            push(stage("worker-map-index"));
            if let Some(folder) = map.file.parent() {
                let limit = cache_limit_bytes();
                with_map_cache(|cache| cache.record_folder(folder, unix_now(), limit, true));
            }
            Ok(map.file)
        }
        crate::maps::Step::Nowhere => Err("no mirror has the map".to_owned()),
        crate::maps::Step::Failed(why) => Err(format!("the map: {why}")),
        _ => Err("the map was not fetched".to_owned()),
    }
}

fn skin_for(setup: &Setup, job: &bot::Job, skin: &bot::JobSkin, push: &mut dyn FnMut(Step) -> bool) -> Result<PathBuf, String> {
    let skins = crate::sources::own_root().join("cache").join("farm-skins");
    let stage = |key| Step::Stage { title: job.title.clone(), key };
    let mut cached = true;
    let ready = prepare_skin(&skins, skin, |archive| {
        cached = false;
        if !push(Step::Getting { title: job.title.clone(), what: Getting::Skin }) { return Err("worker stopped".into()); }
        let bytes = bot::job_file_limited(&setup.server, &setup.token, &setup.name, &job.id, "skin", archive, SKIN_ARCHIVE_LIMIT)
            .map_err(|e| e.to_string())?;
        push(stage("worker-skin-verify"));
        Ok(bytes)
    }).map_err(|why| format!("the skin: {why}"))?;
    if cached { push(stage("worker-skin-hit")); }
    Ok(ready)
}

const SKIN_ARCHIVE_LIMIT: u64 = 256 * 1024 * 1024;
const SKIN_EXPANDED_LIMIT: u64 = 512 * 1024 * 1024;
const SKIN_FILES_LIMIT: usize = 8192;
const SKIN_READY: &str = ".dossier-ready-v1";

fn prepare_skin(cache: &Path, skin: &bot::JobSkin, fetch: impl FnOnce(&Path) -> Result<u64, String>) -> Result<PathBuf, String> {
    let hash = skin.hash.to_ascii_lowercase();
    if !matches!(hash.len(), 32 | 64) || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("expected the MD5 or SHA-256 of the skin archive".into());
    }
    if skin.size > SKIN_ARCHIVE_LIMIT { return Err("the skin archive is too large".into()); }
    let destination = cache.join(&hash);
    if std::fs::read_to_string(destination.join(SKIN_READY)).ok().as_deref() == Some(hash.as_str()) {
        if let Ok(root) = skin_root(&destination) { return Ok(root); }
    }
    std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
    let pending = tempfile::Builder::new().prefix(".skin-").tempdir_in(cache).map_err(|e| e.to_string())?;
    let staging = pending.path();
    let archive = staging.join("skin.osk");
    fetch(&archive)?;
    let size = std::fs::metadata(&archive).map_err(|e| e.to_string())?.len();
    if size == 0 || size > SKIN_ARCHIVE_LIMIT { return Err("the skin archive is empty or too large".into()); }
    if skin.size > 0 && size != skin.size { return Err("the skin archive size does not match the job".into()); }
    use sha2::Digest;
    let mut file = std::fs::File::open(&archive).map_err(|e| e.to_string())?;
    let actual = if hash.len() == 64 {
        let mut digest = sha2::Sha256::new();
        std::io::copy(&mut file, &mut digest).map_err(|e| e.to_string())?;
        format!("{:x}", digest.finalize())
    } else {
        let mut digest = md5::Md5::new();
        std::io::copy(&mut file, &mut digest).map_err(|e| e.to_string())?;
        format!("{:x}", digest.finalize())
    };
    if actual != hash { return Err("the skin archive checksum does not match the job".into()); }
    let extracted = staging.join("files");
    unpack_worker_skin(&archive, &extracted)?;
    let root = skin_root(&extracted)?;
    let relative = root.strip_prefix(&extracted).map_err(|e| e.to_string())?.to_path_buf();
    std::fs::write(extracted.join(SKIN_READY), &hash).map_err(|e| e.to_string())?;
    if destination.exists() { std::fs::remove_dir_all(&destination).map_err(|e| e.to_string())?; }
    std::fs::rename(&extracted, &destination).map_err(|e| e.to_string())?;
    Ok(destination.join(relative))
}

fn unpack_worker_skin(archive: &Path, into: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if zip.len() > SKIN_FILES_LIMIT { return Err("the skin has too many files".into()); }
    let mut remaining = SKIN_EXPANDED_LIMIT;
    for at in 0..zip.len() {
        let mut entry = zip.by_index(at).map_err(|e| e.to_string())?;
        let relative = entry.enclosed_name().ok_or("the skin contains an invalid path")?;
        if entry.name().map_err(|e| e.to_string())?.contains('\\') || relative.components().any(|c| c.as_os_str().to_string_lossy().contains(':')) {
            return Err("the skin contains an invalid path".into());
        }
        if entry.unix_mode().is_some_and(|mode| mode & 0o170000 == 0o120000) { return Err("the skin contains a symbolic link".into()); }
        if entry.is_dir() { continue; }
        if entry.size() > remaining { return Err("the expanded skin is too large".into()); }
        let target = into.join(relative);
        std::fs::create_dir_all(target.parent().ok_or("the skin contains an invalid path")?).map_err(|e| e.to_string())?;
        let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
        let written = std::io::copy(&mut std::io::Read::take(&mut entry, remaining + 1), &mut out).map_err(|e| e.to_string())?;
        remaining = remaining.checked_sub(written).ok_or("the expanded skin is too large")?;
    }
    Ok(())
}

fn skin_root(folder: &Path) -> Result<PathBuf, String> {
    if crate::settings::looks_like_skin(folder) { return Ok(folder.to_path_buf()); }
    let mut pending = vec![folder.to_path_buf()];
    let mut found = None;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if !entry.file_type().map_err(|e| e.to_string())?.is_dir() { continue; }
            let path = entry.path();
            if crate::settings::looks_like_skin(&path) {
                if found.is_some() { return Err("the archive contains several skins; send one skin".into()); }
                found = Some(path);
            } else { pending.push(path); }
        }
    }
    found.ok_or_else(|| "the archive does not contain a skin".into())
}

pub(crate) fn replay_clock_rate(replay: &dossier_replay::Replay) -> f64 {
    if let Some(info) = &replay.score_info {
        for (acronym, default) in [("DT", 1.5), ("NC", 1.5), ("HT", 0.75), ("DC", 0.75)] {
            if let Some(m) = info.mod_named(acronym) {
                return m.number("speed_change", default).clamp(0.25, 4.0);
            }
        }
    }
    dossier_witness::overlay::clock_rate(replay.mods.raw())
}

fn replay_real_duration(replay: &Path) -> Option<Duration> {
    let bytes = std::fs::read(replay).ok()?;
    let replay = dossier_replay::Replay::parse(&bytes).ok()?;
    let ms = replay.duration_ms();
    (ms > 0).then(|| Duration::from_secs_f64((ms as f64 / 1000.0) / replay_clock_rate(&replay)))
}

pub(crate) fn verify_video_length(replay_real: Option<Duration>, drawn_ms: i64, sent_ms: i64) -> Result<(), String> {
    if sent_ms <= 0 {
        return Err("the rendered video has zero duration".to_owned());
    }
    if drawn_ms > 0 {
        let diff = (sent_ms - drawn_ms).abs();
        let tolerance = (((drawn_ms as f64) * 0.10).round() as i64).max(3_000);
        if diff > tolerance {
            return Err(format!("post-processing changed the video length ({drawn_ms} ms -> {sent_ms} ms)"));
        }
    }
    if let Some(replay_real) = replay_real {
        let replay_ms = replay_real.as_millis() as i64;
        if replay_ms >= 10_000 {
            let min_ms = ((replay_ms as f64) * 0.45).round() as i64;
            let max_ms = ((replay_ms as f64) * 2.5).round() as i64 + 30_000;
            if sent_ms < min_ms && replay_ms - sent_ms > 15_000 {
                return Err(format!("the rendered video ({sent_ms} ms) is much shorter than the replay ({replay_ms} ms)"));
            }
            if sent_ms > max_ms {
                return Err(format!("the rendered video ({sent_ms} ms) is much longer than the replay ({replay_ms} ms)"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_jobs_cannot_reach_the_worker_or_read_secrets_from_debug() {
        let setup = Setup {
            server: "https://example.net".into(), name: "test".into(), token: "worker-credential".into(),
            ffmpeg: PathBuf::new(), songs: vec![], own_songs: PathBuf::new(), gpu: false, cache_limit_mb: 1,
        };
        assert!(!format!("{setup:?}").contains(&setup.token));
        let run = Arc::new(AtomicBool::new(true));
        let mut job: bot::Job = serde_json::from_str(
            r#"{"id":"job","beatmap_md5":"m","settings":{"width":1280,"height":720,"fps":60}}"#,
        ).unwrap();
        for bad in ["../bad", "/absolute", "a/b", r"a\b"] {
            job.id = bad.to_owned();
            assert!(one(&setup, &job, &run, &mut |_| panic!("invalid jobs never start")).unwrap_err().contains("invalid job id"));
        }
    }

    #[test]
    fn the_remote_worker_has_a_fixed_render_budget() {
        assert_eq!(render_size(u32::MAX, u32::MAX), (3840, 2160));
        assert_eq!(render_size(1920, 1080), (1920, 1080));
        assert_eq!(render_size(0, 0), (640, 360));
        assert_eq!(crate::net::REPLAY_LIMIT, 32 * 1024 * 1024);
    }

    #[test]
    fn body_progress_does_not_imply_server_acceptance() {
        let mut events = Vec::new();
        let result = upload_with_progress(100, "test", &mut |event| { events.push(event); true }, |mut tell| {
            tell(25);
            tell(100);
            tell(100);
            Err(bot::Refused::Said("422".into()))
        });
        assert!(result.is_err());
        assert!(matches!(events.as_slice(), [
            Step::Sending { done: 25, .. }, Step::Sending { done: 100, .. },
            Step::Stage { key: "worker-confirm", .. }
        ]));
    }

    #[test]
    fn late_heartbeat_cannot_override_upload_response() {
        assert_eq!(job_outcome(Ok(()), true, "sending"), Ok(()));
        let rejected = Err("sending: 422".to_owned());
        assert_eq!(job_outcome(rejected.clone(), true, "sending"), rejected);
    }

    #[test]
    fn only_a_revoked_claim_replaces_a_render_error() {
        let stopped = Err("the render was stopped".to_owned());
        assert_eq!(job_outcome(stopped.clone(), true, "drawing"), Err(CLAIM_LOST.to_owned()));
        assert_eq!(job_outcome(stopped.clone(), false, "drawing"), stopped);
    }

    #[test]
    fn only_osu_s_own_avatars_are_fetched_for_the_leaderboard() {
        assert_eq!(avatar_of(""), None);
        assert_eq!(avatar_of("https://evil.example/a.png"), None);
        assert_eq!(avatar_of("http://a.ppy.sh/1"), None);
        let rivals = rivals_of(&[bot::JobRival { stable: None, standard: None, name: "kotofey".into(), score: 7, accuracy: Some(98.0), mods: "HD".into(), avatar: String::new() }]);
        assert_eq!((rivals[0].name.as_str(), rivals[0].score, rivals[0].avatar.is_none()), ("kotofey", 7, true));
    }

    fn skin_archive(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn skin_case(bytes: &[u8]) -> (PathBuf, bot::JobSkin) {
        use sha2::Digest;
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!("dossier-worker-skin-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        (root, bot::JobSkin { name: "Player skin".into(), hash: format!("{:x}", sha2::Sha256::digest(bytes)), size: bytes.len() as u64 })
    }

    #[test]
    fn worker_skin_is_verified_cached_and_found_in_a_nested_folder() {
        let mut picture = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut picture, 16, 16);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().unwrap().write_image_data(&[12, 34, 56, 255].repeat(256)).unwrap();
        }
        let bytes = skin_archive(&[("My skin/skin.ini", b"[General]\nName: Player\n[Colours]\nCombo1: 3,17,99"), ("My skin/cursor.png", &picture)]);
        let (root, mut skin) = skin_case(&bytes);
        skin.hash = skin.hash.to_uppercase();
        let loaded = prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(bytes.len() as u64) }).unwrap();
        assert_eq!(std::fs::read(loaded.join("cursor.png")).unwrap(), picture);
        assert_eq!(loaded.file_name().unwrap(), "My skin");
        assert_eq!(prepare_skin(&root, &skin, |_| panic!("verified skin should not be downloaded again")).unwrap(), loaded);
        let rendered_skin = dossier_produce::skin::from_folder(dossier_render::Skin::default(), &loaded, None);
        assert!((rendered_skin.combo_colours[0].red() - 3.0 / 255.0).abs() < 1e-6);
        assert!(rendered_skin.sprites.as_ref().unwrap().get(dossier_render::elements::Element::Cursor).is_some(), "the renderer must import the uploaded cursor");
        use sha2::Digest;
        skin.hash = format!("{:x}", md5::Md5::digest(&bytes));
        assert!(prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(bytes.len() as u64) }).unwrap().join("skin.ini").is_file());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn an_interrupted_skin_cache_is_replaced_and_failed_downloads_are_cleaned() {
        let bytes = skin_archive(&[("skin.ini", b"[General]")]);
        let (root, skin) = skin_case(&bytes);
        let stale = root.join(&skin.hash);
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("partial.png"), b"partial").unwrap();
        assert!(prepare_skin(&root, &skin, |path| { std::fs::write(path, b"partial").unwrap(); Err("disconnected".into()) }).is_err());
        assert!(!root.join(format!(".{}.part", skin.hash)).exists());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1, "failed imports leave only the previous cache");
        let loaded = prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(bytes.len() as u64) }).unwrap();
        assert!(loaded.join("skin.ini").is_file());
        assert!(!loaded.join("partial.png").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn incorrect_hash_size_and_archives_never_become_ready_skins() {
        for files in [vec![("../escaped", &b"bad"[..])], vec![("notes.txt", &b"not a skin"[..])], vec![("A/skin.ini", &b"A"[..]), ("B/skin.ini", &b"B"[..])]] {
            let bytes = skin_archive(&files);
            let (root, skin) = skin_case(&bytes);
            assert!(prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(bytes.len() as u64) }).is_err());
            assert!(!root.join(&skin.hash).exists());
            std::fs::remove_dir_all(root).unwrap();
        }
        let bytes = skin_archive(&[("skin.ini", b"[General]")]);
        let (root, mut skin) = skin_case(&bytes);
        skin.size += 1;
        assert!(prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(0) }).unwrap_err().contains("size"));
        skin.size = 0;
        skin.hash = "a".repeat(64);
        assert!(prepare_skin(&root, &skin, |path| { std::fs::write(path, &bytes).unwrap(); Ok(0) }).unwrap_err().contains("checksum"));
        skin.hash = "../abc".into();
        assert!(prepare_skin(&root, &skin, |_| panic!("invalid hashes must not reach the downloader")).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn job_play_merges_sts_hud_switches_with_defaults() {
        let base = bot::JobLook {
            width: 1920,
            height: 1080,
            fps: 60,
            music: 1.0,
            hitsounds: 1.0,
            play: None,
            pp_counter: None,
            strain_graph: None,
            leaderboard: None,
        };
        let default_play = job_play(&base);
        assert!(!default_play.map_sounds);
        assert!(!default_play.pp_counter);
        assert!(!default_play.strain_graph);
        assert!(default_play.leaderboard);

        let top_level = bot::JobLook {
            pp_counter: Some(true),
            strain_graph: Some(true),
            leaderboard: Some(false),
            play: Some(render::Play { pp_counter: false, strain_graph: false, leaderboard: true, ..render::Play::default() }),
            ..base
        };
        let merged = job_play(&top_level);
        assert!(merged.pp_counter);
        assert!(merged.strain_graph);
        assert!(!merged.leaderboard);
    }

    #[test]
    fn map_cache_indexes_entire_set_and_evicts_cold_sets_within_limit() {
        let root = std::env::temp_dir().join(format!("dossier-worker-map-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let make_set = |name: &str, osu_a: &str, osu_b: Option<&str>, pad: usize| -> (PathBuf, String, Option<String>) {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("a.osu"), osu_a).unwrap();
            let hash_a = crate::library::md5_hex(osu_a.as_bytes());
            let hash_b = osu_b.map(|text| {
                std::fs::write(dir.join("b.osu"), text).unwrap();
                crate::library::md5_hex(text.as_bytes())
            });
            std::fs::write(dir.join("audio.bin"), vec![0u8; pad]).unwrap();
            (dir, hash_a, hash_b)
        };

        let mut cache = MapCache::open(root.clone());
        let (dir_hot, hot_a, hot_b) = make_set("1 hot", "osu file format v14\n[Metadata]\nTitle:Hot\nVersion:A\n", Some("osu file format v14\n[Metadata]\nTitle:Hot\nVersion:B\n"), 2_000);
        let (dir_cold, cold_a, _) = make_set("2 cold", "osu file format v14\n[Metadata]\nTitle:Cold\nVersion:A\n", None, 2_000);
        let (dir_new, new_a, _) = make_set("3 new", "osu file format v14\n[Metadata]\nTitle:New\nVersion:A\n", None, 2_000);

        cache.record_folder(&dir_hot, 1_000, 10_000, true);
        // Simulate hot map being rendered repeatedly in a chat.
        assert_eq!(cache.lookup(&hot_b.as_ref().unwrap(), 1_010), Some(dir_hot.join("b.osu")));
        assert_eq!(cache.lookup(&hot_a, 1_020), Some(dir_hot.join("a.osu")));

        // Cold map rendered once slightly more recently than hot.
        cache.record_folder(&dir_cold, 1_500, 10_000, true);

        // Tight limit fits only 2 sets: adding dir_new must evict dir_cold and keep dir_hot (high hits) + dir_new (active).
        cache.record_folder(&dir_new, 1_600, 4_600, true);
        assert!(dir_hot.is_dir(), "frequently played chat set stays in cache");
        assert!(dir_new.is_dir(), "just-fetched active set stays in cache");
        assert!(!dir_cold.exists(), "one-off cold set is evicted to honour the disk limit");

        // Re-opening from disk preserves the manifest and fast lookup.
        let mut reopened = MapCache::open(root.clone());
        assert_eq!(reopened.lookup(&new_a, 1_700), Some(dir_new.join("a.osu")));
        assert_eq!(reopened.lookup(&cold_a, 1_700), None);

        // Even if the limit is smaller than a single set, the active set is never evicted mid-render.
        reopened.record_folder(&dir_new, 1_800, 100, true);
        assert!(dir_new.is_dir());
        assert!(!dir_hot.exists());

        // A pinned active set survives when a prefetched set trims the cache.
        let pinned_name = reopened.folder_name_of(&dir_new.join("a.osu")).expect("folder inside cache");
        assert_eq!(pinned_name, "3 new");
        reopened.pin(&pinned_name);
        let dir_pref = root.join("set-pref");
        std::fs::create_dir_all(&dir_pref).unwrap();
        std::fs::write(dir_pref.join("p.osu"), "osu file format v14\n[Metadata]\nTitle:Pref\n").unwrap();
        std::fs::write(dir_pref.join("blob.bin"), vec![1u8; 4000]).unwrap();
        reopened.record_folder(&dir_pref, 1_900, 100, false);
        assert!(dir_new.is_dir(), "pinned active beatmap folder must not be evicted by prefetch");
        reopened.unpin(&pinned_name);
        reopened.trim(100, Some("set-pref"));
        assert!(!dir_new.exists(), "unpinned folder becomes evictable again");

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn worker_stop_invalidates_a_freshly_started_token_without_race() {
        let token = start_run_token();
        assert!(token.load(Ordering::SeqCst));
        stop();
        assert!(!token.load(Ordering::SeqCst));
    }

    #[test]
    fn verify_video_length_accepts_valid_and_rejects_broken_renders() {
        assert!(verify_video_length(Some(Duration::from_secs(120)), 122_000, 122_100).is_ok());
        assert!(verify_video_length(Some(Duration::from_secs(120)), 120_000, 125_000).is_ok());
        assert!(verify_video_length(Some(Duration::from_secs(20)), 14_000, 14_000).is_ok());

        assert!(verify_video_length(Some(Duration::from_secs(60)), 60_000, 0).is_err());
        assert!(verify_video_length(Some(Duration::from_secs(120)), 120_000, 40_000).is_err());
        assert!(verify_video_length(Some(Duration::from_secs(180)), 30_000, 30_000).is_err());
        assert!(verify_video_length(Some(Duration::from_secs(60)), 250_000, 250_000).is_err());
    }

    #[test]
    fn replay_clock_rate_respects_legacy_and_lazer_mods() {
        use dossier_replay::{bits, GameMode, HitCounts, LazerMod, Mods, Replay, ScoreInfo, Setting};
        let mut replay = Replay {
            mode: GameMode::Standard,
            game_version: 20260101,
            beatmap_hash: String::new(),
            player: String::new(),
            replay_hash: String::new(),
            hits: HitCounts::default(),
            score: 0,
            max_combo: 0,
            perfect_combo: false,
            mods: Mods::default(),
            life_bar: String::new(),
            timestamp_ticks: 0,
            online_score_id: 0,
            target_practice_accuracy: None,
            frames: Vec::new(),
            rng_seed: None,
            score_info: None,
        };
        assert_eq!(replay_clock_rate(&replay), 1.0);
        replay.mods = Mods::new(bits::DOUBLE_TIME);
        assert_eq!(replay_clock_rate(&replay), 1.5);
        replay.mods = Mods::new(bits::HALF_TIME);
        assert_eq!(replay_clock_rate(&replay), 0.75);

        let mut dt = LazerMod::plain("DT");
        dt.settings.insert("speed_change".into(), Setting::Number(1.25));
        replay.score_info = Some(ScoreInfo { mods: vec![dt], ..ScoreInfo::default() });
        assert_eq!(replay_clock_rate(&replay), 1.25);
    }
}
