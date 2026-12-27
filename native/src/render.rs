use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use dossier_produce::{events, halt, locate, notes, render, scenery, video};

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    ReplayRead,
    MapOnDisk,
    Judged,
    Drawing { frames: u64, of: u64, left_seconds: f64 },
    Encoded,
    Saved(PathBuf, crate::videos::Probe),
    Stopped,
    Failed(String),
}

impl Step {
    pub fn is_last(&self) -> bool {
        matches!(self, Step::Saved(..) | Step::Stopped | Step::Failed(_))
    }
}

#[derive(Debug, Clone)]
pub struct Ask {
    pub replay: PathBuf,
    pub map: PathBuf,
    pub map_hash: String,
    pub ffmpeg: PathBuf,
    pub out: PathBuf,
    pub size: (u32, u32),
    pub fps: u32,
    pub crf: u32,
    pub max_bytes: Option<u64>,
    pub skin: Option<PathBuf>,
    pub music_level: f32,
    pub duck_music: bool,
    pub hitsound_level: f32,
    pub play: Play,
    pub rivals: Vec<dossier_render::Entry>,
    pub rivals_from: Option<RivalsFrom>,
    pub gpu: bool,
}

#[derive(Debug, Clone)]
pub struct RivalsFrom {
    pub server: String,
    pub token: String,
    pub device: String,
    pub from_chat: bool,
}

fn own_face(player: &str) -> Option<PathBuf> {
    let card = crate::osu_profile::load_player(player).or_else(|| crate::osu_profile::fetch(player).ok())?;
    crate::worker::avatar_of(&card.avatar_url)
}

const PACE_GAP_MS: f64 = 100.0;
const PACE_MOST: f64 = 1200.0;
const PACE_FRAMES: f64 = 30.0;
const STRAIN_SECTIONS: usize = 110;
const STRAIN_REACH: usize = 3;

pub(crate) fn pace_of(
    beatmap: &dossier_beatmap::Beatmap,
    state: &dossier_sim::GameState,
    replay: &dossier_replay::Replay,
) -> Vec<(f64, f32)> {
    use dossier_sim::Part;

    let Some(judge) = state.judge().filter(|_| beatmap.mode == 0) else {
        return Vec::new();
    };
    let played = state.objects_played();
    let mut events = judge.events().iter().filter(|event| event.object_index < played);
    let Some(first) = events.clone().next() else { return Vec::new() };
    let end = state.ending();
    let last = end.map_or_else(|| events.clone().next_back().unwrap().scored_ms, |e| e.time_ms);
    let rate = state.playback_rate().clamp(0.25, 4.0);
    let step = (PACE_GAP_MS * rate).max((last - first.scored_ms) / PACE_MOST);
    let mut next = first.scored_ms;
    let (mut tails, mut ticks) = (0u32, 0u32);
    let mut samples = Vec::new();
    // Sample at real judgements, and stop at the recorded end instead of
    // counting misses on the part of the map nobody played.
    for event in events.by_ref().take_while(|event| event.scored_ms <= last) {
        if event.result.is_miss() {
            match event.part {
                Part::SliderTail => tails += 1,
                Part::SliderTick | Part::SliderRepeat => ticks += 1,
                _ => {}
            }
        }
        let at = event.scored_ms;
        if at >= next && at < last && !event.part.is_bonus() {
            let seen = judge.state_at(at);
            if seen.counts.total_hits() > 0 {
                samples.push((at, seen, tails, ticks));
                next = at + step;
            }
        }
    }
    let final_state = end.map_or_else(|| judge.state_at(last), |end| end.score);
    samples.push((last, final_state, tails, ticks));
    let recorded = state.matches_recording(replay);
    let difficulty = dossier_assay::DifficultyProgress::new(beatmap, state.timeline());
    let threads = std::thread::available_parallelism().map_or(1, usize::from).clamp(1, 8);
    let share = samples.len().div_ceil(threads);
    let mut aims = vec![(0.0, 0.0); samples.len()];
    std::thread::scope(|scope| {
        let difficulty = &difficulty;
        for (part, out) in samples.chunks(share).zip(aims.chunks_mut(share)) {
            scope.spawn(move || {
                for (&(at, seen, tails, ticks), value) in part.iter().zip(out) {
                    let pp = if recorded && at == last {
                        crate::rating::recorded_pp(replay, &difficulty.after(played))
                    } else {
                        let count = (seen.counts.total_hits() as usize).min(played);
                        crate::rating::running_pp(replay, &difficulty.after(count), seen, tails, ticks)
                    };
                    *value = (at, pp as f32);
                }
            });
        }
    });
    let mut shown = chased(&aims, rate);
    if end.is_some() {
        // The fail animation freezes the HUD at this exact timestamp.
        shown.retain(|(at, _)| *at < last);
        shown.push(*aims.last().unwrap());
    }
    shown
}

fn chased(aims: &[(f64, f32)], rate: f64) -> Vec<(f64, f32)> {
    let frame = 1000.0 / PACE_FRAMES * rate;
    let settle = 360.0 * rate;
    let half_life = 1000.0 * f64::from(dossier_hud::RATE_HALF_LIFE) * rate;
    let mut out = Vec::new();
    let mut shown = 0.0;
    for (i, &(at, target)) in aims.iter().enumerate() {
        let gap = aims.get(i + 1).map_or(settle, |next| (next.0 - at).clamp(0.0, settle));
        if gap == 0.0 { continue; }
        // Never start drifting toward the next hit during a break. Bounded
        // samples per hit also keep very long gaps cheap.
        out.push((at, shown));
        let start = shown;
        for n in 1..=(gap / frame).ceil() as usize {
            let elapsed = (n as f64 * frame).min(gap);
            let remaining = 0.5f64.powf(elapsed / half_life) * (1.0 - (elapsed / settle).powi(3));
            shown = target + (start - target) * remaining as f32;
            if elapsed < gap || aims.get(i + 1).is_none_or(|next| at + elapsed < next.0) {
                out.push((at + elapsed, shown));
            }
        }
    }
    out
}

