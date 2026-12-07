use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use dossier_replay::{GameMode, HitCounts, Mods, Replay, ReplayFrame};

use super::Stage;

pub const SIZE_SPLIT: (u32, u32) = (640, 360);
pub const SIZE_FOCUS: (u32, u32) = (960, 540);

#[derive(Debug, Clone)]
pub struct RenderedFrame {
    pub beatmap: i64,
    pub player: i64,
    pub round: u32,
    pub time_ms: i64,
    pub frame: crate::film::Frame,
}

#[derive(Clone)]
pub struct RenderRequest {
    pub stage: Arc<Stage>,
    pub beatmap: i64,
    pub player: i64,
    pub player_name: String,
    pub round: u32,
    pub mods: Mods,
    pub time_ms: i64,
    pub frame_count: usize,
    pub frames: Option<Vec<ReplayFrame>>,
    pub size: (u32, u32),
}

fn synthetic_replay(player_name: &str, mods: Mods, frames: Vec<ReplayFrame>) -> Replay {
    Replay {
        mode: GameMode::Standard,
        game_version: 20240101,
        beatmap_hash: String::new(),
        player: player_name.to_owned(),
        replay_hash: String::new(),
        hits: HitCounts::default(),
        score: 0,
        max_combo: 0,
        perfect_combo: false,
        mods,
        life_bar: String::new(),
        timestamp_ticks: 0,
        online_score_id: 0,
        target_practice_accuracy: None,
        frames,
        rng_seed: None,
        score_info: None,
    }
}

fn sim_mods(mods: Mods) -> Mods {
    Mods::new(mods.raw() | dossier_replay::bits::NO_FAIL)
}

fn build_scene<'a>(
    stage: &'a Stage,
    game: &'a dossier_sim::GameState,
    replay: &Replay,
    frames: &[ReplayFrame],
    size: (u32, u32),
) -> dossier_render::Scene<'a> {
    let mut scene = dossier_render::Scene::new(game, stage.render_skin.clone()).signed_by(replay);
    if let Some(bg) = stage.backdrop_for(size) {
        scene = scene.with_backdrop((**bg).clone());
    }
    let first_obj_ms = stage.timeline(Mods::new(0)).objects.first().map_or(0.0, |o| o.start_ms);
    let joined_late = frames.first().is_some_and(|f| (f.time_ms as f64) > first_obj_ms + 500.0);
    if joined_late {
        scene = scene.bare();
    }
    scene
}

pub fn render_once(
    stage: &Stage,
    player_name: &str,
    mods: Mods,
    frames: &[ReplayFrame],
    time_ms: f64,
    size: (u32, u32),
) -> crate::film::Frame {
    let replay = synthetic_replay(player_name, mods, frames.to_vec());
    let game = dossier_sim::GameState::with_mods(&stage.map, &replay, sim_mods(mods));
    let scene = build_scene(stage, &game, &replay, frames, size);
    let layout = dossier_render::Layout::new(size.0, size.1);
    let pixmap = scene.frame(time_ms, &layout);
    crate::film::Frame::new(crate::film::reel(), size.0, size.1, pixmap.take())
}

struct Shared {
    stop: AtomicBool,
    pending: Mutex<Option<RenderRequest>>,
    knock: Condvar,
    latest: Mutex<Option<RenderedFrame>>,
    sent_count: Mutex<((i64, i64, u32, u32), usize)>,
}

struct SideWorker {
    shared: Arc<Shared>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SideWorker {
    fn spawn() -> Self {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            pending: Mutex::new(None),
            knock: Condvar::new(),
            latest: Mutex::new(None),
            sent_count: Mutex::new(((0, 0, 0, 0), 0)),
        });
        let worker_shared = shared.clone();
        let handle = std::thread::Builder::new()
            .name("dossier-duel-watch".into())
            .spawn(move || run_worker(worker_shared))
            .ok();
        Self { shared, handle }
    }

    fn needs_frames(&self, key: (i64, i64, u32, u32), count: usize) -> bool {
        let held = self.shared.sent_count.lock().expect("duel watch sent_count");
        held.0 != key || count > held.1
    }

    fn push(&self, request: RenderRequest) {
        if request.frames.is_some() {
            let mut held = self.shared.sent_count.lock().expect("duel watch sent_count");
            *held = ((request.beatmap, request.player, request.round, request.mods.raw()), request.frame_count);
        }
        let mut pending = self.shared.pending.lock().expect("duel watch pending");
        let kept_frames = pending.as_mut().and_then(|old| old.frames.take());
        let mut next = request;
        if next.frames.is_none() {
            next.frames = kept_frames;
        }
        *pending = Some(next);
        self.shared.knock.notify_one();
    }

    fn latest(&self) -> Option<RenderedFrame> {
        self.shared.latest.lock().expect("duel watch latest").clone()
    }

    fn clear(&self) {
        *self.shared.pending.lock().expect("duel watch pending") = None;
        *self.shared.latest.lock().expect("duel watch latest") = None;
        *self.shared.sent_count.lock().expect("duel watch sent_count") = ((0, 0, 0, 0), 0);
    }
}

