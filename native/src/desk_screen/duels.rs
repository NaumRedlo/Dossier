use crate::button::button;
use iced::widget::{column, container, row, scrollable, stack, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use crate::desk;
use crate::duels_screen::{player_face, ROW};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    ago, block, bold, busy, field_kk, heading_k, labelled_k, line_button_k, main_button_kk, panel,
    quiet, selected_fill, spoken, strong, tag, tile, unix_of, words,
};
use super::{Message, State, BAD, GOOD, PICKED, UNSURE};

fn happened(w: &Words, event: &desk::Happened) -> String {
    let reason = event.reason.clone().unwrap_or_default();
    if event.kind == "state" {
        return spoken(w, &format!("desk-state-{}", reason.to_lowercase().replace('_', "-")), &reason);
    }
    spoken(w, &format!("desk-event-{}", event.kind.replace('_', "-")), &event.kind)
}

fn due_text(w: &Words, due: &desk::Due, now: i64) -> String {
    let what = spoken(w, &format!("desk-due-{}", due.kind.replace('_', "-")), &due.kind);
    match unix_of(due.at.as_deref()) {
        Some(at) if at > now => w.with("desk-due-in", &[("what", what), ("minutes", ((at - now + 59) / 60).to_string())]),
        Some(_) => w.with("desk-due-passed", &[("what", what)]),
        None => what,
    }
}

fn presence_line<'a>(w: &Words, seat: Option<&crate::duels::Seat>, k: f32) -> Element<'a, Message> {
    let Some(on) = seat.and_then(|seat| seat.present) else { return Space::new().into() };
    words(w.t(if on { "desk-present" } else { "desk-absent" }), 12.0 * k, if on { GOOD } else { BAD })
}

fn duel_state(w: &Words, duel: &desk::Stuck) -> String {
    spoken(w, &format!("desk-state-{}", duel.state.to_lowercase().replace('_', "-")), &duel.state)
}

