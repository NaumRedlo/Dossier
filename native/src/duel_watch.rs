pub mod engine;
mod skin;
pub mod sound;

pub use engine::RenderedFrame;

use std::io::Read;
use std::sync::OnceLock;
use dossier_render::elements::Element as Part;
use std::sync::Arc;

use dossier_replay::{bits, Mods};
use dossier_sim::{TimedKind, TimedObject, Timeline};
use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{column, container, row, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Theme};

use crate::duels::Running;
use crate::duels_screen::{bold, fa, player_face, slab_faded, strong, words, Message, State, SIDE_A, SIDE_B};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, FAINT, INK, MUTED};
use crate::ui;

const TRAIL: usize = 60;
const FILE_LIMIT: u64 = 8 * 1024 * 1024;
const HIT_FADE_MS: f64 = 150.0;
const LEAD_FULL: f64 = 100_000.0;
const SPINNER_REACH: f64 = 180.0;
pub const MAX_SYNC_GAP_MS: i64 = 8_000;
const SYNC_STALL_MS: i64 = 1_500;
const FRAME_RADIUS: f32 = 12.0;

const CURSOR: Color = theme::GRADE_S;
const BODY: Color = Color::from_rgb(0.07, 0.05, 0.06);
const GROUND: Color = Color::from_rgb(0.035, 0.022, 0.03);

pub struct Backdrops {
    pub split: Arc<dossier_render::Pixmap>,
    pub focus: Arc<dossier_render::Pixmap>,
}

pub struct Stage {
    pub beatmap: i64,
    pub map: Arc<dossier_beatmap::Beatmap>,
    timelines: [OnceLock<Timeline>; 6],
    skin: skin::Skin,
    pub render_skin: dossier_render::Skin,
    pub backdrop: OnceLock<Option<Backdrops>>,
    colours: Vec<usize>,
    last_ends: Vec<f64>,
    combos: Vec<u32>,
    pub length_ms: f64,
    pub audio: OnceLock<std::path::PathBuf>,
    pub sounds: dossier_audio::SamplePack,
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Stage({}, {} objects)", self.beatmap, self.map.objects.len())
    }
}

impl Stage {
    pub fn read(beatmap: i64, text: &str) -> Option<Stage> {
        let parsed = dossier_beatmap::Beatmap::parse(text).ok()?;
        if parsed.mode != 0 || parsed.objects.is_empty() {
            return None;
        }
        let plain = Timeline::build(&parsed, Mods::new(0));
        let mut colour = 0usize;
        let mut colours = Vec::with_capacity(plain.objects.len());
        let mut last_ends = Vec::with_capacity(plain.objects.len());
        let mut length_ms = 0.0f64;
        let mut combos = Vec::with_capacity(plain.objects.len());
        let mut number = 0;
        let mut after_spinner = true;
        for object in &plain.objects {
            number = if object.new_combo || after_spinner { 1 } else { number + 1 };
            after_spinner = object.is_spinner();
            combos.push(number);
            if number == 1 && object.index > 0 { colour += 1; }
            colours.push(colour);
            length_ms = length_ms.max(object.end_ms);
            last_ends.push(length_ms);
        }
        let timelines: [OnceLock<Timeline>; 6] = std::array::from_fn(|_| OnceLock::new());
        timelines[0].set(plain).ok()?;
        let skin = skin::Skin::load(&parsed, None);
        let render_skin = dossier_render::Skin::with_combo_colours(parsed.combo_colours())
            .with_font(crate::render::hud_font());
        Some(Stage {
            beatmap,
            map: Arc::new(parsed),
            timelines,
            skin,
            render_skin,
            backdrop: OnceLock::new(),
            combos,
            colours,
            last_ends,
            length_ms,
            audio: OnceLock::new(),
            sounds: dossier_audio::SamplePack::default(),
        })
    }

    pub fn with_skin(mut self, folder: Option<&std::path::Path>) -> Self {
        if let Some(folder) = folder {
            self.skin = skin::Skin::load(&self.map, Some(folder));
            if folder.is_dir() {
                self.render_skin = dossier_produce::skin::from_folder(self.render_skin, folder, None);
            }
        }
        if let (Some(folder), Some(ffmpeg)) = (folder, crate::checks::ffmpeg_on_path()) {
            self.sounds = dossier_audio::SamplePack::load_with_ffmpeg(folder, &ffmpeg);
        }
        self
    }

    pub fn backdrop_for(&self, size: (u32, u32)) -> Option<&Arc<dossier_render::Pixmap>> {
        let pair = self.backdrop.get()?.as_ref()?;
        if size == engine::SIZE_FOCUS {
            Some(&pair.focus)
        } else if size == engine::SIZE_SPLIT {
            Some(&pair.split)
        } else {
            None
        }
    }

    pub fn timeline(&self, mods: Mods) -> &Timeline {
        let difficulty = if mods.contains(bits::EASY) { 1 } else if mods.contains(bits::HARD_ROCK) { 2 } else { 0 };
        let mirror = mods.contains(bits::MIRROR);
        self.timelines[difficulty + 3 * usize::from(mirror)].get_or_init(|| {
            let mut tuning = dossier_sim::Tuning::default();
            tuning.reflect.along = mirror;
            Timeline::tuned(&self.map, mods, tuning)
        })
    }
}

