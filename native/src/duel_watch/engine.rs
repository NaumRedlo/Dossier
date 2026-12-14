use std::sync::{Arc, Condvar, Mutex};

use dossier_replay::{GameMode, HitCounts, Mods, Replay, ReplayFrame};

use super::Stage;

pub const SIZE_SPLIT: (u32, u32) = (800, 450);
pub const SIZE_FOCUS: (u32, u32) = (1280, 720);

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
    size: (u32, u32),
) -> dossier_render::Scene<'a> {
    let mut scene = dossier_render::Scene::new(game, stage.render_skin.clone()).signed_by(replay);
    if let Some(bg) = stage.backdrop_for(size) {
        scene = scene.with_backdrop((**bg).clone());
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
    let scene = build_scene(stage, &game, &replay, size);
    let layout = dossier_render::Layout::new(size.0, size.1);
    let pixmap = scene.frame(time_ms, &layout);
    crate::film::Frame::new(crate::film::reel(), size.0, size.1, pixmap.take())
}

type StreamKey = (i64, i64, u32, u32);

impl RenderRequest {
    fn key(&self) -> StreamKey {
        (self.beatmap, self.player, self.round, self.mods.raw())
    }
}

#[derive(Default)]
struct State {
    stop: bool,
    generation: u64,
    pending: Option<RenderRequest>,
    latest: Option<RenderedFrame>,
    sent_count: Option<(StreamKey, usize)>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    knock: Condvar,
}

impl Shared {
    fn publish(&self, generation: u64, frame: RenderedFrame) {
        let mut state = self.state.lock().expect("duel watch");
        if !state.stop && state.generation == generation {
            state.latest = Some(frame);
        }
    }
}

struct SideWorker {
    shared: Arc<Shared>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl SideWorker {
    fn spawn() -> Self {
        let shared = Arc::new(Shared::default());
        let worker_shared = shared.clone();
        let handle = std::thread::Builder::new()
            .name("dossier-duel-watch".into())
            .spawn(move || run_worker(worker_shared))
            .ok();
        Self { shared, handle }
    }

    fn needs_frames(&self, key: (i64, i64, u32, u32), count: usize) -> bool {
        let state = self.shared.state.lock().expect("duel watch");
        state.sent_count != Some((key, count))
    }

    fn push(&self, mut request: RenderRequest) {
        let mut state = self.shared.state.lock().expect("duel watch");
        if request.frames.is_some() {
            state.sent_count = Some((request.key(), request.frame_count));
        } else if let Some(old) = state.pending.take().filter(|old| old.key() == request.key()) {
            request.frames = old.frames;
        }
        state.pending = Some(request);
        self.shared.knock.notify_one();
    }

    fn latest(&self) -> Option<RenderedFrame> {
        self.shared.state.lock().expect("duel watch").latest.clone()
    }

    fn clear(&self) {
        let mut state = self.shared.state.lock().expect("duel watch");
        state.generation = state.generation.wrapping_add(1);
        state.pending = None;
        state.latest = None;
        state.sent_count = None;
    }
}

impl Drop for SideWorker {
    fn drop(&mut self) {
        // Change the wait predicate under the same lock as Condvar::wait.
        // Release it before joining so the worker can observe shutdown.
        self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).stop = true;
        self.shared.knock.notify_one();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn wait_request(shared: &Shared) -> Option<(u64, RenderRequest)> {
    let mut state = shared.state.lock().expect("duel watch");
    while !state.stop {
        if let Some(req) = state.pending.take() {
            return Some((state.generation, req));
        }
        state = shared.knock.wait(state).expect("duel watch");
    }
    None
}

fn run_worker(shared: Arc<Shared>) {
    let reel = crate::film::reel();
    let mut cached_frames: Vec<ReplayFrame> = Vec::new();
    let mut cached_key = None;
    let mut next_req = wait_request(&shared);

    while let Some((generation, mut req)) = next_req {
        let key = Some((generation, req.key()));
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
        let scene = build_scene(&stage, &game, &replay, scene_size);
        let mut drawn_key = (req.time_ms.wrapping_sub(1), req.size);
        let mut current = req;
        loop {
            if drawn_key != (current.time_ms, current.size) {
                let layout = dossier_render::Layout::new(current.size.0, current.size.1);
                let pixmap = scene.frame(current.time_ms as f64, &layout);
                let frame = crate::film::Frame::new(reel, current.size.0, current.size.1, pixmap.take());
                shared.publish(generation, RenderedFrame {
                    beatmap: current.beatmap,
                    player: current.player,
                    round: current.round,
                    time_ms: current.time_ms,
                    frame,
                });
                drawn_key = (current.time_ms, current.size);
            }
            let Some((incoming_generation, incoming)) = wait_request(&shared) else {
                return;
            };
            let inc_key = Some((incoming_generation, incoming.key()));
            let backdrop_now = incoming.stage.backdrop_for(incoming.size).is_some();
            let backdrop_resized = backdrop_now && incoming.size != scene_size;
            if inc_key != cached_key || incoming.frames.is_some() || backdrop_now != has_backdrop || backdrop_resized {
                next_req = Some((incoming_generation, incoming));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clearing_a_view_rejects_an_in_flight_frame() {
        let side = SideWorker::spawn();
        let frame = RenderedFrame {
            beatmap: 7, player: 12, round: 1, time_ms: 20,
            frame: crate::film::Frame::new(crate::film::reel(), 1, 1, vec![255; 4]),
        };
        side.clear();
        side.shared.publish(0, frame.clone());
        assert!(side.latest().is_none());
        side.shared.publish(1, frame);
        assert!(side.latest().is_some());
    }

    #[test]
    fn closing_an_idle_watch_always_wakes_both_workers() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for _ in 0..32 {
                let engine = LiveEngine::new();
                std::thread::yield_now();
                drop(engine);
            }
            tx.send(()).unwrap();
        });
        rx.recv_timeout(std::time::Duration::from_secs(5)).expect("watch workers stopped");
    }
}
