use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use dossier_produce::{locate, scenery};

pub const SIZE: (u32, u32) = (960, 540);
pub const FPS: f64 = 60.0;
pub const EASE: Duration = Duration::from_millis(700);

#[derive(Debug, Default)]
pub struct Control {
    preview: Option<crate::render::Play>,
    stop: AtomicBool,
    paused: AtomicBool,
    suspended: AtomicBool,
    settled: AtomicBool,
    seek: Mutex<Option<f64>>,
    wanted: Mutex<bool>,
    knock: std::sync::Condvar,
}

fn ease(k: f64) -> f64 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

impl Control {
    pub fn preview(play: crate::render::Play) -> Self {
        Self { preview: Some(play), ..Self::default() }
    }

    fn size(&self) -> (u32, u32) {
        if self.preview.is_some() { (640, 360) } else { SIZE }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
        self.request();
    }

    pub fn pause(&self, paused: bool) {
        self.paused.store(paused, Ordering::SeqCst);
        self.request();
    }

    pub fn suspend(&self, suspended: bool) {
        self.suspended.store(suspended, Ordering::SeqCst);
        self.request();
    }

    pub fn suspended(&self) -> bool {
        self.suspended.load(Ordering::SeqCst)
    }

    pub fn paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }

    pub fn seek_by(&self, delta_ms: f64) {
        let mut seek = self.seek.lock().expect("the seek");
        *seek = Some(seek.unwrap_or(0.0) + delta_ms);
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    pub fn settled(&self) -> bool {
        self.settled.load(Ordering::SeqCst)
    }

    pub fn request(&self) {
        *self.wanted.lock().expect("the request") = true;
        self.knock.notify_one();
    }

    fn await_request(&self) -> bool {
        let mut wanted = self.wanted.lock().expect("the request");
        while !*wanted && !self.stopped() {
            wanted = self.knock.wait(wanted).expect("the request");
        }
        std::mem::replace(&mut *wanted, false)
    }

    fn take_seek(&self) -> Option<f64> {
        self.seek.lock().expect("the seek").take()
    }
}

#[derive(Debug, Clone)]
pub enum Frame {
    Picture { frame: crate::film::Frame, at_ms: f64, from_ms: f64, to_ms: f64 },
    Failed(String),
    Ended,
}

#[derive(Debug, Clone)]
pub struct Ask {
    pub replay: PathBuf,
    pub map: PathBuf,
    pub map_hash: String,
    pub skin: Option<PathBuf>,
    pub start: f64,
    pub once: bool,
}

pub fn play(ask: Ask, control: Arc<Control>) -> iced::Task<Frame> {
    crate::ui::streamed(move |push| {
        if let Err(why) = run(&ask, &control, push) {
            push(Frame::Failed(why));
        }
    })
}

// Keep only the most recent decoded skin. Sprites and mod icons are Arc-backed.
// The map palette matters when the skin does not define its own combo colours.
fn replay_skin(base: dossier_render::Skin, folder: &std::path::Path) -> dossier_render::Skin {
    struct Cached {
        folder: PathBuf,
        modified: Option<std::time::SystemTime>,
        loaded: Instant,
        palette: Vec<[u8; 4]>,
        skin: dossier_render::Skin,
    }
    static LAST: Mutex<Option<Cached>> = Mutex::new(None);
    let palette: Vec<_> = base.combo_colours.iter().map(|c| {
        let c = c.to_color_u8();
        [c.red(), c.green(), c.blue(), c.alpha()]
    }).collect();
    let modified = folder.metadata().and_then(|m| m.modified()).ok();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = last.as_ref().filter(|hit| {
        hit.folder == folder && hit.modified == modified && hit.loaded.elapsed() < Duration::from_secs(60)
            && hit.palette == palette
    }) {
        return hit.skin.clone();
    }
    let skin = dossier_produce::skin::from_folder(base, folder, None);
    *last = Some(Cached { folder: folder.into(), modified, loaded: Instant::now(), palette, skin: skin.clone() });
    skin
}