fn fits(text: &str, beatmap: i64) -> bool {
    text.trim_start_matches('\u{feff}').starts_with("osu file format")
        && text.lines().find_map(|line| line.strip_prefix("BeatmapID:")).is_none_or(|said| said.trim().parse::<i64>().ok() == Some(beatmap))
}

fn osu_text(beatmap: i64) -> Option<String> {
    let root = crate::sources::own_root().join("cache");
    let path = root.join("duel-maps").join(format!("{beatmap}.osu"));
    for known in [path.clone(), root.join("balance-maps").join(format!("{beatmap}-latest.osu"))] {
        if let Ok(text) = std::fs::read_to_string(&known) {
            if fits(&text, beatmap) {
                return Some(text);
            }
        }
    }
    let client = crate::bot::client().ok()?;
    for address in [format!("https://osu.direct/api/osu/{beatmap}")] {
        let Some(response) = crate::desk::mirror_get(&client, &address) else { continue };
        if !response.status().is_success() {
            continue;
        }
        let mut text = String::new();
        if response.take(FILE_LIMIT).read_to_string(&mut text).is_err() || !fits(&text, beatmap) {
            continue;
        }
        if let Some(folder) = path.parent() {
            let part = path.with_extension("part");
            if std::fs::create_dir_all(folder).is_ok() && std::fs::write(&part, &text).is_ok() {
                let _ = std::fs::rename(&part, &path);
            }
        }
        return Some(text);
    }
    None
}

pub fn stage(beatmap: i64) -> Option<Stage> {
    Stage::read(beatmap, &osu_text(beatmap)?)
}

pub fn load_music(stage: &std::sync::Weak<Stage>, set: i64) {
    let Some(archive) = crate::preview::archive(set) else { return };
    let Some(stage) = stage.upgrade() else { return };
    let origin = dossier_produce::locate::Origin::Archive(archive);
    let make_bg = |size| {
        let behind = dossier_produce::scenery::Behind {
            background: true,
            storyboard: false,
            video: false,
            dim: Some(72),
            blur: None,
            ffmpeg: "",
            size,
            at_ms: None,
            scratch: None,
        };
        dossier_produce::scenery::backdrop(&behind, &stage.map, &origin, &stage.render_skin).map(Arc::new)
    };
    let backdrops = make_bg(engine::SIZE_SPLIT)
        .zip(make_bg(engine::SIZE_FOCUS))
        .map(|(split, focus)| Backdrops { split, focus });
    let _ = stage.backdrop.set(backdrops);
    let folder = crate::sources::own_root().join("cache").join("duel-maps").join(format!("audio-{}", stage.beatmap));
    if std::fs::create_dir_all(&folder).is_ok() {
        if let Some(path) = dossier_produce::locate::extract_audio(&origin, &stage.map.audio_filename, &folder) {
            let _ = stage.audio.set(path);
        }
    }
}

struct Field {
    trail: Vec<(f32, f32)>,
    colour: Color,
    progress: Option<f32>,
    alpha: f32,
    stage: Option<Arc<Stage>>,
    time: Option<f64>,
    mods: Mods,
    note: Option<(String, Option<String>)>,
    corner: Option<String>,
}

fn share(value: f64) -> f32 {
    value.clamp(0.0, 1.0) as f32
}

fn dim(colour: Color, alpha: f32) -> Color {
    Color { a: colour.a * alpha, ..colour }
}

fn mix(from: Color, to: Color, by: f32) -> Color {
    let by = by.clamp(0.0, 1.0);
    Color::from_rgb(from.r + (to.r - from.r) * by, from.g + (to.g - from.g) * by, from.b + (to.b - from.b) * by)
}

fn shade(colour: Color, by: f32) -> Color {
    Color { r: colour.r * by, g: colour.g * by, b: colour.b * by, a: colour.a }
}

impl Field {
    fn object_alpha(&self, object: &TimedObject, preempt: f64, fade_in: f64, time: f64) -> f32 {
        let shown = share((time - (object.start_ms - preempt)) / fade_in.max(1.0));
        let gone = if time > object.end_ms { 1.0 - share((time - object.end_ms) / HIT_FADE_MS) } else { 1.0 };
        let hidden = if self.mods.contains(bits::HIDDEN) && !object.is_spinner() {
            let from = object.start_ms - preempt * 0.6;
            let until = if object.is_slider() { object.end_ms.max(from + 1.0) } else { from + preempt * 0.3 };
            1.0 - share((time - from) / (until - from))
        } else {
            1.0
        };
        shown * gone * hidden
    }

