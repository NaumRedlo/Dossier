use std::collections::HashSet;

use crate::button::{self, button};
use iced::widget::{column, container, row, scrollable, stack, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk::{self, Task};
use crate::duels_screen::ROW;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::catalog::slot_guide_view;
use super::shared::{
    ago, bar, block, bold, chip_k, cover, fact, field_k, hero_cover, line_button_k, link_button,
    listen_button, map_heading, meta_pill, one_line, process_button, quiet, selected_fill, skill,
    slot_rule, stars_of, status_pill, strong, tag, tight, tile, warning_badge, with_slot_rule,
    words,
};
use super::{occupancy, version_name, Filter, Message, State, BAD, GOOD, PICKED, UNSURE};

fn reason_colour(task: &Task) -> Color {
    match task.reason.as_str() {
        "uncertain_revealed" | "uncertain" | "doubted" => UNSURE,
        "unassigned" => MUTED,
        "manual" => MUTED,
        _ => BAD,
    }
}

pub(super) fn filter_tile<'a>(label: String, count: usize, on: bool, press: Message, k: f32) -> Element<'a, Message> {
    let badge = tight(count.to_string(), 12.0 * k, if on { INK } else if count > 0 { FAINT } else { Color::from_rgba(1.0, 1.0, 1.0, 0.25) });
    let inside = row![
        container(one_line(label, 12.5 * k, if on { INK } else { MUTED }, if on { theme::SANS_SEMI } else { theme::SANS })).width(Length::Fill),
        badge,
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    button(container(inside).padding([0.0, 9.0 * k]).width(Length::Fill).center_y(32.0 * k))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if on {
                Color::from_rgba(ACCENT.r, ACCENT.g, ACCENT.b, if hovered { 0.20 } else { 0.14 })
            } else if hovered {
                selected_fill()
            } else {
                ROW
            };
            let border = if on {
                PICKED
            } else if hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.10)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.03)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border, width: 1.0, radius: theme::CONTROL_RADIUS.into() },
                text_color: if on { INK } else { MUTED },
                ..button::Style::default()
            }
        }))
        .on_press(press)
        .into()
}

