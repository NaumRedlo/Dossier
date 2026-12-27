use crate::button::{self, button};
use iced::widget::{column, container, row, scrollable, stack, text, text_input, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk::{self, Held};
use crate::duels_screen::ROW;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    band_name, bar, bold, busy, chip_k, cover, field_k, heading_k, labelled_k, line_button_k,
    link_button, map_heading, meta_pill, minutes, note, one_line, panel, process_button, quiet,
    selected_fill, skill, slot_rule, stars_of, status_pill, strong, tag, tight, warning_badge,
    with_slot_rule, words,
};
use super::{occupancy, Message, State, Tab, BAD, GOOD, UNSURE};

const ENOUGH: u32 = 5;
const PLENTY: u32 = 20;
pub(super) const CATALOG_WIDEST: f32 = 1380.0;

fn tone(count: u32) -> (Color, Color) {
    match count {
        0 => (iced::color!(0x442224), BAD),
        1..ENOUGH => (ui::mix(iced::color!(0x30261a), iced::color!(0x4a3819), count as f32 / ENOUGH as f32), UNSURE),
        _ => (ui::mix(iced::color!(0x28331f), iced::color!(0x2f5426), (count - ENOUGH) as f32 / (PLENTY - ENOUGH) as f32), iced::color!(0xb6e59a)),
    }
}

fn band_pill<'a>(said: String, on: bool, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(if on { ui::mix(theme::accent(), theme::ground(), 0.7) } else { workspace::ITEM });
    container(text(said).font(theme::SANS_SEMI).size(11.5 * k).color(ui::faded(if on { INK } else { MUTED })).wrapping(text::Wrapping::None))
        .padding([4.0 * k, 5.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
        })
        .into()
}

fn cell_style(fill: Color, ink: Color, chosen: bool, crossed: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    ui::button_faded(move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let shown = if lit { ui::mix(fill, Color::WHITE, 0.1) } else if crossed { ui::mix(fill, Color::WHITE, 0.04) } else { fill };
        let (edge, width) = if chosen { (INK, 2.0) } else if lit { (Color { a: 0.45, ..ink }, 1.0) } else { (Color::TRANSPARENT, 0.0) };
        button::Style { background: Some(Background::Color(shown)), text_color: ink, border: Border { color: edge, width, radius: 8.0.into() }, ..button::Style::default() }
    })
}

fn count_of(coverage: &desk::Coverage, slot: &str, band: usize) -> u32 {
    coverage.grid.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default()
}

pub(super) fn health_colour(score: u8) -> Color {
    if score >= 80 { GOOD } else if score >= 50 { UNSURE } else { BAD }
}

fn listen_mark<'a>(w: &Words, state: &State, beatmap: i64, side: f32) -> Element<'a, Message> {
    let said = if state.silent == Some(beatmap) { w.t("desk-no-preview") } else { w.t("desk-listen") };
    let made = button(container(glyph(Icon::Volume, 16.0 * (side / 38.0).max(32.0 / 38.0), INK)).center_x(side).center_y(side))
        .padding(0)
        .style(quiet(state.hearing == Some(beatmap), theme::CONTROL_RADIUS))
        .on_press(Message::Hear(beatmap));
    ui::tip(made, said)
}