    fn draw_objects(&self, frame: &mut Frame, at: &dyn Fn(f64, f64) -> Point, scale: f32, seen: &dyn Fn(Color) -> Color) {
        let (Some(stage), Some(time)) = (self.stage.as_ref(), self.time) else { return };
        let timeline = stage.timeline(self.mods);
        let preempt = timeline.difficulty.preempt_ms();
        let fade_in = timeline.difficulty.fade_in_ms_in_lazer();
        let radius = timeline.difficulty.circle_radius() as f32 * scale;
        let last = timeline.objects.partition_point(|object| object.start_ms - preempt <= time);
        let border = Color::from_rgba(1.0, 1.0, 1.0, 0.92);
        for object in timeline.objects[..last].iter().rev() {
            if stage.last_ends[object.index] + HIT_FADE_MS < time {
                break;
            }
            if object.end_ms + HIT_FADE_MS < time {
                continue;
            }
            let alpha = self.object_alpha(object, preempt, fade_in, time);
            if alpha <= 0.0 {
                continue;
            }
            let centre = at(object.pos.x, object.pos.y);
            let combo = stage.colours[object.index];
            let colour = stage.skin.palette.get(combo % stage.skin.palette.len().max(1)).copied().unwrap_or(self.colour);
            match &object.kind {
                TimedKind::Spinner => {
                    let left = share((object.end_ms - time) / object.duration_ms().max(1.0));
                    let middle = at(256.0, 192.0);
                    frame.stroke(&Path::circle(middle, (SPINNER_REACH as f32 * scale * left).max(radius * 0.3)), Stroke::default().with_width(3.0).with_color(seen(dim(self.colour, alpha))));
                    frame.fill(&Path::circle(middle, radius * 0.25), seen(dim(border, alpha)));
                }
                TimedKind::Slider { path, slides, slide_duration_ms, tick_times_ms, .. } => {
                    let points = path.points();
                    if let Some((head, rest)) = points.split_first() {
                        let body = Path::new(|builder| {
                            builder.move_to(at(head.x, head.y));
                            for point in rest {
                                builder.line_to(at(point.x, point.y));
                            }
                        });
                        let wide = |width: f32| Stroke::default().with_width(width).with_line_cap(canvas::LineCap::Round).with_line_join(canvas::LineJoin::Round);
                        frame.stroke(&body, wide(radius * 2.0).with_color(seen(dim(stage.skin.border.unwrap_or(border), alpha * 0.85))));
                        frame.stroke(&body, wide(radius * 1.74).with_color(seen(mix(GROUND, stage.skin.track.unwrap_or_else(|| mix(BODY, colour, 0.22)), alpha))));
                    }
                    let span = ((time - object.start_ms).max(0.0) / slide_duration_ms.max(1.0)).floor() as u32;
                    let span_start = object.start_ms + f64::from(span) * slide_duration_ms;
                    for &offset in tick_times_ms {
                        let stamp = object.start_ms + offset;
                        if stamp < time || stamp < span_start || stamp >= span_start + slide_duration_ms { continue; }
                        if let Some(point) = object.ball_at(stamp) {
                            let dot = at(point.x, point.y);
                            if !stage.skin.paint(frame, Part::SliderScorePoint, dot, radius / 64.0, combo, self.alpha * alpha, 0.0) {
                                frame.fill(&Path::circle(dot, radius * 0.16), seen(dim(border, alpha)));
                            }
                        }
                    }
                    if span + 1 < *slides {
                        let forward = span % 2 == 0;
                        if let Some((tip, inside)) = path.position_at(if forward { 1.0 } else { 0.0 }).zip(path.position_at(if forward { 0.98 } else { 0.02 })) {
                            let angle = (inside.y - tip.y).atan2(inside.x - tip.x) as f32;
                            let end = at(tip.x, tip.y);
                            let wing = |rotation: f32| Point::new(end.x - (angle + rotation).cos() * radius * 0.55, end.y - (angle + rotation).sin() * radius * 0.55);
                            let arrow = Path::new(|b| { b.move_to(wing(-0.7)); b.line_to(end); b.line_to(wing(0.7)); });
                            frame.stroke(&arrow, Stroke::default().with_width(radius * 0.16).with_color(seen(dim(border, alpha))));
                        }
                    }
                    if time <= object.start_ms {
                        self.draw_circle(frame, centre, radius, object, stage, alpha, colour, seen);
                    }
                    if let Some(ball) = object.ball_at(time) {
                        let ball = at(ball.x, ball.y);
                        if !stage.skin.paint(frame, Part::SliderFollowCircle, ball, radius / 64.0, combo, self.alpha, time - object.start_ms) {
                            frame.stroke(&Path::circle(ball, radius * 2.2), Stroke::default().with_width(2.0).with_color(seen(dim(border, 0.55))));
                        }
                        if !stage.skin.paint(frame, Part::SliderBall, ball, radius / 64.0, combo, self.alpha, time - object.start_ms) {
                            frame.fill(&Path::circle(ball, radius * 0.86), seen(colour));
                        }
                    }
                }
                TimedKind::Circle => {
                    let grown = if time > object.start_ms { 1.0 + 0.35 * share((time - object.start_ms) / HIT_FADE_MS) } else { 1.0 };
                    self.draw_circle(frame, centre, radius * grown, object, stage, alpha, colour, seen);
                }
            }
            if !self.mods.contains(bits::HIDDEN) && time < object.start_ms && !object.is_spinner() {
                let closing = share((time - (object.start_ms - preempt)) / preempt.max(1.0));
                let ring = radius * (4.0 - 3.0 * closing);
                if !stage.skin.paint(frame, Part::ApproachCircle, centre, ring / 64.0, combo, self.alpha * alpha, 0.0) {
                    frame.stroke(&Path::circle(centre, ring), Stroke::default().with_width(2.5).with_color(seen(dim(colour, alpha * 0.9))));
                }
            }
        }
    }

