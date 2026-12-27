use crate::button::{self, button};
use iced::widget::{column, container, row, scrollable, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk;
use crate::duels_screen::player_face;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::shared::{
    band_name, chip_k, cover, heading_k, line_button_k, map_heading, meta_pill, panel, quiet,
    role_name, spoken, strong, tag, unix_of, words,
};
use super::{version_name, Kind, Message, State, Tab, BAD, GOOD, UNSURE};

fn stage_name(w: &Words, stage: &str) -> String {
    let key = format!("desk-stage-{}", stage.replace(' ', "-"));
    let said = w.t(&key);
    if said == key { stage.to_owned() } else { said }
}

fn first_upper(said: &str) -> String {
    let mut letters = said.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

pub(super) fn did(w: &Words, state: &State, entry: &desk::Entry) -> String {
    let key = format!("desk-did-{}", entry.action.replace('_', "-"));
    let after = |field: &str| entry.after.get(field).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    if entry.action.starts_with("map_") {
        let title = entry.target.parse::<i64>().ok().and_then(|beatmap| state.about(beatmap)).map(|found| found.title.clone()).filter(|title| !title.is_empty()).unwrap_or_else(|| entry.target.clone());
        return w.with(&key, &[("slot", after("slot")), ("title", title)]);
    }
    if entry.action == "corpus_label" {
        let mut parts = entry.target.split(':');
        let (year, stage, slot) = (parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default().to_owned());
        let label = after("label");
        let label = if label == desk::EXCLUDED { w.t("desk-no-slot") } else { label };
        return w.with(&key, &[("year", year), ("stage", stage_name(w, stage).to_lowercase()), ("slot", slot), ("label", label)]);
    }
    if entry.action == "discover_result" {
        let outcomes = entry.after.get("outcomes").and_then(serde_json::Value::as_object);
        let count = |accept: fn(&str) -> bool| outcomes.map(|all| all.iter().filter(|(key, _)| accept(key)).filter_map(|(_, value)| value.as_u64()).sum::<u64>()).unwrap_or_default().to_string();
        let band = entry.after.get("band").and_then(serde_json::Value::as_u64).filter(|band| *band < desk::BANDS.len() as u64).map(|band| band_name(w, band as usize)).unwrap_or_default();
        let summary = w.with(&key, &[
            ("slot", after("slot")), ("band", band),
            ("assigned", count(|key| key.starts_with("proposed "))),
            ("waiting", count(|key| matches!(key, "no_slot" | "unassigned" | "below_threshold" | "reserve_slot" | "unknown_slot"))),
            ("known", count(|key| key == "known")),
            ("failed", count(|key| matches!(key, "failed" | "download_failed" | "no_file" | "parse_failed" | "mirrors_unavailable"))),
        ]);
        return summary;
    }
    if entry.action == "auto_discover" {
        let (slot, band) = entry.target.split_once(':').unwrap_or((entry.target.as_str(), ""));
        let band = band.parse::<usize>().ok().filter(|band| *band < desk::BANDS.len()).map(|band| band_name(w, band)).unwrap_or_default();
        let added = entry.after.get("added").and_then(serde_json::Value::as_u64).unwrap_or_default();
        return w.with(&key, &[("slot", slot.to_owned()), ("band", band), ("added", added.to_string())]);
    }
    if entry.action.starts_with("batch_") {
        let (year, rest) = entry.target.split_once(':').unwrap_or(("0", entry.target.as_str()));
        let (stage, beatmap) = match rest.rsplit_once(':') {
            Some((stage, tail)) if tail.parse::<i64>().is_ok() => (stage, tail.parse::<i64>().ok()),
            _ => (rest, None),
        };
        let batch = if year == "0" { stage.to_owned() } else { format!("{stage} {year}") };
        let target = match beatmap {
            Some(id) => {
                let title = state.about(id).map(|found| found.title.clone()).filter(|title| !title.is_empty()).unwrap_or_else(|| format!("#{id}"));
                w.with("desk-batch-map", &[("title", title), ("batch", batch)])
            }
            None => w.with("desk-batch-whole", &[("batch", batch)]),
        };
        let renamed = format!("{} {}", after("name"), entry.after.get("year").and_then(serde_json::Value::as_i64).unwrap_or_default());
        return w.with(&key, &[("target", target), ("name", renamed.trim_end_matches(" 0").to_owned())]);
    }
    if matches!(entry.action.as_str(), "grant" | "revoke") {
        let (player, role) = entry.target.split_once(':').unwrap_or((entry.target.as_str(), ""));
        let name = player.parse::<i64>().ok().and_then(|player| state.desk.people.iter().find(|held| held.player == player)).and_then(|held| held.name.clone()).unwrap_or_else(|| player.to_owned());
        return w.with(&key, &[("target", format!("{name}, {}", role_name(w, role).to_lowercase()))]);
    }
    let target = if matches!(entry.action.as_str(), "publish_model" | "delete_model") { version_name(w, &entry.target) } else { entry.target.clone() };
    w.with(&key, &[("target", target)])
}

fn mark_of(action: &str) -> (Icon, Color) {
    match action {
        "map_approve" => (Icon::Check, GOOD),
        "map_move" => (Icon::Right, UNSURE),
        "map_reject" => (Icon::Ban, BAD),
        "map_restore" => (Icon::Undo, GOOD),
        "map_quarantine" => (Icon::Warn, UNSURE),
        "map_add" => (Icon::Plus, GOOD),
        "discover" | "discover_result" => (Icon::Search, MUTED),
        "auto_discover" => (Icon::Search, ACCENT),
        "corpus_label" | "add_tournament" | "batch_rename" => (Icon::Shapes, MUTED),
        "batch_delete" => (Icon::Ban, BAD),
        "batch_exclude" => (Icon::Warn, UNSURE),
        "batch_include" => (Icon::Undo, GOOD),
        "publish_model" | "rollback_model" | "train_model" | "delete_model" => (Icon::Chart, INK),
        "cancel" | "manual_finalize" => (Icon::Swords, BAD),
        "grant" | "revoke" => (Icon::People, MUTED),
        _ => (Icon::Circle, FAINT),
    }
}

fn badge<'a>(icon: Icon, colour: Color, k: f32) -> Element<'a, Message> {
    let fill = ui::dim(ui::mix(theme::live(colour), theme::ground(), 0.82), ui::fade());
    container(glyph(icon, 16.0 * k, colour)).center_x(34.0 * k).center_y(34.0 * k).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: (17.0 * k).into(), ..Border::default() },
        ..container::Style::default()
    }).into()
}