fn held_card<'a>(w: &Words, state: &'a State, map: &Held, k: f32) -> Element<'a, Message> {
    let shown = state.shown_map(&desk::Map { beatmap_id: map.beatmap_id, beatmapset_id: map.beatmapset_id, title: map.title.clone(), artist: map.artist.clone(), version: map.version.clone(), ..Default::default() });
    let colour = match map.level.as_str() { "human" => GOOD, "uncertain" => UNSURE, _ => MUTED };
    let fresh = state.added == Some(map.beatmap_id);
    let mut facts = row![stars_of(w, Some(map.stars), 12.0 * k)].spacing(8).align_y(Alignment::Center);
    if let Some((tier, ink)) = map.tier.as_deref().and_then(|tier| match tier { "exemplary" => Some((tier, GOOD)), "borderline" => Some((tier, UNSURE)), _ => None }) {
        facts = facts.push(strong(w.t(&format!("desk-tier-{tier}")), 12.0 * k, ink));
    }
    if let Some(main) = map.main_slot.as_deref() {
        facts = facts.push(row![words(w.t("desk-held-main-slot"), 12.0 * k, MUTED), tag(main, k)].spacing(6).align_y(Alignment::Center));
    }
    facts = facts.push(strong(if map.level == "human" { map.reviewer.as_ref().map_or_else(|| w.t("desk-level-human"), |name| w.with("desk-reviewed-by", &[("name", name.clone())])) } else { w.t(&format!("desk-level-{}", map.level)) }, 12.0 * k, colour));
    let mut info = column![map_heading(shown.version.as_deref(), shown.title.as_deref(), map.beatmap_id, 13.5 * k)].spacing(2).width(Length::Fill);
    if let Some(artist) = shown.artist.as_deref().filter(|said| !said.is_empty()) {
        info = info.push(one_line(artist.to_owned(), 12.0 * k, MUTED, theme::SANS));
    }
    info = info.push(facts.wrap().vertical_spacing(4));
    let top = row![
        cover(state, shown.beatmapset_id, 76.0 * k, 46.0 * k, 8.0),
        info,
    ].spacing(10).align_y(Alignment::Center);
    let edit = button(container(row![glyph(Icon::Sliders, 15.0 * k, INK), tight(w.t("desk-edit-short"), 13.0 * k, INK)].spacing(6).align_y(Alignment::Center)).center_x(Length::Fill).center_y(32.0 * k))
        .width(Length::Fill)
        .padding([0.0, 12.0 * k])
        .style(quiet(false, theme::CONTROL_RADIUS))
        .on_press_maybe((!state.posting).then_some(Message::Inspect(map.beatmap_id)));
    let actions = row![listen_mark(w, state, map.beatmap_id, 32.0 * k), edit, link_button(w, state, map.beatmap_id, 32.0 * k)].spacing(6).align_y(Alignment::Center);
    let mut inner = column![top].spacing(7);
    if !map.warnings.is_empty() {
        let mut warns = row![].spacing(5);
        for code in &map.warnings {
            warns = warns.push(warning_badge(w, code, k));
        }
        inner = inner.push(warns.wrap().vertical_spacing(4));
    }
    inner = inner.push(actions);
    let has_warnings = !map.warnings.is_empty();
    let card_fill = ui::faded(if fresh { selected_fill() } else { ROW });
    let edge = ui::faded(if has_warnings { Color { a: 0.22, ..UNSURE } } else { Color::TRANSPARENT });
    let card = container(inner).padding(10).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(card_fill)),
        border: Border { color: edge, width: if has_warnings { 1.0 } else { 0.0 }, radius: 12.0.into() },
        ..container::Style::default()
    }).into();
    occupancy::mark(state, card, fresh, 12.0, |person| person.beatmap == Some(map.beatmap_id))
}

pub(super) fn slot_guide_view<'a>(w: &Words, slot: &str, back_key: &str, k: f32) -> Element<'a, Message> {
    let close = ui::close_square(Some(Message::SlotGuide(false)), ui::CLOSE_SIDE * k);
    let head = row![
        tag(slot, k),
        container(one_line(skill(w, slot), 15.0 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true),
        close,
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let guide_key = format!("desk-guide-{}", slot.to_ascii_lowercase());
    let raw = w.t(&guide_key);
    let parts: Vec<&str> = raw.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let card = |content: Element<'a, Message>| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        container(content)
            .padding([11.0 * k, 13.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 10.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let mut body = column![].spacing(8);
    if let Some(&focus) = parts.first() {
        let mut skill_box = column![
            strong(w.t("desk-guide-focus"), 12.0 * k, GOOD),
            words(focus.to_owned(), 13.0 * k, INK),
        ]
        .spacing(5);
        if let Some(&decides) = parts.get(1) {
            skill_box = skill_box
                .push(Space::new().height(4.0 * k))
                .push(strong(w.t("desk-guide-decides"), 11.5 * k, MUTED))
                .push(words(decides.to_owned(), 12.5 * k, MUTED));
        }
        body = body.push(card(skill_box.into()));
    }
    if let Some(&bounds) = parts.get(2) {
        let chip_fill = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.045));
        let mut chips = row![].spacing(5);
        for item in bounds.split('|').map(str::trim).filter(|s| !s.is_empty()) {
            chips = chips.push(
                container(tight(item.to_owned(), 12.0 * k, INK))
                    .padding([3.5 * k, 8.0 * k])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(chip_fill)),
                        border: Border { radius: 6.0.into(), ..Border::default() },
                        ..container::Style::default()
                    }),
            );
        }
        body = body.push(card(column![strong(w.t("desk-guide-bounds"), 12.0 * k, MUTED), chips.wrap().vertical_spacing(5)].spacing(7).into()));
    }
    if let Some(&avoid) = parts.get(3) {
        body = body.push(card(column![strong(w.t("desk-guide-avoid"), 12.0 * k, UNSURE), words(avoid.to_owned(), 12.5 * k, MUTED)].spacing(5).into()));
    }
    let common_raw = w.t("desk-guide-common");
    let dot_fill = ui::faded(FAINT);
    let mut common_lines = column![strong(w.t("desk-guide-common-title"), 12.0 * k, MUTED)].spacing(7);
    for line in common_raw.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let dot = container(Space::new().width(4.0 * k).height(4.0 * k))
            .style(move |_| container::Style {
                background: Some(Background::Color(dot_fill)),
                border: Border { radius: 999.0.into(), ..Border::default() },
                ..container::Style::default()
            });
        common_lines = common_lines.push(
            row![container(dot).padding(Padding::ZERO.top(6.0 * k)), words(line.to_owned(), 12.0 * k, MUTED)]
                .spacing(8)
                .align_y(Alignment::Start),
        );
    }
    body = body.push(card(common_lines.into()));
    column![
        head,
        scrollable(body).direction(ui::hidden_bar()).height(Length::Fill),
        line_button_k(w.t(back_key), Some(Message::SlotGuide(false)), k),
    ]
    .spacing(12)
    .into()
}