impl Drop for SideWorker {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        self.shared.knock.notify_one();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn wait_request(shared: &Shared) -> Option<RenderRequest> {
    let mut pending = shared.pending.lock().expect("duel watch pending");
    loop {
        if shared.stop.load(Ordering::SeqCst) {
            return None;
        }
        if let Some(req) = pending.take() {
            return Some(req);
        }
        pending = shared.knock.wait(pending).expect("duel watch pending");
    }
}

fn run_worker(shared: Arc<Shared>) {
    let reel = crate::film::reel();
    let mut cached_frames: Vec<ReplayFrame> = Vec::new();
    let mut cached_key: (i64, i64, u32, u32) = (0, 0, 0, 0);
    let mut next_req = wait_request(&shared);

    while let Some(mut req) = next_req {
        let key = (req.beatmap, req.player, req.round, req.mods.raw());
        if key != cached_key {
            cached_frames.clear();
            cached_key = key;
        }
        if let Some(fresh) = req.frames.take() {
            cached_frames = fresh;
        }
        if cached_frames.is_empty() {
            next_req = wait_request(&shared);
            continue;
        }
        let stage = req.stage.clone();
        let scene_size = req.size;
        let has_backdrop = stage.backdrop_for(scene_size).is_some();
        let replay = synthetic_replay(&req.player_name, req.mods, cached_frames.clone());
        let game = dossier_sim::GameState::with_mods(&stage.map, &replay, sim_mods(req.mods));
        let scene = build_scene(&stage, &game, &replay, &cached_frames, scene_size);
        let mut drawn_key = (req.time_ms.wrapping_sub(1), req.size);
        let mut current = req;
        loop {
            if drawn_key != (current.time_ms, current.size) {
                let layout = dossier_render::Layout::new(current.size.0, current.size.1);
                let pixmap = scene.frame(current.time_ms as f64, &layout);
                let frame = crate::film::Frame::new(reel, current.size.0, current.size.1, pixmap.take());
                *shared.latest.lock().expect("duel watch latest") = Some(RenderedFrame {
                    beatmap: current.beatmap,
                    player: current.player,
                    round: current.round,
                    time_ms: current.time_ms,
                    frame,
                });
                drawn_key = (current.time_ms, current.size);
            }
            let Some(incoming) = wait_request(&shared) else {
                return;
            };
            let inc_key = (incoming.beatmap, incoming.player, incoming.round, incoming.mods.raw());
            let backdrop_now = incoming.stage.backdrop_for(incoming.size).is_some();
            let backdrop_resized = backdrop_now && incoming.size != scene_size;
            if inc_key != cached_key || incoming.frames.is_some() || backdrop_now != has_backdrop || backdrop_resized {
                next_req = Some(incoming);
                break;
            }
            current = incoming;
        }
    }
}

pub struct LiveEngine {
    sides: [SideWorker; 2],
}

impl LiveEngine {
    pub fn new() -> Self {
        Self { sides: [SideWorker::spawn(), SideWorker::spawn()] }
    }

    pub fn needs_frames(&self, side: usize, key: (i64, i64, u32, u32), count: usize) -> bool {
        self.sides.get(side).is_some_and(|w| w.needs_frames(key, count))
    }

    pub fn push(&self, side: usize, request: RenderRequest) {
        if let Some(worker) = self.sides.get(side) {
            worker.push(request);
        }
    }

    pub fn latest(&self, side: usize) -> Option<RenderedFrame> {
        self.sides.get(side).and_then(SideWorker::latest)
    }

    pub fn clear(&self) {
        for worker in &self.sides {
            worker.clear();
        }
    }
}