fn in_points_of_the_replay(mut rivals: Vec<dossier_render::Entry>, standardised: bool, objects: usize) -> Vec<dossier_render::Entry> {
    rivals.retain_mut(|rival| {
        rival.score = match (standardised, rival.standard, rival.stable) {
            (true, Some(score), _) | (false, _, Some(score)) => score,
            (false, Some(score), None) => classic_of(score, objects),
            // There is no inverse for an actual ScoreV1 total. In particular,
            // do not put tens of millions on a ScoreV2 or lazer board.
            (true, None, Some(_)) => return false,
            // Older workers supply only a single score in the requested scale.
            (_, None, None) => rival.score,
        };
        true
    });
    rivals
}
fn classic_of(standardised: u64, objects: usize) -> u64 {
    let objects = objects as f64;
    ((objects * objects * 32.57 + 100_000.0) * standardised as f64 / 1_000_000.0).round() as u64
}

pub(crate) fn strains_of(state: &dossier_sim::GameState) -> (Vec<f32>, (f64, f64)) {
    let objects = &state.timeline().objects;
    let (Some(first), Some(last)) = (objects.first(), objects.last()) else {
        return (Vec::new(), (0.0, 0.0));
    };
    let (from, to) = (first.start_ms, last.start_ms);
    let wide = (to - from).max(1.0) / STRAIN_SECTIONS as f64;
    let mut peaks = vec![0.0_f64; STRAIN_SECTIONS];
    let mut strain = 0.0_f64;
    for pair in objects.windows(2) {
        let gap = (pair[1].start_ms - pair[0].start_ms).max(20.0);
        let travel = (pair[1].pos.x - pair[0].pos.x).hypot(pair[1].pos.y - pair[0].pos.y);
        strain = strain * 0.25_f64.powf(gap / 1000.0) + (1.0 + travel / 120.0) * (120.0 / gap);
        let at = (((pair[1].start_ms - from) / wide) as usize).min(STRAIN_SECTIONS - 1);
        peaks[at] = peaks[at].max(strain);
    }
    let most = peaks.iter().copied().fold(0.0_f64, f64::max).max(0.0001);
    let smooth: Vec<f32> = (0..STRAIN_SECTIONS)
        .map(|at| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for near in at.saturating_sub(STRAIN_REACH)..(at + STRAIN_REACH + 1).min(STRAIN_SECTIONS) {
                let close = (STRAIN_REACH + 1 - near.abs_diff(at)) as f64;
                sum += peaks[near] * close;
                weight += close;
            }
            ((sum / weight / most).powf(1.15) as f32).clamp(0.0, 1.0)
        })
        .collect();
    (smooth, (from, to))
}

fn rivals_for(
    ask: &Ask, beatmap: &dossier_beatmap::Beatmap, player: &str, standardised: bool,
) -> Vec<dossier_render::Entry> {
    if !ask.play.hud || !ask.play.leaderboard {
        return Vec::new();
    }
    let usable = |board| {
        let mut rows = in_points_of_the_replay(board, standardised, beatmap.objects.len());
        rows.retain(|r| !r.name.trim().is_empty() && !r.name.trim().eq_ignore_ascii_case(player.trim()));
        rows
    };
    if !ask.rivals.is_empty() {
        return usable(ask.rivals.clone());
    }
    let (Some(from), Some(id)) = (&ask.rivals_from, beatmap.metadata.beatmap_id.filter(|id| *id > 0)) else {
        return Vec::new();
    };
    board_or_global(from.from_chat, |chat| {
        let board = crate::bot::map_rivals(&from.server, &from.token, &from.device, id as u64, chat)?;
        Ok(usable(crate::worker::rivals_of(&board)))
    })
}

fn board_or_global(
    chat: bool,
    mut fetch: impl FnMut(bool) -> Result<Vec<dossier_render::Entry>, crate::bot::Refused>,
) -> Vec<dossier_render::Entry> {
    match fetch(chat) {
        Ok(rows) if chat && rows.is_empty() => fetch(false).unwrap_or_default(),
        Ok(rows) => rows,
        Err(_) => Vec::new(),
    }
}
pub fn encoder_for(ffmpeg: &str, gpu: bool) -> video::Encoder {
    static FOUND: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, video::Encoder>>> = std::sync::OnceLock::new();
    if !gpu {
        return video::Encoder::Software;
    }
    let held = FOUND.get_or_init(Default::default);
    if let Some(known) = held.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).get(ffmpeg) {
        return *known;
    }
    let found = video::Encoder::found(ffmpeg);
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).insert(ffmpeg.to_owned(), found);
    found
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Play {
    pub hud: bool,
    pub cursor_grows: bool,
    pub hide_cursor: bool,
    pub dim: u32,
    pub blur: u32,
    pub map_sounds: bool,
    pub skin_sounds: bool,
    pub snaking: bool,
    pub hit_lighting: bool,
    pub cursor_trail: bool,
    pub key_overlay: bool,
    pub error_meter: bool,
    pub unstable_rate: bool,
    pub show_300: bool,
    pub storyboard: bool,
    pub map_video: bool,
    pub leaderboard: bool,
    pub pp_counter: bool,
    pub strain_graph: bool,
    pub cursor_size: u32,
    pub meter_size: u32,
}