fn cell_view<'a>(w: &Words, state: &'a State, coverage: &desk::Coverage, slot: &str, band: usize, k: f32) -> Element<'a, Message> {
    if state.slot_guide {
        return slot_guide_view(w, slot, "desk-guide-back", k);
    }
    let count = count_of(coverage, slot, band);
    let (_, ink) = tone(count);
    let mut list = column![].spacing(8);
    for map in &state.held {
        list = list.push(held_card(w, state, map, k));
    }
    let extra = coverage.secondary.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default();
    if state.held.is_empty() {
        list = list.push(if count + extra == 0 {
            ui::states::Notice::Empty(Icon::Pool).line(w.t("desk-cell-empty"), k)
        } else {
            ui::loading_centered(22.0 * k)
        });
    }
    let range = format!("{}★", band_name(w, band));
    let search = button(container(if state.posting { busy(w, state, k) } else { row![glyph(Icon::Download, 16.0 * k, INK), strong(w.t("desk-search"), 14.0 * k, INK), meta_pill(range, k)].spacing(8).align_y(Alignment::Center).into() }).center_x(Length::Fill).center_y(40.0 * k))
        .padding(0)
        .style(ui::button_faded(theme::primary))
        .on_press_maybe((!state.posting).then_some(Message::Discover));
    let more = column![
        line_button_k(w.t("desk-add-map-here"), (!state.posting).then_some(Message::AddingMap(true)), k),
        line_button_k(w.t("desk-label-waiting"), Some(Message::Tab(Tab::Queue)), k),
    ].spacing(8);
    let title_text = container(one_line(skill(w, slot), 15.0 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true);
    let mut head_row = row![tag(slot, k), title_text].spacing(8).align_y(Alignment::Center);
    if slot_rule(w, slot).is_some() {
        let help_btn = ui::tip(
            button(container(glyph(Icon::Help, 15.0 * k, MUTED)).center_x(26.0 * k).center_y(26.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press(Message::SlotGuide(true)),
            w.t("desk-guide-open"),
        );
        head_row = head_row.push(help_btn);
    }
    let cell_health = coverage.health.get(slot).and_then(|sh| sh.cells.get(band));
    let mut progress = column![
        row![strong(w.with("desk-band-count", &[("count", count.to_string())]), 14.0 * k, ink), words(if extra > 0 { format!("+{extra}") } else { String::new() }, 12.0 * k, ink)].spacing(4).align_y(Alignment::Center),
        bar(count as f32 / ENOUGH as f32, ink),
    ].spacing(6);
    if let Some(ch) = cell_health.filter(|_| count > 0) {
        let score_el = strong(w.with("desk-cell-efficiency", &[("pct", ch.score.to_string())]), 12.0 * k, health_colour(ch.score));
        let mapper_label = strong(
            w.with("desk-cell-mappers", &[("count", ch.mappers.to_string())]),
            12.0 * k,
            if ch.skew { UNSURE } else { MUTED },
        );
        let mapper_el: Element<'a, Message> = if ch.skew {
            ui::tip(mapper_label, w.t("desk-cell-mapper-skew"))
        } else {
            mapper_label
        };
        let issues_el = if ch.issues > 0 {
            strong(w.with("desk-cell-issues", &[("count", ch.issues.to_string())]), 12.0 * k, UNSURE)
        } else {
            strong(w.t("desk-cell-clean"), 12.0 * k, GOOD)
        };
        let health_fill = ui::faded(ROW);
        let health_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        progress = progress.push(
            container(row![score_el, mapper_el, issues_el].spacing(10).wrap().vertical_spacing(4))
                .padding([7.0 * k, 10.0 * k])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(health_fill)),
                    border: Border { color: health_edge, width: 1.0, radius: 8.0.into() },
                    ..container::Style::default()
                }),
        );
    }
    column![
        head_row,
        progress,
        crate::glide::brim(scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)).on(Color { a: 1.0, ..workspace::SURFACE }).bottom().high(44.0 * k),
        search,
        more,
    ].spacing(12).into()
}