fn journal_row<'a>(w: &Words, state: &'a State, entry: &desk::Entry, open: bool, restorable: bool, k: f32) -> Element<'a, Message> {
    let (icon, colour) = mark_of(&entry.action);
    let who = if entry.role == "SYSTEM" { "Kamerton".to_owned() } else { entry.name.clone().unwrap_or_else(|| entry.actor.to_string()) };
    let mut meta = vec![who, role_name(w, &entry.role)];
    if let Some(at) = unix_of(entry.at.as_deref()) {
        meta.push(w.clock(at));
    }
    let beatmap = entry.action.starts_with("map_").then(|| entry.target.parse::<i64>().ok()).flatten();
    let about = beatmap.and_then(|id| state.about(id));
    let headline: Element<'a, Message> = match beatmap {
        Some(id) => {
            let slot_of = |value: &serde_json::Value| value.get("slot").and_then(serde_json::Value::as_str).map(str::to_owned);
            let mut line = row![strong(spoken(w, &format!("desk-verb-{}", entry.action.replace('_', "-")), &entry.action), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center);
            match (slot_of(&entry.before), slot_of(&entry.after)) {
                (Some(from), Some(to)) if from != to => line = line.push(tag(&from, k)).push(glyph(Icon::Right, 14.0 * k, FAINT)).push(tag(&to, k)),
                (_, Some(to)) => line = line.push(tag(&to, k)),
                _ => {}
            }
            let title = about.map(|found| found.title.as_str()).filter(|title| !title.is_empty());
            let version = about.map(|found| found.version.as_str()).filter(|version| !version.is_empty());
            line.push(container(map_heading(version, title, id, 14.0 * k)).width(Length::Fill).clip(true)).into()
        }
        None => strong(did(w, state, entry), 14.0 * k, INK),
    };
    let mut text = column![headline, words(meta.join(", "), 12.0 * k, FAINT)].spacing(3).width(Length::Fill);
    if !entry.reason.trim().is_empty() {
        text = text.push(words(w.with("desk-quoted", &[("text", entry.reason.trim().to_owned())]), 13.0 * k, MUTED));
    }
    let mut line = row![badge(icon, colour, k), text].spacing(12).align_y(Alignment::Center);
    if let Some(set) = about.and_then(|found| found.set) {
        line = line.push(cover(state, Some(set), 64.0 * k, 38.0 * k, 7.0));
    }
    let made = container(line).padding([10.0 * k, 12.0 * k]).width(Length::Fill);
    let main: Element<'a, Message> = match beatmap.filter(|_| open && !state.posting) {
        Some(id) => button(made).padding(0).style(ui::button_faded(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed).then_some(Background::Color(workspace::HOVER)),
            text_color: INK,
            border: Border { radius: theme::CONTROL_RADIUS.into(), ..Border::default() },
            ..button::Style::default()
        })).on_press(Message::Inspect(id)).into(),
        None => made.into(),
    };
    let Some(id) = beatmap.filter(|_| restorable) else { return main };
    let sure = state.restoring == Some(id);
    let may = !state.posting && !state.loading;
    let mut side = row![container(line_button_k(w.t(if sure { "desk-journal-restore-sure" } else { "desk-journal-restore" }), may.then_some(Message::Restore(id)), k)).width(150.0 * k)].spacing(6).align_y(Alignment::Center);
    if sure {
        side = side.push(container(line_button_k(w.t("desk-journal-restore-abort"), may.then_some(Message::RestoreAbort), k)).width(100.0 * k));
    }
    row![main, side].spacing(8).align_y(Alignment::Center).into()
}

