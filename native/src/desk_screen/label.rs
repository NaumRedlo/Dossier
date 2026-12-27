use crate::button::{self, button};
use iced::widget::{column, container, mouse_area, row, scrollable, stack, text_input, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk;
use crate::duels_screen::ROW;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::queue::filter_tile;
use super::shared::{
    bar, bold, busy, cover, field_kk, heading_k, labelled_k, line_button_k, link_button,
    listen_button, main_button_k, map_heading, minutes, one_line, panel, process_button, quiet,
    selected_fill, skill, stars_of, stat_pill, strong, tag, tight, tile, with_slot_rule,
    with_slot_rule_key, words,
};
use super::{occupancy, read_pool, sheet_cell, Message, State, Tab, Tournament, BAD, GOOD, PICKED};

fn tournament_name(w: &Words, tournament: &Tournament) -> String {
    match &tournament.stage {
        Some(stage) if tournament.year == 0 => stage.clone(),
        Some(stage) => format!("{stage} {}", tournament.year),
        None => w.with("desk-owc-year", &[("year", tournament.year.to_string())]),
    }
}

fn stat_badge<'a>(name: &str, value: String, k: f32) -> Element<'a, Message> {
    stat_pill(words(name.to_owned(), 11.5 * k, FAINT), value, k)
}

fn stat_badge_icon<'a>(icon: Icon, value: String, k: f32) -> Element<'a, Message> {
    stat_pill(glyph(icon, 12.5 * k, FAINT), value, k)
}

fn duel_slot_button<'a>(w: &Words, state: &'a State, slot: &'static str, number: usize, current: bool, suggested: bool, k: f32) -> Element<'a, Message> {
    let accent = crate::duel_view::slot_colour(slot);
    let key_colour = if current { MUTED } else { Color { a: 0.36, ..MUTED } };
    let inside = row![
        tag(slot, k),
        container(one_line(skill(w, slot), 13.0 * k, if current { INK } else { MUTED }, theme::SANS_SEMI))
            .width(Length::Fill)
            .clip(true),
        tight(number.to_string(), 11.5 * k, key_colour),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let made = button(container(inside).padding([9.0 * k, 11.0 * k]).width(Length::Fill))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| {
            let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if current { selected_fill() } else if lit { workspace::HOVER } else { ROW };
            let (border_color, width) = if current {
                (PICKED, 1.5)
            } else if lit {
                (Color { a: 0.55, ..accent }, 1.0)
            } else if suggested {
                (Color { a: 0.42, ..accent }, 1.2)
            } else {
                (Color::from_rgba(1.0, 1.0, 1.0, 0.028), 1.0)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border_color, width, radius: 10.0.into() },
                text_color: INK,
                ..button::Style::default()
            }
        }));
    let made = if state.posting { made } else { made.on_press(Message::MapLabel(slot.to_owned())) };
    container(with_slot_rule_key(w, slot, Some(number.to_string()), made)).width(Length::FillPortion(1)).into()
}