    fn draw_circle(&self, frame: &mut Frame, centre: Point, radius: f32, object: &TimedObject, stage: &Stage, alpha: f32, colour: Color, seen: &dyn Fn(Color) -> Color) {
        if alpha <= 0.0 {
            return;
        }
        let combo = stage.colours[object.index];
        let skinned = |frame: &mut Frame, part| stage.skin.paint(frame, part, centre, radius / 64.0, combo, self.alpha * alpha, 0.0);
        if !(object.is_slider() && skinned(frame, Part::SliderHead)) && !skinned(frame, Part::HitCircle) {
            frame.fill(&Path::circle(centre, radius), seen(dim(shade(colour, 0.78), alpha)));
        frame.stroke(&Path::circle(centre, radius - 1.5), Stroke::default().with_width(3.0).with_color(seen(Color::from_rgba(1.0, 1.0, 1.0, 0.92 * alpha))));
        }
        if !(object.is_slider() && skinned(frame, Part::SliderHeadOverlay)) { skinned(frame, Part::HitCircleOverlay); }
        let number = stage.combos.get(object.index).copied();
        if let Some(number) = number.filter(|_| radius >= 9.0) {
            if stage.skin.paint_number(frame, centre, radius, number, self.alpha * alpha) { return; }
            frame.fill_text(canvas::Text {
                content: number.to_string(),
                position: centre,
                color: seen(Color::from_rgba(1.0, 1.0, 1.0, alpha)),
                size: (radius * 0.95).into(),
                font: theme::SANS_SEMI,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
    }
}

impl<M> canvas::Program<M> for Field {
    type State = ();

    fn draw(&self, _: &(), renderer: &Renderer, _: &Theme, bounds: Rectangle, _: mouse::Cursor) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let seen = |colour: Color| Color { a: colour.a * self.alpha, ..colour };
        let layout = dossier_render::Layout::new(bounds.width.round() as u32, bounds.height.round() as u32);
        let scale = layout.scale() as f32;
        let at = |x, y| {
            let (x, y) = layout.map(dossier_beatmap::Point { x, y });
            Point::new(x, y)
        };
        let cursor_at = |(x, y): (f32, f32)| at(f64::from(x), f64::from(y));
        frame.fill(&Path::rounded_rectangle(Point::ORIGIN, bounds.size(), 16.0.into()), seen(Color::from_rgba(0.024, 0.012, 0.02, 0.72)));
        self.draw_objects(&mut frame, &at, scale, &seen);
        let count = self.trail.len();
        for (index, pair) in self.trail.windows(2).enumerate() {
            let fade = (index + 1) as f32 / count.max(1) as f32;
            let path = Path::line(cursor_at(pair[0]), cursor_at(pair[1]));
            frame.stroke(&path, Stroke::default().with_width(3.0 * fade + 1.0).with_color(seen(Color { a: 0.5 * fade, ..CURSOR })).with_line_cap(canvas::LineCap::Round));
        }
        if let Some(last) = self.trail.last() {
            let position = cursor_at(*last);
            let custom = self.stage.as_ref().is_some_and(|s| s.skin.paint(&mut frame, Part::Cursor, position, scale, 0, self.alpha, 0.0));
            if !custom {
            frame.stroke(&Path::circle(cursor_at(*last), 11.0), Stroke::default().with_width(3.0).with_color(seen(INK)));
            frame.fill(&Path::circle(cursor_at(*last), 5.0), seen(CURSOR));
            }
            if let Some(s) = &self.stage { s.skin.paint(&mut frame, Part::CursorMiddle, position, scale, 0, self.alpha, 0.0); }
        }
        if let Some((said, more)) = &self.note {
            let middle = Point::new(bounds.width / 2.0, bounds.height / 2.0 - if more.is_some() { 10.0 } else { 0.0 });
            frame.fill_text(canvas::Text {
                content: said.clone(),
                position: middle,
                color: seen(MUTED),
                size: 16.0.into(),
                font: theme::SANS_SEMI,
                align_x: iced::widget::text::Alignment::Center,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
            if let Some(more) = more.as_ref().filter(|_| bounds.width >= 420.0) {
                frame.fill_text(canvas::Text {
                    content: more.clone(),
                    position: Point::new(middle.x, middle.y + 24.0),
                    color: seen(FAINT),
                    size: 13.0.into(),
                    font: theme::SANS,
                    align_x: iced::widget::text::Alignment::Center,
                    align_y: iced::alignment::Vertical::Center,
                    ..canvas::Text::default()
                });
            }
        }
        if let Some(corner) = &self.corner {
            frame.fill_text(canvas::Text {
                content: corner.clone(),
                position: Point::new(14.0, bounds.height - 26.0),
                color: seen(FAINT),
                size: 12.0.into(),
                font: theme::SANS,
                align_y: iced::alignment::Vertical::Center,
                ..canvas::Text::default()
            });
        }
        if let Some(progress) = self.progress {
            let bar = ui::EdgeBar { fraction: progress, colour: self.colour, radius: 16.0, edge: 0.0, thick: crate::duel_view::EDGE_THICK, tint: 0.0, alpha: self.alpha };
            bar.paint(&mut frame, bounds.size());
        }
        vec![frame.into_geometry()]
    }
}

fn score_text<'a>(w: &Words, score: Option<i64>, side: Color, leading: bool, tied: bool) -> Element<'a, Message> {
    let Some(score) = score else { return Space::new().into() };
    let text = w.lang().group(score.max(0) as u64);
    if leading {
        bold(text, 28.0, side)
    } else {
        bold(text, 20.0, if tied { INK } else { MUTED })
    }
}

fn placed_score<'a>(score: Element<'a, Message>, reach: f32, left_side: bool, leading: bool) -> Element<'a, Message> {
    if !leading {
        return if left_side {
            row![Space::new().width(Length::Fill), score].width(Length::Fill).align_y(Alignment::Center).into()
        } else {
            row![score, Space::new().width(Length::Fill)].width(Length::Fill).align_y(Alignment::Center).into()
        };
    }
    let inner = (reach.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let outer = 1000u16.saturating_sub(inner);
    let mut items = row![].width(Length::Fill).align_y(Alignment::Center);
    if left_side {
        if outer > 0 { items = items.push(Space::new().width(Length::FillPortion(outer))); }
        items = items.push(score);
        if inner > 0 { items = items.push(Space::new().width(Length::FillPortion(inner))); }
    } else {
        if inner > 0 { items = items.push(Space::new().width(Length::FillPortion(inner))); }
        items = items.push(score);
        if outer > 0 { items = items.push(Space::new().width(Length::FillPortion(outer))); }
    }
    items.into()
}

fn diff_label<'a>(w: &Words, gap: Option<i64>) -> Element<'a, Message> {
    let Some(gap) = gap else { return Space::new().width(120).into() };
    let colour = if gap > 0 { SIDE_A } else if gap < 0 { SIDE_B } else { MUTED };
    let said = if gap == 0 {
        w.t("duels-watch-even")
    } else {
        format!("+{}", w.lang().group(gap.unsigned_abs()))
    };
    container(strong(said, 14.0, colour))
        .width(120)
        .align_x(iced::alignment::Horizontal::Center)
        .into()
}

pub fn player_mods(running: &Running, said: Option<&serde_json::Value>) -> Mods {
    if let Some(mods) = said.and_then(|said| said.get("mods")).and_then(serde_json::Value::as_u64) {
        return Mods::new(mods as u32);
    }
    let slot = running.slot.as_deref().unwrap_or_default();
    let mods = [("HR", bits::HARD_ROCK), ("HD", bits::HIDDEN), ("DT", bits::DOUBLE_TIME),
        ("NC", bits::NIGHTCORE), ("HT", bits::HALF_TIME), ("EZ", bits::EASY), ("FL", bits::FLASHLIGHT)];
    Mods::new(mods.iter().find(|(prefix, _)| slot.starts_with(prefix)).map_or(0, |(_, bit)| *bit))
}

fn caption(w: &Words, state: &str) -> String {
    w.t(match state {
        "DRAFTING" | "SELECTING" => "duels-caption-draft",
        "ROUND_SETUP" | "WAITING_READY" | "STARTING" => "duels-preparing",
        "VERIFYING" | "FINALIZING" => "duels-waiting-match",
        "ABORTING" => "duels-stopped",
        "PAUSED" | "RECOVERING" => "duels-recovering",
        _ => "duels-caption-room",
    })
}

pub fn score_of(state: &State, player: i64) -> Option<i64> {
    state.heard_states.get(&player).and_then(|said| said.get("score")).and_then(serde_json::Value::as_i64)
}

pub fn synced_times(state: &State, running: &Running, now: std::time::Instant) -> [Option<i64>; 2] {
    let mut raw = [None; 2];
    let mut rates = [1.0f64; 2];
    let mut live = [false; 2];
    for (index, seat) in running.players.iter().take(2).enumerate() {
        let round = state.rounds.get(&seat.player).copied().unwrap_or_default();
        let mods = player_mods(running, state.heard_states.get(&seat.player));
        let rate = mods.speed_multiplier();
        rates[index] = rate;
        let time = state.broadcast.play_time(seat.player, round, now, rate);
        raw[index] = time;
        if let (Some(at), Some(clock)) = (time, state.broadcast.until_at_rate(seat.player, round, now, rate)) {
            live[index] = clock - at < SYNC_STALL_MS;
        }
    }
    if let [Some(ta), Some(tb)] = raw {
        let same_speed = (rates[0] - rates[1]).abs() < 0.01;
        let close = (ta - tb).abs() <= MAX_SYNC_GAP_MS;
        if live[0] && live[1] && same_speed && close {
            let shared = ta.min(tb);
            return [Some(shared), Some(shared)];
        }
    }
    raw
}

fn plain_button<'a>(inside: Element<'a, Message>, on: Message) -> Element<'a, Message> {
    crate::button::button(inside)
        .padding(0)
        .style(|_, _| iced::widget::button::Style {
            background: None,
            text_color: INK,
            border: Border::default(),
            ..iced::widget::button::Style::default()
        })
        .on_press(on)
        .into()
}

fn viewport_of<'a>(
    w: &Words,
    state: &State,
    running: &Running,
    index: usize,
    synced: Option<i64>,
    playing: bool,
    wide: f32,
    focused: bool,
) -> Element<'a, Message> {
    let Some(seat) = running.players.get(index) else { return Space::new().into() };
    let colour = if seat.side.as_deref() == Some("B") { SIDE_B } else { SIDE_A };
    let round = state.rounds.get(&seat.player).copied().unwrap_or_default();
    let heard = state.heard_states.get(&seat.player);
    let mods = player_mods(running, heard);
    let time = synced.filter(|_| playing);
    let shown = time.map_or(&[][..], |until| state.broadcast.visible_until(seat.player, round, until));
    let arrived = state.watch_stage.as_ref().filter(|(beatmap, _)| Some(*beatmap) == running.beatmap_id);
    let stage = arrived.and_then(|(_, stage)| stage.clone());
    let tall = if focused { (wide * 9.0 / 16.0).min(680.0) } else { wide * 9.0 / 16.0 };
    let rendered = playing
        .then(|| state.watch_frames[index].as_ref())
        .flatten()
        .filter(|frame| Some(frame.beatmap) == running.beatmap_id && frame.player == seat.player && frame.round == round);
    if let Some(rendered) = rendered {
        let edge = fa(Color { a: 0.28, ..colour });
        let ground = fa(GROUND);
        let picture = container(crate::film::show_rounded(&rendered.frame, crate::film::Fit::Contain, ui::fade(), FRAME_RADIUS))
            .width(Length::Fill)
            .height(tall)
            .style(move |_| container::Style {
                background: Some(Background::Color(ground)),
                border: Border { color: edge, width: 1.0, radius: FRAME_RADIUS.into() },
                ..container::Style::default()
            });
        plain_button(picture.into(), Message::WatchFocus(if focused { None } else { Some(index) }))
    } else {
        let trail: Vec<(f32, f32)> = shown.iter().rev().take(TRAIL).rev().map(|frame| (frame.x, frame.y)).collect();
        let length = running.song_seconds.map(|seconds| f64::from(seconds) * 1000.0).or_else(|| stage.as_ref().map(|stage| stage.length_ms));
        let progress = time.map(|t| t as f64).zip(length).map(|(time, length)| (time / length.max(1.0)) as f32);
        let note = if !playing {
            Some((caption(w, &running.state), None))
        } else if shown.is_empty() {
            Some((w.t("duels-watch-waiting"), Some(w.t("duels-watch-witness"))))
        } else {
            None
        };
        let corner = match arrived {
            _ if note.is_some() || running.beatmap_id.is_none() => None,
            Some((_, None)) => Some(w.t("duels-watch-no-map")),
            Some((_, Some(_))) => None,
            None => Some(w.t("duels-watch-map-loading")),
        };
        let canvas = Canvas::new(Field {
            trail,
            colour,
            progress,
            alpha: ui::fade(),
            stage,
            time: time.map(|t| t as f64),
            mods,
            note,
            corner,
        })
        .width(Length::Fill)
        .height(tall);
        if playing && !shown.is_empty() {
            plain_button(canvas.into(), Message::WatchFocus(if focused { None } else { Some(index) }))
        } else {
            canvas.into()
        }
    }
}