fn gaps_view<'a>(w: &Words, state: &State, coverage: &desk::Coverage, k: f32) -> Element<'a, Message> {
    let mut gaps: Vec<(u32, usize, usize)> = Vec::new();
    let mut flagged: Vec<(u32, String, usize)> = Vec::new();
    for (at, slot) in desk::SLOTS.iter().enumerate() {
        for band in 0..desk::BANDS.len() {
            let count = count_of(coverage, slot, band);
            if count < ENOUGH { gaps.push((count, at, band)); }
        }
    }
    for slot in &coverage.slots {
        if let Some(sh) = coverage.health.get(slot) {
            for (band, ch) in sh.cells.iter().enumerate() {
                if ch.issues > 0 {
                    flagged.push((ch.issues, slot.clone(), band));
                }
            }
        }
    }
    gaps.sort();
    flagged.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    let mut body = column![ui::told(heading_k(k, w.t("desk-gaps-title")), w.t("desk-gaps-hint"), 15.0 * k)].spacing(12);
    if gaps.is_empty() {
        body = body.push(words(w.t("desk-gaps-none"), 14.0 * k, GOOD));
    } else {
        let mut list = column![].spacing(4);
        for (count, at, band) in gaps.iter().take(5).copied() {
            let slot = desk::SLOTS[at];
            let (fill, ink) = tone(count);
            let amount_fill = ui::faded(fill);
            let amount = container(bold(count.to_string(), 14.0 * k, ink)).center_x(34.0 * k).center_y(26.0 * k).style(move |_| container::Style {
                background: Some(Background::Color(amount_fill)), border: Border { radius: 7.0.into(), ..Border::default() }, ..container::Style::default()
            });
            let inside = row![tag(slot, k), band_pill(band_name(w, band), false, k), container(one_line(skill(w, slot), 13.0 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true), amount].spacing(8).align_y(Alignment::Center);
            list = list.push(button(container(inside).padding([6.0 * k, 8.0 * k]).width(Length::Fill)).padding(0).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::Band(slot.to_owned(), band)));
        }
        body = body.push(list);
    }
    if !flagged.is_empty() {
        let mut issues_col = column![strong(w.t("desk-audit-issues-title"), 13.0 * k, UNSURE)].spacing(4);
        let badge_fill = ui::faded(Color { a: 0.16, ..UNSURE });
        for (issues, slot, band) in flagged.into_iter().take(4) {
            let count_box = container(bold(issues.to_string(), 13.0 * k, UNSURE))
                .center_x(30.0 * k)
                .center_y(24.0 * k)
                .style(move |_| container::Style {
                    background: Some(Background::Color(badge_fill)),
                    border: Border { radius: 7.0.into(), ..Border::default() },
                    ..container::Style::default()
                });
            let inside = row![
                tag(&slot, k),
                band_pill(band_name(w, band), false, k),
                container(one_line(skill(w, &slot), 12.5 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true),
                count_box,
            ].spacing(8).align_y(Alignment::Center);
            issues_col = issues_col.push(
                button(container(inside).padding([5.0 * k, 8.0 * k]).width(Length::Fill))
                    .padding(0)
                    .style(quiet(false, theme::CONTROL_RADIUS))
                    .on_press(Message::Band(slot, band)),
            );
        }
        body = body.push(issues_col);
    }
    body.push(line_button_k(w.t("desk-add-map"), (!state.posting).then_some(Message::AddingMap(true)), k))
        .into()
}

fn map_preview<'a>(w: &Words, state: &State, found: &desk::About, k: f32) -> Element<'a, Message> {
    let high = 150.0 * k;
    let row_fill = ui::faded(ROW);
    let cover_shown = found.set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    let picture: Element<'a, Message> = match state.hero(found.set) {
        Some(handle) => container(ui::inset_picture_seen(handle.clone(), 12.0, cover_shown)).width(Length::Fill).height(high).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..Default::default() }).into(),
        None => container(Space::new()).width(Length::Fill).height(high).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() }).into(),
    };
    let mut facts = row![status_pill(w, &found.status, k), stars_of(w, found.stars, 12.0 * k)].spacing(8).align_y(Alignment::Center);
    if let Some(seconds) = found.seconds {
        facts = facts.push(words(minutes(seconds), 13.0 * k, MUTED));
    }
    if let Some(bpm) = found.bpm {
        facts = facts.push(words(w.with("desk-bpm", &[("bpm", format!("{bpm:.0}"))]), 13.0 * k, MUTED));
    }
    let shown = column![
        facts,
        Space::new().height(Length::Fill),
        map_heading((!found.version.is_empty()).then_some(found.version.as_str()), (!found.title.is_empty()).then_some(found.title.as_str()), 0, 15.5 * k),
        one_line(found.artist.clone(), 12.5 * k, MUTED, theme::SANS),
    ].spacing(3);
    let veil_bg = crate::duel_view::veil_fill();
    let veil = container(shown).padding(12.0 * k).width(Length::Fill).height(high).style(move |_| container::Style {
        background: Some(veil_bg), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
    });
    stack![picture, veil].into()
}

