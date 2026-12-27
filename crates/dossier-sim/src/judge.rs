use std::f64::consts::{PI, TAU};

use dossier_beatmap::Point;
use dossier_replay::{HitCounts, Keys, ReplayFrame};

use crate::cursor::{CursorTrack, Side};
use crate::ruleset::Ruleset;
use crate::timeline::{TimedKind, TimedObject, Timeline};

mod recorded_score;

pub const FOLLOW_CIRCLE_SCALE: f64 = 2.4;

pub const TAIL_LENIENCE_MS: f64 = 36.0;

const WHOLE_MS_DOUBT: f64 = 0.001;
const FEWEST_PIECES_TO_READ_FRAMES: usize = 20;
const FRAME_WAIT_SHARE: f64 = 0.98;
const UPDATE_WAIT_SHARE: f64 = 0.9;
const LONGEST_WAIT_FOR_A_FRAME_MS: f64 = 10.0;
const FRAME_PERIOD_MS: f64 = 17.0;
const TAIL_FRAME_TOLERANCE_MS: f64 = 2.0;

const CLICK_KEYS: u8 = Keys::M1 | Keys::M2 | Keys::K1 | Keys::K2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Judgement {
    Great,

    Ok,

    Meh,
    Miss,
}

impl Judgement {
    pub fn value(self) -> u32 {
        match self {
            Self::Great => 300,
            Self::Ok => 100,
            Self::Meh => 50,
            Self::Miss => 0,
        }
    }

    pub fn is_miss(self) -> bool {
        self == Self::Miss
    }