fn duel_tile<'a>(w: &Words, duel: &desk::Stuck, on: bool, now: i64, k: f32) -> Element<'a, Message> {
    let names: Vec<String> = duel.players.iter().map(|seat| seat.name.clone().unwrap_or_default()).collect();
    let a = names.first().cloned().unwrap_or_default();
    let b = names.get(1).cloned().unwrap_or_default();
    let face_a = duel.players.first().and_then(|seat| seat.osu_id);
    let face_b = duel.players.get(1).and_then(|seat| seat.osu_id);
    let faces = stack![row![player_face(&a, face_a, 32.0 * k)], row![Space::new().width(24.0 * k), player_face(&b, face_b, 32.0 * k)]].width(56.0 * k).height(32);
    let mut about = column![strong(w.with("desk-pair", &[("a", a), ("b", b)]), 15.0 * k, INK)].spacing(2).width(Length::Fill);
    if duel.stuck {
        about = about.push(strong(w.with(&format!("desk-stuck-{}", duel.reason.replace('_', "-")), &[("waited", ago(w, duel.since.as_deref(), now))]), 13.0 * k, if duel.reason == "verifying" { UNSURE } else { BAD }));
    } else {
        about = about.push(words(duel_state(w, duel), 13.0 * k, MUTED));
    }
    if let Some(attempt) = duel.round.as_ref().map(|round| round.attempt).filter(|attempt| *attempt > 1) {
        about = about.push(strong(w.with("desk-attempt", &[("count", attempt.to_string())]), 13.0 * k, UNSURE));
    }
    let inside = row![
        faces,
        about,
        bold(format!("{} : {}", duel.wins.a, duel.wins.b), 15.0 * k, INK),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let fill = if on { selected_fill() } else { ROW };
    tile(fill, on.then_some((PICKED, 1.5)), inside.into(), Some(Message::Stuck(duel.id.clone())))
}

pub(super) fn duels_view<'a>(w: &Words, state: &'a State, now: i64, k: f32) -> Element<'a, Message> {
    if state.desk.stuck.is_empty() {
        return container(if state.loading {
            ui::loading_centered(32.0 * k)
        } else {
            container(ui::states::empty_notice(
                Icon::Swords,
                w.t("desk-duels-empty-title"),
                w.t("desk-duels-empty-note"),
                None,
                24,
            ))
            .width(460.0 * k)
            .center_y(240.0 * k)
            .style(ui::box_faded(workspace::surface))
            .into()
        })
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }
    let shown = state.stuck_shown().map(|found| found.id.clone());
    let mut list = column![].spacing(8);
    let (late, going): (Vec<&desk::Stuck>, Vec<&desk::Stuck>) = state.desk.stuck.iter().partition(|duel| duel.stuck);
    if !late.is_empty() {
        list = list.push(heading_k(k, w.t("desk-stuck")));
        for duel in late {
            list = list.push(duel_tile(w, duel, Some(&duel.id) == shown.as_ref(), now, k));
        }
    }
    if !going.is_empty() || state.desk.stuck.is_empty() {
        let head = container(heading_k(k, w.t("desk-running"))).padding(Padding::ZERO.top(if state.desk.stuck.len() > going.len() { 10.0 * k } else { 0.0 }));
        list = list.push(head);
    }
    for duel in going {
        list = list.push(duel_tile(w, duel, Some(&duel.id) == shown.as_ref(), now, k));
    }
    if state.desk.stuck.is_empty() {
        list = list.push(if state.loading {
            ui::loading_centered(22.0 * k)
        } else {
            ui::states::Notice::Empty(Icon::Swords).line(w.t("desk-running-none"), k)
        });
    }
    let aside = container(scrollable(list).direction(ui::hidden_bar())).padding(18).width(300.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    let Some(duel) = state.stuck_shown() else { return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into() };
    let seat_a = duel.players.first();
    let seat_b = duel.players.get(1);
    let a = seat_a.and_then(|seat| seat.name.clone()).unwrap_or_default();
    let b = seat_b.and_then(|seat| seat.name.clone()).unwrap_or_default();
    let ordinal = duel.round.as_ref().map_or(duel.wins.a + duel.wins.b + 1, |round| round.ordinal);
    let mut playing = row![words(w.with("desk-round", &[("round", ordinal.to_string())]), 13.0 * k, FAINT)].spacing(6).align_y(Alignment::Center);
    if let Some(round) = &duel.round {
        playing = playing.push(tag(&round.slot, k));
        if let Some(title) = &round.title {
            playing = playing.push(words(title.clone(), 13.0 * k, MUTED));
        }
    }
    let head_fill = ui::faded(ROW);
    let head = container(row![
        container(row![player_face(&a, seat_a.and_then(|seat| seat.osu_id), 42.0 * k), column![strong(a.clone(), 18.0 * k, crate::duels_screen::SIDE_A), presence_line(w, seat_a, k)].spacing(3)].spacing(14).align_y(Alignment::Center)).width(Length::Fill),
        column![bold(format!("{} : {}", duel.wins.a, duel.wins.b), 34.0 * k, INK), playing].spacing(2).align_x(Alignment::Center),
        container(row![column![strong(b.clone(), 18.0 * k, crate::duels_screen::SIDE_B), presence_line(w, seat_b, k)].spacing(3).align_x(Alignment::End), player_face(&b, seat_b.and_then(|seat| seat.osu_id), 42.0 * k)].spacing(14).align_y(Alignment::Center)).width(Length::Fill).align_x(iced::alignment::Horizontal::Right),
    ].align_y(Alignment::Center))
    .padding([12, 20])
    .width(Length::Fill)
    .style(move |_| container::Style { background: Some(Background::Color(head_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() });
    let mut about = if duel.stuck {
        column![words(w.with(&format!("desk-stuck-{}-note", duel.reason.replace('_', "-")), &[("round", ordinal.to_string()), ("waited", ago(w, duel.since.as_deref(), now))]), 15.0 * k, MUTED)].spacing(4)
    } else {
        let mut said = row![strong(duel_state(w, duel), 15.0 * k, INK)].spacing(10).align_y(Alignment::Center);
        if let Some(round) = duel.round.as_ref().filter(|round| round.attempt > 1) {
            said = said.push(strong(w.with("desk-attempt", &[("count", round.attempt.to_string())]), 14.0 * k, UNSURE));
        }
        if let Some(round) = duel.round.as_ref().filter(|round| round.ties > 0) {
            said = said.push(words(w.with("desk-ties", &[("count", round.ties.to_string())]), 14.0 * k, MUTED));
        }
        let mut about = column![said].spacing(4);
        if unix_of(duel.since.as_deref()).is_some_and(|since| now - since >= 120) {
            about = about.push(words(w.with("desk-since", &[("waited", ago(w, duel.since.as_deref(), now))]), 13.0 * k, FAINT));
        }
        about
    };
    if let Some(due) = duel.deadline.as_ref().filter(|due| due.kind != "room_join" || duel.state == "WAITING_PLAYERS") {
        about = about.push(words(due_text(w, due, now), 13.0 * k, UNSURE));
    }
    let watch = row![glyph(Icon::Eye, 16.0 * k, INK), words(w.t("desk-watch"), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center);
    let watch = button(container(watch).center_y((theme::CONTROL_HEIGHT + 12.0) * k)).padding([0.0, 14.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::WatchDuel(duel.id.clone()));
    let sign = if duel.stuck { glyph(Icon::Clock, 20.0 * k, UNSURE) } else { glyph(Icon::Swords, 20.0 * k, MUTED) };
    let warn_fill = ui::faded(ROW);
    let warning = container(row![sign, about.width(Length::Fill), watch].spacing(12).align_y(Alignment::Center))
        .padding([12, 16])
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(warn_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() });
    let mut story = column![].spacing(6);
    for event in &duel.events {
        let at = unix_of(event.at.as_deref()).map(|at| w.clock(at)).unwrap_or_default();
        story = story.push(row![container(words(at, 13.0 * k, FAINT)).width(52.0 * k), words(happened(w, event), 14.0 * k, INK)].spacing(10).align_y(Alignment::Center));
    }
    if duel.events.is_empty() {
        story = story.push(ui::states::Notice::Empty(Icon::Clock).line(w.t("desk-happened-none"), k));
    }
    let ready = !state.posting;
    let mut body = column![head, warning, block(strong(w.t("desk-happened"), 16.0 * k, INK), story.into(), k),
        labelled_k(k, w.t("desk-reason"), field_kk(k, w.t("desk-reason-hint"), &state.reason, Message::Reason))].spacing(16);
    let room_match = duel.room.as_ref().and_then(|room| room.match_id);
    if duel.client == crate::duels::Client::Stable && (duel.stuck || duel.state == "VERIFYING") && (room_match.is_some() || matches!(duel.reason.as_str(), "verifying" | "absent" | "disconnect" | "aborting")) {
        let numbers = !state.match_id.is_empty() && !state.game_id.is_empty();
        let mut matched = row![container(labelled_k(k, w.t("desk-match"), field_kk(k, String::new(), &state.match_id, Message::MatchId))).width(Length::Fill)].spacing(8).align_y(Alignment::End);
        if let Ok(found) = state.match_id.parse::<i64>() {
            let open = button(container(row![glyph(Icon::External, 16.0 * k, INK), words(w.t("desk-open-match"), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center)).center_y((theme::CONTROL_HEIGHT + 12.0) * k))
                .padding([0.0, 12.0 * k])
                .style(quiet(false, theme::CONTROL_RADIUS))
                .on_press(Message::OpenMatch(found));
            matched = matched.push(open);
        }
        let label = if state.finalize_sure { w.with("desk-finalize-sure", &[("round", ordinal.to_string())]) } else { w.t("desk-finalize") };
        let count = column![
            matched,
            labelled_k(k, w.t("desk-game"), field_kk(k, w.t("desk-game-hint"), &state.game_id, Message::GameId)),
            container(main_button_kk(k, label, (ready && numbers).then_some(Message::Finalize))).width(Length::Shrink),
        ]
        .spacing(10);
        body = body.push(block(ui::told(strong(w.t("desk-finalize-title"), 16.0 * k, INK), w.t("desk-finalize-about"), 15.0 * k), count.into(), k));
    }
    let stop = column![
        container(line_button_k(w.t(if state.duel_confirming { "desk-cancel-sure" } else { "desk-cancel-duel" }), ready.then_some(Message::CancelDuel), k)).width(Length::Shrink),
    ]
    .spacing(10);
    body = body.push(block(ui::told(strong(w.t("desk-cancel-title"), 16.0 * k, INK), w.t("desk-cancel-about"), 15.0 * k), stop.into(), k)).push(busy(w, state, k));
    let detail = container(scrollable(body).direction(ui::hidden_bar())).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface));
    row![aside, detail].spacing(14).height(Length::Fill).into()
}