pub(super) fn label_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    if state.adding {
        return tournament_view(w, state, k);
    }
    let tournaments = state.tournaments();
    let at = state.tournament.unwrap_or(0);
    let Some(tournament) = tournaments.get(at) else {
        let content = column![strong(w.t("desk-batches"), 22.0 * k, INK),
            container(if state.loading {
                ui::loading_centered(26.0 * k)
            } else {
                ui::states::Notice::Empty(Icon::Pool).line(w.t("desk-label-empty"), k)
            }).center_x(Length::Fill),
            container(line_button_k(w.t("desk-add-tournament"), Some(Message::Adding(true)), k)).width(280.0 * k)]
            .spacing(24).align_x(Alignment::Center);
        let panel = container(content).padding(32).width(600.0 * k).center_y(260.0 * k)
            .id(iced::widget::Id::new("desk-empty-batches")).style(ui::box_faded(workspace::surface));
        return container(panel).center_x(Length::Fill).center_y(Length::Fill)
            .id(iced::widget::Id::new("desk-label-area")).into();
    };
    let held = state.held_by(tournament);
    let done_verified = held.iter().filter(|(_, map)| map.verified).count();
    let remaining_count = held.len().saturating_sub(done_verified);
    let current_id = state.next_map().map(|(_, map)| map.beatmap_id);
    let main: Element<'a, Message> = match state.next_map() {
        Some((_, map)) => {
            let about = state.about(map.beatmap_id);
            let pick = |own: &Option<String>, other: Option<&String>| own.clone().filter(|said| !said.is_empty()).or_else(|| other.cloned()).unwrap_or_default();
            let title = pick(&map.title, about.map(|found| &found.title));
            let version = pick(&map.version, about.map(|found| &found.version));
            let artist = pick(&map.artist, about.map(|found| &found.artist));
            let listen_btn = crate::tip::Tip::new(
                container(listen_button(w, state, map.beatmap_id, theme::CONTROL_HEIGHT)).width(Length::Shrink),
                w.t("desk-listen"),
            )
            .keys("Space");
            let listen = row![listen_btn, link_button(w, state, map.beatmap_id, theme::CONTROL_HEIGHT)].spacing(8);
            let mut facts = row![].spacing(8).align_y(Alignment::Center);
            if desk::SLOTS.contains(&map.label.as_str()) || desk::RESERVE.contains(&map.label.as_str()) {
                facts = facts.push(tag(&map.label, k));
            }
            let stars = map.stars.or_else(|| about.and_then(|found| found.stars));
            let cs = map.cs.or_else(|| about.and_then(|found| found.cs));
            let ar = map.ar.or_else(|| about.and_then(|found| found.ar));
            let od = map.od.or_else(|| about.and_then(|found| found.od));
            let bpm = map.bpm.or_else(|| about.and_then(|found| found.bpm));
            let seconds = map.seconds.or_else(|| about.and_then(|found| found.seconds));
            if stars.is_some() {
                facts = facts.push(stars_of(w, stars, 13.0 * k));
            }
            if let Some(value) = cs { facts = facts.push(stat_badge("CS", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = ar { facts = facts.push(stat_badge("AR", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = od { facts = facts.push(stat_badge("OD", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = bpm { facts = facts.push(stat_badge_icon(Icon::Metronome, format!("{value:.0}"), k)); }
            if let Some(value) = seconds { facts = facts.push(stat_badge_icon(Icon::Clock, minutes(value), k)); }
            let words_block = column![
                map_heading((!version.is_empty()).then_some(version.as_str()), (!title.is_empty()).then_some(title.as_str()), map.beatmap_id, 26.0 * k),
                words(artist, 15.0 * k, MUTED),
            ]
            .spacing(4);
            let veil = crate::duel_view::veil_fill();
            let shown = container(column![row![facts.wrap(), Space::new().width(Length::Fill), listen].spacing(10).align_y(Alignment::Center), Space::new().height(Length::Fill), words_block])
                .padding([18, 22])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style { background: Some(veil), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() });
            let set = map.beatmapset_id.or_else(|| about.and_then(|found| found.set));
            let row_fill = ui::faded(ROW);
            let cover_shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
            let picture: Element<'a, Message> = match state.hero(set) {
                Some(handle) => container(ui::inset_picture_seen(handle.clone(), 16.0, cover_shown)).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..Default::default() }).into(),
                None => container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() }).into(),
            };
            let hero = occupancy::mark(state, stack![picture, shown].height(250.0 * k).into(), true, 16.0, |person| person.beatmap == Some(map.beatmap_id));

            let top_guess = (!map.verified).then(|| map.guess.first().map(|item| item.slot.as_str())).flatten();
            let mut body = column![hero].spacing(12).width(Length::Fill);

            if !map.guess.is_empty() {
                let mut hint_row = row![words(w.t("desk-label-kamerton"), 13.0 * k, MUTED)].spacing(8).align_y(Alignment::Center);
                for odds in map.guess.iter().take(2) {
                    let pct = format!("{}%", (odds.probability * 100.0).round() as u32);
                    let chip = row![tag(&odds.slot, k), strong(pct, 12.5 * k, INK)].spacing(6).align_y(Alignment::Center);
                    let press = (!state.posting).then(|| Message::MapLabel(odds.slot.clone()));
                    let btn = button(container(chip).padding([4.0 * k, 8.0 * k])).padding(0).style(quiet(false, 8.0)).on_press_maybe(press);
                    hint_row = hint_row.push(with_slot_rule(w, &odds.slot, btn));
                }
                let strip_fill = ui::faded(ROW);
                let strip_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
                let strip = container(hint_row.wrap())
                    .padding([8.0 * k, 12.0 * k])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(strip_fill)),
                        border: Border { color: strip_edge, width: 1.0, radius: 10.0.into() },
                        ..container::Style::default()
                    });
                body = body.push(strip);
            }

            let mut duel_grid = column![strong(w.t("desk-label-duel-slots"), 13.0 * k, MUTED)].spacing(8).width(Length::Fill);
            for (row_idx, chunk) in desk::SLOTS.chunks(3).enumerate() {
                let mut line = row![].spacing(8).width(Length::Fill);
                for (col_idx, &slot) in chunk.iter().enumerate() {
                    let num = row_idx * 3 + col_idx + 1;
                    let current = map.verified && map.label == slot;
                    let suggested = top_guess == Some(slot);
                    line = line.push(duel_slot_button(w, state, slot, num, current, suggested, k));
                }
                duel_grid = duel_grid.push(line);
            }
            body = body.push(duel_grid);

            let mut reserve_keys = row![].spacing(6);
            for slot in desk::RESERVE {
                let current = map.verified && map.label == slot;
                let made = button(container(tag(slot, k)).center_x(56.0 * k).center_y(32.0 * k)).padding(0).style(quiet(current, 8.0));
                let made = if state.posting { made } else { made.on_press(Message::MapLabel(slot.to_owned())) };
                reserve_keys = reserve_keys.push(with_slot_rule(w, slot, occupancy::mark(state, made.into(), current, 8.0, |_| false)));
            }
            let reserve_block = column![words(w.t("desk-label-reserve-slots"), 12.5 * k, FAINT), reserve_keys.wrap()].spacing(6).width(Length::Fill);
            body = body.push(reserve_block);

            let revisiting = state.revisiting.is_some();
            let other_on = map.verified && map.label == desk::OTHER;
            let other_btn = crate::tip::Tip::new(
                button(container(strong(w.t("desk-fits-none"), 13.5 * k, INK)).padding([8.0 * k, 14.0 * k]))
                    .padding(0)
                    .style(quiet(other_on, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then(|| Message::MapLabel(desk::OTHER.to_owned()))),
                w.t("desk-fits-none"),
            )
            .keys("0");
            let next_label = w.t(if revisiting { "desk-resume-labels" } else { "desk-skip" });
            let next_btn = crate::tip::Tip::new(
                button(container(strong(next_label.clone(), 13.5 * k, INK)).padding([8.0 * k, 14.0 * k]))
                    .padding(0)
                    .style(quiet(false, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then_some(if revisiting { Message::ResumeLabels } else { Message::Skip })),
                next_label,
            )
            .keys("→");
            let actions = row![other_btn, next_btn, Space::new().width(Length::Fill), busy(w, state, k)].spacing(8).align_y(Alignment::Center);
            body.push(actions).into()
        }
        None => {
            let next_unfinished = tournaments.iter().enumerate()
                .find(|(idx, t)| *idx != at && state.held_by(t).iter().any(|(_, m)| !m.verified));
            let all_done = next_unfinished.is_none() && remaining_count == 0;
            let badge_bg = ui::faded(Color::from_rgba(GOOD.r, GOOD.g, GOOD.b, 0.14));
            let badge_edge = ui::faded(Color::from_rgba(GOOD.r, GOOD.g, GOOD.b, 0.35));
            let check_badge = container(glyph(Icon::Check, 22.0 * k, GOOD))
                .center_x(48.0 * k)
                .center_y(48.0 * k)
                .style(move |_| container::Style {
                    background: Some(Background::Color(badge_bg)),
                    border: Border { color: badge_edge, width: 1.0, radius: 999.0.into() },
                    ..container::Style::default()
                });
            let (title_text, sub_text) = if all_done {
                (w.t("desk-label-all-done"), w.t("desk-label-all-done-note"))
            } else {
                (tournament_name(w, tournament), w.t("desk-label-done"))
            };
            let mut cta = row![].spacing(10).align_y(Alignment::Center);
            if let Some((next_idx, _)) = next_unfinished {
                cta = cta.push(container(main_button_k(w.t("desk-label-next-batch"), Some(Message::Tournament(next_idx)), k)).width(Length::Shrink));
                cta = cta.push(container(line_button_k(w.t("desk-label-open-batches"), Some(Message::Tab(Tab::Batches)), k)).width(Length::Shrink));
            } else {
                cta = cta.push(container(main_button_k(w.t("desk-label-open-batches"), Some(Message::Tab(Tab::Batches)), k)).width(Length::Shrink));
                cta = cta.push(container(line_button_k(w.t("desk-add-tournament"), (!state.posting).then_some(Message::Adding(true)), k)).width(Length::Shrink));
            }
            let done_card = column![
                check_badge,
                bold(title_text, 22.0 * k, INK),
                words(sub_text, 14.5 * k, MUTED),
                container(cta).padding(Padding::ZERO.top(6.0 * k)),
            ]
            .spacing(10)
            .align_x(Alignment::Center);
            container(done_card)
                .padding([42.0 * k, 32.0 * k])
                .width(Length::Fill)
                .center_x(Length::Fill)
                .style(ui::box_faded(workspace::surface))
                .into()
        }
    };
    let title = mouse_area(row![container(heading_k(k, tournament_name(w, tournament))).width(Length::Fill), glyph(Icon::Chevron, 16.0 * k, MUTED)].spacing(8).align_y(Alignment::Center))
        .on_press(Message::Picking(!state.picking))
        .interaction(mouse::Interaction::Pointer);
    let mut aside = column![title].spacing(10);
    if !state.picking {
        aside = aside.push(line_button_k(w.t("desk-add-tournament"), (!state.posting).then_some(Message::Adding(true)), k));
    }
    if state.picking {
        let mut list = column![].spacing(2);
        for (index, each) in tournaments.iter().enumerate() {
            let on = index == at;
            list = list.push(tile(if on { selected_fill() } else { Color::TRANSPARENT }, None, words(tournament_name(w, each), 14.0 * k, if on { INK } else { MUTED }), Some(Message::Tournament(index))));
        }
        list = list.push(tile(Color::TRANSPARENT, None, strong(w.t("desk-add-tournament"), 14.0 * k, INK), Some(Message::Adding(true))));
        aside = aside.push(list);
    } else {
        let total = held.len().max(1);
        let show_saved = state.label_saved_tab || (remaining_count == 0 && done_verified > 0);
        aside = aside
            .push(row![
                bold(done_verified.to_string(), 24.0 * k, INK),
                container(words(w.with("desk-of-total", &[("total", held.len().to_string())]), 14.0 * k, FAINT))
                    .padding(Padding::ZERO.bottom(ui::baseline_lift(24.0 * k, 14.0 * k))),
            ].spacing(8).align_y(Alignment::End))
            .push(bar(done_verified as f32 / total as f32, if remaining_count == 0 { GOOD } else { ACCENT }))
            .push(
                row![
                    filter_tile(w.t("desk-label-remaining"), remaining_count, !show_saved, Message::LabelListTab(false), k),
                    filter_tile(w.t("desk-label-saved"), done_verified, show_saved, Message::LabelListTab(true), k),
                ]
                .spacing(6),
            );
        let mut items = column![].spacing(6);
        let mut shown_any = false;
        for (cell, map) in held.iter().filter(|(_, map)| map.verified == show_saved) {
            shown_any = true;
            let about = state.about(map.beatmap_id);
            let title = map.title.as_deref().filter(|s| !s.is_empty()).or_else(|| about.map(|f| f.title.as_str()).filter(|s| !s.is_empty()));
            let version = map.version.as_deref().filter(|s| !s.is_empty()).or_else(|| about.map(|f| f.version.as_str()).filter(|s| !s.is_empty()));
            let on = current_id == Some(map.beatmap_id)
                && state.revisiting.as_ref().is_none_or(|(target, id)| *id == map.beatmap_id && target.stage == cell.stage && target.slot == cell.slot);
            let mut inside = row![container(map_heading(version, title, map.beatmap_id, 13.0 * k)).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
            if desk::SLOTS.contains(&map.label.as_str()) || desk::RESERVE.contains(&map.label.as_str()) {
                inside = inside.push(tag(&map.label, k));
            } else if map.verified && map.label == desk::OTHER {
                inside = inside.push(tight("—".to_owned(), 12.0 * k, FAINT));
            }
            items = items.push(occupancy::mark(
                state,
                button(container(inside).padding([7.0 * k, 9.0 * k]).width(Length::Fill))
                    .padding(0)
                    .style(quiet(on, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then(|| Message::Revisit((*cell).clone(), map.beatmap_id)))
                    .into(),
                on,
                8.0,
                |person| person.beatmap == Some(map.beatmap_id),
            ));
        }
        if !shown_any {
            items = items.push(ui::states::Notice::Empty(Icon::File).line(w.t("desk-label-list-empty"), k));
        }
        aside = aside.push(scrollable(items).direction(ui::hidden_bar()).height(Length::Fill));
    }
    let aside = container(aside).padding(16).width(316.0 * k).style(ui::box_faded(theme::slab));
    container(row![container(scrollable(main).direction(ui::hidden_bar())).width(Length::Fill).height(Length::Fill), aside].spacing(14).height(Length::Fill)).max_width(1240.0).height(Length::Fill).into()
}

fn archive_picker<'a>(w: &Words, state: &'a State, k: f32) -> iced::widget::Column<'a, Message> {
    let mut list = column![ui::told(heading_k(k, w.t("desk-archive-title")), w.t("desk-archive-hint"), 15.0 * k)].spacing(8);
    for packed in &state.archive {
        let on = state.archive_picked.contains(&packed.beatmap);
        let note = if packed.standard { format!("#{}", packed.beatmap) } else { w.t("desk-archive-other-mode") };
        let inside = row![
            glyph(if on { Icon::Check } else { Icon::Circle }, 16.0 * k, if on { ACCENT } else { FAINT }),
            column![one_line(packed.version.clone(), 14.0 * k, if packed.standard { INK } else { FAINT }, theme::SANS_SEMI), words(note, 12.0 * k, FAINT)].spacing(1).width(Length::Fill),
            stars_of(w, packed.stars, 12.0 * k),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let made = button(container(inside).padding(8).width(Length::Fill)).padding(0).style(quiet(on, theme::CONTROL_RADIUS));
        list = list.push(if packed.standard { made.on_press(Message::ArchivePick(packed.beatmap)) } else { made });
    }
    let count = state.archive_picked.len();
    list.push(main_button_k(w.with("desk-archive-take", &[("count", count.to_string())]), (count > 0).then_some(Message::ArchiveTake), k))
        .push(line_button_k(w.t("desk-archive-drop"), Some(Message::ArchiveDrop), k))
}

fn tournament_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let found = read_pool(&state.pool.text());
    let lines = state.pool.filled();
    let ready = !state.name.trim().is_empty() && (state.year_text.is_empty() || state.year_text.len() == 4) && !found.is_empty() && !state.posting && !state.loading;
    let editor = sheet(w, state, k);
    let archive = button(container(row![glyph(Icon::Download, 16.0 * k, INK), strong(w.t("desk-from-archive"), theme::BODY, INK)].spacing(8).align_y(Alignment::Center)).center_y(theme::CONTROL_HEIGHT - 2.0)).padding([0, 12]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::Archive);
    let wiki_ready = !state.wiki_loading && !state.posting && !state.wiki_url.trim().is_empty();
    let wiki_input = text_input(&w.t("desk-wiki-hint"), &state.wiki_url)
        .on_input(Message::WikiUrl)
        .on_submit(Message::WikiLoad)
        .font(theme::SANS)
        .size(13.5 * k)
        .padding([8.0 * k, 10.0 * k])
        .style(theme::field_faded(ui::fade()));
    let wiki_btn = button(
        container(strong(w.t(if state.wiki_loading { "desk-wiki-loading" } else { "desk-wiki-load" }), 13.5 * k, INK))
            .center_y(theme::CONTROL_HEIGHT - 2.0),
    )
    .padding([0, 14])
    .style(quiet(false, theme::CONTROL_RADIUS))
    .on_press_maybe(wiki_ready.then_some(Message::WikiLoad));
    let mut wiki_box = column![
        words(w.t("desk-wiki-title"), 13.0 * k, FAINT),
        row![container(wiki_input).width(Length::Fill), wiki_btn].spacing(8).align_y(Alignment::Center),
    ]
    .spacing(5);
    if let Some(err) = &state.wiki_error {
        wiki_box = wiki_box.push(words(err.clone(), 12.5 * k, BAD));
    }
    let form = panel(column![
        row![heading_k(k, w.t("desk-add-tournament")), Space::new().width(Length::Fill),
            container(button(container(strong(w.t("desk-back"), 14.0 * k, INK)).center_y(34.0 * k)).padding([0, 14]).style(quiet(false, theme::CONTROL_RADIUS)).on_press_maybe((!state.posting).then_some(Message::Adding(false)))).id(iced::widget::Id::new("desk-batch-back"))].spacing(12).align_y(Alignment::Center),
        wiki_box,
        row![labelled_k(k, w.t("desk-name"), field_kk(k, String::new(), &state.name, Message::Name)), container(labelled_k(k, w.t("desk-year"), field_kk(k, String::new(), &state.year_text, Message::YearText))).width(180.0 * k)].spacing(10),
        column![words(w.t("desk-pool"), 13.0 * k, FAINT), editor].spacing(6).height(Length::Fill),
        row![archive, Space::new().width(Length::Fill), container(process_button(w, state, w.with("desk-add-maps", &[("count", found.len().to_string())]), ready.then_some(Message::AddTournament), k)).width(Length::Shrink)].align_y(Alignment::Center),
    ].spacing(12).into());
    let mut parsed = column![row![heading_k(k, w.t("desk-parsed")), Space::new().width(Length::Fill), words(w.with("desk-of", &[("count", found.len().to_string()), ("total", lines.to_string())]), 13.0 * k, FAINT)].align_y(Alignment::Center)].spacing(4);
    for (slot, beatmap) in &found {
        let about = state.about(*beatmap);
        let title = about.map(|found| found.title.as_str()).filter(|title| !title.is_empty());
        let version = about.map(|found| found.version.as_str()).filter(|v| !v.is_empty());
        parsed = parsed.push(row![
            cover(state, about.and_then(|found| found.set), 72.0 * k, 40.0 * k, 7.0),
            if slot == "PENDING" { words(w.t("desk-filter-unassigned"), 12.0 * k, MUTED) } else { tag(slot, k) },
            container(map_heading(version, title, *beatmap, 13.5 * k)).width(Length::Fill),
            stars_of(w, about.and_then(|found| found.stars), 12.0 * k),
        ].spacing(10).height(46).align_y(Alignment::Center));
    }
    let aside = if state.archive.is_empty() { parsed } else { archive_picker(w, state, k) };
    let aside = container(scrollable(aside).direction(ui::hidden_bar())).padding(18).width(316.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    container(row![form, aside].spacing(14).height(Length::Fill)).max_width(1240.0).max_height(700.0).height(Length::Fill).into()
}

fn sheet_style(alpha: f32) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let field = theme::field_faded(alpha)(theme, status);
        let focused = matches!(status, text_input::Status::Focused { .. });
        let lit = matches!(status, text_input::Status::Hovered);
        let dim = |c: Color| Color { a: c.a * alpha, ..c };
        text_input::Style {
            background: Background::Color(if lit { dim(theme::LINE) } else { Color::TRANSPARENT }),
            border: Border { color: if focused { dim(ACCENT) } else { Color::TRANSPARENT }, width: if focused { 1.5 } else { 0.0 }, radius: 0.0.into() },
            ..field
        }
    }
}