pub(super) fn journal_view<'a>(w: &Words, state: &'a State, roles: &[String], now: i64, k: f32) -> Element<'a, Message> {
    let open = desk::allows(roles, desk::REVIEWER);
    let mut chips = row![].spacing(6);
    for kind in Kind::ALL {
        chips = chips.push(chip_k(w.t(kind.key()), state.journal_kind == kind, Message::JournalKind(kind), k));
    }
    if let Some(player) = state.journal_person {
        let name = state.desk.people.iter().find(|person| person.player == player).and_then(|person| person.name.clone())
            .or_else(|| state.desk.journal.iter().find(|entry| entry.actor == player).and_then(|entry| entry.name.clone()))
            .unwrap_or_else(|| player.to_string());
        let inside = row![words(name, 13.0 * k, INK), glyph(Icon::Close, 12.0 * k, MUTED)].spacing(6).align_y(Alignment::Center);
        chips = chips.push(button(container(inside).center_y(30.0 * k)).padding([0.0, 12.0 * k]).style(ui::button_faded(workspace::choice(true))).on_press(Message::JournalPerson(None)));
    }
    let shown = state.journal_shown();
    let mut log = column![].spacing(2);
    let mut day: Option<String> = None;
    for entry in &shown {
        let label = unix_of(entry.at.as_deref()).map(|at| first_upper(&if w.days_back(at, now) == 1 { w.t("desk-yesterday") } else { w.day(at, now) }));
        if label != day {
            if let Some(said) = &label {
                log = log.push(container(strong(said.clone(), 13.0 * k, MUTED)).padding(Padding { top: 14.0 * k, bottom: 4.0 * k, left: 12.0 * k, right: 0.0 }));
            }
            day = label;
        }
        let restorable = open && entry.action == "map_reject" && !state.desk.journal.iter().any(|later| {
            later.id > entry.id && later.target == entry.target && matches!(later.action.as_str(), "map_restore" | "map_approve" | "map_move" | "map_add")
        });
        log = log.push(journal_row(w, state, entry, open, restorable, k));
    }
    if shown.is_empty() {
        if state.loading {
            log = log.push(ui::loading_centered(24.0 * k));
        } else {
            let said = if state.desk.journal.is_empty() { "desk-journal-empty" } else { "desk-journal-none-here" };
            log = log.push(container(words(w.t(said), 14.0 * k, FAINT)).padding(12));
        }
    }
    if !state.desk.journal.is_empty() && !state.journal_end {
        let more: Element<'a, Message> = if state.journal_more {
            container(ui::loading(18.0 * k)).center_x(Length::Fill).padding([8, 0]).into()
        } else {
            line_button_k(w.t("desk-journal-more"), Some(Message::JournalMore), k)
        };
        log = log.push(container(container(more).width(240.0 * k)).center_x(Length::Fill).padding([12, 0]));
    }
    let main = panel(column![heading_k(k, w.t("desk-journal")), chips.wrap().vertical_spacing(6), scrollable(log).direction(ui::hidden_bar()).height(Length::Fill)].spacing(12).into());
    let mut people = column![ui::told(heading_k(k, w.t("desk-journal-who")), w.t("desk-journal-who-hint"), 15.0 * k)].spacing(8);
    for held in &state.desk.people {
        let name = held.name.clone().unwrap_or_else(|| held.player.to_string());
        let count = state.desk.journal.iter().filter(|entry| entry.actor == held.player).count();
        let on = state.journal_person == Some(held.player);
        let roles = held.roles.iter().map(|role| role_name(w, role)).collect::<Vec<_>>().join(", ");
        let inside = row![player_face(&name, held.osu_id, 30.0 * k), column![strong(name.clone(), 14.0 * k, INK), words(roles, 12.0 * k, FAINT)].spacing(1).width(Length::Fill), meta_pill(count.to_string(), k)]
            .spacing(10)
            .align_y(Alignment::Center);
        people = people.push(button(container(inside).padding(8).width(Length::Fill)).padding(0).style(quiet(on, theme::CONTROL_RADIUS)).on_press(Message::JournalPerson(if on { None } else { Some(held.player) })));
    }
    people = people.push(Space::new().height(4)).push(line_button_k(w.t("desk-grant"), Some(Message::Tab(Tab::People)), k));
    let aside = container(people).padding(18).width(320.0 * k).style(ui::box_faded(theme::slab));
    row![main, column![aside].height(Length::Fill)].spacing(14).height(Length::Fill).into()
}