fn run(ask: &Ask, control: &Control, push: &mut dyn FnMut(Frame) -> bool) -> Result<(), String> {
    if control.stopped() { return Ok(()); }
    let bytes = std::fs::read(&ask.replay).map_err(|e| e.to_string())?;
    let replay = dossier_replay::Replay::parse(&bytes).map_err(|e| e.to_string())?;
    if control.stopped() { return Ok(()); }
    let found = locate::load_map(&ask.map, &ask.map_hash)?;
    let beatmap = dossier_beatmap::Beatmap::parse(&found.text).map_err(|e| e.to_string())?;
    if replay.mode == dossier_replay::GameMode::Mania {
        return run_mania(&replay, &beatmap, &found.origin, (ask.start, ask.once), control, push);
    }
    if control.stopped() { return Ok(()); }
    let state = dossier_sim::GameState::new(&beatmap, &replay);

    let mut skin = dossier_render::Skin::with_combo_colours(beatmap.combo_colours());
    skin = skin.with_font(crate::render::hud_font());
    if let Some(folder) = ask.skin.as_ref().filter(|folder| folder.is_dir()) {
        if control.stopped() { return Ok(()); }
        skin = replay_skin(skin, folder);
    }
    if let Some(play) = control.preview {
        play.dress(&mut skin);
    }
    if control.stopped() { return Ok(()); }
    let layering = skin.sprites.as_ref().is_none_or(|s| s.ini().layered_hit_sounds);
    let scene = dossier_render::Scene::new(&state, skin).signed_by(&replay);
    let scene = match control.preview {
        Some(play) if play.hud => {
            let (strains, span_ms) = if play.strain_graph { crate::render::strains_of(&state) } else { Default::default() };
            scene.with_leaderboard(dossier_render::Leaderboard {
                player: replay.player.clone(),
                pace: if play.pp_counter { crate::render::pace_of(&found.text, &state, replay.mods.raw()) } else { Vec::new() },
                strains, span_ms, ..Default::default()
            })
        }
        _ => scene.bare(),
    };
    let fired = dossier_produce::hitsounds::sounded(&state, &beatmap, layering);
    let behind = scenery::Behind {
        background: true,
        storyboard: control.preview.is_some_and(|p| p.storyboard),
        video: false,
        dim: control.preview.map(|p| p.dim.min(100)),
        blur: control.preview.map(|p| p.blur.min(100)),
        ffmpeg: "",
        size: control.size(),
        at_ms: None,
        scratch: None,
    };
    if control.stopped() { return Ok(()); }
    let scene = scenery::dress(scene, &behind, &beatmap, (&found.text, &found.origin), &fired);
    let layout = dossier_render::Layout::new(control.size().0, control.size().1);

    let (from_ms, to_ms) = state.span_ms();
    roll(control, push, (from_ms, to_ms), state.playback_rate(), (ask.start, ask.once), |at_ms| scene.frame(at_ms, &layout))
}

fn run_mania(replay: &dossier_replay::Replay, beatmap: &dossier_beatmap::Beatmap, origin: &locate::Origin, reach: (f64, bool), control: &Control, push: &mut dyn FnMut(Frame) -> bool) -> Result<(), String> {
    let judged = dossier_produce::render::judge_mania(beatmap, replay)?;
    let behind = scenery::Behind {
        background: true,
        storyboard: false,
        video: false,
        dim: control.preview.map(|p| p.dim.min(100)),
        blur: control.preview.map(|p| p.blur.min(100)),
        ffmpeg: "",
        size: control.size(),
        at_ms: None,
        scratch: None,
    };
    let background = scenery::backdrop(&behind, beatmap, origin, &dossier_render::Skin::default());
    let scene = dossier_render::mania::Mania::new(&judged.playback, &judged.judge, judged.trace.as_deref())
        .with_font(crate::render::hud_font())
        .over(background);
    let scene = if control.preview.is_some_and(|p| p.hud) { scene } else { scene.bare() };
    let layout = dossier_render::Layout::new(control.size().0, control.size().1);
    let span = scene.span_ms();
    roll(control, push, span, judged.playback.clock_rate(), reach, |at_ms| {
        let mut pixmap = dossier_render::Pixmap::new(control.size().0, control.size().1).expect("a live frame has a size");
        dossier_render::Picture::draw_into(&scene, &mut pixmap, at_ms, &layout, None);
        pixmap
    })
}

