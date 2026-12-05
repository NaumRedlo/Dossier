use std::collections::BTreeMap;

use dossier_beatmap::Beatmap;
use dossier_replay::Replay;

use crate::score::{difficulty_multiplier, drain_seconds, stable_mod_multiplier, stable_points};
use crate::ScoreTrack;

use super::{
    accrue, build_slider_events, frame_marks, in_order, judge_heads, slider_judgement,
    tail_check_whole_ms, CursorTrack, Event, Judge, Judgement, Part, Ruleset, Timeline,
    FOLLOW_CIRCLE_SCALE,
};

#[derive(Default)]
struct SliderEvents {
    tail: Option<usize>,
    grade: Option<usize>,
    ticks_and_repeats: Vec<usize>,
    pieces: u32,
    hits: u32,
}

impl Judge {
    pub(crate) fn resolve_uncertain_slider_parts(
        &mut self,
        timeline: &Timeline,
        cursor: &CursorTrack,
        beatmap: &Beatmap,
        replay: &Replay,
        ruleset: Ruleset,
        baseline: &ScoreTrack,
        played: usize,
    ) -> bool {
        let recorded_score = replay.score as u64;
        let recorded_combo = u32::from(replay.max_combo);
        if baseline.total() == recorded_score
            || baseline.total().abs_diff(recorded_score) > recorded_score / 12
        {
            return false;
        }
        let event_count = self
            .events
            .iter()
            .position(|event| event.object_index >= played)
            .unwrap_or(self.events.len());
        if self.events[event_count..]
            .iter()
            .any(|event| event.object_index < played)
        {
            return false;
        }
        let marks = frame_marks(timeline, cursor, ruleset);
        let period = super::FRAME_PERIOD_MS * timeline.rate();
        let heads = judge_heads(timeline, cursor, ruleset, marks.map(|m| m.period_ms));
        let multiplier = f64::from(difficulty_multiplier(
            beatmap,
            beatmap.objects.len(),
            drain_seconds(beatmap),
        )) * stable_mod_multiplier(replay.mods);
        let mut sliders: Vec<_> = (0..timeline.objects.len())
            .map(|_| SliderEvents::default())
            .collect();
        for (index, event) in self.events[..event_count].iter().enumerate() {
            let slider = &mut sliders[event.object_index];
            match event.part {
                Part::Slider => slider.grade = Some(index),
                Part::SliderHead | Part::SliderTick | Part::SliderRepeat | Part::SliderTail => {
                    slider.pieces += 1;
                    slider.hits += u32::from(!event.result.is_miss());
                    if event.part == Part::SliderTail {
                        slider.tail = Some(index);
                    }
                    if matches!(event.part, Part::SliderRepeat | Part::SliderTick) {
                        slider.ticks_and_repeats.push(index);
                    }
                }
                _ => {}
            }
        }

        let mut candidates = Vec::new();
        let mut periodic_tails = Vec::new();
        let mut ambiguous_parts = Vec::new();
        let mut interpolated = Vec::new();
        for (object_index, slider) in sliders.iter().enumerate() {
            let (Some(tail), Some(grade)) = (slider.tail, slider.grade) else {
                continue;
            };
            let object = &timeline.objects[object_index];
            if object.duration_ms() <= 0.0 {
                continue;
            }
            interpolated.clear();
            build_slider_events(
                timeline,
                cursor,
                object_index,
                object,
                heads.heads[object_index],
                ruleset,
                if marks.is_some() {
                    None
                } else {
                    Some(super::Marks {
                        period_ms: period,
                        noticed_within_ms: 0.0,
                    })
                },
                &mut interpolated,
            );
            let old = self.events[tail].result;
            let mut periodic_tail = false;
            let mut rim_tail = false;
            let mut alternate = interpolated
                .iter()
                .find(|event| event.part == Part::SliderTail && event.result != old)
                .map(|event| event.result);
            if alternate.is_none() && marks.is_some() {
                let check = tail_check_whole_ms(object);
                let has_frame = cursor.has_frame_at(check as i64);
                if old.is_miss() && has_frame {
                    let close = object
                        .ball_on_whole_ms(check)
                        .zip(cursor.sample(check))
                        .is_some_and(|(ball, sample)| {
                            sample.keys.is_pressed()
                                && sample.pos.distance_to(ball)
                                    <= timeline.difficulty.circle_radius() * FOLLOW_CIRCLE_SCALE
                        });
                    if close {
                        alternate = Some(Judgement::Great);
                    }
                } else if !old.is_miss() {
                    let frames = cursor.frames();
                    let next = frames.partition_point(|frame| (frame.time_ms as f64) < check);
                    // A frame well after the check may be a regular sample rather than a score update.
                    if frames
                        .get(next)
                        .is_none_or(|frame| frame.time_ms as f64 > check + 1.0)
                    {
                        alternate = Some(Judgement::Miss);
                    } else if let Some((prior, frame)) = next
                        .checked_sub(1)
                        .and_then(|i| frames.get(i).zip(frames.get(next)))
                    {
                        let gap = (frame.time_ms - prior.time_ms) as f64;
                        if frame.keys == prior.keys && (gap - period).abs() <= 2.0 * timeline.rate()
                        {
                            periodic_tail = true;
                            alternate = Some(Judgement::Miss);
                        } else if frame.keys != prior.keys
                            || object
                                .ball_on_whole_ms(check)
                                .zip(cursor.sample(check))
                                .is_some_and(|(ball, sample)| {
                                    sample.pos.distance_to(ball)
                                        > timeline.difficulty.circle_radius()
                                })
                        {
                            rim_tail = true;
                            alternate = Some(Judgement::Miss);
                        }
                    }
                }
            }
            let mut add_candidate = |index, result: Judgement, ambiguous_frame: bool| {
                let mut piece: Event = self.events[index];
                let hits =
                    slider.hits - u32::from(!piece.result.is_miss()) + u32::from(!result.is_miss());
                piece.result = result;
                let mut revised_grade = self.events[grade];
                revised_grade.result = slider_judgement(hits, slider.pieces);
                let change = [(index, piece), (grade, revised_grade)];
                if ambiguous_frame {
                    ambiguous_parts.push(change);
                } else if index == tail && periodic_tail {
                    periodic_tails.push(change);
                } else {
                    candidates.push(change);
                }
            };
            for &index in &slider.ticks_and_repeats {
                let event = &self.events[index];
                if let Some(other) = interpolated.iter().find(|other| {
                    other.part == event.part
                        && other.time_ms == event.time_ms
                        && other.result != event.result
                }) {
                    add_candidate(index, other.result, false);
                } else if let Some(marks) = marks {
                    let frames = cursor.frames();
                    let next = frames.partition_point(|f| (f.time_ms as f64) < event.scored_ms);
                    if let Some(frame) = frames.get(next) {
                        let delay = frame.time_ms as f64 - event.scored_ms;
                        if !event.result.is_miss() && delay > marks.noticed_within_ms.max(1.0) {
                            add_candidate(index, Judgement::Miss, true);
                        } else if event.result.is_miss()
                            && delay <= 1.0
                            && frame.keys.is_pressed()
                            && object
                                .ball_on_whole_ms(event.scored_ms)
                                .zip(cursor.sample(event.scored_ms))
                                .is_some_and(|(ball, sample)| {
                                    sample.pos.distance_to(ball)
                                        < timeline.difficulty.circle_radius()
                                })
                        {
                            add_candidate(index, Judgement::Great, true);
                        }
                    }
                }
            }
            if let Some(alternate) = alternate {
                add_candidate(tail, alternate, rim_tail);
            }
        }

        // A regular input sample can coincide with a tail without recording a scoring update.
        // Try those weaker candidates only after the other evidence yields no solution.
        let mut using_periodic_frames = false;
        let mut using_ambiguous_parts = false;
        let has_combo_ends = replay.hits.count_geki > 0 || replay.hits.count_katu > 0;
        let combo_was_wrong = event_count
            .checked_sub(1)
            .is_some_and(|last| self.states[last].max_combo != recorded_combo);
        let combo_end_error = |changes: &[(usize, Event)]| {
            let (geki, katu) =
                crate::health::combo_end_counts(&self.events[..event_count], timeline, changes);
            geki.abs_diff(u32::from(replay.hits.count_geki))
                + katu.abs_diff(u32::from(replay.hits.count_katu))
        };
        let baseline_medal_error = combo_end_error(&[]);
        let baseline_score_error = baseline.total().abs_diff(recorded_score);
        loop {
            let mut chosen = None;
            let mut medal_match = None;
            let mut closest = u64::MAX;
            let mut runner_up = u64::MAX;
            let mut deltas = Vec::with_capacity(candidates.len());
            let mut candidates_by_delta: BTreeMap<_, Vec<_>> = BTreeMap::new();
            let score_delta = |score: u64| score as i64 - baseline.total() as i64;
            for (index, patch) in candidates.iter().enumerate() {
                let (total, combo) =
                    self.score_with_changes(baseline, multiplier, event_count, patch);
                let delta = score_delta(total);
                let error = total.abs_diff(recorded_score);
                if !combo_was_wrong
                    && has_combo_ends
                    && baseline_medal_error > 0
                    && combo == recorded_combo
                    && total != recorded_score
                    && error < baseline_score_error
                    && self.events[patch[1].0].result != patch[1].1.result
                    && combo_end_error(patch) < baseline_medal_error
                {
                    if error < closest {
                        runner_up = closest;
                        closest = error;
                        medal_match = Some(patch.to_vec());
                    } else {
                        runner_up = runner_up.min(error);
                    }
                }
                if total == recorded_score
                    && combo == recorded_combo
                    && (!using_ambiguous_parts
                        || combo_was_wrong
                        || combo_end_error(patch) < baseline_medal_error)
                    && chosen.replace(patch.to_vec()).is_some()
                {
                    return false;
                }
                deltas.push(delta);
                candidates_by_delta.entry(delta).or_default().push(index);
            }

            const MAX_CANDIDATES_FOR_PAIRS: usize = 500;
            const MAX_CANDIDATES_FOR_EXHAUSTIVE_PAIRS: usize = 24;
            if chosen.is_none() && candidates.len() < MAX_CANDIDATES_FOR_PAIRS {
                let target = score_delta(recorded_score);
                let exhaustive = candidates.len() <= MAX_CANDIDATES_FOR_EXHAUSTIVE_PAIRS;
                for (index, first) in candidates.iter().enumerate() {
                    let seconds = candidates_by_delta.get(&(target - deltas[index]));
                    let exact_deltas = seconds
                        .into_iter()
                        .flatten()
                        .copied()
                        .filter(|&other| other > index);
                    let other_deltas = (index + 1..candidates.len()).filter(|&other| {
                        (exhaustive || first[1].0 == candidates[other][1].0)
                            && deltas[other] != target - deltas[index]
                    });
                    for second in exact_deltas.chain(other_deltas) {
                        let second = candidates[second];
                        let mut changes = [first[0], second[0], first[1], second[1]];
                        let patch = if first[1].0 == second[1].0 {
                            let slider = &sliders[first[1].1.object_index];
                            let mut hits = slider.hits;
                            for (index, replacement) in &changes[..2] {
                                hits -= u32::from(!self.events[*index].result.is_miss());
                                hits += u32::from(!replacement.result.is_miss());
                            }
                            changes[2].1.result = slider_judgement(hits, slider.pieces);
                            &changes[..3]
                        } else {
                            &changes[..]
                        };
                        // Replaying both changes verifies their combined score across overlapping combo runs.
                        let (total, combo) =
                            self.score_with_changes(baseline, multiplier, event_count, patch);
                        if total == recorded_score
                            && combo == recorded_combo
                            && (!using_ambiguous_parts
                                || combo_was_wrong
                                || combo_end_error(patch) < baseline_medal_error)
                            && chosen.replace(patch.to_vec()).is_some()
                        {
                            return false;
                        }
                    }
                }
            }

            if chosen.is_none() {
                if !periodic_tails.is_empty() {
                    candidates.append(&mut periodic_tails);
                    using_periodic_frames = true;
                    continue;
                } else if !ambiguous_parts.is_empty()
                    && (combo_was_wrong || has_combo_ends && baseline_medal_error > 0)
                {
                    candidates.append(&mut ambiguous_parts);
                    using_ambiguous_parts = true;
                    continue;
                } else if closest < baseline_score_error / 3 && closest < runner_up / 3 {
                    chosen = medal_match;
                }
            }
            let Some(changes) = chosen else {
                return false;
            };
            if using_periodic_frames
                && !using_ambiguous_parts
                && has_combo_ends
                && combo_end_error(&changes) >= baseline_medal_error
            {
                return false;
            }
            for (index, replacement) in changes {
                self.events[index] = replacement;
            }
            self.states = in_order(&mut self.events, self.missed_slider_breaks_combo);
            return true;
        }
    }

    fn score_with_changes(
        &self,
        baseline: &ScoreTrack,
        multiplier: f64,
        event_count: usize,
        changes: &[(usize, Event)],
    ) -> (u64, u32) {
        let first = changes
            .iter()
            .map(|(index, _)| *index)
            .min()
            .expect("score patch has changes");
        let mut total = baseline.points_before_event(first);
        let mut state = first
            .checked_sub(1)
            .map_or_else(Default::default, |index| self.states[index]);
        for (index, original) in self.events[..event_count].iter().enumerate().skip(first) {
            let event = changes
                .iter()
                .find(|(slot, _)| *slot == index)
                .map_or(original, |(_, replacement)| replacement);
            total += stable_points(event, state.combo, multiplier);
            accrue(&mut state, event, self.missed_slider_breaks_combo);
        }
        (total, state.max_combo)
    }
}
