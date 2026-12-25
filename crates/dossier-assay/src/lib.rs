pub mod aim;
pub mod flashlight;
pub mod legacy;
pub mod mania;
pub mod performance;
pub mod preprocessing;
pub mod reading;
pub mod slider;
pub mod speed;
pub mod strain;
pub mod utils;

use dossier_beatmap::Beatmap;
use dossier_replay::Mods;
use dossier_sim::{TimedKind, TimedObject, Timeline};

use crate::slider::{nested_objects, tick_distance, NestedObject};

#[derive(Debug, Clone, Default)]
pub struct Attributes {
    pub max_combo: u32,
    pub aim_difficulty: f64,
    pub speed_difficulty: f64,
    pub slider_factor: f64,
    pub aim_difficult_slider_count: f64,
    pub aim_difficult_strain_count: f64,
    pub speed_difficult_strain_count: f64,
    pub speed_note_count: f64,

    pub overall_difficulty_raw: f64,
    pub clock_rate: Option<f64>,
    pub reading_difficulty: f64,
    pub reading_difficult_note_count: f64,
    pub flashlight_difficulty: f64,
    pub aim_top_weighted_slider_factor: f64,
    pub speed_top_weighted_slider_factor: f64,

    pub hit_circle_count: u32,
    pub slider_count: u32,
    pub spinner_count: u32,

    pub large_tick_count: u32,

    pub nested_score_per_object: f64,
    pub legacy_score_base_multiplier: f64,
    pub maximum_legacy_combo_score: f64,

    pub star_rating: f64,
}

pub(crate) const PERFORMANCE_NORM_EXPONENT: f64 = 1.1;
pub(crate) const PERFORMANCE_BASE_MULTIPLIER: f64 = 1.12;

pub fn hit_windows(overall_difficulty: f64, clock_rate: f64) -> (f64, f64, f64) {
    let at = |min, mid, max| {
        (dossier_beatmap::difficulty_range(overall_difficulty, min, mid, max).floor() - 0.5)
            / clock_rate
    };
    (
        at(80.0, 50.0, 20.0),
        at(140.0, 100.0, 60.0),
        at(200.0, 150.0, 100.0),
    )
}

pub fn attributes(beatmap: &Beatmap, mods: Mods) -> Attributes {
    DifficultyProgress::new(beatmap, &Timeline::build(beatmap, mods)).after(beatmap.objects.len())
}

#[derive(Clone, Copy, Default)]
struct Totals {
    circles: u32,
    sliders: u32,
    spinners: u32,
    ticks: u32,
    combo: u32,
    nested: f64,
    combo_points: f64,
}

/// Reuse the same geometry and clock for every PP sample. In particular,
/// randomised notes near a boundary may depend on later objects, so cutting
/// the map and rerunning the mod for every sample changes earlier positions.
pub struct DifficultyProgress {
    objects: Vec<preprocessing::DiffObject>,
    totals: Vec<Totals>,
    mods: Mods,
    clock_rate: f64,
    od: f64,
    base_multiplier: f64,
}

impl DifficultyProgress {
    pub fn new(beatmap: &Beatmap, timeline: &Timeline) -> Self {
        let (objects, parts) = preprocessing::prepare(beatmap, timeline);
        let base_multiplier = f64::from(legacy::difficulty_peppy_stars(beatmap));
        let mut totals = Vec::with_capacity(timeline.objects.len() + 1);
        let mut tally = Totals::default();
        totals.push(tally);
        for (object, parts) in timeline.objects.iter().zip(parts) {
            match &object.kind {
                TimedKind::Circle => tally.circles += 1,
                TimedKind::Spinner => tally.spinners += 1,
                TimedKind::Slider { .. } => {
                    tally.sliders += 1;
                    tally.ticks += parts.iter().filter(|part| {
                        matches!(part.kind, slider::Nested::Tick | slider::Nested::Repeat)
                    }).count() as u32;
                }
            }
            tally.combo += if object.is_slider() { parts.len() as u32 } else { 1 };
            tally.nested += legacy::nested_points(object, &parts);
            tally.combo_points += legacy::combo_points(tally.combo, base_multiplier);
            totals.push(tally);
        }
        Self {
            objects, totals, mods: timeline.mods, clock_rate: timeline.rate(),
            od: timeline.difficulty.overall_difficulty, base_multiplier,
        }
    }

    pub fn after(&self, played: usize) -> Attributes {
        let n = played.min(self.totals.len() - 1);
        let totals = self.totals[n];
        let parts = &self.objects[..n.saturating_sub(1)];
        Attributes {
            max_combo: totals.combo,
            hit_circle_count: totals.circles,
            slider_count: totals.sliders,
            spinner_count: totals.spinners,
            large_tick_count: totals.ticks,
            nested_score_per_object: totals.nested / (n as f64).max(1.0),
            legacy_score_base_multiplier: self.base_multiplier,
            maximum_legacy_combo_score: totals.combo_points,
            overall_difficulty_raw: self.od,
            clock_rate: Some(self.clock_rate),
            ..skills(parts, self.mods)
        }
    }
}