fn add_map_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let beatmap = desk::read_map(&state.map_link);
    let about = beatmap.and_then(|beatmap| state.about(beatmap));
    let foreign = about.is_some_and(|found| !found.standard);
    let unranked = about.is_some_and(|found| !found.status.is_empty() && found.status != "ranked");
    let nominal = about.and_then(|found| found.stars);
    let too_hard = nominal.is_some_and(|stars| stars > desk::TOP);
    let too_easy = nominal.is_some_and(|stars| stars < desk::BANDS[0])
        && state.map_slot.as_deref().is_some_and(|slot| !slot.starts_with("DT") && !slot.starts_with("HR"));
    let ready = beatmap.is_some() && !foreign && !too_hard && !state.posting;
    let field = text_input(&w.t("desk-map-link-hint"), &state.map_link)
        .on_input(Message::MapLink)
        .on_submit(Message::LookMap)
        .font(theme::SANS)
        .size(15.0 * k)
        .padding([11.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(theme::field_faded(ui::fade()));
    let asked = state.map_asked || state.map_link.contains('/');
    let preview: Element<'a, Message> = match (beatmap, about) {
        (None, _) if state.map_link.trim().is_empty() => Space::new().into(),
        (None, _) => words(w.t("desk-map-link-bad"), 13.0 * k, BAD),
        (Some(_), Some(found)) => map_preview(w, state, found, k),
        (Some(id), None) if state.missing.contains(&id) => words(w.t("desk-map-missing"), 13.0 * k, UNSURE),
        (Some(_), None) if asked => words(w.t("desk-map-looking"), 13.0 * k, MUTED),
        (Some(_), None) => words(w.t("desk-map-press-enter"), 13.0 * k, FAINT),
    };
    let mut slots = row![].spacing(6).align_y(Alignment::Center);
    for slot in state.catalog_slots().iter().map(String::as_str) {
        let on = state.map_slot.as_deref() == Some(slot);
        slots = slots.push(button(container(tag(slot, k)).center_y(34.0 * k)).padding([0.0, 5.0 * k]).style(quiet(on, 9.0)).on_press(Message::MapSlot(Some(slot.to_owned()))));
    }
    slots = slots.push(chip_k(w.t("desk-map-slot-model"), state.map_slot.is_none(), Message::MapSlot(None), k));
    let close = ui::close_square((!state.posting).then_some(Message::AddingMap(false)), ui::CLOSE_SIDE * k);
    let warning = |said: String, colour: Color| -> Element<'a, Message> {
        row![glyph(Icon::Warn, 16.0 * k, colour), container(words(said, 13.0 * k, colour)).width(Length::Fill)].spacing(8).align_y(Alignment::Center).into()
    };
    let mut body = column![
        row![glyph(Icon::Plus, 18.0 * k, ACCENT), container(ui::told(heading_k(k, w.t("desk-add-map")), format!("{} {}", w.t("desk-add-map-about"), w.t("desk-map-link-about")), 15.0 * k)).width(Length::Fill), close].spacing(8).align_y(Alignment::Center),
        labelled_k(k, w.t("desk-map-link"), field.into()),
        preview,
        labelled_k(k, w.t("desk-map-slot"), slots.wrap().vertical_spacing(6).into()),
    ]
    .spacing(14);
    if let Some(rule) = state.map_slot.as_deref().and_then(|slot| slot_rule(w, slot)) {
        body = body.push(words(rule, 13.0 * k, MUTED));
    }
    if foreign {
        body = body.push(warning(w.t("desk-add-map-not-standard"), BAD));
    } else if too_hard || too_easy {
        body = body.push(warning(w.t("desk-map-stars-range"), if too_hard { BAD } else { UNSURE }));
    } else if unranked && state.map_slot.is_none() {
        body = body.push(warning(w.t("desk-map-unranked-note"), UNSURE));
    }
    body = body.push(labelled_k(k, w.t("desk-reason"), field_k(String::new(), &state.reason, Message::Reason, k)));
    if let Some(why) = &state.map_failed {
        body = body.push(warning(why.clone(), BAD));
    }
    let label = match &state.map_slot {
        Some(slot) => w.with("desk-add-map-to", &[("slot", slot.clone())]),
        None => w.t("desk-add-map-model"),
    };
    body = body.push(process_button(w, state, label, ready.then_some(Message::AddMap), k));
    scrollable(body).direction(ui::hidden_bar()).height(Length::Fill).into()
}