fn roll(control: &Control, push: &mut dyn FnMut(Frame) -> bool, (from_ms, to_ms): (f64, f64), rate: f64, (start, once): (f64, bool), draw: impl Fn(f64) -> dossier_render::Pixmap) -> Result<(), String> {
    let rate = rate.max(0.01);
    let step = Duration::from_secs_f64(1.0 / FPS);
    let mut at_ms = from_ms + (to_ms - from_ms) * start.clamp(0.0, 1.0);
    let mut tick = Instant::now();
    let mut speed = 1.0f64;
    let mut eased_since: Option<(Instant, f64, bool)> = None;
    let mut was_paused = false;
    let mut first = true;
    let mut drawn: Option<Instant> = None;
    let reel = crate::film::reel();
    loop {
        if control.stopped() {
            return Ok(());
        }
        let suspended = control.suspended();
        let asked = first || control.await_request();
        first = false;
        if control.stopped() {
            return Ok(());
        }
        if suspended || control.suspended() {
            tick = Instant::now();
            if control.suspended() {
                continue;
            }
        }
        if let Some(delta) = control.take_seek() {
            at_ms = (at_ms + delta).clamp(from_ms, to_ms);
        }
        let paused = control.paused();
        if paused != was_paused {
            eased_since = Some((Instant::now(), speed, paused));
            was_paused = paused;
            control.settled.store(false, Ordering::SeqCst);
        }
        if let Some((since, from_speed, to_pause)) = eased_since {
            let k = ease(since.elapsed().as_secs_f64() / EASE.as_secs_f64());
            let target = if to_pause { 0.0 } else { 1.0 };
            speed = from_speed + (target - from_speed) * k;
            if k >= 1.0 {
                eased_since = None;
                speed = target;
            }
        }
        let now = Instant::now();
        at_ms += now.duration_since(tick).as_secs_f64() * 1000.0 * rate * speed;
        tick = now;
        if at_ms > to_ms {
            if once {
                push(Frame::Ended);
                return Ok(());
            }
            at_ms = from_ms;
        }
        if speed <= 0.0 {
            control.settled.store(true, Ordering::SeqCst);
            continue;
        }
        // Settings already pace requests from the UI clock. A second limiter drops
        // the next request whenever the timer fires a little early.
        if !asked || control.preview.is_none() && drawn.is_some_and(|at| now.duration_since(at) < step.mul_f64(0.9)) {
            continue;
        }
        drawn = Some(now);
        let pixmap = draw(at_ms);
        let rgba = pixmap.take();
        let frame = crate::film::Frame::new(reel, control.size().0, control.size().1, rgba);
        if !push(Frame::Picture { frame, at_ms, from_ms, to_ms }) {
            return Ok(());
        }
    }
}

pub fn trace(replay: &std::path::Path) -> Vec<(f64, f32, f32)> {
    let Ok(bytes) = std::fs::read(replay) else {
        return Vec::new();
    };
    let Ok(parsed) = dossier_replay::Replay::parse(&bytes) else {
        return Vec::new();
    };
    if parsed.mode != dossier_replay::GameMode::Standard {
        return Vec::new();
    }
    parsed
        .frames
        .iter()
        .filter(|f| f.time_ms >= 0)
        .map(|f| (f.time_ms as f64, f.x, f.y))
        .collect()
}

const DIM: [(f32, f32); 5] = [(0.0, 0.96), (0.28, 0.4), (0.5, 0.4), (0.7, 0.93), (1.0, 0.99)];