pub(super) fn queue_view<'a>(w: &Words, state: &'a State, now: i64, k: f32, wide: f32) -> Element<'a, Message> {
    let count_for = |filter: Filter| -> usize {
        let mut sets = HashSet::new();
        state.matching_tasks(filter).into_iter().filter(|task| {
            sets.insert(task.map.beatmapset_id.map(|id| (true, id)).unwrap_or((false, task.map.beatmap_id)))
        }).count()
    };
    let mut filters = column![].spacing(6);
    for pair in Filter::ALL.chunks(2) {
        let mut line = row![].spacing(6);
        for &filter in pair {
            line = line.push(filter_tile(w.t(filter.key()), count_for(filter), state.filter == filter, Message::Filter(filter), k));
        }
        filters = filters.push(line);
    }
    let picked = state.task().map(|task| task.map.beatmap_id);
    let mut list = column![].spacing(6);
    for task in state.tasks() {
        let map = state.shown_map(&task.map);
        let on = picked == Some(task.map.beatmap_id) || state.task().is_some_and(|chosen| task.map.beatmapset_id.is_some() && task.map.beatmapset_id == chosen.map.beatmapset_id);
        let mut tags = row![].spacing(6).align_y(Alignment::Center);
        if let Some(slot) = task.slot.as_deref().filter(|_| task.kind != "unassigned") {
            tags = tags.push(tag(slot, k));
        }
        if task.reason != "doubted" {
            tags = tags.push(strong(w.t(&format!("desk-reason-{}", task.reason.replace('_', "-"))), 12.0 * k, reason_colour(task)));
        }
        let mut meta_col = column![map_heading(map.version.as_deref(), map.title.as_deref(), map.beatmap_id, 13.5 * k)].spacing(2).width(Length::Fill);
        if let Some(artist) = map.artist.as_deref().filter(|said| !said.is_empty()) {
            meta_col = meta_col.push(one_line(artist.to_owned(), 12.0 * k, MUTED, theme::SANS));
        }
        meta_col = meta_col.push(tags);
        let inside = row![
            cover(state, map.beatmapset_id, 60.0 * k, 38.0 * k, 7.0),
            meta_col,
            tight(ago(w, task.since.as_deref(), now), 12.0 * k, FAINT),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let fill = if on { selected_fill() } else { ROW };
        list = list.push(occupancy::mark(state, tile(fill, None, inside.into(), Some(Message::Pick(task.map.beatmap_id))), on, 12.0, |person| person.beatmap == Some(map.beatmap_id)));
    }
    if state.tasks().is_empty() {
        list = list.push(if state.loading {
            ui::loading_centered(24.0 * k)
        } else {
            ui::states::Notice::Empty(Icon::File).line(w.t("desk-queue-empty"), k)
        });
    }
    let (low, high) = state.stars.unwrap_or((0.0, crate::carousel::STARS_TOP));
    let edge = |value| if value >= crate::carousel::STARS_TOP { "∞".to_owned() } else { w.decimal(value, 1) };
    let mut range_head = row![
        words(w.t("filter-stars"), 12.5 * k, MUTED),
        Space::new().width(Length::Fill),
        tight(format!("{}–{}", edge(low), edge(high)), 12.5 * k, if state.stars.is_some() { ACCENT } else { INK }),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if state.stars.is_some() {
        range_head = range_head.push(
            button(tight("×".to_owned(), 13.0 * k, MUTED))
                .padding([0.0, 5.0 * k])
                .style(quiet(false, 6.0))
                .on_press(Message::StarsReset),
        );
    }
    let range_fill = ui::faded(ROW);
    let range_border = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    let ranges = container(
        column![
            range_head,
            iced::widget::canvas(crate::main_screen::select::StarBar { low, high, alpha: ui::fade(), on_at: Message::StarsAt, on_done: || Message::StarsDone }).width(Length::Fill).height(crate::main_screen::select::BAR_H),
        ]
        .spacing(6),
    )
    .padding([9.0 * k, 11.0 * k])
    .width(Length::Fill)
    .id(iced::widget::Id::new("desk-star-range"))
    .style(move |_| container::Style {
        background: Some(Background::Color(range_fill)),
        border: Border { color: range_border, width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    });
    let aside = container(column![filters, ranges, scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)].spacing(10)).padding(14).width(344.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    let detail: Element<'a, Message> = match state.task() {
        Some(task) => task_detail(w, state, task, k, wide),
        None => container(if state.loading {
            ui::loading_centered(28.0 * k)
        } else {
            ui::states::Notice::Empty(Icon::File).line(w.t("desk-queue-empty"), k)
        }).padding(20).width(Length::Fill).into(),
    };
    row![aside, container(detail).max_width(1040.0)].spacing(14).height(Length::Fill).into()
}

fn task_detail<'a>(w: &Words, state: &'a State, task: &Task, k: f32, wide: f32) -> Element<'a, Message> {
    let map = &state.shown_map(&task.map);
    let veil = crate::duel_view::veil_fill();
    let card = stack![
        hero_cover(state, map.beatmapset_id, 280.0 * k, 160.0 * k, 14.0),
        container(column![
            row![task.slot.as_deref().filter(|_| task.kind != "unassigned").map(|slot| tag(slot, k)).unwrap_or_else(|| Space::new().into()), Space::new().width(Length::Fill), container(stars_of(w, map.stars, 12.0 * k)).id(iced::widget::Id::new("desk-map-stars"))].align_y(Alignment::Center),
            Space::new().height(Length::Fill),
            map_heading(map.version.as_deref(), map.title.as_deref(), map.beatmap_id, 16.0 * k),
            row![
                container(one_line(map.artist.clone().unwrap_or_default(), 13.0 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true),
                map.ranked_status.as_deref().filter(|status| !status.is_empty()).map(|status| status_pill(w, status, k)).unwrap_or_else(|| Space::new().into()),
            ].spacing(8).align_y(Alignment::Center),
        ].spacing(4))
        .padding(12.0 * k)
        .width(280.0 * k)
        .height(160.0 * k)
        .align_y(iced::alignment::Vertical::Bottom)
        .style(move |_| container::Style { background: Some(veil), border: Border { radius: 14.0.into(), ..Border::default() }, ..container::Style::default() }),
    ];
    let card = occupancy::mark(state, card.into(), true, 14.0, |person| person.beatmap == Some(map.beatmap_id));
    let mut difficulties = row![].spacing(6);
    if let Some(set) = map.beatmapset_id {
        let versions: Vec<_> = state.matching_tasks(state.filter).into_iter().filter(|other| other.map.beatmapset_id == Some(set)).collect();
        for other in versions.iter().filter(|_| versions.len() > 1) {
            difficulties = difficulties.push(chip_k(other.map.version.clone().unwrap_or_else(|| other.map.beatmap_id.to_string()), other.map.beatmap_id == map.beatmap_id, Message::Pick(other.map.beatmap_id), k));
        }
    }
    let ready = !state.posting;
    let ask = |message: Message| ready.then_some(message);
    let (caption, question, answers): (String, String, Element<'a, Message>) = match (task.kind.as_str(), task.slot.clone()) {
        ("review", Some(slot)) if state.moving => {
            let mut buttons = row![].spacing(6).align_y(Alignment::Center);
            for other in desk::SLOTS.into_iter().filter(|other| *other != slot) {
                let made = button(container(tag(other, k)).center_y(36.0 * k)).padding([0.0, 6.0 * k]).style(quiet(false, 9.0));
                buttons = buttons.push(with_slot_rule(w, other, made.on_press_maybe(ask(Message::Decide("MOVE", Some(other.to_owned()))))));
            }
            buttons = buttons.push(container(line_button_k(w.t("desk-fits-none"), ask(Message::Decide("REJECT", None)), k)).width(Length::Shrink));
            buttons = buttons.push(container(line_button_k(w.t("desk-back"), Some(Message::NotThis(false)), k)).width(Length::Shrink));
            let answers = column![buttons.wrap().vertical_spacing(6), spare_slots(w, state, "MOVE", ready, k)].spacing(10);
            (w.with("desk-not-slot", &[("slot", slot.clone())]), w.t("desk-which-then"), answers.into())
        }
        ("review", Some(slot)) => {
            let caption = if task.reason == "manual" { w.t("desk-edit-map") } else if task.reason.starts_with("uncertain") || task.reason == "doubted" { w.with("desk-ask-uncertain", &[("slot", slot.clone())]) } else { w.with("desk-ask-feedback", &[("slot", slot.clone())]) };
            let buttons = row![
                container(process_button(w, state, w.with("desk-yes", &[("slot", slot.clone())]), ask(Message::Decide("APPROVE", None)), k)).width(Length::Shrink),
                container(line_button_k(w.with("desk-no", &[("slot", slot.clone())]), (!state.posting).then_some(Message::NotThis(true)), k)).width(Length::Shrink),
                container(line_button_k(w.t("desk-quarantine"), ask(Message::Decide("QUARANTINE", None)), k)).width(Length::Shrink),
                container(line_button_k(w.t("desk-remove-map"), ask(Message::Decide("REJECT", None)), k)).width(Length::Shrink),
            ]
            .spacing(8)
            .wrap()
            .vertical_spacing(8);
            (caption, w.with("desk-is-it", &[("skill", first_lower(&skill(w, &slot)))]), buttons.into())
        }
        _ => {
            let mut buttons = row![].spacing(6).align_y(Alignment::Center);
            let tagged = |slot: &str| map.tags.as_ref().is_some_and(|tags| tags.slots.iter().any(|held| held == slot));
            for slot in desk::SLOTS {
                let made = button(container(tag(slot, k)).center_y(36.0 * k)).padding([0.0, 6.0 * k]).style(quiet(tagged(slot), 9.0));
                buttons = buttons.push(with_slot_rule(w, slot, made.on_press_maybe(ask(Message::Decide("APPROVE", Some(slot.to_owned()))))));
            }
            buttons = buttons.push(container(line_button_k(w.t("desk-quarantine"), ask(Message::Decide("QUARANTINE", None)), k)).width(Length::Shrink));
            let answers = column![buttons.wrap().vertical_spacing(6), spare_slots(w, state, "APPROVE", ready, k)].spacing(10);
            (w.t("desk-ask-unassigned"), w.t("desk-which-slot"), answers.into())
        }
    };
    let under = row![listen_button(w, state, map.beatmap_id, 38.0 * k), link_button(w, state, map.beatmap_id, 38.0 * k)].spacing(8).width(280.0 * k);
    let mut facts = row![].spacing(6).width(280.0 * k);
    for (key, name) in [("cs", "CS"), ("ar", "AR"), ("od", "OD"), ("hp", "HP")] {
        if let Some(value) = map.settings.get(key) {
            facts = facts.push(fact(name.to_owned(), w.decimal(f64::from(*value), 1), k));
        }
    }
    if let Some(bpm) = map.bpm.filter(|bpm| bpm.is_finite() && *bpm > 0.0) {
        facts = facts.push(fact("BPM".into(), w.decimal(f64::from(bpm), 0), k));
    }
    if let Some(length) = map.length.filter(|length| *length > 0.0) {
        let seconds = length.round() as u32;
        facts = facts.push(fact(w.t("desk-length"), format!("{}:{:02}", seconds / 60, seconds % 60), k));
    }
    let reason = column![words(w.t("desk-reason"), 13.0 * k, MUTED), field_k(String::new(), &state.reason, Message::Reason, k)].spacing(6);
    let _ = caption;
    let guide_slot = (!state.moving).then(|| task.slot.as_deref()).flatten().filter(|slot| slot_rule(w, slot).is_some());
    let decision: Element<'a, Message> = if state.slot_guide {
        if let Some(slot) = guide_slot {
            container(slot_guide_view(w, slot, "desk-back", k))
                .width(Length::Fill)
                .height(Length::Fixed(460.0 * k))
                .into()
        } else {
            column![bold(question, 24.0 * k, INK), container(answers).padding(Padding { top: 4.0 * k, bottom: 8.0 * k, ..Padding::ZERO }), grade_row(w, state, task, k), secondary_row(w, state, task, k), reason]
                .spacing(8)
                .width(Length::Fill)
                .into()
        }
    } else {
        let mut q_row = row![bold(question, 24.0 * k, INK)].spacing(8).align_y(Alignment::Center);
        if guide_slot.is_some() {
            let help_btn = ui::tip(
                button(container(glyph(Icon::Help, 16.0 * k, MUTED)).center_x(28.0 * k).center_y(28.0 * k))
                    .padding(0)
                    .style(quiet(false, 8.0))
                    .on_press(Message::SlotGuide(true)),
                w.t("desk-guide-open"),
            );
            q_row = q_row.push(help_btn);
        }
        let mut dec = column![q_row].spacing(8).width(Length::Fill);
        if !task.warnings.is_empty() {
            let mut warns = row![].spacing(6).align_y(Alignment::Center);
            for code in &task.warnings {
                warns = warns.push(warning_badge(w, code, k));
            }
            dec = dec.push(warns.wrap().vertical_spacing(4));
        }
        dec.push(container(answers).padding(Padding { top: 4.0 * k, bottom: 8.0 * k, ..Padding::ZERO }))
            .push(grade_row(w, state, task, k))
            .push(secondary_row(w, state, task, k))
            .push(reason)
            .into()
    };
    let mut summary = column![card].spacing(8);
    if let (false, Some(plain)) = (map.mods.is_empty(), map.plain_stars) {
        summary = summary.push(row![meta_pill("NM".into(), k), stars_of(w, Some(plain), 12.0 * k)].spacing(8).align_y(Alignment::Center));
    }
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    let mut told = false;
    if let Some(tags) = map.tags.as_ref() {
        for said in tags.tournaments.iter().map(|tag| tag_tournament(tag)).chain(tags.stages.iter().map(|stage| tag_stage(w, stage))) {
            chips = chips.push(meta_pill(said, k));
            told = true;
        }
        for slot in &tags.slots {
            chips = chips.push(tag(slot, k));
            told = true;
        }
    }
    if told {
        summary = summary.push(container(chips.wrap().vertical_spacing(6)).width(280.0 * k));
    }
    let summary = summary.push(facts.wrap().vertical_spacing(6)).push(under);
    let top: Element<'a, Message> = if wide < 800.0 {
        column![summary, decision].spacing(16).into()
    } else { row![summary, decision].spacing(22.0 * k).into() };
    let mut why = column![].spacing(8);
    if let Some(guess) = &map.model {
        for odds in guess.top.iter().filter(|odds| odds.slot != desk::OTHER) {
            let chosen = Some(&odds.slot) == task.slot.as_ref() || (task.slot.is_none() && Some(&odds.slot) == guess.slot.as_ref());
            why = why.push(row![container(tag(&odds.slot, k)).width(56.0 * k), bar(odds.probability, if chosen { ACCENT } else { MUTED }), container(strong(format!("{:.0}%", odds.probability * 100.0), 14.0 * k, INK)).width(44.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(10).align_y(Alignment::Center));
        }
        let mut reasons = column![].spacing(5).padding(Padding { top: 6.0 * k, ..Padding::ZERO });
        for reason in guess.reasons.iter().take(3) {
            let (sign, colour) = if reason.weight >= 0.0 { ("+", GOOD) } else { ("−", BAD) };
            let level = match reason.level {
                Some(level) if level > 0.5 => w.t("desk-level-above"),
                Some(level) if level < -0.5 => w.t("desk-level-below"),
                Some(_) => w.t("desk-level-usual"),
                None => String::new(),
            };
            reasons = reasons.push(row![container(strong(sign.to_owned(), 14.0 * k, colour)).width(14.0 * k), words(feature(w, &reason.feature), 14.0 * k, MUTED), words(level, 13.0 * k, FAINT)].spacing(10).align_y(Alignment::Center));
        }
        why = why.push(reasons);
    } else {
        why = why.push(words(w.t("desk-no-model"), 14.0 * k, FAINT));
    }
    let version = map.model.as_ref().map(|guess| version_name(w, &guess.version)).unwrap_or_default();
    let model_side = block(row![strong(w.t("desk-why"), 17.0 * k, INK), container(tight(version, 13.0 * k, FAINT)).width(Length::Fill).align_x(iced::alignment::Horizontal::Right).clip(true)].spacing(12).align_y(Alignment::Center).into(), why.into(), k);
    let has_opinions = task.opinions.as_ref().is_some_and(|op| op.played > 0 || op.fits + op.off > 0 || !op.comments.is_empty());
    let info: Element<'a, Message> = if let Some(opinions) = task.opinions.as_ref().filter(|_| has_opinions) {
        let voted = opinions.fits + opinions.off;
        let difficulty = opinions.difficulty.iter().max_by_key(|(_, count)| **count).map(|(label, _)| w.t(&format!("desk-difficulty-{label}"))).unwrap_or_else(|| "—".to_owned());
        let slot = task.slot.clone().unwrap_or_default();
        let stat = |value: String, label: String, colour: Color| -> Element<'a, Message> { row![words(label, 14.0 * k, MUTED), Space::new().width(Length::Fill), bold(value, 18.0 * k, colour)].spacing(12).align_y(Alignment::Center).into() };
        let said = column![
            stat(opinions.played.to_string(), w.t("desk-played"), INK),
            stat(w.with("desk-of", &[("count", opinions.off.to_string()), ("total", voted.to_string())]), w.with("desk-off", &[("slot", slot)]), if opinions.off > 0 { BAD } else { INK }),
            stat(difficulty, w.t("desk-difficulty"), INK),
        ]
        .spacing(12.0 * k)
        .into();
        let players = block(strong(w.t("desk-players-say"), 17.0 * k, INK), said, k);
        if wide >= 1300.0 {
            row![container(model_side).width(Length::FillPortion(2)), container(players).width(Length::Fill)].spacing(14).into()
        } else {
            column![model_side, players].spacing(14).into()
        }
    } else {
        model_side
    };
    container(scrollable(column![difficulties.wrap(), top, info].spacing(18.0 * k)).direction(ui::hidden_bar()))
        .padding(workspace::INSET).width(Length::Fill).style(ui::box_faded(workspace::surface)).into()
}

