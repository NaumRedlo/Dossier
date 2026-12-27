use crate::button::button;
use iced::widget::{column, container, row, scrollable, Space};
use iced::{Alignment, Background, Border, Color, Element, Length};

use crate::desk;
use crate::duels_screen::{player_face, ROW};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    bar, bold, busy, cover, field_kk, heading_k, line_button_k, main_button_k, map_heading_toned,
    meta_pill, one_line, panel, quiet, selected_fill, strong, tag, tight, tile, unix_of, words,
};
use super::{Message, State, BAD, GOOD, PICKED, UNSURE};

fn batch_stat<'a>(label: String, value: String, tone: Color, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    container(column![bold(value, 20.0 * k, tone), words(label, 12.0 * k, FAINT)].spacing(2))
        .padding([10.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 12.0.into() },
            ..container::Style::default()
        })
        .into()
}

pub(super) fn batches_view<'a>(w: &Words, state: &'a State, now: i64, k: f32) -> Element<'a, Message> {
    if state.desk.batches.is_empty() {
        let content = column![
            strong(w.t("desk-batches"), 22.0 * k, INK),
            container(if state.loading {
                ui::loading_centered(26.0 * k)
            } else {
                ui::states::Notice::Empty(Icon::Pool).line(w.t("desk-batches-none"), k)
            }).center_x(Length::Fill),
            container(main_button_k(w.t("desk-add-tournament"), Some(Message::Adding(true)), k)).width(260.0 * k),
        ]
        .spacing(20)
        .align_x(Alignment::Center);
        let panel = container(content).padding(32).width(560.0 * k).center_y(240.0 * k).style(ui::box_faded(workspace::surface));
        return container(panel).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    let shown = state.batch_shown();
    let add_btn = button(
        container(row![glyph(Icon::Plus, 14.0 * k, INK), strong(w.t("desk-batches-add"), 13.0 * k, INK)].spacing(6).align_y(Alignment::Center))
            .padding([6.0 * k, 11.0 * k]),
    )
    .padding(0)
    .style(quiet(false, 8.0))
    .on_press_maybe((!state.posting).then_some(Message::Adding(true)));
    let list_head = row![container(heading_k(k, w.t("desk-batches"))).width(Length::Fill), add_btn].spacing(8).align_y(Alignment::Center);
    let mut list = column![].spacing(8);
    for batch in &state.desk.batches {
        let on = shown.is_some_and(|held| held.name == batch.name && held.year == batch.year);
        let title = if batch.year == 0 { batch.name.clone() } else { format!("{} {}", batch.name, batch.year) };
        let who = batch.author.as_ref().and_then(|author| author.name.clone()).unwrap_or_else(|| w.t("desk-batches-unknown"));
        let when = unix_of(batch.added_at.as_deref()).map(|at| w.day(at, now)).unwrap_or_default();
        let complete = batch.maps > 0 && batch.labelled >= batch.maps;
        let all_out = batch.maps > 0 && batch.excluded >= batch.maps;
        let counter_colour = if all_out { FAINT } else if complete { GOOD } else { MUTED };
        let mut meta = row![
            player_face(&who, batch.author.as_ref().and_then(|author| author.osu_id), 18.0 * k),
            container(one_line(if when.is_empty() { who } else { format!("{who}, {when}") }, 12.0 * k, FAINT, theme::SANS)).width(Length::Fill).clip(true),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if batch.excluded > 0 {
            meta = meta.push(tight(w.with("desk-batches-excluded", &[("count", batch.excluded.to_string())]), 11.5 * k, UNSURE));
        }
        let progress = batch.labelled as f32 / batch.maps.max(1) as f32;
        let inside = column![
            row![
                container(one_line(title, 14.5 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true),
                tight(format!("{}/{}", batch.labelled, batch.maps), 12.5 * k, counter_colour),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            meta,
            bar(progress, if all_out { FAINT } else if complete { GOOD } else { ACCENT }),
        ]
        .spacing(7);
        list = list.push(tile(if on { selected_fill() } else { ROW }, on.then_some((PICKED, 1.5)), inside.into(), Some(Message::Batch(batch.name.clone(), batch.year))));
    }
    let aside = container(column![list_head, scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)].spacing(12))
        .padding(16)
        .width(332.0 * k)
        .height(Length::Fill)
        .style(ui::box_faded(theme::slab));
    let Some(batch) = shown else { return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into() };
    let ready = !state.posting;
    let held = state.batch.is_some();
    let (name_shown, year_shown) = if held { (state.batch_name.clone(), state.batch_year.clone()) } else { (batch.name.clone(), batch.year.to_string()) };
    let renamed = held && state.batch_year.parse::<i32>().is_ok() && !state.batch_name.trim().is_empty()
        && (state.batch_name.trim() != batch.name || state.batch_year != batch.year.to_string());
    let whole_out = batch.excluded >= batch.maps && batch.maps > 0;
    let deleting = state.batch_sure == Some(None);

    let author = batch.author.as_ref().and_then(|author| author.name.clone()).unwrap_or_else(|| w.t("desk-batches-unknown"));
    let added_when = unix_of(batch.added_at.as_deref()).map(|at| w.day(at, now)).unwrap_or_default();
    let batch_title = if batch.year == 0 { batch.name.clone() } else { format!("{} {}", batch.name, batch.year) };

    let open_label_btn = button(
        container(row![strong(w.t("desk-batches-open-label"), 13.5 * k, INK), glyph(Icon::Right, 14.0 * k, INK)].spacing(6).align_y(Alignment::Center))
            .padding([8.0 * k, 13.0 * k]),
    )
    .padding(0)
    .style(ui::button_faded(theme::primary))
    .on_press_maybe(ready.then(|| Message::OpenBatchInLabel(batch.name.clone(), batch.year, None)));

    let toggle_whole_btn = ui::tip(
        button(
            container(
                row![
                    glyph(if whole_out { Icon::Undo } else { Icon::Ban }, 14.0 * k, if whole_out { GOOD } else { INK }),
                    strong(w.t(if whole_out { "desk-batches-include" } else { "desk-batches-exclude" }), 13.0 * k, INK),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8.0 * k, 12.0 * k]),
        )
        .padding(0)
        .style(quiet(false, theme::CONTROL_RADIUS))
        .on_press_maybe(ready.then_some(Message::ExcludeBatch(None, !whole_out))),
        w.t(if whole_out { "desk-batches-include" } else { "desk-batches-exclude" }),
    );

    let delete_whole_btn = button(
        container(
            row![
                glyph(Icon::Close, 14.0 * k, if deleting { BAD } else { MUTED }),
                strong(w.t(if deleting { "desk-batches-delete-map-sure" } else { "desk-batches-delete" }), 13.0 * k, if deleting { BAD } else { MUTED }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8.0 * k, 12.0 * k]),
    )
    .padding(0)
    .style(quiet(deleting, theme::CONTROL_RADIUS))
    .on_press_maybe(ready.then_some(Message::DeleteBatch(None)));

    let head = row![
        player_face(&author, batch.author.as_ref().and_then(|author| author.osu_id), 42.0 * k),
        column![
            bold(batch_title, 22.0 * k, INK),
            words(w.with("desk-batches-by", &[("name", author), ("when", added_when)]), 13.0 * k, FAINT),
        ]
        .spacing(2)
        .width(Length::Fill),
        row![open_label_btn, toggle_whole_btn, delete_whole_btn].spacing(8).align_y(Alignment::Center),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let active_in_training = batch.maps.saturating_sub(batch.excluded);
    let mut stats = row![
        batch_stat(w.t("desk-batches-total"), batch.maps.to_string(), INK, k),
        batch_stat(
            w.t("desk-batches-labelled"),
            format!("{}/{}", batch.labelled, batch.maps),
            if batch.maps > 0 && batch.labelled >= batch.maps { GOOD } else { INK },
            k,
        ),
        batch_stat(
            w.t("desk-batches-in-training"),
            active_in_training.to_string(),
            if batch.excluded > 0 { UNSURE } else { GOOD },
            k,
        ),
    ]
    .spacing(10);
    if batch.excluded > 0 {
        stats = stats.push(batch_stat(w.t("desk-batches-out-badge"), batch.excluded.to_string(), UNSURE, k));
    }

    let edit_fill = ui::faded(ROW);
    let edit_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    let rename_strip = container(
        row![
            container(field_kk(k, w.t("desk-name"), &name_shown, Message::BatchName)).width(Length::Fill),
            container(field_kk(k, w.t("desk-year"), &year_shown, Message::BatchYear)).width(92.0 * k),
            container(line_button_k(w.t("desk-batches-save"), (ready && renamed).then_some(Message::RenameBatch), k)).width(Length::Shrink),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10.0 * k, 12.0 * k])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(edit_fill)),
        border: Border { color: edit_edge, width: 1.0, radius: 12.0.into() },
        ..container::Style::default()
    });

    let mut maps = column![].spacing(6);
    for (_, map) in state.batch_maps() {
        let about = state.about(map.beatmap_id);
        let title = map.title.as_deref().filter(|t| !t.is_empty()).or_else(|| about.map(|f| f.title.as_str()).filter(|t| !t.is_empty()));
        let version = map.version.as_deref().filter(|v| !v.is_empty()).or_else(|| about.map(|f| f.version.as_str()).filter(|v| !v.is_empty()));
        let artist = map.artist.as_deref().filter(|a| !a.is_empty()).or_else(|| about.map(|f| f.artist.as_str()).filter(|a| !a.is_empty()));
        let set = map.beatmapset_id.or_else(|| about.and_then(|found| found.set));
        let shade = if map.excluded { FAINT } else { INK };

        let mut map_info = column![map_heading_toned(version, title, map.beatmap_id, 13.5 * k, shade)].spacing(2).width(Length::Fill).clip(true);
        if let Some(artist) = artist {
            map_info = map_info.push(one_line(artist.to_owned(), 12.0 * k, if map.excluded { FAINT } else { MUTED }, theme::SANS));
        }

        let mut badges = row![].spacing(6).align_y(Alignment::Center);
        if map.excluded {
            let out_bg = ui::faded(Color::from_rgba(UNSURE.r, UNSURE.g, UNSURE.b, 0.14));
            badges = badges.push(
                container(tight(w.t("desk-batches-out-badge"), 11.5 * k, UNSURE))
                    .padding([3.0 * k, 8.0 * k])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(out_bg)),
                        border: Border { radius: 6.0.into(), ..Border::default() },
                        ..container::Style::default()
                    }),
            );
        }
        if desk::SLOTS.contains(&map.label.as_str()) || desk::RESERVE.contains(&map.label.as_str()) {
            badges = badges.push(tag(&map.label, k));
        } else if map.verified && map.label == desk::OTHER {
            badges = badges.push(tight("—".to_owned(), 12.5 * k, FAINT));
        } else {
            badges = badges.push(tight(w.t("desk-batches-waiting-badge"), 12.0 * k, FAINT));
        }

        let sure = state.batch_sure == Some(Some(map.beatmap_id));
        let open_one = ui::tip(
            button(container(glyph(Icon::Right, 14.0 * k, MUTED)).center_x(30.0 * k).center_y(30.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press_maybe(ready.then(|| Message::OpenBatchInLabel(batch.name.clone(), batch.year, Some(map.beatmap_id)))),
            w.t("desk-batches-open-map"),
        );
        let toggle = ui::tip(
            button(container(glyph(if map.excluded { Icon::Undo } else { Icon::Ban }, 14.0 * k, if map.excluded { GOOD } else { MUTED })).center_x(30.0 * k).center_y(30.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press_maybe(ready.then_some(Message::ExcludeBatch(Some(map.beatmap_id), !map.excluded))),
            w.t(if map.excluded { "desk-batches-include" } else { "desk-batches-exclude" }),
        );
        let remove = button(
            container(if sure { tight(w.t("desk-batches-delete-map-sure"), 12.0 * k, BAD) } else { glyph(Icon::Close, 14.0 * k, MUTED) })
                .center_y(30.0 * k)
                .padding([0.0, 8.0 * k]),
        )
        .padding(0)
        .style(quiet(sure, 8.0))
        .on_press_maybe(ready.then_some(Message::DeleteBatch(Some(map.beatmap_id))));

        let line = row![
            cover(state, set, 56.0 * k, 34.0 * k, 7.0),
            map_info,
            badges,
            row![open_one, toggle, remove].spacing(4).align_y(Alignment::Center),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let row_fill = ui::faded(ROW);
        maps = maps.push(container(line).padding([7.0 * k, 10.0 * k]).width(Length::Fill).style(move |_| container::Style {
            background: Some(Background::Color(row_fill)),
            border: Border { radius: 10.0.into(), ..Border::default() },
            ..container::Style::default()
        }));
    }

    let maps_head = row![
        strong(w.t("desk-batches-maps-title"), 15.5 * k, INK),
        meta_pill(batch.maps.to_string(), k),
        Space::new().width(Length::Fill),
        busy(w, state, k),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let body = column![
        head,
        stats,
        rename_strip,
        column![maps_head, maps].spacing(10),
    ]
    .spacing(16);
    let detail = container(scrollable(body).direction(ui::hidden_bar())).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface));
    row![aside, detail].spacing(14).height(Length::Fill).into()
}