fn single_under<'a>(w: &Words, state: &State, running: &Running, index: usize, playing: bool) -> Element<'a, Message> {
    let Some(seat) = running.players.get(index) else { return Space::new().into() };
    let colour = if seat.side.as_deref() == Some("B") { SIDE_B } else { SIDE_A };
    let score = playing.then(|| score_of(state, seat.player)).flatten();
    let other = running.players.get(1 - index).and_then(|other| playing.then(|| score_of(state, other.player)).flatten());
    let gap = score.zip(other).map(|(mine, theirs)| mine - theirs);
    let leading = gap.is_some_and(|d| d > 0);
    let tied = gap == Some(0);
    let mut items = row![Space::new().width(Length::Fill)].spacing(12).align_y(Alignment::Center);
    if let Some(d) = gap.filter(|d| *d > 0) {
        items = items.push(strong(format!("+{}", w.lang().group(d as u64)), 14.0, colour));
    }
    items = items.push(score_text(w, score, colour, leading, tied));
    items.into()
}

fn mirrored_scoreboard<'a>(w: &Words, state: &State, running: &Running, playing: bool) -> Element<'a, Message> {
    let (Some(a), Some(b)) = (running.players.first(), running.players.get(1)) else { return Space::new().into() };
    let score_a = playing.then(|| score_of(state, a.player)).flatten();
    let score_b = playing.then(|| score_of(state, b.player)).flatten();
    if score_a.is_none() && score_b.is_none() {
        return Space::new().into();
    }
    let gap = score_a.zip(score_b).map(|(first, second)| first - second);
    let reach = gap.map_or(0.0, |d| share(d.unsigned_abs() as f64 / LEAD_FULL));
    let a_leads = gap.is_some_and(|d| d > 0);
    let b_leads = gap.is_some_and(|d| d < 0);
    let tied = gap == Some(0);
    let left = placed_score(score_text(w, score_a, SIDE_A, a_leads, tied), reach, true, a_leads);
    let right = placed_score(score_text(w, score_b, SIDE_B, b_leads, tied), reach, false, b_leads);
    row![left, diff_label(w, gap), right]
        .spacing(10)
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .into()
}