impl Default for Play {
    fn default() -> Play {
        Play {
            hud: true,
            cursor_grows: false,
            hide_cursor: false,
            dim: 82,
            blur: 100,
            map_sounds: true,
            skin_sounds: true,
            snaking: false,
            hit_lighting: false,
            cursor_trail: true,
            key_overlay: true,
            error_meter: true,
            unstable_rate: true,
            show_300: true,
            storyboard: false,
            map_video: false,
            leaderboard: true,
            pp_counter: false,
            strain_graph: false,
            cursor_size: 100,
            meter_size: 100,
        }
    }
}

impl Play {
    pub fn of(settings: &crate::settings::Settings) -> Play {
        Play {
            hud: settings.hud,
            cursor_grows: settings.cursor_grows,
            hide_cursor: !settings.skin_cursor,
            dim: (settings.background_dim * 100.0).round() as u32,
            blur: (settings.background_blur * 100.0).round() as u32,
            map_sounds: settings.map_sounds,
            skin_sounds: settings.skin_sounds,
            snaking: settings.snaking,
            hit_lighting: settings.hit_lighting,
            cursor_trail: settings.cursor_trail,
            key_overlay: settings.key_overlay,
            error_meter: settings.error_meter,
            unstable_rate: settings.unstable_rate,
            show_300: settings.show_300,
            storyboard: settings.storyboard,
            map_video: settings.map_video,
            leaderboard: settings.video_leaderboard,
            pp_counter: settings.video_pp,
            strain_graph: settings.video_strains,
            cursor_size: settings.cursor_size,
            meter_size: settings.meter_size,
        }
    }

    pub fn dress(&self, skin: &mut dossier_render::Skin) {
        skin.cursor_expand = self.cursor_grows;
        skin.snake_in = self.snaking;
        skin.snake_out = self.snaking;
        skin.hit_lighting = self.hit_lighting;
        skin.cursor_trail = self.cursor_trail;
        skin.keypad = self.key_overlay;
        skin.error_bar = self.error_meter;
        skin.unstable_rate = self.unstable_rate;
        skin.show_300 = self.show_300;
        skin.cursor_scale = if self.hide_cursor { 0.0 } else { self.cursor_size.clamp(40, 200) as f32 / 100.0 };
        skin.meter_scale = self.meter_size.clamp(50, 300) as f32 / 100.0;
    }
}

pub fn verdicts(replay: &Path, map: &Path, map_hash: &str) -> Result<Vec<(f64, String)>, String> {
    let bytes = std::fs::read(replay).map_err(|e| e.to_string())?;
    let replay = dossier_replay::Replay::parse(&bytes).map_err(|e| e.to_string())?;
    let found = locate::load_map(map, map_hash)?;
    let beatmap = dossier_beatmap::Beatmap::parse(&found.text).map_err(|e| e.to_string())?;
    let state = dossier_sim::GameState::new(&beatmap, &replay);
    let Some(judge) = state.judge() else {
        return Ok(Vec::new());
    };
    Ok(judge
        .events()
        .iter()
        .filter(|event| event.result != dossier_sim::Judgement::Great)
        .map(|event| (event.time_ms, format!("{:?}", event.result)))
        .collect())
}

const HUD_FACES: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/VarelaRound-Regular.ttf"),
    include_bytes!("../../assets/fonts/Commissioner-Regular.ttf"),
    include_bytes!("../../assets/fonts/MPLUSRounded1c-Regular.ttf"),
    include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf"),
];

const HUD_WIDE_FACE: usize = 2;

fn hud_chain() -> dossier_render::Font {
    let mut faces = HUD_FACES.iter().enumerate().filter_map(|(at, bytes)| if at == HUD_WIDE_FACE { Some(dossier_render::Font::late(bytes)) } else { dossier_render::Font::from_bytes(bytes).ok() });
    let front = faces.next().expect("the HUD's first face is built into the application");
    faces.fold(front, |built, behind| built.behind(&behind))
}

pub fn hud_font() -> dossier_render::Font {
    static CHAIN: std::sync::OnceLock<dossier_render::Font> = std::sync::OnceLock::new();
    CHAIN.get_or_init(hud_chain).clone()
}

pub fn still(replay: &Path, map: &Path, map_hash: &str, skin_folder: Option<&Path>, hud: bool, at_ms: f64, size: (u32, u32)) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(replay).map_err(|e| e.to_string())?;
    let replay = dossier_replay::Replay::parse(&bytes).map_err(|e| e.to_string())?;
    let found = locate::load_map(map, map_hash)?;
    let beatmap = dossier_beatmap::Beatmap::parse(&found.text).map_err(|e| e.to_string())?;
    let state = dossier_sim::GameState::new(&beatmap, &replay);
    let mut skin = dossier_render::Skin::with_combo_colours(beatmap.combo_colours());
    skin = skin.with_font(hud_font());
    if let Some(folder) = skin_folder.filter(|folder| folder.is_dir()) {
        if let Some(icons) = crate::client_sounds::icons_ready(&crate::settings::Settings::load().sources) {
            skin = dossier_produce::skin::with_mod_icons(skin, &icons);
        }
        skin = dossier_produce::skin::from_folder(skin, folder, None);
    }
    let scene = dossier_render::Scene::new(&state, skin).signed_by(&replay);
    let scene = if hud { scene } else { scene.bare() };
    let frame = scene.frame(at_ms, &dossier_render::Layout::new(size.0, size.1));
    frame.encode_png().map_err(|e| e.to_string())
}