fn skills(objects: &[preprocessing::DiffObject], mods: Mods) -> Attributes {
    use dossier_replay::bits;
    let relax = mods.contains(bits::RELAX);
    let touch = mods.contains(bits::TOUCH_DEVICE);
    let autopilot = mods.contains(bits::AUTOPILOT);

    let mut with = aim::Aim::of(objects, true, relax, touch, autopilot);
    let mut without = aim::Aim::of(objects, false, relax, touch, autopilot);
    let aim_value = with.difficulty_value();
    let aim_rating = aim::difficulty_rating(aim_value);

    let mut speed = speed::Speed::of(objects, relax);
    let speed_value = speed.difficulty_value();

    let hidden = mods.contains(bits::HIDDEN);
    let mut reading = reading::Reading::of(objects, hidden, relax, touch, autopilot);
    let reading_value = reading.difficulty_value();
    let reading_rating = reading::difficulty_rating(reading_value);

    let has_flashlight = mods.contains(bits::FLASHLIGHT);
    let torch = flashlight::Flashlight::of(
        objects,
        has_flashlight,
        hidden,
        relax,
        touch,
        autopilot,
        objects.len() + 1,
    );
    let flashlight_rating = if has_flashlight {
        flashlight::difficulty_rating(torch.difficulty_value())
    } else {
        0.0
    };

    let cognition = flashlight::sum_cognition(
        speed::harmonic_to_performance(reading_rating),
        flashlight::difficulty_to_performance(flashlight_rating),
        PERFORMANCE_NORM_EXPONENT,
    );
    let base = utils::norm(
        PERFORMANCE_NORM_EXPONENT,
        &[
            aim::difficulty_to_performance(aim_rating),
            speed::harmonic_to_performance(speed::difficulty_rating(speed_value)),
            cognition,
        ],
    );
    let star_rating = (base * PERFORMANCE_BASE_MULTIPLIER).cbrt();

    let no_slider_value = without.difficulty_value();
    let aim_slider_count = without.count_top_weighted_sliders(no_slider_value);
    let aim_strain_count = without.top_weighted_strains(no_slider_value);
    let aim_top_weighted_slider_factor =
        aim_slider_count / (aim_strain_count - aim_slider_count).max(1.0);
    let speed_slider_count = speed.count_top_weighted_sliders(speed_value);
    let speed_strain_count = speed.top_weighted_strains(speed_value);
    let speed_top_weighted_slider_factor =
        speed_slider_count / (speed_strain_count - speed_slider_count).max(1.0);

    Attributes {
        aim_difficulty: aim_rating,
        speed_difficulty: speed::difficulty_rating(speed_value),
        slider_factor: if aim_value > 0.0 {
            aim::difficulty_rating(without.difficulty_value()) / aim_rating
        } else {
            1.0
        },
        aim_difficult_slider_count: with.difficult_sliders(),
        aim_difficult_strain_count: with.top_weighted_strains(aim_value),

        speed_difficult_strain_count: speed.top_weighted_strains(speed_value),
        reading_difficult_note_count: reading.top_weighted_notes(reading_value),
        speed_note_count: speed.note_count(),
        reading_difficulty: reading_rating,
        flashlight_difficulty: flashlight_rating,
        star_rating,
        aim_top_weighted_slider_factor,
        speed_top_weighted_slider_factor,
        ..Attributes::default()
    }
}

pub fn aim_difficulty(beatmap: &Beatmap, mods: Mods) -> (f64, f64) {
    use dossier_replay::bits;
    let objects = preprocessing::difficulty_objects(beatmap, mods);
    let relax = mods.contains(bits::RELAX);
    let touch = mods.contains(bits::TOUCH_DEVICE);
    let autopilot = mods.contains(bits::AUTOPILOT);

    let mut with = aim::Aim::of(&objects, true, relax, touch, autopilot);
    let mut without = aim::Aim::of(&objects, false, relax, touch, autopilot);
    let value = with.difficulty_value();
    let rating = aim::difficulty_rating(value);
    let slider_factor = if value > 0.0 {
        aim::difficulty_rating(without.difficulty_value()) / rating
    } else {
        1.0
    };
    (rating, slider_factor)
}

pub fn speed_difficulty(beatmap: &Beatmap, mods: Mods) -> f64 {
    let objects = preprocessing::difficulty_objects(beatmap, mods);
    let relax = mods.contains(dossier_replay::bits::RELAX);
    let mut skill = speed::Speed::of(&objects, relax);
    speed::difficulty_rating(skill.difficulty_value())
}

pub fn slider_parts(beatmap: &Beatmap, object: &TimedObject) -> Vec<NestedObject> {
    let TimedKind::Slider {
        path,
        slides,
        slide_duration_ms,
        ..
    } = &object.kind
    else {
        return Vec::new();
    };
    let velocity = if *slide_duration_ms > 0.0 {
        path.length() / slide_duration_ms
    } else {
        0.0
    };
    let beat_length = beatmap
        .timing
        .timing_point_at(object.start_ms)
        .map_or(0.0, |point| point.beat_length);
    let tick_distance = if beatmap.timing.slider_ticks_at(object.start_ms) {
        tick_distance(velocity, beat_length, beatmap.difficulty.slider_tick_rate)
    } else {
        0.0
    };
    nested_objects(
        path,
        object.start_ms,
        *slide_duration_ms,
        *slides,
        tick_distance,
        velocity,
    )
}

pub fn max_combo(beatmap: &Beatmap, mods: Mods) -> u32 {
    let timeline = Timeline::build(beatmap, mods);
    timeline
        .objects
        .iter()
        .map(|object| match &object.kind {
            TimedKind::Circle | TimedKind::Spinner => 1,

            TimedKind::Slider { .. } => slider_parts(beatmap, object).len() as u32,
        })
        .sum()
}