fn lead_bar<'a>(state: &State, running: &Running, playing: bool) -> Element<'a, Message> {
    let (Some(a), Some(b)) = (running.players.first(), running.players.get(1)) else { return Space::new().into() };
    let (Some(first), Some(second)) = (score_of(state, a.player), score_of(state, b.player)) else { return Space::new().height(6).into() };
    if !playing {
        return Space::new().height(6).into();
    }
    let gap = first - second;
    let reach = share(gap.unsigned_abs() as f64 / LEAD_FULL);
    let colour = if gap >= 0 { SIDE_A } else { SIDE_B };
    let track = fa(Color::from_rgba(1.0, 1.0, 1.0, 0.07));
    let fill = fa(colour);
    let bar = |grow: f32, painted: bool| -> Element<'a, Message> {
        let part = (grow * 1000.0).round().max(0.0) as u16;
        if part == 0 {
            return Space::new().width(Length::FillPortion(1)).into();
        }
        container(Space::new()).width(Length::FillPortion(part)).height(6).style(move |_| container::Style {
            background: Some(Background::Color(if painted { fill } else { track })),
            border: Border { radius: 3.0.into(), ..Border::default() },
            ..container::Style::default()
        }).into()
    };
    let left: Element<'a, Message> = if gap > 0 {
        row![bar(1.0 - reach, false), bar(reach, true)].width(Length::Fill).align_y(Alignment::Center).into()
    } else {
        row![bar(1.0, false)].width(Length::Fill).align_y(Alignment::Center).into()
    };
    let right: Element<'a, Message> = if gap < 0 {
        row![bar(reach, true), bar(1.0 - reach, false)].width(Length::Fill).align_y(Alignment::Center).into()
    } else {
        row![bar(1.0, false)].width(Length::Fill).align_y(Alignment::Center).into()
    };
    row![left, right].spacing(6).align_y(Alignment::Center).width(Length::Fill).height(6).into()
}