fn sheet_rule<'a>(wide: Length, high: Length) -> Element<'a, Message> {
    let fill = ui::faded(theme::LINE_HIGH);
    container(Space::new()).width(wide).height(high).style(move |_| container::Style {
        background: Some(Background::Color(fill)), ..container::Style::default()
    }).into()
}

fn sheet<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let (number, slot, high) = (Length::Fixed(38.0 * k), Length::Fixed(104.0 * k), 36.0 * k);
    let across = || sheet_rule(Length::Fill, Length::Fixed(1.0));
    let down = || sheet_rule(Length::Fixed(1.0), Length::Fixed(high));
    let head = |said: String, wide: Length| -> Element<'a, Message> {
        container(tight(said, 12.0 * k, MUTED)).padding([0.0, 10.0 * k]).width(wide).height(high).align_y(Alignment::Center).into()
    };
    let mut grid = column![row![head(String::new(), number), down(), head(w.t("desk-sheet-slot"), slot), down(), head(w.t("desk-sheet-map"), Length::Fill)], across()];
    for at in 0..state.pool.shown() {
        let cell = |column: usize, hint: String, wide: Length| -> Element<'a, Message> {
            let input = text_input(&hint, state.pool.cell(at, column))
                .id(iced::widget::Id::from(sheet_cell(at, column)))
                .on_input(move |value| Message::SheetCell(at, column, value))
                .on_paste(move |value| Message::SheetPaste(at, column, value))
                .on_submit(Message::SheetNext(at, column))
                .font(theme::SANS)
                .size(14.0 * k)
                .padding([0.0, 10.0 * k])
                .line_height(iced::widget::text::LineHeight::Absolute((high - 2.0).into()))
                .style(sheet_style(ui::fade()));
            container(input).width(wide).height(high).into()
        };
        let label = container(tight((at + 1).to_string(), 12.0 * k, FAINT)).width(number).height(high).center_x(number).center_y(high);
        let (slot_hint, map_hint) = if at == 0 { ("NM1".to_owned(), w.t("desk-pool-hint")) } else { (String::new(), String::new()) };
        grid = grid.push(row![label, down(), cell(0, slot_hint, slot), down(), cell(1, map_hint, Length::Fill)]);
        grid = grid.push(across());
    }
    let sunk = ui::faded(theme::SUNK);
    let line = ui::faded(theme::LINE_HIGH);
    let framed = container(grid).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(sunk)), border: Border { color: line, width: 1.0, radius: theme::CONTROL_RADIUS.into() }, ..container::Style::default()
    });
    container(scrollable(framed).direction(ui::hidden_bar())).height(Length::Fill).into()
}