fn sample_pack(play: &Play, skin: Option<&Path>, map_samples: Option<&Path>, client: Option<&Path>, ffmpeg: &Path) -> dossier_audio::SamplePack {
    let pack = match skin.filter(|folder| play.skin_sounds && folder.is_dir()) {
        Some(folder) => {
            let pack = dossier_audio::SamplePack::load_with_ffmpeg(folder, ffmpeg);
            match client {
                Some(own) => pack.with_game_sounds_through(own, ffmpeg),
                None => pack,
            }
        }
        None => dossier_audio::SamplePack::default(),
    };
    match map_samples.filter(|_| play.map_sounds) {
        Some(folder) if play.skin_sounds => pack.with_beatmap_using(folder, ffmpeg).with_the_skin_before_the_map(),
        Some(folder) => pack.with_beatmap_using(folder, ffmpeg),
        None => pack,
    }
}

pub const SIZE: (u32, u32) = (1920, 1080);
pub const FPS: f64 = 60.0;

pub fn renders_dir() -> PathBuf {
    crate::sources::own_root().join("Renders")
}

pub fn file_name(player: &str, map_line: &str) -> String {
    let raw = format!("{player} - {map_line}");
    let clean: String = raw
        .chars()
        .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect();
    format!("{}.mp4", clean.trim())
}

pub fn stop() {
    halt::ask();
}

fn step_of(line: &str) -> Option<Step> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    match value.get("event")?.as_str()? {
        "progress" => Some(Step::Drawing {
            frames: value.get("frames")?.as_u64()?,
            of: value.get("of")?.as_u64()?,
            left_seconds: value.get("left_seconds")?.as_f64()?,
        }),
        "wrote" => Some(Step::Encoded),
        _ => None,
    }
}

pub fn run(ask: Ask) -> iced::Task<Step> {
    crate::ui::streamed(move |push| perform(ask, push))
}

static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CPU: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(100);
static RENDER_LOCK: std::sync::OnceLock<Mutex<()>> = std::sync::OnceLock::new();

fn render_lock() -> &'static Mutex<()> {
    RENDER_LOCK.get_or_init(Mutex::default)
}

struct BusyGuard;

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

struct ListenerGuard;

impl Drop for ListenerGuard {
    fn drop(&mut self) {
        events::unlisten();
        notes::unlisten();
        halt::clear();
    }
}

pub fn share_cpu(percent: u32) {
    CPU.store(percent.clamp(10, 100), std::sync::atomic::Ordering::SeqCst);
}

pub fn threads() -> (Option<usize>, Option<usize>) {
    threads_for(video::Encoder::Software)
}

pub fn threads_for(encoder: video::Encoder) -> (Option<usize>, Option<usize>) {
    threads_of(CPU.load(std::sync::atomic::Ordering::SeqCst), std::thread::available_parallelism().map_or(1, |n| n.get()), encoder != video::Encoder::Software)
}

pub fn threads_of(share: u32, cores: usize, hardware: bool) -> (Option<usize>, Option<usize>) {
    if share >= 100 {
        return (None, None);
    }
    let allowed = ((cores * share as usize + 50) / 100).clamp(1, cores.max(1));
    let draw = if hardware { allowed } else { allowed.div_ceil(2) };
    (Some(draw), Some(allowed.saturating_sub(draw).max(1)))
}

pub fn busy() -> bool {
    BUSY.load(std::sync::atomic::Ordering::SeqCst)
}

// Keep unfinished MP4s out of the library, including during a rescan.
fn staged_render<T>(target: &Path, encode: impl FnOnce(&Path) -> Result<T, String>) -> Result<(PathBuf, T), String> {
    let parent = target.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let dir = tempfile::Builder::new().prefix(".dossier-render-").tempdir_in(parent).map_err(|e| e.to_string())?;
    let mut staged = tempfile::Builder::new().suffix(".mp4").tempfile_in(dir.path()).map_err(|e| e.to_string())?.into_temp_path();
    let media = encode(&staged)?;
    let stem = target.file_stem().ok_or("Missing video name")?.to_string_lossy();
    for n in 1..=10_000 {
        let out = if n == 1 { target.to_owned() } else { target.with_file_name(format!("{stem} ({n}).mp4")) };
        // Claim the name at publication time, even if another render just finished.
        match staged.persist_noclobber(&out) {
            Ok(()) => return Ok((out, media)),
            Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => staged = error.path,
            Err(error) => return Err(error.error.to_string()),
        }
    }
    Err("No free video name".to_owned())
}

pub fn perform(ask: Ask, push: &mut dyn FnMut(Step) -> bool) {
    let _lock = render_lock().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    perform_locked(ask, push);
}