pub fn view<'a>(state: &State, running: &Running, w: &Words, wide: f32) -> Element<'a, Message> {
    let stacked = wide < 640.0;
    let inside = (wide - 40.0).max(1.0);
    let field = if stacked { inside } else { (inside - 14.0) / 2.0 };
    let now = std::time::Instant::now();
    let playing = state.watch_active(now);
    let times = synced_times(state, running, now);
    let focus = state.watch_focus.filter(|idx| *idx < running.players.len());
    let names: Vec<String> = running.players.iter().map(|seat| seat.name.clone().unwrap_or_default()).collect();
    let a = names.first().cloned().unwrap_or_default();
    let b = names.get(1).cloned().unwrap_or_default();
    let osu_a = running.players.first().and_then(|seat| seat.osu_id);
    let osu_b = running.players.get(1).and_then(|seat| seat.osu_id);
    let head = container(row![
        container(plain_button(row![player_face(&a, osu_a, 42.0), strong(a.clone(), 18.0, SIDE_A)].spacing(14).align_y(Alignment::Center).into(), Message::WatchFocus(if focus == Some(0) { None } else { Some(0) }))).width(Length::Fill),
        plain_button(column![bold(format!("{} : {}", running.wins.a, running.wins.b), 34.0, INK), words(w.t("duels-watching"), 13.0, FAINT)].spacing(2).align_x(Alignment::Center).into(), Message::WatchFocus(None)),
        container(plain_button(row![strong(b.clone(), 18.0, SIDE_B), player_face(&b, osu_b, 42.0)].spacing(14).align_y(Alignment::Center).into(), Message::WatchFocus(if focus == Some(1) { None } else { Some(1) }))).width(Length::Fill).align_x(iced::alignment::Horizontal::Right),
    ].align_y(Alignment::Center)).width(Length::Fill);
    let title = running.title.clone().unwrap_or_else(|| caption(w, &running.state));
    let mut line = row![
        running.slot.as_deref().map(crate::duel_view::slot_tag).unwrap_or_else(|| Space::new().into()),
        strong(title, 18.0, INK),
        running.stars.map(|value| crate::dossier::star_pill(format!("{value:.2}").replace('.', ","), value, 13.0)).unwrap_or_else(|| Space::new().into()),
        Space::new().width(Length::Fill),
        glyph(Icon::Eye, 16.0, FAINT),
        words(running.watching.to_string(), 14.0, FAINT),
    ].spacing(10).align_y(Alignment::Center);
    if focus.is_some() {
        line = line.push(crate::duels_screen::outlined(words(w.t("duels-watch-both"), 14.0, INK), Some(Message::WatchFocus(None))));
    }
    line = line.push(crate::duels_screen::outlined(words(w.t("close"), 14.0, INK), Some(Message::Unwatch)));
    let body: Element<'a, Message> = match focus {
        Some(idx) => column![
            viewport_of(w, state, running, idx, times[idx], playing, inside, true),
            single_under(w, state, running, idx, playing),
        ]
        .spacing(8)
        .width(Length::Fill)
        .into(),
        None if stacked => column![
            column![viewport_of(w, state, running, 0, times[0], playing, field, false), single_under(w, state, running, 0, playing)].spacing(8),
            column![viewport_of(w, state, running, 1, times[1], playing, field, false), single_under(w, state, running, 1, playing)].spacing(8),
        ]
        .spacing(14)
        .width(Length::Fill)
        .into(),
        None => column![
            row![
                viewport_of(w, state, running, 0, times[0], playing, field, false),
                viewport_of(w, state, running, 1, times[1], playing, field, false),
            ]
            .spacing(14)
            .width(Length::Fill),
            lead_bar(state, running, playing),
            mirrored_scoreboard(w, state, running, playing),
        ]
        .spacing(10)
        .width(Length::Fill)
        .into(),
    };
    let panel = column![head, line, body].spacing(12);
    container(panel).width(Length::Fill).padding(20).style(slab_faded()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = include_str!("../../crates/dossier-assay/corpus/maps/898576.osu");

    #[test]
    fn a_stage_numbers_combos_and_keeps_a_mirrored_copy_for_hard_rock() {
        let stage = Stage::read(898576, MAP).expect("the map reads");
        assert_eq!(stage.timeline(Mods::new(0)).objects.len(), stage.timeline(Mods::new(bits::HARD_ROCK)).objects.len());
        assert_eq!(stage.combos.first(), Some(&1));
        assert!(stage.combos.iter().all(|number| *number >= 1));
        assert!(stage.length_ms > 60_000.0);
        assert!(stage.timeline(Mods::new(bits::HARD_ROCK)).difficulty.circle_radius() < stage.timeline(Mods::new(0)).difficulty.circle_radius());
        assert!(stage.timeline(Mods::new(bits::HARD_ROCK)).difficulty.preempt_ms() < stage.timeline(Mods::new(0)).difficulty.preempt_ms());
        assert!(Stage::read(1, "not a map").is_none());
    }

    #[test]
    fn only_a_file_for_the_asked_map_is_kept() {
        assert!(fits(MAP, 898576));
        assert!(!fits(MAP, 5));
        assert!(!fits("<html>", 898576));
        assert!(fits("osu file format v14\n[Metadata]\nTitle:x", 5));
    }

    #[test]
    fn a_slot_or_the_players_own_mods_decide_how_the_field_looks() {
        let hard = Running { slot: Some("HR2".into()), ..Running::default() };
        assert!(player_mods(&hard, None).raw() == bits::HARD_ROCK);
        let tie = Running { slot: Some("TB".into()), ..Running::default() };
        let said = serde_json::json!({ "mods": bits::HIDDEN | bits::HARD_ROCK | bits::NO_FAIL });
        let mods = player_mods(&tie, Some(&said));
        assert!(mods.contains(bits::HARD_ROCK) && mods.contains(bits::HIDDEN));
        assert!(player_mods(&tie, None).is_empty());
    }

    #[test]
    fn synced_times_locks_both_live_players_to_the_slower_clock_and_releases_on_stall_or_gap() {
        use std::time::{Duration, Instant};
        let mut state = State::default();
        let running = Running {
            players: vec![
                crate::duels::Seat { player: 1, name: Some("A".into()), side: Some("A".into()), ..Default::default() },
                crate::duels::Seat { player: 2, name: Some("B".into()), side: Some("B".into()), ..Default::default() },
            ],
            state: "PLAYING".into(),
            ..Running::default()
        };
        let t0 = Instant::now();
        // Both streams received up to ~12s / ~10s; at t0 + 1s (buffer still full), A is 2s ahead of B.
        state.broadcast.take(1, 1, &[(5_000, 256.0, 192.0, 0), (12_000, 256.0, 192.0, 0)], t0);
        state.broadcast.take(2, 1, &[(5_000, 256.0, 192.0, 0), (10_000, 256.0, 192.0, 0)], t0);
        state.rounds.insert(1, 1);
        state.rounds.insert(2, 1);

        let live_now = t0 + Duration::from_millis(200);
        // raw A = 12_000 + (200 - WATCH_DELAY_MS), raw B = 10_000 + (200 - WATCH_DELAY_MS) -> synced both to B.
        let expected_b = 10_000 + 200 - crate::duels::WATCH_DELAY_MS;
        assert_eq!(synced_times(&state, &running, live_now), [Some(expected_b), Some(expected_b)]);

        // If player B stops sending frames and stalls (> SYNC_STALL_MS past last frame), player A keeps moving.
        let later = t0 + Duration::from_millis(5_000);
        state.broadcast.take(1, 1, &[(16_000, 256.0, 192.0, 0)], later);
        let [ta, tb] = synced_times(&state, &running, later);
        assert_eq!(tb, Some(10_000));
        assert!(ta.unwrap() > 13_000, "player A should not stay frozen on stalled B: {ta:?}");

        // If speed rates differ (e.g. DT vs NM), do not force sync.
        state.heard_states.insert(1, serde_json::json!({ "mods": bits::DOUBLE_TIME }));
        state.broadcast.take_at_rate(2, 1, &[(15_000, 256.0, 192.0, 0)], later, 1.0);
        let [ta_dt, tb_nm] = synced_times(&state, &running, later);
        assert_ne!(ta_dt, tb_nm);
    }

    #[test]
    fn engine_renders_a_real_frame_for_live_duel_watch() {
        let stage = Stage::read(898576, MAP).expect("map parses");
        let frames: Vec<dossier_replay::ReplayFrame> = (0..120)
            .map(|step| dossier_replay::ReplayFrame {
                time_ms: 35_000 + step * 16,
                x: 256.0,
                y: 192.0,
                keys: dossier_replay::Keys(1),
            })
            .collect();
        let frame = engine::render_once(&stage, "Tester", Mods::new(0), &frames, 36_000.0, engine::SIZE_SPLIT);
        assert_eq!(frame.bytes(), (engine::SIZE_SPLIT.0 * engine::SIZE_SPLIT.1 * 4) as usize);
    }
}