pub(super) fn catalog_view<'a>(w: &Words, state: &'a State, wide: f32, k: f32) -> Element<'a, Message> {
    let Some(coverage) = &state.desk.coverage else { return panel(ui::loading_centered(28.0 * k)) };
    let totals = &coverage.totals;
    let group = |value: u32| w.lang().group(u64::from(value));
    let tiles = row![
        note(group(totals.playable), w.t("desk-total-playable"), INK, k),
        note(group(totals.human), w.t("desk-total-human"), GOOD, k),
        note(group(totals.uncertain), w.t("desk-total-uncertain"), UNSURE, k),
        note(group(totals.quarantined), w.t("desk-total-quarantined"), BAD, k),
        note(group(totals.unassigned), w.t("desk-total-unassigned"), MUTED, k),
    ]
    .spacing(10);
    let chosen = state.band.as_ref().map(|(slot, band)| (slot.as_str(), *band));
    let (label_wide, cell_wide, cell_high, sum_wide, eff_wide) = (182.0 * k, 60.0 * k, 42.0 * k, 46.0 * k, 46.0 * k);
    let slots = state.catalog_slots();
    let reserve_slots: Vec<&str> = slots.iter().map(String::as_str).filter(|slot| !desk::SLOTS.contains(slot)).collect();
    let mut folded = Vec::new();
    let mut columns = vec![0u32; desk::BANDS.len()];
    let mut eff_sum = 0u32;
    let mut eff_count = 0u32;
    let mut rows = column![].spacing(5);
    for slot in slots.iter().map(String::as_str) {
        if state.folded.contains(slot) {
            folded.push(slot);
            for (band, total) in columns.iter_mut().enumerate() {
                *total += count_of(coverage, slot, band);
            }
            continue;
        }
        let on_row = chosen.is_some_and(|(held, _)| held == slot);
        let label = row![tag(slot, k), container(one_line(skill(w, slot), 12.5 * k, if on_row { INK } else { MUTED }, theme::SANS)).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
        let label = button(label).padding(0).width(label_wide).style(ui::button_faded(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
            border: Border { radius: 6.0.into(), ..Border::default() },
            ..button::Style::default()
        })).on_press(Message::Fold(slot.to_owned()));
        let mut line = row![with_slot_rule(w, slot, label)].spacing(5).align_y(Alignment::Center);
        let slot_health = coverage.health.get(slot);
        let mut sum = 0u32;
        for band in 0..desk::BANDS.len() {
            let count = count_of(coverage, slot, band);
            sum += count;
            columns[band] += count;
            let (fill, ink) = tone(count);
            let picked = chosen == Some((slot, band));
            let crossed = !picked && (on_row || chosen.is_some_and(|(_, at)| at == band));
            let more = coverage.secondary.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default();
            let issues = slot_health.and_then(|sh| sh.cells.get(band)).map_or(0, |ch| ch.issues);
            let shown: Element<'a, Message> = if more > 0 {
                row![bold(count.to_string(), 15.0 * k, ink), words(format!("+{more}"), 11.0 * k, ink)].spacing(2).align_y(Alignment::Center).into()
            } else {
                bold(count.to_string(), 15.0 * k, ink)
            };
            let cell_body: Element<'a, Message> = if issues > 0 {
                let dot_colour = ui::faded(if issues >= 2 { BAD } else { UNSURE });
                let dot = container(Space::new().width(5.0 * k).height(5.0 * k))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dot_colour)),
                        border: Border { radius: 999.0.into(), ..Border::default() },
                        ..container::Style::default()
                    });
                stack![
                    container(shown).center_x(cell_wide).center_y(cell_high),
                    container(dot)
                        .width(cell_wide)
                        .height(cell_high)
                        .align_x(iced::alignment::Horizontal::Right)
                        .align_y(iced::alignment::Vertical::Top)
                        .padding(Padding::ZERO.top(5.0 * k).right(5.0 * k)),
                ]
                .into()
            } else {
                container(shown).center_x(cell_wide).center_y(cell_high).into()
            };
            let made = button(container(cell_body).id(iced::widget::Id::from(format!("desk-cell-{slot}-{band}"))))
                .padding(0)
                .style(cell_style(fill, ink, false, crossed))
                .on_press(Message::Band(slot.to_owned(), band));
            line = line.push(occupancy::mark(state, made.into(), picked, 8.0, |person| person.section == "catalog" && person.slot.as_deref() == Some(slot) && person.band == Some(band)));
        }
        line = line.push(container(strong(group(sum), 14.0 * k, if on_row { INK } else { MUTED })).center_x(sum_wide).center_y(cell_high));
        let eff_cell: Element<'a, Message> = match slot_health {
            Some(sh) => {
                eff_sum += u32::from(sh.score);
                eff_count += 1;
                let tip_text = w.with(
                    "desk-slot-health-tip",
                    &[
                        ("ready", sh.ready.to_string()),
                        ("total", desk::BANDS.len().to_string()),
                        ("mappers", sh.mappers.to_string()),
                        ("issues", sh.issues.to_string()),
                    ],
                );
                ui::tip(
                    container(strong(format!("{}%", sh.score), 13.0 * k, health_colour(sh.score))).center_x(eff_wide).center_y(cell_high),
                    tip_text,
                )
            }
            None => container(words("—".to_owned(), 13.0 * k, FAINT)).center_x(eff_wide).center_y(cell_high).into(),
        };
        line = line.push(eff_cell);
        rows = rows.push(line);
    }
    let reserve_only_folded = !reserve_slots.is_empty()
        && reserve_slots.iter().all(|slot| state.folded.contains(*slot))
        && folded.len() == reserve_slots.len();
    let duel_only_btn = button(tight(w.t("desk-fold-duels-only"), 12.0 * k, if reserve_only_folded { INK } else { MUTED }))
        .padding([4.0 * k, 10.0 * k])
        .style(quiet(reserve_only_folded, theme::CONTROL_RADIUS))
        .on_press(Message::FoldReserve);
    let mut head = row![container(duel_only_btn).width(label_wide).align_y(Alignment::Center)].spacing(5).align_y(Alignment::Center);
    for band in 0..desk::BANDS.len() {
        head = head.push(container(band_pill(band_name(w, band), chosen.is_some_and(|(_, at)| at == band), k)).center_x(cell_wide));
    }
    head = head.push(container(tight(w.t("desk-catalog-sum"), 13.0 * k, FAINT)).center_x(sum_wide));
    head = head.push(ui::tip(container(tight(w.t("desk-catalog-health"), 13.0 * k, FAINT)).center_x(eff_wide), w.t("desk-catalog-health-tip")));
    let mut foot = row![container(words(w.t("desk-catalog-total"), 13.0 * k, FAINT)).width(label_wide)].spacing(5).align_y(Alignment::Center);
    for total in &columns {
        foot = foot.push(container(strong(group(*total), 13.0 * k, MUTED)).center_x(cell_wide).center_y(28.0 * k));
    }
    foot = foot.push(container(strong(group(columns.iter().sum::<u32>()), 13.0 * k, INK)).center_x(sum_wide).center_y(28.0 * k));
    let avg_eff: Element<'a, Message> = if eff_count > 0 {
        let avg = (eff_sum as f32 / eff_count as f32).round() as u8;
        container(strong(format!("{avg}%"), 13.0 * k, health_colour(avg))).center_x(eff_wide).center_y(28.0 * k).into()
    } else {
        container(words("—".to_owned(), 13.0 * k, FAINT)).center_x(eff_wide).center_y(28.0 * k).into()
    };
    foot = foot.push(avg_eff);
    let body_rows = scrollable(rows).direction(ui::hidden_bar());
    let mut table_col = column![head, body_rows, container(foot).id(iced::widget::Id::new("desk-catalog-totals"))].spacing(6.0 * k);
    let inner_table_wide = label_wide + (desk::BANDS.len() as f32) * cell_wide + sum_wide + eff_wide + ((desk::BANDS.len() + 2) as f32) * 5.0;
    if !reserve_only_folded && !folded.is_empty() {
        let mut strip = row![words(w.t("desk-folded"), 12.5 * k, FAINT)].spacing(6).align_y(Alignment::Center);
        for slot in folded {
            strip = strip.push(button(tag(slot, k)).padding(0).style(|_, _| button::Style::default()).on_press(Message::Fold(slot.to_owned())));
        }
        strip = strip.push(button(tight(w.t("desk-unfold-all"), 12.5 * k, MUTED)).padding([4.0 * k, 9.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::UnfoldAll));
        table_col = column![container(strip.wrap().vertical_spacing(4)).width(Length::Fixed(inner_table_wide)), table_col].spacing(8.0 * k);
    }
    let aside_wide = if wide < 1160.0 { 280.0 * k } else { 320.0 * k };
    let table_natural = inner_table_wide + 2.0 * workspace::INSET;
    let avail = (wide - 80.0).max(400.0);
    let needs_hscroll = table_natural + workspace::GAP + aside_wide > avail;
    let table_body: Element<'a, Message> = if needs_hscroll {
        scrollable(table_col)
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new().width(5).scroller_width(5),
            ))
            .width(Length::Fill)
            .into()
    } else {
        table_col.into()
    };
    let table = container(table_body)
        .padding([14.0 * k, workspace::INSET])
        .width(if needs_hscroll { Length::Fill } else { Length::Shrink })
        .height(Length::Shrink)
        .max_height(620.0 * k)
        .id(iced::widget::Id::new("desk-catalog-table"))
        .style(ui::box_faded(workspace::surface));
    let (aside, tall): (Element<'a, Message>, bool) = if state.adding_map {
        (add_map_view(w, state, k), true)
    } else {
        match &state.band {
            Some((slot, band)) => (cell_view(w, state, coverage, slot, *band, k), true),
            None => (gaps_view(w, state, coverage, k), false),
        }
    };
    let aside: Element<'a, Message> = container(aside)
        .padding(18)
        .width(aside_wide)
        .height(if tall { Length::Fill } else { Length::Shrink })
        .max_height(if state.adding_map { 760.0 } else { 620.0 } * k)
        .id(iced::widget::Id::new("desk-catalog-aside"))
        .style(ui::box_faded(workspace::surface))
        .into();
    let aside = container(occupancy::mark(state, aside, state.band.is_some(), 12.0, |person| {
        person.section == "catalog" && state.band.as_ref().is_some_and(|(slot, band)| person.slot.as_ref() == Some(slot) && person.band == Some(*band))
    }))
        .width(aside_wide)
        .height(if tall { Length::Fill } else { Length::Shrink })
        .max_height(if state.adding_map { 760.0 } else { 620.0 } * k);
    let content = row![table, aside].spacing(workspace::GAP).height(Length::Fill);
    let total_wide = (table_natural + workspace::GAP + aside_wide).min(CATALOG_WIDEST);
    container(column![tiles, content].spacing(12).height(Length::Fill)).max_width(total_wide).height(Length::Fill).into()
}