pub fn try_perform(ask: Ask, push: &mut dyn FnMut(Step) -> bool) -> bool {
    let _lock = match render_lock().try_lock() {
        Ok(guard) => guard,
        Err(std::sync::TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(std::sync::TryLockError::WouldBlock) => return false,
    };
    perform_locked(ask, push);
    true
}

fn perform_locked(mut ask: Ask, push: &mut dyn FnMut(Step) -> bool) {
    BUSY.store(true, std::sync::atomic::Ordering::SeqCst);
    let _busy = BusyGuard;
    let (tell, heard) = std::sync::mpsc::channel::<Step>();
    let worker = std::thread::spawn(move || {
        halt::clear();
        let _cleanup = ListenerGuard;
        let sink = Mutex::new(tell.clone());
        events::listen(move |line| {
            if let Some(step) = step_of(line) {
                let _ = sink.lock().unwrap_or_else(std::sync::PoisonError::into_inner).send(step);
            }
        });
        notes::listen(|_| {});
        let target = ask.out.clone();
        let outcome = staged_render(&target, |path| {
            ask.out = path.to_owned();
            draw(&ask, &tell)?;
            let media = crate::videos::probe(&ask.ffmpeg, path)
                .ok_or("Could not read the rendered video's duration and dimensions")?;
            if halt::asked() { return Err("Render stopped".into()); }
            Ok(media)
        });
        let last = match outcome {
            Ok((path, media)) => Step::Saved(path, media),
            Err(why) if halt::was_it(&why) || halt::asked() => Step::Stopped,
            Err(why) => Step::Failed(why),
        };
        let _ = tell.send(last);
    });
    forward(heard, push);
    let _ = worker.join();
}

const EVERY: Duration = Duration::from_millis(120);

fn forward(heard: Receiver<Step>, push: &mut dyn FnMut(Step) -> bool) {
    let mut said = Instant::now() - EVERY;
    let mut held: Option<Step> = None;
    loop {
        match heard.recv_timeout(Duration::from_millis(60)) {
            Ok(step @ Step::Drawing { .. }) => {
                if said.elapsed() >= EVERY {
                    said = Instant::now();
                    held = None;
                    if !push(step) {
                        return;
                    }
                } else {
                    held = Some(step);
                }
            }
            Ok(step) => {
                if let Some(frame) = held.take() {
                    if !push(frame) {
                        return;
                    }
                }
                let last = step.is_last();
                if !push(step) || last {
                    return;
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if let Some(step) = held.take() {
                    said = Instant::now();
                    if !push(step) {
                        return;
                    }
                }
            }
            Err(_) => return,
        }
    }
}

fn draw(ask: &Ask, tell: &Sender<Step>) -> Result<PathBuf, String> {
    let bytes = std::fs::read(&ask.replay).map_err(|e| e.to_string())?;
    let replay = dossier_replay::Replay::parse(&bytes).map_err(|e| e.to_string())?;
    let _ = tell.send(Step::ReplayRead);

    let found = locate::load_map(&ask.map, &ask.map_hash)?;
    let beatmap = dossier_beatmap::Beatmap::parse(&found.text).map_err(|e| e.to_string())?;
    let _ = tell.send(Step::MapOnDisk);

    if replay.mode == dossier_replay::GameMode::Mania {
        return draw_mania(ask, tell, &replay, &beatmap, &found);
    }

    let state = dossier_sim::GameState::new(&beatmap, &replay);
    let _ = tell.send(Step::Judged);
    let mut skin = dossier_render::Skin::with_combo_colours(beatmap.combo_colours());
    skin = skin.with_font(hud_font());
    if let Some(folder) = ask.skin.as_ref().filter(|folder| folder.is_dir()) {
        if let Some(icons) = crate::client_sounds::icons_ready(&crate::settings::Settings::load().sources) {
            skin = dossier_produce::skin::with_mod_icons(skin, &icons);
        }
        skin = dossier_produce::skin::from_folder(skin, folder, None);
    }
    ask.play.dress(&mut skin);
    let layering = skin.sprites.as_ref().is_none_or(|s| s.ini().layered_hit_sounds);

    let scratch_dir = tempfile::Builder::new()
        .prefix("dossier-native-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let scratch = scratch_dir.path().to_path_buf();
    if let Some(dir) = ask.out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let ffmpeg = ask.ffmpeg.display().to_string();

    let encoder = encoder_for(&ffmpeg, ask.gpu);
    let (draw, code) = threads_for(encoder);
    let settings = video::Settings {
        encoder,
        out: ask.out.clone(),
        fps: ask.fps as f64,
        size: ask.size,
        from_ms: None,
        to_ms: None,
        ffmpeg: ffmpeg.clone(),
        crf: ask.crf,
        max_bytes: ask.max_bytes,
        preset: "medium".to_owned(),
        music_level: ask.music_level,
        duck_music: ask.duck_music,
        hitsound_level: ask.hitsound_level,
        threads: draw,
        encoder_threads: code,
        audio: locate::extract_audio(&found.origin, &beatmap.audio_filename, &scratch),
        video: None,
        hitsounds: None,
        events: events::Events::wanted(true),
        slow_at_ms: None,
        slow_focus: None,
    };
    let (strains, span_ms) = if ask.play.hud && ask.play.strain_graph {
        strains_of(&state)
    } else {
        (Vec::new(), (0.0, 0.0))
    };
    let standardised = state.score_track().is_some_and(|track| track.standardised());
    let rivals = rivals_for(ask, &beatmap, &replay.player, standardised);
    let avatar = if rivals.is_empty() { None } else { own_face(replay.player.trim()) };
    let job = render::Job {
        state: &state,
        beatmap: &beatmap,
        replay: &replay,
        map_text: &found.text,
        origin: &found.origin,
        skin,
        leaderboard: dossier_render::Leaderboard {
            rivals,
            player: replay.player.clone(),
            avatar,
            pace: if ask.play.hud && ask.play.pp_counter { pace_of(&beatmap, &state, &replay) } else { Vec::new() },
            strains,
            span_ms,
            ..dossier_render::Leaderboard::default()
        },
        bare: !ask.play.hud,
        layering,
        behind: scenery::Behind {
            background: true,
            storyboard: ask.play.storyboard,
            video: ask.play.map_video,
            dim: Some(ask.play.dim.min(100)),
            blur: Some(ask.play.blur.min(100)),
            ffmpeg: &ffmpeg,
            size: SIZE,
            at_ms: None,
            scratch: Some(&scratch),
        },
        settings,
    };

    let kit = dossier_audio::Kit::by_name("click").unwrap_or_else(dossier_audio::Kit::plain);
    let from_map = scratch.join("map-samples");
    let map_samples = ask.play.map_sounds
        && std::fs::create_dir_all(&from_map).is_ok()
        && locate::extract_samples(&found.origin, &from_map, &ffmpeg) > 0;
    let client = crate::client_sounds::ready(&crate::settings::Settings::load().sources);
    let samples = sample_pack(&ask.play, ask.skin.as_deref(), map_samples.then_some(from_map.as_path()), client.as_deref(), &ask.ffmpeg);
    let sounds = |plan: &video::Plan| -> Option<PathBuf> {
        let track = dossier_produce::hitsounds::build(
            &state,
            &beatmap,
            |map_ms| plan.video_time_of(map_ms),
            plan.video_seconds,
            kit,
            samples.clone(),
            layering,
        );
        if track.is_empty() {
            return None;
        }
        let path = scratch.join("hitsounds.pcm");
        std::fs::write(&path, track.to_pcm()).ok()?;
        Some(path)
    };

    render::render(job, &sounds)
}

fn draw_mania(ask: &Ask, tell: &Sender<Step>, replay: &dossier_replay::Replay, beatmap: &dossier_beatmap::Beatmap, found: &locate::FoundMap) -> Result<PathBuf, String> {
    let scratch_dir = tempfile::Builder::new()
        .prefix("dossier-native-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let scratch = scratch_dir.path().to_path_buf();
    if let Some(dir) = ask.out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = tell.send(Step::Judged);
    let ffmpeg = ask.ffmpeg.display().to_string();
    let encoder = encoder_for(&ffmpeg, ask.gpu);
    let (draw, code) = threads_for(encoder);
    let settings = video::Settings {
        encoder,
        out: ask.out.clone(),
        fps: ask.fps as f64,
        size: ask.size,
        from_ms: None,
        to_ms: None,
        ffmpeg: ffmpeg.clone(),
        crf: ask.crf,
        max_bytes: ask.max_bytes,
        preset: "medium".to_owned(),
        music_level: ask.music_level,
        duck_music: ask.duck_music,
        hitsound_level: ask.hitsound_level,
        threads: draw,
        encoder_threads: code,
        audio: locate::extract_audio(&found.origin, &beatmap.audio_filename, &scratch),
        video: None,
        hitsounds: None,
        events: events::Events::wanted(true),
        slow_at_ms: None,
        slow_focus: None,
    };
    let job = render::ManiaJob {
        beatmap,
        replay,
        origin: &found.origin,
        font: Some(hud_font()),
        behind: scenery::Behind {
            background: true,
            storyboard: false,
            video: false,
            dim: Some(ask.play.dim.min(100)),
            blur: Some(ask.play.blur.min(100)),
            ffmpeg: &ffmpeg,
            size: ask.size,
            at_ms: None,
            scratch: Some(&scratch),
        },
        settings,
    };
    render::render_mania(job)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_video_counter_climbs_towards_the_reached_pp_as_the_overlay_does() {
        let aims = [(0.0, 0.0), (250.0, 10.0), (500.0, 40.0), (750.0, 40.0)];
        let seen = chased(&aims, 1.0);
        assert_eq!(seen[0].1, 0.0);
        assert!(seen.windows(2).all(|pair| pair[1].1 >= pair[0].1 - 0.001), "a rising play never drops");
        let at = |ms: f64| seen.iter().find(|point| point.0 >= ms).map(|point| point.1).unwrap();
        assert!(at(300.0) > 0.0 && at(300.0) < 10.0, "it does not jump: {}", at(300.0));
        assert!((seen[seen.len() - 1].1 - 40.0).abs() < 0.5, "and arrives");
        let faster = chased(&aims, 1.5);
        assert!(faster.len() < seen.len(), "double time spends less map time per second of video");
    }

    #[test]
    fn a_last_pp_change_settles_exactly_and_never_anticipates_a_hit_after_a_break() {
        let board = dossier_render::Leaderboard {
            pace: chased(&[(100.0, 100.0), (460.0, 220.0), (30_000.0, 15.0)], 1.0),
            ..Default::default()
        };
        assert!(board.pace.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert_eq!(board.pp_at(99.0), Some(0.0));
        assert_eq!(board.pp_at(460.0), Some(100.0));
        assert_eq!(board.pp_at(29_999.0), Some(220.0));
        assert_eq!(board.pp_at(30_000.0), Some(220.0));
        assert_eq!(board.pp_at(30_360.0), Some(15.0));
        assert!(board.pace.len() < 45);
    }

    #[test]
    fn video_pp_finishes_on_the_same_value_as_the_card_including_a_failed_play() {
        use dossier_replay::{HitCounts, Replay};
        let map = dossier_beatmap::Beatmap::parse(
            "osu file format v14\n[General]\nMode:0\n[Difficulty]\nOverallDifficulty:7\n[HitObjects]\n\
            232,183,15,1,0\n232,183,76,1,0\n232,183,193,1,0\n232,183,276,1,0\n232,183,356,1,0\n232,183,470,1,0\n"
        ).unwrap();
        let mut replay = Replay::parse(include_bytes!("../tests/fixtures/witness.osr")).unwrap();
        for hits in [3, 6] {
            replay.hits = HitCounts { count_300: hits, ..Default::default() };
            replay.max_combo = hits;
            replay.score = 0;
            let state = dossier_sim::GameState::new(&map, &replay);
            let target = crate::rating::standard(&map, state.timeline(), &replay);
            let pace = pace_of(&map, &state, &replay);
            let &(at, shown) = pace.last().unwrap();
            assert!(target.pp > 0.0);
            assert_eq!(shown, target.pp as f32);
            assert!(pace.windows(2).all(|pair| pair[0].0 < pair[1].0));
            if hits == 3 {
                assert_eq!(at, state.ending().unwrap().time_ms);
            } else {
                assert!(at <= 830.0);
            }
        }
    }

    #[test]
    fn every_rival_is_shown_in_the_points_of_the_replay() {
        let rival = |stable: Option<u64>, standard: Option<u64>, score: u64| dossier_render::Entry { name: "a".into(), score, stable, standard, accuracy: None, mods: String::new(), avatar: None, cover: None };
        let scores = |standardised: bool, entry: dossier_render::Entry| in_points_of_the_replay(vec![entry], standardised, 1000)[0].score;
        assert_eq!(scores(true, rival(Some(9_000_000), Some(950_000), 9_000_000)), 950_000, "a lazer replay reads the million scale");
        assert_eq!(scores(false, rival(Some(9_000_000), Some(950_000), 9_000_000)), 9_000_000, "a stable replay reads stable points");
        assert_eq!(scores(false, rival(None, Some(1_000_000), 1_000_000)), classic_of(1_000_000, 1000), "a chat's stored score is converted");
        assert_eq!(classic_of(1_000_000, 1000), 32_670_000);
        assert_eq!(scores(true, rival(None, None, 500)), 500, "an old answer is taken as it is");
        let v1_only = rival(Some(49_000_000), None, 49_000_000);
        assert!(in_points_of_the_replay(vec![v1_only], true, 1000).is_empty());
    }

    #[test]
    fn only_a_successfully_read_empty_chat_board_falls_back_to_global() {
        let global = dossier_render::Leaderboard::parse("rival\t1234", "self").rivals;
        let mut asked = vec![];
        let found = board_or_global(true, |chat| {
            asked.push(chat);
            Ok(if chat { vec![] } else { global.clone() })
        });
        assert_eq!(asked, [true, false]);
        assert_eq!(found, global);

        for (chat, answer) in [
            (false, Ok(vec![])), (true, Ok(global.clone())), (true, Err(crate::bot::Refused::NotThere))
        ] {
            asked.clear();
            let found = board_or_global(chat, |query| {
                asked.push(query);
                answer.clone()
            });
            assert_eq!(asked, [chat]);
            assert_eq!(found, answer.unwrap_or_default());
        }
    }

    #[test]
    fn untouched_settings_draw_what_the_engine_draws_on_its_own() {
        assert_eq!(Play::of(&crate::settings::Settings::default()), Play::default());
        let plain = dossier_render::Skin::default();
        let mut dressed = dossier_render::Skin::default();
        Play::default().dress(&mut dressed);
        assert_eq!(
            (dressed.snake_in, dressed.snake_out, dressed.hit_lighting, dressed.cursor_trail, dressed.keypad, dressed.error_bar, dressed.unstable_rate, dressed.show_300, dressed.cursor_expand),
            (plain.snake_in, plain.snake_out, plain.hit_lighting, plain.cursor_trail, plain.keypad, plain.error_bar, plain.unstable_rate, plain.show_300, plain.cursor_expand),
            "a farm render would look different from before"
        );
        assert_eq!((dressed.cursor_scale, dressed.meter_scale), (plain.cursor_scale, plain.meter_scale));
    }

    #[test]
    fn every_switch_reaches_the_skin() {
        let mut settings = crate::settings::Settings::default();
        for effect in crate::settings::Effect::ALL {
            settings.set_effect(effect, !settings.effect(effect));
        }
        settings.cursor_size = 150;
        settings.meter_size = 200;
        let play = Play::of(&settings);
        let mut skin = dossier_render::Skin::default();
        play.dress(&mut skin);
        assert!(skin.snake_in && skin.snake_out && skin.hit_lighting);
        assert!(!skin.cursor_trail && !skin.keypad && !skin.error_bar && !skin.unstable_rate && !skin.show_300);
        assert!(play.storyboard && play.map_video && play.pp_counter && play.strain_graph && !play.leaderboard);
        assert_eq!((skin.cursor_scale, skin.meter_scale), (1.5, 2.0));
    }

    #[test]
    fn a_share_of_the_processor_leaves_the_rest_alone() {
        assert_eq!(threads_of(100, 8, false), (None, None));
        assert_eq!(threads_of(50, 8, false), (Some(2), Some(2)));
        assert_eq!(threads_of(25, 12, false), (Some(2), Some(1)));
        assert_eq!(threads_of(75, 16, false), (Some(6), Some(6)));
        assert_eq!(threads_of(25, 2, false), (Some(1), Some(1)));
        assert_eq!(threads_of(75, 1, false), (Some(1), Some(1)));
        assert_eq!(threads_of(100, 8, true), (None, None));
        assert_eq!(threads_of(50, 8, true), (Some(4), Some(1)));
    }

    #[test]
    fn progress_lines_become_steps() {
        assert_eq!(
            step_of(r#"{"event":"progress","frames":4512,"of":7280,"per_second":341.0,"left_seconds":18.2}"#),
            Some(Step::Drawing { frames: 4512, of: 7280, left_seconds: 18.2 })
        );
        assert_eq!(step_of(r#"{"event":"wrote","path":"a.mp4","bytes":10}"#), Some(Step::Encoded));
        assert_eq!(step_of(r#"{"event":"video","width":1920,"height":1080,"seconds":231.4}"#), None);
        assert_eq!(step_of("not json"), None);
    }

    fn folder_of_sounds(name: &str, leaves: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dossier-native-sounds-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let frames: Vec<u8> = (0..480i16).flat_map(|n| (n * 40).to_le_bytes()).collect();
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + frames.len() as u32).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&96_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(frames.len() as u32).to_le_bytes());
        wav.extend_from_slice(&frames);
        for leaf in leaves {
            std::fs::write(dir.join(leaf), &wav).expect("a sound");
        }
        dir
    }

    #[test]
    fn without_the_maps_sounds_its_hitsounds_are_played_by_the_skin() {
        use dossier_audio::{Found, SampleSet, Voice};
        let skin = folder_of_sounds("skin", &["soft-hitwhistle.wav", "drum-hitclap.wav"]);
        let map = folder_of_sounds("map", &["soft-hitwhistle3.wav", "normal-hitfinish3.wav"]);
        let both = Play::default();
        let map_only = Play { skin_sounds: false, ..Play::default() };
        let skin_only = Play { map_sounds: false, ..Play::default() };
        let neither = Play { map_sounds: false, skin_sounds: false, ..Play::default() };

        let pack = sample_pack(&both, Some(&skin), Some(&map), None, Path::new("ffmpeg"));
        assert_eq!(pack.trace(SampleSet::Soft, Voice::Whistle, 3), Found::SkinPlain, "with both switched on the skin's voice comes first");
        assert_eq!(pack.trace(SampleSet::Drum, Voice::Clap, 3), Found::SkinPlain);
        assert_eq!(pack.trace(SampleSet::Normal, Voice::Finish, 3), Found::Beatmap(3), "what the skin has not got is still the map's");

        let pack = sample_pack(&map_only, Some(&skin), Some(&map), None, Path::new("ffmpeg"));
        assert_eq!(pack.trace(SampleSet::Soft, Voice::Whistle, 3), Found::Beatmap(3));

        let pack = sample_pack(&skin_only, Some(&skin), Some(&map), None, Path::new("ffmpeg"));
        assert_eq!(pack.trace(SampleSet::Soft, Voice::Whistle, 3), Found::SkinPlain, "the map's whistle is still heard, in the skin's voice");
        assert_eq!(pack.trace(SampleSet::Drum, Voice::Clap, 1), Found::SkinPlain);

        let pack = sample_pack(&neither, Some(&skin), Some(&map), None, Path::new("ffmpeg"));
        assert_eq!(pack.trace(SampleSet::Soft, Voice::Whistle, 3), Found::Synthesised);

        let _ = std::fs::remove_dir_all(&skin);
        let _ = std::fs::remove_dir_all(&map);
    }

    #[test]
    fn the_hud_font_travels_inside_the_application() {
        let font = hud_font();
        assert_eq!(font.faces(), HUD_FACES.len());
        assert!(font.width("1984", 24.0) > 0.0);
        assert!(font.width("Съешь", 24.0) > 0.0, "no width for Cyrillic");
        assert!(font.width("結界", 24.0) > 0.0, "no width for a CJK title");
    }

    #[test]
    fn the_wide_hud_face_is_parsed_only_for_a_character_the_other_faces_lack() {
        let font = hud_chain();
        assert_eq!(font.faces(), HUD_FACES.len());
        assert_eq!(font.parsed_faces(), HUD_FACES.len() - 1, "the wide face waits");
        for usual in ["NaumRedlo 1,234,567 99.52% 1984x", "Съешь ещё этих булок", "xi - Blue Zenith [FOUR DIMENSIONS] +HDDT", "7.25 ~ 180bpm (4:32) <A&B> #1 @ 50% × …"] {
            assert!(font.width(usual, 24.0) > 0.0);
            assert_eq!(font.parsed_faces(), HUD_FACES.len() - 1, "{usual:?} woke the wide face");
        }
        assert!(font.width("結界", 24.0) > 0.0);
        assert_eq!(font.parsed_faces(), HUD_FACES.len(), "a CJK title is the wide face's work");
    }

    #[test]
    fn a_file_name_keeps_the_player_and_the_map_and_nothing_the_disk_rejects() {
        assert_eq!(file_name("Naum", "xi — Blue Zenith [FOUR DIMENSIONS]"), "Naum - xi — Blue Zenith [FOUR DIMENSIONS].mp4");
        assert_eq!(file_name("a/b", "c: d?"), "a_b - c_ d_.mp4");
    }

    #[test]
    fn failed_render_keeps_existing_video_and_cleans_only_its_own_output() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("saved.mp4");
        std::fs::write(&target, b"saved").unwrap();
        for partial in [false, true] {
            let result = staged_render(&target, |path| {
                if partial { std::fs::write(path, b"partial").unwrap(); }
                Err::<(), _>("stopped".into())
            });
            assert!(result.is_err());
            assert_eq!(std::fs::read(&target).unwrap(), b"saved");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn simultaneous_render_names_never_overwrite_another_video() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join(file_name("A/B", "Song [Hard]"));
        let same = dir.path().join(file_name("A:B", "Song [Hard]"));
        let (last, ()) = staged_render(&target, |path| {
            std::fs::write(path, b"last").unwrap();
            staged_render(&same, |other| Ok(std::fs::write(other, b"first").unwrap()))?;
            Ok(())
        }).unwrap();
        assert_eq!(last, dir.path().join("A_B - Song [Hard] (2).mp4"));
        assert_eq!(std::fs::read(target).unwrap(), b"first");
        assert_eq!(std::fs::read(last).unwrap(), b"last");
    }
}