fn grade_row<'a>(w: &Words, state: &State, task: &Task, k: f32) -> Element<'a, Message> {
    let chosen = state.tier_for(task);
    let mut tiers = row![].spacing(6).align_y(Alignment::Center);
    for tier in desk::TIERS {
        let made = button(container(words(w.t(&format!("desk-tier-{tier}")), 13.0 * k, if chosen == tier { INK } else { MUTED })).center_y(30.0 * k))
            .padding([0.0, 12.0 * k])
            .style(ui::button_faded(workspace::choice(chosen == tier)));
        tiers = tiers.push(if state.posting { made } else { made.on_press(Message::Tier(tier.to_owned())) });
    }
    let marks = state.marks_for(task);
    let full = marks.len() >= desk::MOST_MARKS;
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for mark in desk::MARKS {
        let on = marks.iter().any(|held| held == mark);
        let made = button(container(words(w.t(&format!("desk-mark-{}", mark.replace('_', "-"))), 13.0 * k, if on { INK } else { MUTED })).center_y(30.0 * k))
            .padding([0.0, 12.0 * k])
            .style(ui::button_faded(workspace::choice(on)));
        chips = chips.push(if state.posting || (full && !on) { made } else { made.on_press(Message::Mark(mark.to_owned())) });
    }
    let body = column![
        column![row![words(w.t("desk-tier"), 13.0 * k, FAINT), ui::explained(w.t("desk-tier-explained"), 14.0 * k)].spacing(6).align_y(Alignment::Center), tiers.wrap().vertical_spacing(6)].spacing(6),
        column![words(w.t("desk-marks"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6),
    ].spacing(14.0 * k);
    container(body).padding(Padding { bottom: 6.0 * k, ..Padding::ZERO }).into()
}

fn secondary_row<'a>(w: &Words, state: &State, task: &Task, k: f32) -> Element<'a, Message> {
    let primary = task.slot.clone().or_else(|| task.map.model.as_ref().and_then(|guess| guess.slot.clone()));
    let chosen = state.secondary_for(task);
    let hint = task.map.model.as_ref().and_then(|guess| {
        guess.top.iter().filter(|odds| odds.slot != desk::OTHER && Some(&odds.slot) != primary.as_ref())
            .max_by(|a, b| a.probability.total_cmp(&b.probability)).filter(|odds| odds.probability >= 0.25).cloned()
    });
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for slot in desk::SLOTS.iter().map(|slot| (*slot).to_owned()).chain(state.reserve()) {
        if Some(&slot) == primary.as_ref() {
            continue;
        }
        let on = chosen.as_ref() == Some(&slot);
        let suggested = hint.as_ref().is_some_and(|odds| odds.slot == slot);
        let made = button(container(tag(&slot, k)).center_y(30.0 * k)).padding([0.0, 5.0 * k]).style(quiet(on || suggested, 9.0));
        chips = chips.push(if state.posting { made } else { made.on_press(Message::Secondary(Some(slot))) });
    }
    chips = chips.push(chip_k(w.t("desk-secondary-none"), chosen.is_none(), Message::Secondary(None), k));
    let body = column![words(w.t("desk-secondary"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6);
    container(body).padding(Padding { bottom: 6.0 * k, ..Padding::ZERO }).into()
}

fn spare_slots<'a>(w: &Words, state: &State, decision: &'static str, ready: bool, k: f32) -> Element<'a, Message> {
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for slot in state.reserve() {
        let made = button(container(tag(&slot, k)).center_y(32.0 * k)).padding([0.0, 6.0 * k]).style(quiet(false, 9.0));
        chips = chips.push(with_slot_rule(w, &slot, made.on_press_maybe(ready.then(|| Message::Decide(decision, Some(slot.clone()))))));
    }
    column![words(w.t("desk-reserve"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6).into()
}

pub(super) fn feature(w: &Words, path: &str) -> String {
    if let Some((mods, inner)) = path.split_once(':') {
        return w.with("desk-feature-with", &[("feature", feature(w, inner)), ("mods", mods.trim_start_matches("NF").to_owned())]);
    }
    let key = format!("desk-feature-{}", path.replace(['.', '_'], "-"));
    let said = w.t(&key);
    if said == format!("[{key}]") { path.to_owned() } else { said }
}

fn tag_tournament(tag: &str) -> String {
    for (prefix, name) in [("owc", "OWC"), ("moe", "MOE"), ("roundtable", "The Roundtable"), ("perennial", "Perennial")] {
        if let Some(rest) = tag.strip_prefix(prefix) {
            return if rest.is_empty() { name.to_owned() } else { format!("{name} {rest}") };
        }
    }
    tag.to_uppercase()
}

fn tag_stage(w: &Words, stage: &str) -> String {
    let key = match stage {
        "qualifiers" => "qualifiers",
        "ro32" => "round-of-32",
        "ro16" => "round-of-16",
        "qf" => "quarterfinals",
        "sf" => "semifinals",
        "f" => "finals",
        "gf" => "grand-finals",
        other => return other.to_uppercase(),
    };
    w.t(&format!("desk-stage-{key}"))
}

fn first_lower(said: &str) -> String {
    let mut letters = said.chars();
    letters.next().map(|first| first.to_lowercase().chain(letters).collect()).unwrap_or_default()
}