pub fn dim_at(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    for pair in DIM.windows(2) {
        let ((t0, a0), (t1, a1)) = (pair[0], pair[1]);
        if t <= t1 {
            let k = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
            let soft = k * k * (3.0 - 2.0 * k);
            return a0 + (a1 - a0) * soft;
        }
    }
    DIM[DIM.len() - 1].1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires an installed local osu! replay and its map"]
    fn settings_preview_draws_local_replay_with_and_without_hud() {
        let library = crate::library::read(&[crate::sources::own().unwrap()]);
        let entry = library.entries.iter().find(|e| e.mania.is_none() && e.map.is_some()).expect("local standard replay");
        let ask = Ask {
            replay: entry.path.clone(),
            map: entry.map.as_ref().unwrap().file.clone(),
            map_hash: entry.map_hash.clone(),
            skin: None,
            start: 0.35,
            once: false,
        };
        let draw = |hud| {
            let control = Control::preview(crate::render::Play { hud, ..Default::default() });
            let mut first = None;
            let mut times = Vec::new();
            let mut started = Instant::now();
            run(&ask, &control, &mut |picture| {
                if let Frame::Picture { frame, .. } = picture {
                    assert_eq!(frame.bytes(), 640 * 360 * 4);
                    if first.is_some() {
                        times.push(started.elapsed());
                        if times.len() == 30 { return false; }
                    }
                    started = Instant::now();
                    control.request();
                    if first.is_some() { return true; }
                    let iced::widget::image::Handle::Rgba { pixels, .. } = frame.still() else { panic!("no pixels") };
                    first = Some(pixels);
                    return true;
                }
                false
            }).unwrap();
            times.sort();
            eprintln!("HUD={hud} median {:?}, p95 {:?}", times[15], times[28]);
            first.unwrap()
        };
        let bare = draw(false);
        let hud = draw(true);
        assert!(bare.iter().zip(hud.iter()).filter(|(a, b)| a != b).count() > 500);
    }

    #[test]
    fn suspended_renderer_waits_for_resume_and_stop_wakes_the_worker() {
        let control = Arc::new(Control::default());
        control.suspend(true);
        let worker_control = control.clone();
        let (sent, received) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || roll(&worker_control, &mut |frame| sent.send(frame).is_ok(), (0.0, 60_000.0), 1.0, (0.0, false), |_| dossier_render::Pixmap::new(SIZE.0, SIZE.1).unwrap()));
        assert!(received.recv_timeout(Duration::from_millis(100)).is_err());
        control.request();
        assert!(received.recv_timeout(Duration::from_millis(100)).is_err(), "even queued frame requests must not render in the tray");
        control.suspend(false);
        let Frame::Picture { at_ms, .. } = received.recv_timeout(Duration::from_secs(2)).unwrap() else { panic!("a frame"); };
        assert!(at_ms < 100.0, "time in the tray must not advance playback: {at_ms}");
        assert!(received.recv_timeout(Duration::from_millis(100)).is_err(), "no rendering without a new request");
        control.stop();
        worker.join().unwrap().unwrap();
    }

    #[test]
    fn resting_lowers_the_journal_shade_without_losing_the_bottom_edge() {
        for curve in [dim_at as fn(f32) -> f32, crate::main_screen::dim_at] {
            let awake = crate::ui::SceneShade { alpha: 1.0, rest: 0.0, curve };
            let resting = crate::ui::SceneShade { alpha: 1.0, rest: 1.0, curve };
            let midway = crate::ui::SceneShade { alpha: 1.0, rest: 0.5, curve };
            assert!((awake.at(0.7) - curve(0.7)).abs() < 0.001);
            assert!(resting.at(0.72) < midway.at(0.72) && midway.at(0.72) < awake.at(0.72));
            assert_eq!(resting.at(1.0), awake.at(1.0));
            assert_eq!(resting.at(0.0), awake.at(0.0));
        }
    }
}