    fn from_flag(hit: bool) -> Self {
        if hit {
            Self::Great
        } else {
            Self::Miss
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Circle,
    SliderHead,
    SliderTick,
    SliderRepeat,
    SliderTail,

    Slider,
    Spinner,

    SpinnerSpin,

    SpinnerPoints,

    SpinnerBonus,
}

impl Part {
    pub fn counts_for_accuracy(self) -> bool {
        matches!(self, Self::Circle | Self::Slider | Self::Spinner)
    }

    pub fn adds_combo(self) -> bool {
        !matches!(
            self,
            Self::Slider | Self::SpinnerSpin | Self::SpinnerPoints | Self::SpinnerBonus
        )
    }

    pub fn is_bonus(self) -> bool {
        matches!(
            self,
            Self::SpinnerSpin | Self::SpinnerPoints | Self::SpinnerBonus
        )
    }

    pub fn breaks_combo(self) -> bool {
        !matches!(self, Self::Slider | Self::SliderTail)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Verdict {
    Landed { object: usize },

    TookItEarly { object: usize },

    Refused { object: usize, blocked_by: usize },

    OutOfRange { object: usize },

    Ignored { object: usize },

    FoundNothing,
}

impl Verdict {
    pub fn object(self) -> Option<usize> {
        match self {
            Self::Landed { object }
            | Self::TookItEarly { object }
            | Self::Refused { object, .. }
            | Self::OutOfRange { object }
            | Self::Ignored { object } => Some(object),
            Self::FoundNothing => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Landed { .. } => "landed",
            Self::TookItEarly { .. } => "took a note early",
            Self::Refused { .. } => "refused by the lock",
            Self::OutOfRange { .. } => "out of range",
            Self::Ignored { .. } => "ignored, stacked",
            Self::FoundNothing => "found nothing",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressTrace {
    pub time_ms: f64,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Event {
    pub time_ms: f64,

    pub scored_ms: f64,

    pub object_index: usize,
    pub part: Part,
    pub result: Judgement,

    pub error_ms: Option<f64>,
    pub combo_after: u32,
}

const PASSES_TO_SETTLE_UNSEEN_MISSES: usize = 3;

const SWEEP_COMES_LAST_MS: f64 = 0.5;

fn after_the_rest_of_its_update(cursor: &CursorTrack, time_ms: f64) -> f64 {
    let frames = cursor.frames();
    let from = frames.partition_point(|frame| (frame.time_ms as f64) < time_ms);
    let written = frames[from..]
        .iter()
        .take_while(|frame| frame.time_ms as f64 == time_ms)
        .count();
    if written > 1 {
        time_ms
    } else {
        time_ms + SWEEP_COMES_LAST_MS
    }
}

fn in_order(events: &mut [Event], missed_slider_breaks_combo: bool) -> Vec<ScoreState> {
    events.sort_by(|a, b| {
        a.scored_ms
            .total_cmp(&b.scored_ms)
            .then(a.object_index.cmp(&b.object_index))
    });
    let mut state = ScoreState::default();
    let mut states = Vec::with_capacity(events.len());
    for event in events {
        accrue(&mut state, event, missed_slider_breaks_combo);
        event.combo_after = state.combo;
        states.push(state);
    }
    states
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScoreState {
    pub combo: u32,
    pub max_combo: u32,
    pub counts: HitCounts,
}

impl ScoreState {
    pub fn accuracy(&self) -> f64 {
        self.counts.accuracy_std()
    }
}

#[derive(Debug, Clone)]
pub struct Judge {
    events: Vec<Event>,

    shakes: Vec<(usize, f64)>,

    trace: Vec<PressTrace>,

    clicks: Vec<Press>,

    states: Vec<ScoreState>,

    missed_slider_breaks_combo: bool,
}

impl Judge {
    pub fn run(timeline: &Timeline, cursor: &CursorTrack, ruleset: Ruleset) -> Self {
        let marks = frame_marks(timeline, cursor, ruleset);
        let window = marks.map(|marks| marks.period_ms);
        let Heads {
            heads,
            shakes,
            trace,
            clicks,
        } = judge_heads(timeline, cursor, ruleset, window);
        let mut events = Vec::new();
        for (index, object) in timeline.objects.iter().enumerate() {
            build_events(
                timeline,
                cursor,
                index,
                object,
                heads[index],
                ruleset,
                marks,
                &mut events,
            );
        }

        let missed_slider_breaks_combo = ruleset.missed_slider_breaks_combo();
        let mut states = in_order(&mut events, missed_slider_breaks_combo);
        if ruleset.slider_runs_on_whole_ms() {
            for _ in 0..PASSES_TO_SETTLE_UNSEEN_MISSES {
                let mut moved = false;
                let mut carried = 0;
                for event in &mut events {
                    let swept = event.part == Part::SliderHead
                        && event.result.is_miss()
                        && event.scored_ms != event.time_ms;
                    if swept && carried > 0 {
                        let seen = after_the_rest_of_its_update(cursor, event.time_ms);
                        if event.scored_ms != seen {
                            event.scored_ms = seen;
                            moved = true;
                        }
                    }
                    carried = event.combo_after;
                }
                if !moved {
                    break;
                }
                states = in_order(&mut events, missed_slider_breaks_combo);
            }
        }

        Self {
            events,
            shakes,
            trace,
            clicks,
            states,
            missed_slider_breaks_combo,
        }
    }

    pub fn shakes(&self) -> &[(usize, f64)] {
        &self.shakes
    }

    pub(crate) fn clicks(&self) -> &[Press] {
        &self.clicks
    }

    pub fn trace(&self) -> &[PressTrace] {
        &self.trace
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn state_at(&self, time_ms: f64) -> ScoreState {
        let i = self.events.partition_point(|e| e.scored_ms <= time_ms);
        if i == 0 {
            ScoreState::default()
        } else {
            self.states[i - 1]
        }
    }

    pub fn breaks_combo(&self, event: &Event) -> bool {
        event.result.is_miss()
            && (event.part.breaks_combo() || (self.missed_slider_breaks_combo && event.part == Part::Slider))
    }

    pub fn final_state(&self) -> ScoreState {
        self.states.last().copied().unwrap_or_default()
    }

    pub fn state_up_to_object(&self, objects: usize) -> ScoreState {
        let mut state = ScoreState::default();
        for event in self.events.iter().filter(|e| e.object_index < objects) {
            accrue(&mut state, event, self.missed_slider_breaks_combo);
        }
        state
    }

    pub fn events_for(&self, object_index: usize) -> impl Iterator<Item = &Event> {
        self.events
            .iter()
            .filter(move |e| e.object_index == object_index)
    }

    pub fn errors_ms(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        self.events
            .iter()
            .filter_map(|e| e.error_ms.map(|err| (e.time_ms, err)))
    }

    pub fn unstable_rate(&self, time_ms: f64) -> Option<f64> {
        let errors: Vec<f64> = self
            .errors_ms()
            .filter(|&(at, _)| at <= time_ms)
            .map(|(_, err)| err)
            .collect();
        if errors.len() < 2 {
            return None;
        }
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        let variance = errors
            .iter()
            .map(|err| (err - mean) * (err - mean))
            .sum::<f64>()
            / errors.len() as f64;
        Some(variance.sqrt() * 10.0)
    }
}

fn accrue(state: &mut ScoreState, event: &Event, missed_slider_breaks_combo: bool) {
    if event.result.is_miss() {
        if event.part.breaks_combo() || (missed_slider_breaks_combo && event.part == Part::Slider) {
            state.combo = 0;
        }
    } else if event.part.adds_combo() {
        state.combo += 1;
        state.max_combo = state.max_combo.max(state.combo);
    }
    if event.part.counts_for_accuracy() {
        match event.result {
            Judgement::Great => state.counts.count_300 = state.counts.count_300.saturating_add(1),
            Judgement::Ok => state.counts.count_100 = state.counts.count_100.saturating_add(1),
            Judgement::Meh => state.counts.count_50 = state.counts.count_50.saturating_add(1),
            Judgement::Miss => state.counts.count_miss = state.counts.count_miss.saturating_add(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Head {
    Hit { press: Press, error_ms: f64 },

    Missed { at_ms: Option<f64> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Press {
    pub time_ms: f64,
    pub pos: Point,
    pub frame: Option<usize>,
    pub after_the_sweep: bool,
}

const RELAX_LEAD_MS: f64 = 12.0;

fn relax_presses(
    frames: &[ReplayFrame],
    objects: &[TimedObject],
    window_50: f64,
    radius: f64,
    lazer: bool,
    marked: bool,
) -> Vec<Press> {
    let mut out = Vec::new();
    if frames.is_empty() {
        return out;
    }
    let time_of = |at: usize| f64::from(frames[at].time_ms as i32);

    let mut at = 0usize;

    let mut lock_until = f64::NEG_INFINITY;
    let mut lock_from = 0usize;
    for object in objects {
        if object.is_spinner() {
            continue;
        }

        let lead = if marked { RELAX_LEAD_MS - 1.0 } else { RELAX_LEAD_MS };
        let want = (object.start_ms - lead).max(lock_until);

        while at + 1 < frames.len() && (time_of(at) < want || at < lock_from) {
            at += 1;
        }

        let mut when = at;
        let deadline = object.start_ms + window_50;
        while when < frames.len() {
            if time_of(when) > deadline {
                break;
            }
            let here = Point {
                x: f64::from(frames[when].x),
                y: f64::from(frames[when].y),
            };
            if here.distance_to(object.pos) <= radius {
                break;
            }
            when += 1;
        }
        let landed = when < frames.len() && time_of(when) <= deadline;
        if landed || lazer {
            lock_until = f64::NEG_INFINITY;
        } else if marked {
            lock_until = f64::NEG_INFINITY;
            lock_from = lock_from.max(frames.partition_point(|frame| f64::from(frame.time_ms as i32) <= deadline));
        } else {
            lock_until = deadline + 2.0;
        }
        let chosen = if landed { when } else { at };
        let now = time_of(chosen);
        if now < want {
            continue;
        }
        let pos = Point {
            x: f64::from(frames[chosen].x),
            y: f64::from(frames[chosen].y),
        };

        if lazer && !landed {
            continue;
        }
        out.push(Press { time_ms: now, pos, frame: marked.then_some(chosen), after_the_sweep: true });
    }
    out
}

pub(crate) fn presses(frames: &[ReplayFrame]) -> Vec<Press> {
    let mut out = Vec::new();
    let left = |k: u8| k & (Keys::M1 | Keys::K1) != 0;
    let right = |k: u8| k & (Keys::M2 | Keys::K2) != 0;
    let mut previous = 0u8;
    for (at, frame) in frames.iter().enumerate() {
        let held = frame.keys.0 & CLICK_KEYS;
        let rising =
            u8::from(left(held) && !left(previous)) + u8::from(right(held) && !right(previous));
        for _ in 0..rising {
            out.push(Press {
                time_ms: frame.time_ms as f64,
                pos: Point {
                    x: f64::from(frame.x),
                    y: f64::from(frame.y),
                },
                frame: Some(at),
                after_the_sweep: false,
            });
        }
        previous = held;
    }
    out
}

fn judge_heads(timeline: &Timeline, cursor: &CursorTrack, ruleset: Ruleset, frame_period: Option<f64>) -> Heads {
    let objects = &timeline.objects;
    let mut heads = vec![Head::Missed { at_ms: None }; objects.len()];
    let mut judged = vec![false; objects.len()];
    let mut shakes = Vec::new();
    let mut trace = Vec::new();

    let window = timeline.difficulty.hit_window_50();
    let radius = timeline.difficulty.circle_radius();
    let preempt = timeline.difficulty.preempt_ms();

    let mut first = 0usize;

    let mut first_live = 0usize;

    let made = ruleset.relax.then(|| {
        relax_presses(
            cursor.frames(),
            objects,
            window,
            radius,
            ruleset.client() == crate::ruleset::Client::Lazer,
            frame_period.is_some(),
        )
    });
    let clicks = made.unwrap_or_else(|| presses(cursor.frames()));
    for press in &clicks {
        for (index, object) in objects.iter().enumerate().skip(first) {
            if object.start_ms - preempt > press.time_ms {
                break;
            }
            let gone = match (press.frame, frame_period) {
                (Some(frame), Some(period)) if object.is_slider() => {
                    let before = frame + usize::from(press.after_the_sweep);
                    let closes = object.end_ms.trunc().min(object.start_ms + window + 1.0);
                    // Stable handles the click before closing the slider on this update.
                    press.time_ms > closes + period || before.checked_sub(1)
                        .is_some_and(|i| cursor.frames()[i].time_ms as f64 >= closes)
                }
                (Some(frame), Some(_)) if !object.is_spinner() => {
                    written_off_before(cursor.frames(), frame + usize::from(press.after_the_sweep), object.start_ms + window)
                }
                _ => past_it(object, press.time_ms, window, ruleset),
            };
            if !judged[index] && gone {
                judged[index] = true;
            }
        }
        while first < objects.len() && judged[first] {
            first += 1;
        }
        while first_live < objects.len() && objects[first_live].end_ms <= press.time_ms {
            first_live += 1;
        }
        if first >= objects.len() {
            trace.push(PressTrace {
                time_ms: press.time_ms,
                verdict: Verdict::FoundNothing,
            });
            continue;
        }

        let candidates = || {
            objects
                .iter()
                .enumerate()
                .skip(first)
                .take_while(|(_, object)| object.start_ms - preempt <= press.time_ms)
                .filter(|(index, object)| {
                    !judged[*index]
                        && !object.is_spinner()
                        && press.pos.distance_to(object.pos) <= radius
                        && (!ruleset.relax || (press.time_ms - object.start_ms).abs() <= window)
                })
        };
        let target = candidates().next().map(|(index, _)| index);
        let Some(target) = target else {
            trace.push(PressTrace {
                time_ms: press.time_ms,
                verdict: Verdict::FoundNothing,
            });
            continue;
        };

        if target > 0 && objects[target - 1].stack_height > 0 && !judged[target - 1] {
            trace.push(PressTrace {
                time_ms: press.time_ms,
                verdict: Verdict::Ignored { object: target },
            });
            continue;
        }

        let target_in_window = press.time_ms >= objects[target].start_ms - window;
        let swallowed = ruleset.slider_swallows_notes_beneath()
            && objects
                .iter()
                .skip(first_live)
                .take(target.saturating_sub(first_live))
                .any(|object| {
                    object.is_slider()
                        && !(ruleset.client() == crate::Client::Stable && judged[object.index]
                            && press.time_ms >= object.start_ms && target_in_window)
                        && object.start_ms - preempt <= press.time_ms
                        && object.end_ms > press.time_ms
                        && press.pos.distance_to(object.pos) <= radius
                });

        let spun = ruleset.spinner_swallows_presses()
            && objects
                .iter()
                .skip(first_live)
                .take(target.saturating_sub(first_live))
                .any(|object| {
                    object.is_spinner()
                        && object.start_ms - preempt <= press.time_ms
                        && object.end_ms > press.time_ms
                });
        let swallowed = swallowed || spun;
        if swallowed {
            trace.push(PressTrace {
                time_ms: press.time_ms,
                verdict: Verdict::Ignored { object: target },
            });
            continue;
        }

        let behind = || {
            objects
                .iter()
                .enumerate()
                .skip(first.min(first_live))
                .take_while(|(index, _)| *index < target)
                .filter(|(_, object)| ruleset.can_block(object.is_spinner()))
        };
        let locked = if ruleset.blocker_is_the_last_one() {
            behind()
                .filter(|(_, object)| object.start_ms < objects[target].start_ms)
                .last()
                .filter(|(index, object)| {
                    !judged[*index]
                        && ruleset.blocks(
                            object.end_ms,
                            object.start_ms,
                            objects[target].start_ms,
                            press.time_ms,
                        )
                })
        } else {
            behind().find(|(index, object)| {
                (!judged[*index] || (object.is_slider() && press.time_ms <= object.end_ms))
                    && ruleset.blocks(
                        object.end_ms,
                        object.start_ms,
                        objects[target].start_ms,
                        press.time_ms,
                    )
            })
        }
        .map(|(index, _)| index);

        let object = &objects[target];
        let error_ms = press.time_ms - object.start_ms;
        if locked.is_some() || error_ms.abs() >= ruleset.hittable_range_ms() {
            if press.time_ms >= object.start_ms - preempt {
                shakes.push((target, press.time_ms));
            }
            trace.push(PressTrace {
                time_ms: press.time_ms,
                verdict: match locked {
                    Some(blocked_by) => Verdict::Refused {
                        object: target,
                        blocked_by,
                    },
                    None => Verdict::OutOfRange { object: target },
                },
            });
            continue;
        }

        if ruleset.writes_off_stranded_notes() {
            for index in first..target {
                if !judged[index] && !objects[index].is_spinner() {
                    judged[index] = true;
                    heads[index] = Head::Missed {
                        at_ms: Some(press.time_ms),
                    };
                }
            }
        }
        judged[target] = true;
        trace.push(PressTrace {
            time_ms: press.time_ms,
            verdict: if error_ms > -window {
                Verdict::Landed { object: target }
            } else {
                Verdict::TookItEarly { object: target }
            },
        });
        heads[target] = if error_ms > -window {
            Head::Hit {
                press: *press,
                error_ms,
            }
        } else {
            Head::Missed {
                at_ms: Some(press.time_ms),
            }
        };
    }

    Heads {
        heads,
        shakes,
        trace,
        clicks,
    }
}

struct Heads {
    heads: Vec<Head>,
    shakes: Vec<(usize, f64)>,
    trace: Vec<PressTrace>,
    clicks: Vec<Press>,
}

fn swept_at(cursor: &CursorTrack, window_closes_ms: f64, marked: Option<f64>, ruleset: Ruleset) -> f64 {
    if !ruleset.slider_runs_on_whole_ms() {
        return window_closes_ms;
    }
    let next = window_closes_ms + 1.0;
    let Some(period) = marked else {
        return next;
    };
    let frames = cursor.frames();
    let at = frames.partition_point(|frame| frame.time_ms as f64 <= window_closes_ms);
    frames
        .get(at)
        .map(|frame| frame.time_ms as f64)
        .filter(|written| written - window_closes_ms <= period)
        .unwrap_or(next)
}

fn written_off_before(frames: &[ReplayFrame], press: usize, window_closes_ms: f64) -> bool {
    frames.partition_point(|frame| frame.time_ms as f64 <= window_closes_ms) < press
}

fn past_it(object: &TimedObject, time_ms: f64, window_50: f64, ruleset: Ruleset) -> bool {
    if object.is_spinner() {
        time_ms > object.end_ms
    } else if object.is_slider() && ruleset.slider_runs_on_whole_ms() {
        time_ms > object.end_ms || time_ms - 1.0 > object.start_ms + window_50
    } else {
        time_ms - 1.0 > object.start_ms + window_50
    }
}

fn build_events(
    timeline: &Timeline,
    cursor: &CursorTrack,
    index: usize,
    object: &TimedObject,
    head: Head,
    ruleset: Ruleset,
    marks: Option<Marks>,
    out: &mut Vec<Event>,
) {
    let difficulty = &timeline.difficulty;
    let window = marks.map(|marks| marks.period_ms);

    match &object.kind {
        TimedKind::Circle => {
            let (time_ms, result, error_ms) = match head {
                Head::Hit { press, error_ms } => (
                    press.time_ms,
                    window_judgement(error_ms, difficulty),
                    Some(error_ms),
                ),
                Head::Missed { at_ms } => (
                    at_ms.unwrap_or_else(|| swept_at(cursor, object.start_ms + difficulty.hit_window_50(), window, ruleset)),
                    Judgement::Miss,
                    None,
                ),
            };
            out.push(Event {
                time_ms,
                scored_ms: time_ms,
                object_index: index,
                part: Part::Circle,
                result,
                error_ms,
                combo_after: 0,
            });
        }

        TimedKind::Slider { .. } => {
            build_slider_events(timeline, cursor, index, object, head, ruleset, marks, out)
        }

        TimedKind::Spinner => {
            let spin = Spin {
                rate: timeline.rate(),
                ..ruleset.spin()
            };
            let turns = spinner_spin_times(cursor, object.start_ms, object.end_ms, spin);
            let rotations = if ruleset.spinner_counts_half_turns() {
                turns.len() as f64
            } else {
                spinner_half_turns(cursor, object.start_ms, object.end_ms, spin)
            };
            let required = if ruleset.spinner_counts_half_turns() {
                required_half_turns(difficulty, object.duration_ms())
            } else {
                required_spins(difficulty, object.duration_ms()) * 2.0
            };

            let spare = spare_spins(difficulty, object.duration_ms()) as i64;
            for (turn, at) in turns.iter().enumerate() {
                let Some(part) = spinner_turn(turn as i64 + 1, required as i64, spare, ruleset)
                else {
                    continue;
                };
                out.push(Event {
                    time_ms: *at,
                    scored_ms: *at,
                    object_index: index,
                    part,
                    result: Judgement::Great,
                    error_ms: None,
                    combo_after: 0,
                });
            }
            out.push(Event {
                time_ms: object.end_ms,
                scored_ms: if ruleset.spinner_counts_half_turns() {
                    after_the_rest_of_its_update(cursor, swept_at(cursor, object.end_ms.trunc(), window, ruleset))
                } else {
                    object.end_ms
                },
                object_index: index,
                part: Part::Spinner,
                result: spinner_judgement(rotations, required, ruleset),
                error_ms: None,
                combo_after: 0,
            });
        }
    }
}

fn build_slider_events(
    timeline: &Timeline,
    cursor: &CursorTrack,
    index: usize,
    object: &TimedObject,
    head: Head,
    ruleset: Ruleset,
    marks: Option<Marks>,
    out: &mut Vec<Event>,
) {
    let difficulty = &timeline.difficulty;
    let window = marks.map(|marks| marks.period_ms);
    let noticed = marks.map(|marks| marks.noticed_within_ms);

    let closes = object.start_ms + difficulty.hit_window_50();
    let (head_time, head_error) = match head {
        Head::Hit { press, .. } if press.time_ms > closes && ruleset.slider_runs_on_whole_ms() => {
            (swept_at(cursor, closes, window, ruleset), None)
        }
        Head::Hit { press, error_ms } => (press.time_ms, Some(error_ms)),

        Head::Missed { at_ms } => (
            at_ms.unwrap_or_else(|| swept_at(cursor, closes, window, ruleset)),
            None,
        ),
    };
    let head_unseen = if ruleset.slider_runs_on_whole_ms() && head_time > closes {
        if noticed.is_some_and(|within| head_time - closes <= within) {
            after_the_rest_of_its_update(cursor, head_time)
        } else {
            closes + 1.0 + SWEEP_COMES_LAST_MS
        }
    } else {
        head_time
    };
    let head_hit = match head {
        Head::Hit { error_ms, .. } if ruleset.slider_runs_on_whole_ms() => {
            !window_judgement(error_ms, difficulty).is_miss()
        }
        Head::Hit { error_ms, .. } => error_ms.abs() <= difficulty.hit_window_50(),
        Head::Missed { .. } => false,
    };

    let head_press = match head {
        Head::Hit { press, .. } if head_hit => Some(press),
        _ => None,
    };

    out.push(Event {
        time_ms: head_time,
        scored_ms: head_unseen,
        object_index: index,
        part: Part::SliderHead,
        result: Judgement::from_flag(head_hit),
        error_ms: head_error,
        combo_after: 0,
    });

    let mut parts_total = 1u32;
    let mut parts_hit = u32::from(head_hit);

    let (mut parts, early) = slider_parts(object, ruleset);
    if !ruleset.slider_runs_on_whole_ms() {
        // lazer will not award nested points until the head is judged.
        // This matters on short sliders whose tail opens during the hit window.
        let mut ready = head_unseen;
        for (at, part) in &mut parts {
            if *part == Part::SliderTail {
                // Replays record inputs on whole milliseconds. Never use
                // the held state just before a fractional tail opens.
                *at = at.ceil().min(object.end_ms);
            }
            ready = ready.max(*at);
            *at = ready;
        }
    }
    let mut tracked = match window {
        Some(window) => track_slider_on_frames(
            cursor,
            object,
            difficulty,
            &parts,
            &early,
            head_press,
            ruleset,
            window,
        ),
        None => track_slider(
            cursor,
            object,
            difficulty,
            &parts,
            head_press,
            ruleset,
        ),
    };

    if window.is_some() && !head_hit {
        if let Some((time_ms, Part::SliderTail, hit)) = tracked.last_mut() {
            // After a missed head, check for a regrab through the same
            // scoring frame window used by the recorded-frame pass.
            let frame_time = *time_ms as i64;
            let has_tail_frame = cursor.has_frame_at(frame_time)
                || (early.last().copied().unwrap_or(false) && cursor.has_frame_at(frame_time - 1));
            if !*hit && has_tail_frame {
                let path_tracking = track_slider(cursor, object, difficulty, &parts, head_press, ruleset);
                *hit = path_tracking.last().is_some_and(|part| part.2);
            }
        }
    }

    for (time_ms, part, hit) in tracked {
        parts_total += 1;
        parts_hit += u32::from(hit);
        out.push(Event {
            time_ms: if part == Part::SliderTail {
                object.end_ms
            } else {
                time_ms
            },
            scored_ms: if part == Part::SliderTail && !ruleset.slider_runs_on_whole_ms() && !hit {
                object.end_ms.max(time_ms)
            } else {
                time_ms
            },
            object_index: index,
            part,
            result: Judgement::from_flag(hit),
            error_ms: None,
            combo_after: 0,
        });
    }

    let head_only_slider = ruleset.slider_runs_on_whole_ms()
        && !ruleset.slider_verdict_from_head()
        && matches!(&object.kind, TimedKind::Slider { path, .. } if path.length() == 0.0);
    let result = if head_only_slider {
        // The unjudged repeats still count toward the grade on a zero-length slider.
        match object.kind {
            TimedKind::Slider { slides, .. } if slides > 1 => {
                slider_judgement(u32::from(head_hit), slides + 1)
            }
            _ => Judgement::from_flag(head_hit),
        }
    } else if ruleset.slider_verdict_from_head() {
        let from_head = match head {
            Head::Hit { error_ms, .. } => window_judgement(error_ms, difficulty),
            Head::Missed { .. } => Judgement::Miss,
        };
        if ruleset.slider_verdict_also_needs_its_pieces() {
            let pieces = slider_judgement(parts_hit, parts_total);
            if head_hit {
                score_v2_slider(pieces, from_head)
            } else if pieces.is_miss() {
                Judgement::Miss
            } else {
                Judgement::Meh
            }
        } else {
            from_head
        }
    } else {
        slider_judgement(parts_hit, parts_total)
    };

    let verdict_at = if ruleset.slider_verdict_from_head() && !ruleset.slider_verdict_also_needs_its_pieces() {
        head_unseen
    } else {
        object.end_ms
    };
    let verdict_scored_at = if head_only_slider {
        head_unseen
    } else if ruleset.slider_runs_on_whole_ms() {
        after_the_rest_of_its_update(cursor, swept_at(cursor, object.end_ms.trunc() - 1.0, window, ruleset))
    } else {
        verdict_at
    };
    out.push(Event {
        time_ms: verdict_at,
        scored_ms: verdict_scored_at,
        object_index: index,
        part: Part::Slider,
        result,
        error_ms: None,
        combo_after: 0,
    });
}

fn score_v2_slider(from_pieces: Judgement, from_head: Judgement) -> Judgement {
    use Judgement::{Great, Meh, Miss, Ok};
    let at_least_ok = |j: Judgement| matches!(j, Great | Ok);
    if from_pieces == Great && from_head == Great {
        Great
    } else if at_least_ok(from_pieces) && at_least_ok(from_head) {
        Ok
    } else if from_pieces != Miss && from_head != Miss {
        Meh
    } else {
        Miss
    }
}

pub(crate) fn window_judgement(
    error_ms: f64,
    difficulty: &dossier_beatmap::Difficulty,
) -> Judgement {
    let error = error_ms.abs();
    if error < difficulty.hit_window_300() {
        Judgement::Great
    } else if error < difficulty.hit_window_100() {
        Judgement::Ok
    } else if error < difficulty.hit_window_50() {
        Judgement::Meh
    } else {
        Judgement::Miss
    }
}

fn slider_judgement(hit: u32, total: u32) -> Judgement {
    if total == 0 || hit == total {
        Judgement::Great
    } else if hit * 2 >= total {
        Judgement::Ok
    } else if hit > 0 {
        Judgement::Meh
    } else {
        Judgement::Miss
    }
}

pub fn tail_check_ms(object: &TimedObject) -> f64 {
    let half_slide = object
        .slide_duration_ms()
        .map_or(0.0, |duration| object.start_ms + duration / 2.0);
    (object.end_ms - TAIL_LENIENCE_MS)
        .max(half_slide)
        .max(object.start_ms)
}

fn slider_parts(object: &TimedObject, ruleset: Ruleset) -> (Vec<(f64, Part)>, Vec<bool>) {
    // Stable includes zero-length repeats in theoretical max combo but never judges them.
    let repeats = if ruleset.slider_runs_on_whole_ms()
        && matches!(&object.kind, TimedKind::Slider { path, .. } if path.length() == 0.0)
    {
        Vec::new()
    } else {
        object.repeat_times()
    };
    let mut parts: Vec<(f64, Part)> = object
        .tick_times()
        .into_iter()
        .map(|t| (t, Part::SliderTick))
        .chain(
            repeats
                .into_iter()
                .map(|t| (t, Part::SliderRepeat)),
        )
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    parts.push((tail_check_ms(object), Part::SliderTail));
    if !ruleset.slider_runs_on_whole_ms() {
        let early = vec![false; parts.len()];
        return (parts, early);
    }
    let on_the_edge = |raw: f64| raw - raw.trunc() < WHOLE_MS_DOUBT;
    let last = parts.len() - 1;
    let mut early: Vec<bool> = parts.iter().map(|&(raw, _)| on_the_edge(raw)).collect();
    for part in &mut parts[..last] {
        part.0 = part.0.trunc();
    }
    early[last] = on_the_edge(object.last_point_ms());
    parts[last].0 = tail_check_whole_ms(object);
    (parts, early)
}

#[derive(Debug, Clone, Copy)]
struct Marks {
    period_ms: f64,
    noticed_within_ms: f64,
}

fn frame_marks(timeline: &Timeline, cursor: &CursorTrack, ruleset: Ruleset) -> Option<Marks> {
    if !ruleset.slider_runs_on_whole_ms() {
        return None;
    }
    let frames = cursor.frames();
    let mut waits = Vec::new();
    let period_ms = FRAME_PERIOD_MS * timeline.rate();
    let near_ms = 2.0 * timeline.rate();
    let frame_delay = |from: f64| {
        let next = frames.partition_point(|frame| (frame.time_ms as f64) < from);
        frames.get(next).map_or(f64::INFINITY, |frame| frame.time_ms as f64 - from)
    };
    let mut near_piece = 0usize;
    let mut near_control = 0usize;
    for object in &timeline.objects {
        if !matches!(object.kind, TimedKind::Slider { .. }) {
            continue;
        }
        let (parts, early) = slider_parts(object, ruleset);
        let swept = track_slider(cursor, object, &timeline.difficulty, &parts, None, ruleset);
        for (at, (time_ms, _, landed)) in swept.into_iter().enumerate() {
            if !landed {
                continue;
            }
            let from = if early.get(at).copied().unwrap_or(false) { time_ms - 1.0 } else { time_ms };
            let delay = frame_delay(from);
            near_piece += usize::from(delay <= near_ms);
            near_control += usize::from(frame_delay(from + period_ms / 2.0) <= near_ms);
            waits.push((delay - (time_ms - from)).max(0.0));
        }
    }
    if waits.len() < FEWEST_PIECES_TO_READ_FRAMES {
        return None;
    }
    waits.sort_by(f64::total_cmp);
    let within = |share: f64| waits[((waits.len() as f64 * share) as usize).min(waits.len() - 1)];
    // Compare scoring instants with nearby off-beat instants to distinguish forced frames
    // from a recording that simply has many frames everywhere.
    let score_aligned = near_piece.saturating_sub(near_control) > waits.len() / 2;
    (score_aligned || within(FRAME_WAIT_SHARE) <= LONGEST_WAIT_FOR_A_FRAME_MS * timeline.rate()).then_some(Marks {
        period_ms,
        noticed_within_ms: within(UPDATE_WAIT_SHARE),
    })
}

#[allow(clippy::too_many_arguments)]
fn track_slider_on_frames(
    cursor: &CursorTrack,
    object: &TimedObject,
    difficulty: &dossier_beatmap::Difficulty,
    parts: &[(f64, Part)],
    early: &[bool],
    head_press: Option<Press>,
    ruleset: Ruleset,
    window: f64,
) -> Vec<(f64, Part, bool)> {
    let radius = difficulty.circle_radius();
    let follow = radius * FOLLOW_CIRCLE_SCALE;
    let frames = cursor.frames();

    let mut sliding = false;
    let mut slide_start = f64::INFINITY;
    let mut down_button = Side::NONE;
    let mut head_seeded = false;
    let mut judged = 0usize;
    let mut out = Vec::with_capacity(parts.len());

    let from = frames.partition_point(|frame| (frame.time_ms as f64) < object.start_ms);
    for (index, frame) in frames.iter().enumerate().skip(from) {
        let now = frame.time_ms as f64;
        let previous = index.checked_sub(1).map(|i| frames[i].time_ms as f64);
        while let Some(&(time_ms, part)) = parts.get(judged) {
            // A delayed update can still observe an uninterrupted hold across one scoring point.
            let held_across_point = sliding
                && previous.is_some_and(|at| {
                    at < time_ms && (judged == 0 || parts[judged - 1].0 <= at)
                })
                && parts.get(judged + 1).is_none_or(|next| next.0 > now);
            if now <= time_ms + window || held_across_point {
                break;
            }
            out.push((time_ms, part, false));
            judged += 1;
        }
        if judged == parts.len() {
            break;
        }

        if let Some(press) = head_press {
            if !head_seeded && press.frame.map_or(now >= press.time_ms, |at| index >= at) {
                head_seeded = true;
                if let Some(b) = press.frame.and_then(|at| cursor.buttons_on(at))
                    .or_else(|| cursor.buttons_at(press.time_ms)) {
                    down_button = if b.left_edge {
                        Side::LEFT
                    } else if b.right_edge {
                        Side::RIGHT
                    } else {
                        b.down
                    };
                }
            }
        }

        let acceptable = match cursor.buttons_on(index) {
            Some(buttons) => {
                let swap = buttons.down.any()
                    && !(buttons.last == Side::BOTH && buttons.last2 == buttons.down);
                let mut ok = false;
                if buttons.down.any() {
                    if down_button == Side::NONE || (buttons.down != Side::BOTH && swap) {
                        down_button = if buttons.left_edge {
                            Side::LEFT
                        } else if buttons.right_edge {
                            Side::RIGHT
                        } else {
                            buttons.down
                        };
                        ok = true;
                    } else if buttons.down.overlaps(down_button) {
                        ok = true;
                    }
                } else {
                    down_button = Side::NONE;
                }
                ok || swap || ruleset.relax
            }
            None => ruleset.relax,
        };
        let ball_time = if now <= object.end_ms + window { now.min(object.end_ms) } else { now };
        let at = Point { x: f64::from(frame.x), y: f64::from(frame.y) };
        let tracking = acceptable && object.ball_on_whole_ms(ball_time)
            .is_some_and(|ball| at.distance_to(ball) < if sliding { follow } else { radius });
        if tracking && !sliding {
            sliding = true;
            slide_start = now;
        }

        while let Some(&(time_ms, part)) = parts.get(judged) {
            let due = if early.get(judged).copied().unwrap_or(false) { time_ms - 1.0 } else { time_ms };
            if now < due {
                break;
            }
            let mut hit = tracking && slide_start <= time_ms;
            if hit && part == Part::SliderTail
                && now > time_ms + TAIL_FRAME_TOLERANCE_MS * window / FRAME_PERIOD_MS
                && previous.is_some_and(|at| now - at <= window)
            {
                // A periodic frame can arrive after the check and place the cursor
                // in range of the new ball position after the tail was missed.
                hit = object.ball_on_whole_ms(time_ms)
                    .is_some_and(|ball| at.distance_to(ball) < follow);
            }
            out.push((time_ms, part, hit));
            judged += 1;
        }

        if !tracking {
            sliding = false;
        }
    }

    for &(time_ms, part) in &parts[judged.min(parts.len())..] {
        out.push((time_ms, part, false));
    }
    out
}

pub fn tail_check_whole_ms(object: &TimedObject) -> f64 {
    let end = object.end_ms.trunc();
    let half = object.start_ms + ((end - object.start_ms) / 2.0).trunc();
    (object.last_point_ms().trunc() - TAIL_LENIENCE_MS).max(half)
}

pub fn required_half_turns(difficulty: &dossier_beatmap::Difficulty, duration_ms: f64) -> f64 {
    (difficulty.half_spins_per_second() * duration_ms / 1000.0).floor()
}

pub fn required_spins(difficulty: &dossier_beatmap::Difficulty, duration_ms: f64) -> f64 {
    (difficulty.half_spins_per_second() / 2.0 * duration_ms / 1000.0 + 0.0001).floor()
}

const LAZER_BONUS_GAP: i64 = 2;

fn spinner_turn(turn: i64, required: i64, spare: i64, ruleset: Ruleset) -> Option<Part> {
    if ruleset.spinner_counts_half_turns() {
        let bonus_from = required + 3;
        return Some(if turn > bonus_from && (turn - bonus_from) % 2 == 0 {
            Part::SpinnerBonus
        } else if turn > 1 && turn % 2 == 0 {
            Part::SpinnerPoints
        } else {
            Part::SpinnerSpin
        });
    }
    if turn % 2 != 0 {
        return None;
    }
    let spun = turn / 2;
    let plain_until = required / 2 + LAZER_BONUS_GAP;
    if spun <= plain_until {
        Some(Part::SpinnerPoints)
    } else if spun <= plain_until + spare {
        Some(Part::SpinnerBonus)
    } else {
        None
    }
}

pub fn spare_spins(difficulty: &dossier_beatmap::Difficulty, duration_ms: f64) -> f64 {
    let full = (difficulty.full_score_spins_per_second() * duration_ms / 1000.0 + 0.0001).floor();
    let required = required_spins(difficulty, duration_ms);
    (full - required - LAZER_BONUS_GAP as f64).max(0.0)
}

fn spinner_judgement(half_turns: f64, required: f64, ruleset: Ruleset) -> Judgement {
    if required <= 0.0 {
        return Judgement::Great;
    }
    if !ruleset.spinner_counts_half_turns() {
        let progress = half_turns / required;
        return if progress >= 1.0 {
            Judgement::Great
        } else if progress > 0.9 {
            Judgement::Ok
        } else if progress > 0.75 {
            Judgement::Meh
        } else {
            Judgement::Miss
        };
    }
    let spun = half_turns.floor();
    if spun < (required / 4.0).floor() {
        Judgement::Miss
    } else if spun > required {
        Judgement::Great
    } else if spun > required - 2.0 {
        Judgement::Ok
    } else {
        Judgement::Meh
    }
}

fn track_slider(
    cursor: &CursorTrack,
    object: &TimedObject,
    difficulty: &dossier_beatmap::Difficulty,
    parts: &[(f64, Part)],
    head_press: Option<Press>,
    ruleset: Ruleset,
) -> Vec<(f64, Part, bool)> {
    let tail_window = ruleset.slider_is_scored_by_its_head();
    let whole_ms = ruleset.slider_runs_on_whole_ms();
    let relax = ruleset.relax;
    let forgiving = ruleset.a_late_head_forgives_what_it_swept_past();
    let radius = difficulty.circle_radius();
    let follow = radius * FOLLOW_CIRCLE_SCALE;

    let mut sliding = false;
    let mut down_button = Side::NONE;
    let mut head_seeded = false;
    let head_press_ms = head_press.map(|press| press.time_ms);
    let mut slide_start = f64::INFINITY;
    let mut judged = 0usize;
    let mut out = Vec::with_capacity(parts.len());

    let mut tail_pending: Option<f64> = None;
    let mut tail_hit = false;
    let mut tail_scored_at = None;

    let swept_past = forgiving
        && head_press_ms.is_some_and(|at| {
            match (object.ball_at(at.min(object.end_ms)), cursor.sample(at)) {
                (Some(ball), Some(sample)) => sample.pos.distance_to(ball) <= follow,
                _ => false,
            }
        });

    const MAX_JUDGE_SPAN_MS: f64 = 600_000.0;
    let mut instants: Vec<f64> = {
        let mut v = Vec::new();
        if object.start_ms.is_finite() && object.end_ms.is_finite() {
            let until = (object.end_ms + TAIL_LENIENCE_MS).min(object.start_ms + MAX_JUDGE_SPAN_MS);
            let mut t = object.start_ms.ceil();
            while t <= until {
                v.push(t);
                let next = t + 1.0;
                if next <= t {
                    break;
                }
                t = next;
            }
        }
        v
    };
    instants.extend(parts.iter().map(|&(t, _)| t));
    instants.sort_by(f64::total_cmp);

    for now in instants {
        let head_landing = tail_window && !head_seeded && head_press_ms.is_some_and(|at| now >= at);

        if let Some(press) = head_press {
            if !head_seeded && now >= press.time_ms {
                head_seeded = true;
                if let Some(b) = press.frame.and_then(|at| cursor.buttons_on(at))
                    .or_else(|| cursor.buttons_at(press.time_ms)) {
                    down_button = if b.left_edge {
                        Side::LEFT
                    } else if b.right_edge {
                        Side::RIGHT
                    } else {
                        b.down
                    };
                }
            }
        }

        // A scoring update and a following release can have the same
        // timestamp. Process the first sample when the tail window opens.
        let opens_tail = !whole_ms && parts.get(judged) == Some(&(now, Part::SliderTail));
        let buttons = if opens_tail {
            let first = cursor.frames().partition_point(|frame| (frame.time_ms as f64) < now);
            cursor.frames().get(first).filter(|frame| frame.time_ms as f64 == now)
                .and_then(|_| cursor.buttons_on(first)).or_else(|| cursor.buttons_at(now))
        } else {
            cursor.buttons_at(now)
        };
        let acceptable = match buttons {
            Some(buttons) => {
                let swap = buttons.down.any()
                    && !(buttons.last == Side::BOTH && buttons.last2 == buttons.down);
                let mut ok = false;
                if buttons.down.any() {
                    if down_button == Side::NONE || (buttons.down != Side::BOTH && swap) {
                        down_button = if buttons.left_edge {
                            Side::LEFT
                        } else if buttons.right_edge {
                            Side::RIGHT
                        } else {
                            buttons.down
                        };
                        ok = true;
                    } else if buttons.down.overlaps(down_button) {
                        ok = true;
                    }
                } else {
                    down_button = Side::NONE;
                }
                ok || swap || relax
            }
            None => relax,
        };
        let ball = if !whole_ms {
            object.ball_at(now.min(object.end_ms))
        } else if now.fract() == 0.0 {
            object.ball_on_whole_ms(now)
        } else {
            object.ball_at(now)
        };
        let allowable = match (ball, cursor.sample(now)) {
            (Some(ball), Some(sample)) => {
                let needed = if sliding || head_landing {
                    follow
                } else {
                    radius
                };
                let apart = sample.pos.distance_to(ball);
                acceptable && if whole_ms { apart < needed } else { apart <= needed }
            }
            _ => false,
        };

        if allowable && !sliding && (!whole_ms || (now.fract() == 0.0 && cursor.has_frame_at(now as i64))) {
            sliding = true;
            slide_start = now;
        }

        if let Some(&(time_ms, part)) = parts.get(judged) {
            if time_ms <= now {
                let forgiven =
                    swept_past && head_press_ms.is_some_and(|at| time_ms <= at);
                let landed = forgiven || (allowable && slide_start <= time_ms);
                if tail_window && part == Part::SliderTail {
                    tail_pending = Some(time_ms);
                    tail_hit = landed;
                    tail_scored_at = landed.then_some(now);
                } else {
                    out.push((time_ms, part, landed));
                }
                judged += 1;
            }
        }
        if let Some(at) = tail_pending {
            if now > at && now <= object.end_ms {
                if !tail_hit && allowable && slide_start <= now {
                    tail_hit = true;
                    tail_scored_at = Some(now);
                }
            }
        }

        if !allowable {
            sliding = false;
        }
    }

    if let Some(at) = tail_pending {
        out.push((tail_scored_at.unwrap_or(at), Part::SliderTail, tail_hit));
    }

    for &(time_ms, part) in &parts[judged.min(parts.len())..] {
        out.push((time_ms, part, false));
    }
    out
}

fn button_down(keys: dossier_replay::Keys, relax: bool) -> bool {
    relax || keys.is_pressed()
}

pub(crate) fn is_tracking(
    cursor: &CursorTrack,
    object: &TimedObject,
    time_ms: f64,
    radius: f64,
    relax: bool,
) -> bool {
    let Some(ball) = object.ball_at(time_ms) else {
        return false;
    };
    let Some(sample) = cursor.sample(time_ms) else {
        return false;
    };
    button_down(sample.keys, relax) && sample.pos.distance_to(ball) <= radius
}

pub fn spinner_half_turns(cursor: &CursorTrack, start_ms: f64, end_ms: f64, spin: Spin) -> f64 {
    spinner_sweep(cursor, start_ms, end_ms, spin).0
}

pub fn spinner_rpm(cursor: &CursorTrack, start_ms: f64, time_ms: f64, spin: Spin) -> f64 {
    const WINDOW_MS: f64 = 200.0;
    let from = (time_ms - WINDOW_MS).max(start_ms);
    let span = time_ms - from;
    if span < 1.0 {
        return 0.0;
    }
    spinner_half_turns(cursor, from, time_ms, spin) / 2.0 / span * 60_000.0
}

pub(crate) fn spinner_spin_times(cursor: &CursorTrack, start_ms: f64, end_ms: f64, spin: Spin) -> Vec<f64> {
    spinner_sweep(cursor, start_ms, end_ms, spin).1
}

fn spinner_sweep(
    cursor: &CursorTrack,
    start_ms: f64,
    end_ms: f64,
    spin: Spin,
) -> (f64, Vec<f64>) {
    if spin.spun_out && !spin.smoothed {
        let (turns, _, crossings) = spun_out_sweep(start_ms, end_ms);
        return (turns, crossings);
    }
    if spin.smoothed {
        smoothed_sweep(cursor, start_ms, end_ms, spin)
    } else {
        counted_sweep(cursor, start_ms, end_ms, spin)
    }
}

const SPUN_OUT_RADIANS_PER_MS: f64 = 0.03;

const SPIN_CEILING_RADIANS_PER_MS: f64 = 0.05;

const SPIN_BASE_ACCELERATION: f64 = 8e-5;

const SPIN_SHORT_SPINNER_MS: f64 = 5_000.0;

const SPIN_FRAME_MS: f64 = 50.0 / 3.0;

const SPIN_FRAME_LENIENCE_MS: f64 = 17.333_332_697_550_457;

const SIXTY_SHARE: f64 = 0.75;

#[derive(Debug, Clone, Copy, Default)]
pub struct Spin {
    pub spun_out: bool,
    pub relax: bool,
    pub smoothed: bool,
    pub rate: f64,
}

pub fn spin_acceleration(duration_ms: f64) -> f64 {
    SPIN_BASE_ACCELERATION + ((SPIN_SHORT_SPINNER_MS - duration_ms) / 1_000.0 / 2_000.0).max(0.0)
}

const USUAL_WAITS_START_AT_SHARE: f64 = 0.1;

fn shortest_usual_wait(waits: &mut [f64]) -> f64 {
    if waits.is_empty() {
        return f64::INFINITY;
    }
    waits.sort_by(f64::total_cmp);
    waits[((waits.len() as f64 * USUAL_WAITS_START_AT_SHARE) as usize).min(waits.len() - 1)]
}

fn smoothed_sweep(cursor: &CursorTrack, start_ms: f64, end_ms: f64, spin: Spin) -> (f64, Vec<f64>) {
    let rate = if spin.rate > 0.0 { spin.rate } else { 1.0 };
    let allowance = spin_acceleration(end_ms - start_ms) / rate;
    let period = SPIN_FRAME_MS * rate;
    let centre = Point::CENTRE;
    let frames = cursor.frames();

    let mut turned = 0.0f32;
    let mut counted = 0i64;
    let mut velocity = 0.0f64;
    let mut observed = 0.0f64;
    let mut smoothed = SPIN_FRAME_MS;
    let mut idle = 0u32;
    let mut facing: Option<f64> = None;
    let mut sampled: Option<f64> = None;
    let mut stepped = start_ms.floor();
    let mut crossings = Vec::new();
    let mut waits = Vec::new();

    let update = |to: f64, velocity: &mut f64, observed: f64, turned: &mut f32, stepped: &mut f64| {
        let elapsed = to - *stepped;
        *stepped = to;
        if elapsed <= 0.0 || to <= start_ms || to >= end_ms {
            return;
        }
        let allowance = allowance * elapsed;
        if spin.spun_out {
            *velocity = SPUN_OUT_RADIANS_PER_MS;
        } else if observed > *velocity {
            let most = if *velocity < 0.0 && spin.relax { allowance / 4.0 } else { allowance };
            *velocity += (observed - *velocity).min(most);
        } else {
            let most = if *velocity > 0.0 && spin.relax { allowance / 4.0 } else { allowance };
            *velocity += (observed - *velocity).max(-most);
        }
        *velocity = velocity.clamp(-SPIN_CEILING_RADIANS_PER_MS, SPIN_CEILING_RADIANS_PER_MS);
        let swept = (*velocity * elapsed) as f32;
        *turned += ((f64::from(swept) / PI) as f32).abs().min(1.0);
    };

    let first = frames.partition_point(|frame| (frame.time_ms as f64) < start_ms - period * 3.0);
    const MAX_SPINNER_SPAN_MS: f64 = 600_000.0;
    if !start_ms.is_finite() || !end_ms.is_finite() || end_ms <= start_ms {
        return (0.0, Vec::new());
    }
    let end_ms = end_ms.min(start_ms + MAX_SPINNER_SPAN_MS);
    let mut held = first.checked_sub(1).map(|before| frames[before].keys);
    for (offset, sample) in frames[first..].iter().enumerate() {
        let at = sample.time_ms as f64;
        if at > end_ms {
            break;
        }
        let pressed_or_let_go = held.is_some_and(|keys| keys != sample.keys);
        held = Some(sample.keys);
        let on_the_beat = sampled.is_none_or(|last| {
            if at <= last || !pressed_or_let_go {
                return at > last;
            }
            // Stable records key transitions between its regular 60 Hz
            // samples. A late press can be almost a full period from the
            // previous sample. Prefer the regular frame if it is closer to
            // the next tick, otherwise the spinner turns twice on one tick.
            let expected = last + period;
            at - last >= period * SIXTY_SHARE
                && !frames.get(first + offset + 1).is_some_and(|next| {
                    let later = next.time_ms as f64;
                    later > at && later <= end_ms && next.keys == sample.keys
                        && (later - expected).abs() < (at - expected).abs()
                })
        });
        if !on_the_beat {
            continue;
        }
        let gap = sampled.map_or(SPIN_FRAME_MS, |last| at - last);
        sampled = Some(at);
        if at < start_ms {
            continue;
        }
        waits.push(gap);
        while stepped + 1.0 < at {
            let to = stepped + 1.0;
            if to <= stepped {
                break;
            }
            update(to, &mut velocity, observed, &mut turned, &mut stepped);
        }

        let (dx, dy) = (f64::from(sample.x) - centre.x, f64::from(sample.y) - centre.y);
        let angle = f64::from(dy as f32).atan2(f64::from(dx as f32));
        let before = *facing.get_or_insert(angle);
        let mut step = angle - before;
        if step < -PI {
            step += TAU;
        } else if step > PI {
            step -= TAU;
        }
        let decay = 0.999f64.powf(gap);
        smoothed = decay * smoothed + (1.0 - decay) * gap;
        if step == 0.0 {
            observed = if idle < 1 { observed / 3.0 } else { 0.0 };
            idle += 1;
        } else {
            idle = 0;
            if !(spin.relax || sample.keys.is_pressed()) {
                step = 0.0;
            }
            observed = if step.abs() < PI {
                if smoothed / rate > SPIN_FRAME_LENIENCE_MS {
                    let over = gap / rate;
                    if over > 0.0 { step / over } else { 0.0 }
                } else {
                    step / SPIN_FRAME_MS
                }
            } else {
                0.0
            };
        }
        facing = Some(angle);

        if turned as i64 != counted {
            counted = turned as i64;
            crossings.push(at);
        }
        update(at, &mut velocity, observed, &mut turned, &mut stepped);
    }
    while stepped + 1.0 < end_ms {
        let to = stepped + 1.0;
        if to <= stepped {
            break;
        }
        update(to, &mut velocity, observed, &mut turned, &mut stepped);
    }
    let ended = frames[frames.partition_point(|frame| frame.time_ms as f64 <= end_ms)..]
        .first()
        .map(|frame| frame.time_ms as f64);
    if let (Some(ended), Some(last)) = (ended, sampled) {
        if turned as i64 != counted && ended - last >= shortest_usual_wait(&mut waits) {
            crossings.push(end_ms);
        }
    }
    (f64::from(turned), crossings)
}

fn spun_out_sweep(start_ms: f64, end_ms: f64) -> (f64, f64, Vec<f64>) {
    const MAX_SPUN_OUT_TURNS: usize = 100_000;
    if !start_ms.is_finite() || !end_ms.is_finite() || end_ms <= start_ms {
        return (0.0, 0.0, Vec::new());
    }
    let swept = (end_ms - start_ms).clamp(0.0, 600_000.0) * SPUN_OUT_RADIANS_PER_MS;
    let halves = swept / PI;
    let each = PI / SPUN_OUT_RADIANS_PER_MS;
    let count = (halves.max(0.0) as usize).min(MAX_SPUN_OUT_TURNS);
    let turns = (1..=count)
        .map(|crossed| start_ms + crossed as f64 * each)
        .collect();
    (halves, swept / TAU, turns)
}

fn counted_sweep(cursor: &CursorTrack, start_ms: f64, end_ms: f64, spin: Spin) -> (f64, Vec<f64>) {
    if !start_ms.is_finite() || !end_ms.is_finite() || end_ms <= start_ms {
        return (0.0, Vec::new());
    }
    // lazer applies the true gameplay rate to each angular delta before
    // accumulating full rotations, including custom DT/NC and HT/DC rates.
    let rate = if spin.rate.is_finite() && spin.rate > 0.0 { spin.rate } else { 1.0 };
    let centre = Point::CENTRE;
    let mut accumulated = 0.0f64;
    let mut at_last = 0.0f64;
    let mut widest = 0.0f64;
    let mut completed = 0.0f64;
    let mut previous: Option<f64> = None;
    let mut turned = 0.0f64;
    let mut crossings = Vec::new();
    let mut was_at = start_ms;

    let frames = cursor.frames();
    let first = frames.partition_point(|frame| (frame.time_ms as f64) < start_ms);
    for sample in &frames[first..] {
        let at = sample.time_ms as f64;
        if at > end_ms {
            break;
        }
        let (dx, dy) = (f64::from(sample.x) - centre.x, f64::from(sample.y) - centre.y);
        if !dx.is_finite() || !dy.is_finite() || dx.hypot(dy) < 1e-9 {
            continue;
        }
        let angle = dy.atan2(dx);
        if !angle.is_finite() {
            continue;
        }
        let Some(before) = previous else {
            previous = Some(angle);
            was_at = at;
            continue;
        };
        previous = Some(angle);

        let mut step = angle - before;
        while step > PI {
            step -= TAU;
        }
        while step < -PI {
            step += TAU;
        }
        if !(spin.relax || sample.keys.is_pressed()) {
            step = 0.0;
        }
        if step != 0.0 {
            accumulated += step * rate;
            widest = widest.max((accumulated - at_last).abs());
            while widest.is_finite() && widest >= TAU {
                let way = (accumulated - at_last).signum();
                completed += 1.0;
                at_last += way * TAU;
                widest = (accumulated - at_last).abs();
            }
        }

        let before_turn = turned;
        turned = (completed * TAU + widest) / PI;
        let mut crossed = before_turn.floor() + 1.0;
        while crossed.is_finite() && crossed <= turned && crossings.len() < 100_000 {
            let share = if turned > before_turn {
                (crossed - before_turn) / (turned - before_turn)
            } else {
                0.0
            };
            crossings.push(was_at + (at - was_at) * share);
            let next = crossed + 1.0;
            if next <= crossed {
                break;
            }
            crossed = next;
        }
        was_at = at;
    }
    (turned, crossings)
}

pub fn spinner_facing(cursor: &CursorTrack, start_ms: f64, end_ms: f64, spin: Spin) -> f64 {
    if spin.spun_out && !spin.smoothed {
        return spun_out_sweep(start_ms, end_ms).1;
    }
    raw_facing(cursor, start_ms, end_ms)
}

fn raw_facing(cursor: &CursorTrack, start_ms: f64, end_ms: f64) -> f64 {
    if !start_ms.is_finite() || !end_ms.is_finite() || end_ms <= start_ms {
        return 0.0;
    }
    let centre = Point::CENTRE;
    let mut facing = 0.0;
    let mut previous: Option<f64> = None;
    let frames = cursor.frames();
    let first = frames.partition_point(|frame| (frame.time_ms as f64) < start_ms);
    for sample in &frames[first..] {
        let at = sample.time_ms as f64;
        if at > end_ms {
            break;
        }
        let (dx, dy) = (f64::from(sample.x) - centre.x, f64::from(sample.y) - centre.y);
        if !dx.is_finite() || !dy.is_finite() || dx.hypot(dy) < 1e-9 {
            continue;
        }
        let angle = dy.atan2(dx);
        if !angle.is_finite() {
            continue;
        }
        if let Some(before) = previous {
            let mut step = angle - before;
            while step > PI {
                step -= TAU;
            }
            while step < -PI {
                step += TAU;
            }
            facing += step;
        }
        previous = Some(angle);
    }
    facing / TAU
}
