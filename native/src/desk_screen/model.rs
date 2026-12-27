use iced::widget::{column, container, row, scrollable, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk;
use crate::duels_screen::ROW;
use crate::lang::Words;
use crate::theme::{self, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    ago, bar, bold, field_k, line_button_k, one_line, panel, process_button, selected_fill, skill,
    status_banner, strong, tag, tight, tile, words,
};
use super::{owc_order, training, version_name, Message, State, BAD, GOOD, PICKED, UNSURE};

const TRUSTED_LEAST: u64 = 10;
const TRUSTED_PRECISION: f64 = 0.90;

fn percent(value: Option<f64>) -> (String, Color) {
    match value {
        Some(value) => (format!("{:.0}%", value * 100.0), if value >= 0.7 { GOOD } else if value >= 0.5 { UNSURE } else { BAD }),
        None => ("—".to_owned(), FAINT),
    }
}

pub(super) fn trusted(report: &serde_json::Value, slot: &str) -> Option<(u64, u64, bool)> {
    let found = report.pointer(&format!("/test/confident/slots/{slot}"))
        .or_else(|| report.pointer(&format!("/test/confident/reserve_slots/{slot}")))?;
    let count = found.get("count").and_then(serde_json::Value::as_u64)?;
    let right = found.get("right").and_then(serde_json::Value::as_u64)?;
    Some((right, count, count >= TRUSTED_LEAST && right as f64 >= TRUSTED_PRECISION * count as f64))
}

pub(super) fn trusted_cell(w: &Words, report: &serde_json::Value, slot: &str) -> (String, Color) {
    match trusted(report, slot) {
        Some((right, count, open)) => (w.with("desk-trusted-count", &[("right", right.to_string()), ("count", count.to_string())]), if open { GOOD } else { BAD }),
        None => ("—".to_owned(), FAINT),
    }
}

fn state_colour(state: &str) -> Color {
    match state {
        "published" => GOOD,
        "shadow" => UNSURE,
        _ => FAINT,
    }
}

pub(super) fn model_view<'a>(w: &Words, state: &'a State, roles: &[String], now: i64, k: f32) -> Element<'a, Message> {
    let chosen = state.version.clone().or_else(|| state.desk.versions.first().map(|found| found.version.clone()));
    let mut list = column![strong(w.t("desk-versions"), 17.0 * k, INK)].spacing(8);
    if let Some(active) = &state.training { list = list.push(training::card(w, active, state.training_selected, k)); }
    for version in &state.desk.versions {
        let on = Some(&version.version) == chosen.as_ref() && !(state.training_selected && state.training.is_some());
        let (score, colour) = percent(version.report.pointer("/test/macro_f1").and_then(serde_json::Value::as_f64));
        let inside = row![
            column![one_line(version_name(w, &version.version), 16.0 * k, INK, theme::SANS_SEMI), tight(w.t(&format!("desk-model-{}", version.state.to_lowercase())), 13.0 * k, state_colour(&version.state))].spacing(3).width(Length::Fill),
            column![tight(score, 18.0 * k, colour), tight(ago(w, version.created_at.as_deref(), now), 12.0 * k, FAINT)].spacing(3).align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let fill = if on { selected_fill() } else { ROW };
        list = list.push(tile(fill, on.then_some((PICKED, 1.5)), container(inside).padding([2.0 * k, 4.0 * k]).into(), Some(Message::Version(version.version.clone()))));
    }
    if state.desk.versions.is_empty() && state.training.is_none() {
        list = list.push(if state.loading {
            ui::loading_centered(24.0 * k)
        } else {
            ui::states::Notice::Empty(crate::glyphs::Icon::Chart).line(w.t("desk-no-versions"), k)
        });
    }
    let may = desk::allows(roles, desk::PUBLISHER) && !state.posting;
    let published = state.desk.versions.iter().any(|version| version.state == "published");
    let mut general = column![row![
        container(line_button_k(w.t("desk-train"), (desk::allows(roles, desk::REVIEWER) && !state.posting && state.training.is_none()).then_some(Message::Train), k)).width(Length::Fill),
        container(line_button_k(w.t("desk-rollback"), (may && published).then_some(Message::Rollback), k)).width(Length::Fill),
    ]
    .spacing(8)]
    .spacing(8);
    if let Some(active) = state.training.as_ref().filter(|active| active.disconnected) {
        let _ = active;
        general = general.push(status_banner(w.t("desk-training-reconnecting"), UNSURE, Some(Message::TrainingFocus), k));
    } else if state.training.is_none() {
        if let Some(version) = &state.training_done {
            general = general.push(status_banner(
                w.with("desk-training-done", &[("version", version_name(w, version))]),
                GOOD,
                Some(Message::Version(version.clone())),
                k,
            ));
        } else if let Some(error) = &state.training_failed {
            general = general.push(status_banner(w.with("desk-training-failed", &[("error", error.clone())]), BAD, None, k));
        } else if state.training_lost {
            general = general.push(status_banner(w.t("desk-training-lost"), BAD, None, k));
        } else if state.nothing_new {
            general = general.push(status_banner(w.t("desk-nothing-new"), FAINT, None, k));
        }
    }
    let aside = container(column![scrollable(list).direction(ui::hidden_bar()).height(Length::Fill), general].spacing(12)).padding(18).width(300.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    if let Some(active) = state.training.as_ref().filter(|_| state.training_selected) {
        return row![aside, training::detail(w, active, k)].spacing(14).height(Length::Fill).into();
    }
    let Some(version) = state.desk.versions.iter().find(|version| Some(&version.version) == chosen.as_ref()) else {
        return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into();
    };
    let report = &version.report;
    let live = version.state == "published";
    let mut buttons = row![].spacing(8);
    if !live {
        buttons = buttons.push(container(line_button_k(w.t(if state.confirming { "desk-delete-sure" } else { "desk-delete" }), may.then_some(Message::Delete), k)).width(170.0 * k));
        buttons = buttons.push(container(process_button(w, state, w.t("desk-publish"), may.then_some(Message::Publish), k)).width(170.0 * k));
    }
    let header = row![
        column![
            bold(version_name(w, &version.version), 30.0 * k, INK),
            tight(w.t(&format!("desk-model-{}", version.state.to_lowercase())), 15.0 * k, state_colour(&version.state)),
        ]
        .spacing(4)
        .width(Length::Fill),
        buttons,
    ]
    .align_y(Alignment::Center);
    let number = |path: &str| report.pointer(path).and_then(serde_json::Value::as_u64);
    let maps = number("/maps").or_else(|| number("/train")).unwrap_or(u64::from(version.labels));
    let people = if version.version.starts_with("kamerton-") { u64::from(version.labels) } else { number("/verified").unwrap_or_default() };
    let figure = |value: String, colour: Color, label: String| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        container(column![bold(value, 30.0 * k, colour), words(label, 13.0 * k, FAINT)].spacing(2))
            .padding([14.0 * k, 18.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 14.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let (score, score_colour) = percent(report.pointer("/test/macro_f1").and_then(serde_json::Value::as_f64));
    let (sure, sure_colour) = percent(report.pointer("/test/confident/precision").and_then(serde_json::Value::as_f64));
    let figures = row![
        figure(score, score_colour, w.t("desk-figure-score")),
        figure(sure, sure_colour, w.t("desk-sure-right")),
        figure(w.lang().group(maps), INK, w.t("desk-figure-maps")),
        figure(w.lang().group(people), INK, w.t("desk-verified")),
    ]
    .spacing(10);
    let mini_figure = |value: String, colour: Color, label: String| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
        container(column![bold(value, 18.0 * k, colour), words(label, 12.0 * k, FAINT)].spacing(2))
            .padding([10.0 * k, 14.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 11.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let figures = match report.pointer("/test/admitted") {
        Some(admitted) => {
            let count = admitted.pointer("/count").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let checked = admitted.pointer("/checked").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let refused = admitted.pointer("/refused/count").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let (prec_text, prec_colour) = percent(admitted.pointer("/precision").and_then(serde_json::Value::as_f64));
            let sub = row![
                mini_figure(format!("{} / {}", w.lang().group(count), w.lang().group(checked)), INK, w.t("desk-admitted-count")),
                mini_figure(prec_text, prec_colour, w.t("desk-admitted-precision")),
                mini_figure(w.lang().group(refused), MUTED, w.t("desk-admitted-refused")),
            ]
            .spacing(10);
            column![figures, sub].spacing(10)
        }
        None => column![figures],
    };
    let cell = |said: String, colour: Color| -> Element<'a, Message> { container(tight(said, 16.0 * k, colour)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right).into() };
    let mut slots = column![row![Space::new().width(Length::Fill), container(tight(w.t("desk-precision"), 13.0 * k, FAINT)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right), container(tight(w.t("desk-recall"), 13.0 * k, FAINT)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right), container(tight(w.t("desk-trusted"), 13.0 * k, FAINT)).width(110.0 * k).align_x(iced::alignment::Horizontal::Right)]].spacing(4);
    let line = |slot: &str| -> Element<'a, Message> {
        let held = report.pointer(&format!("/test/per_slot/{slot}"));
        let (precision, pc) = percent(held.and_then(|held| held.get("precision")).and_then(serde_json::Value::as_f64));
        let (recall, rc) = percent(held.and_then(|held| held.get("recall")).and_then(serde_json::Value::as_f64));
        let (sure, sc) = trusted_cell(w, report, slot);
        row![container(row![tag(slot, k), one_line(skill(w, slot), 14.0 * k, MUTED, theme::SANS)].spacing(10).align_y(Alignment::Center)).width(Length::Fill).clip(true), cell(precision, pc), cell(recall, rc), container(tight(sure, 16.0 * k, sc)).width(110.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(8).height(36.0 * k).align_y(Alignment::Center).into()
    };
    for slot in desk::SLOTS {
        slots = slots.push(line(slot));
    }
    let mut spare: Vec<String> = report.pointer("/test/per_slot").and_then(serde_json::Value::as_object)
        .map(|found| found.keys().filter(|slot| !desk::SLOTS.contains(&slot.as_str()) && !desk::RETIRED.contains(&slot.as_str()) && slot.as_str() != desk::OTHER).cloned().collect())
        .unwrap_or_default();
    spare.extend(state.reserve());
    spare.sort_by_key(|slot| (owc_order(slot), slot.clone()));
    spare.dedup();
    if !spare.is_empty() {
        slots = slots.push(container(words(w.t("desk-reserve"), 13.0 * k, FAINT)).padding(Padding { top: 12.0 * k, ..Padding::ZERO }));
        for slot in &spare {
            slots = slots.push(line(slot));
        }
    }
    let mut years = column![].spacing(10);
    if let Some(found) = report.get("years").and_then(serde_json::Value::as_object) {
        for (fold, scored) in found {
            let value = scored.get("macro_f1").and_then(serde_json::Value::as_f64);
            let (said, colour) = percent(value);
            let name = if fold == "queue" { w.t("desk-fold-queue") } else { fold.clone() };
            years = years.push(row![container(tight(name, 14.0 * k, MUTED)).width(76.0 * k), bar(value.unwrap_or_default() as f32, colour), container(tight(said, 16.0 * k, colour)).width(56.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(12).height(36.0 * k).align_y(Alignment::Center));
        }
    }
    let body = column![
        column![ui::told(strong(w.t("desk-slots"), 17.0 * k, INK), w.t("desk-trusted-rule"), 15.0 * k), slots].spacing(10),
        column![strong(w.t("desk-by-year"), 17.0 * k, INK), years].spacing(10),
    ].spacing(24.0 * k);
    let reason = row![words(w.t("desk-reason"), 13.0 * k, FAINT), field_k(w.t("desk-reason-hint"), &state.reason, Message::Reason, k)].spacing(12).align_y(Alignment::Center);
    let page = column![header, figures, scrollable(body).direction(ui::hidden_bar()).height(Length::Fill), reason].spacing(22.0 * k);
    row![aside, panel(page.into())].spacing(14).height(Length::Fill).into()
}
