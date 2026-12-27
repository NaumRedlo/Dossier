use crate::button::{self, button};
use iced::widget::{column, container, image, mouse_area, row, stack, text, text_input, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length};

use crate::desk;
pub(super) use crate::duels_screen::{bold, strong, words};
use crate::duels_screen::ROW;
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, ACCENT, FAINT, INK, MUTED};
use crate::ui;

use super::{occupancy, Message, State, Tab, BAD, GOOD, UNSURE};

pub(super) fn selected_fill() -> Color {
    theme::mix_color(
        Color::from_rgba(0.21, 0.058, 0.072, 0.94),
        Color { a: 0.94, ..theme::WINTER_ACCENT_TINT },
        theme::winter_t(),
    )
}

pub(super) fn skill(w: &Words, slot: &str) -> String {
    let key = format!("desk-skill-{}", slot.to_lowercase());
    let said = w.t(&key);
    if said == format!("[{key}]") { String::new() } else { said }
}

pub(super) fn slot_rule(w: &Words, slot: &str) -> Option<String> {
    (desk::SLOTS.contains(&slot) || desk::RESERVE.contains(&slot))
        .then(|| w.t(&format!("desk-rule-{}", slot.to_ascii_lowercase())))
}

pub(super) fn with_slot_rule<'a>(w: &Words, slot: &str, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    with_slot_rule_key(w, slot, None, content)
}

pub(super) fn with_slot_rule_key<'a>(w: &Words, slot: &str, key: Option<String>, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    match slot_rule(w, slot) {
        Some(rule) => {
            let tip = crate::tip::Tip::new(content, rule);
            match key {
                Some(keys) => tip.keys(keys).into(),
                None => tip.into(),
            }
        }
        None => content.into(),
    }
}

pub(super) fn ago(w: &Words, stamp: Option<&str>, now: i64) -> String {
    let Some(at) = stamp.and_then(crate::clock::parse_rfc3339_seconds) else { return String::new() };
    let seconds = (now - at).max(0);
    match seconds {
        0..120 => w.t("duels-just-now"),
        120..3600 => w.with("desk-minutes", &[("count", (seconds / 60).to_string())]),
        3600..86_400 => w.with("desk-hours", &[("count", (seconds / 3600).to_string())]),
        86_400..172_800 => w.t("desk-yesterday"),
        _ => w.n("desk-days", (seconds / 86_400) as u64),
    }
}

pub(super) fn unix_of(stamp: Option<&str>) -> Option<i64> {
    stamp.and_then(crate::clock::parse_rfc3339_seconds)
}

pub(super) fn spoken(w: &Words, key: &str, fallback: &str) -> String {
    let said = w.t(key);
    if said == format!("[{key}]") { fallback.to_owned() } else { said }
}

pub(super) fn role_name(w: &Words, role: &str) -> String {
    w.t(&format!("desk-role-{}", role.to_lowercase().replace('_', "-")))
}

pub(super) fn minutes(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub(super) fn band_name(w: &Words, band: usize) -> String {
    let edge = |value: f32| w.decimal(f64::from(value), 1);
    let next = desk::BANDS.get(band + 1).copied().unwrap_or(desk::TOP);
    format!("{}–{}", edge(desk::BANDS[band]), if next == desk::TOP { w.decimal(f64::from(next), 0) } else { edge(next) })
}

pub(super) fn panel<'a>(inside: Element<'a, Message>) -> Element<'a, Message> {
    container(inside).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface)).into()
}

pub(super) fn tight<'a>(said: String, size: f32, colour: Color) -> Element<'a, Message> {
    text(said).size(size).font(theme::SANS_SEMI).color(ui::faded(colour)).wrapping(text::Wrapping::None).into()
}

pub(super) fn chip_k<'a>(said: String, on: bool, press: Message, k: f32) -> Element<'a, Message> {
    button(container(words(said, 13.0 * k, if on { INK } else { MUTED })).center_y(30.0 * k))
        .padding([0.0, 12.0 * k])
        .style(ui::button_faded(workspace::choice(on)))
        .on_press(press)
        .into()
}

pub(super) fn main_button_k<'a>(said: String, on: Option<Message>, k: f32) -> Element<'a, Message> {
    primary_action(tight(said, theme::BODY * k, Color::WHITE), on, k)
}

fn primary_action<'a>(content: Element<'a, Message>, on: Option<Message>, k: f32) -> Element<'a, Message> {
    let made = button(container(content).center_x(Length::Fill).center_y((theme::CONTROL_HEIGHT + 6.0) * k))
        .width(Length::Fill)
        .padding([0.0, 14.0 * k])
        .style(ui::button_faded(theme::primary));
    match on {
        Some(message) => made.on_press(message).into(),
        None => made.into(),
    }
}

pub(super) fn link_button<'a>(w: &Words, state: &State, beatmap: i64, side: f32) -> Element<'a, Message> {
    let icon = 16.0 * (side / 38.0).max(32.0 / 38.0);
    let made = |mark: Icon, press: Message, said: String| -> Element<'a, Message> {
        ui::tip(button(container(glyph(mark, icon, INK)).center_x(side).center_y(side)).padding(0).style(quiet(false, theme::CONTROL_RADIUS)).on_press(press), said)
    };
    let site = made(Icon::External, Message::Open(beatmap), w.t("desk-open-site"));
    if state.supporter {
        row![site, made(Icon::Play, Message::OpenInGame(beatmap), w.t("desk-open-game"))].spacing(6).into()
    } else {
        site
    }
}

pub(super) fn listen_button<'a>(w: &Words, state: &State, beatmap: i64, high: f32) -> Element<'a, Message> {
    let on = state.hearing == Some(beatmap);
    let said = if state.silent == Some(beatmap) { w.t("desk-no-preview") } else { w.t("desk-listen") };
    let k = (high / 38.0).max(32.0 / 38.0);
    let inside = row![glyph(Icon::Volume, 16.0 * k, INK), tight(said, theme::BODY * k, INK)].spacing(8).align_y(Alignment::Center);
    button(container(inside).center_x(Length::Fill).center_y(high))
        .width(Length::Fill)
        .padding([0, 12])
        .style(quiet(on, theme::CONTROL_RADIUS))
        .on_press(Message::Hear(beatmap))
        .into()
}

pub(super) fn line_button_k<'a>(said: String, on: Option<Message>, k: f32) -> Element<'a, Message> {
    button(container(tight(said, theme::BODY * k, INK)).center_x(Length::Fill).center_y((theme::CONTROL_HEIGHT + 6.0) * k)).padding([0.0, 12.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press_maybe(on).into()
}

pub(super) fn quiet(on: bool, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    ui::button_faded(move |theme, status| {
        let mut style = workspace::choice(on)(theme, status);
        style.border.radius = radius.into();
        style
    })
}

pub(super) fn field_k<'a>(hint: String, value: &str, on: fn(String) -> Message, k: f32) -> Element<'a, Message> {
    text_input(&hint, value).on_input(on).font(theme::SANS).size(15.0 * k).padding([11.0 * k, 14.0 * k]).width(Length::Fill).style(theme::field_faded(ui::fade())).into()
}

pub(super) fn heading_k<'a>(k: f32, said: String) -> Element<'a, Message> {
    strong(said, 17.0 * k, INK)
}

pub(super) fn main_button_kk<'a>(k: f32, said: String, on: Option<Message>) -> Element<'a, Message> {
    main_button_k(said, on, k)
}

pub(super) fn field_kk<'a>(k: f32, hint: String, value: &str, on: fn(String) -> Message) -> Element<'a, Message> {
    field_k(hint, value, on, k)
}

pub(super) fn labelled_k<'a>(k: f32, caption: String, inside: Element<'a, Message>) -> Element<'a, Message> {
    column![words(caption, 13.0 * k, FAINT), inside].spacing(6).width(Length::Fill).into()
}

pub(super) fn tile<'a>(fill: Color, frame: Option<(Color, f32)>, inside: Element<'a, Message>, press: Option<Message>) -> Element<'a, Message> {
    let fill = ui::faded(fill);
    let frame = frame.map(|(colour, width)| (ui::faded(colour), width));
    let made = container(inside).padding([9, 9]).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: frame.map_or(Border { radius: 12.0.into(), ..Border::default() }, |(colour, width)| Border { color: colour, width, radius: 12.0.into() }),
        ..container::Style::default()
    });
    match press {
        Some(message) => mouse_area(made).on_press(message).interaction(mouse::Interaction::Pointer).into(),
        None => made.into(),
    }
}

pub(super) fn cover<'a>(state: &State, set: Option<i64>, wide: f32, high: f32, radius: f32) -> Element<'a, Message> {
    let shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    framed(set.and_then(|set| state.covers.get(&set)), wide, high, radius, shown)
}

pub(super) fn hero_cover<'a>(state: &State, set: Option<i64>, wide: f32, high: f32, radius: f32) -> Element<'a, Message> {
    let shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    framed(state.hero(set), wide, high, radius, shown)
}

fn framed<'a>(picture: Option<&image::Handle>, wide: f32, high: f32, radius: f32, shown: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    let base = container(Space::new()).width(wide).height(high).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: radius.into(), ..Border::default() },
        ..container::Style::default()
    });
    match picture {
        Some(handle) => stack![base, container(ui::inset_picture_seen(handle.clone(), radius, shown)).width(wide).height(high)].into(),
        None => base.into(),
    }
}

pub(super) fn one_line<'a>(said: String, size: f32, colour: Color, font: iced::Font) -> Element<'a, Message> {
    ui::marquee(vec![ui::piece(said, font, size, colour)]).into()
}

pub(super) fn map_heading<'a>(version: Option<&str>, title: Option<&str>, beatmap: i64, size: f32) -> Element<'a, Message> {
    map_heading_toned(version, title, beatmap, size, INK)
}

pub(super) fn map_heading_toned<'a>(version: Option<&str>, title: Option<&str>, beatmap: i64, size: f32, colour: Color) -> Element<'a, Message> {
    let song = title.filter(|said| !said.is_empty()).map(str::to_owned).unwrap_or_else(|| beatmap.to_string());
    let pieces = match version.filter(|said| !said.is_empty()) {
        Some(diff) => vec![
            ui::piece(song, theme::SANS_SEMI, size, colour),
            ui::piece(format!("  {diff}"), theme::SANS, (size * 0.92).max(11.0), MUTED),
        ],
        None => vec![ui::piece(song, theme::SANS_SEMI, size, colour)],
    };
    ui::marquee(pieces).into()
}

pub(super) fn stars_of<'a>(w: &Words, stars: Option<f32>, size: f32) -> Element<'a, Message> {
    match stars {
        Some(value) => ui::primitives::star_pill(w, value, size),
        None => Space::new().into(),
    }
}

pub(super) fn fact<'a>(name: String, value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    container(column![tight(value, 15.0 * k, INK), tight(name, 11.0 * k, FAINT)].spacing(1).align_x(iced::alignment::Horizontal::Center))
        .padding([6.0 * k, 0.0])
        .center_x(88.0 * k)
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 9.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

pub(super) fn block<'a>(title: Element<'a, Message>, inside: Element<'a, Message>, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    container(column![title, inside].spacing(12.0 * k))
        .padding(18.0 * k)
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 14.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

pub(super) fn tag<'a>(slot: &str, k: f32) -> Element<'a, Message> {
    ui::primitives::slot_badge(slot, theme::slot_color(slot), 42.0 * k, 12.0 * k)
}

pub(super) fn bar<'a>(share: f32, colour: Color) -> Element<'a, Message> {
    ui::primitives::progress_bar(share, colour, 8.0)
}

pub(super) fn note<'a>(value: String, label: String, colour: Color, k: f32) -> Element<'a, Message> {
    container(column![bold(value, 19.0 * k, colour), words(label, 13.0 * k, FAINT)].spacing(2))
        .padding([10.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(ui::box_faded(workspace::surface))
        .into()
}

pub(super) fn stat_pill<'a>(prefix: Element<'a, Message>, value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(Color::from_rgba(0.06, 0.06, 0.08, 0.72));
    let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.12));
    container(row![prefix, strong(value, 12.5 * k, INK)].spacing(5).align_y(Alignment::Center))
        .padding([3.0 * k, 8.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 7.0.into() },
            ..container::Style::default()
        })
        .into()
}

pub(super) fn meta_pill<'a>(value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(workspace::ITEM);
    container(strong(value, 13.0 * k, INK)).padding([4.0 * k, 9.0 * k]).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
    }).into()
}

pub(super) fn status_pill<'a>(w: &Words, status: &str, k: f32) -> Element<'a, Message> {
    let (colour, key) = match status {
        "ranked" | "approved" => (GOOD, status),
        "loved" => (iced::color!(0xff7eb6), status),
        "qualified" => (UNSURE, status),
        "graveyard" | "wip" | "pending" => (MUTED, status),
        _ => (FAINT, "unknown"),
    };
    let fill = ui::faded(workspace::ITEM);
    container(strong(w.t(&format!("desk-status-{key}")), 12.0 * k, colour)).padding([3.0 * k, 8.0 * k]).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 10.0.into(), ..Border::default() }, ..container::Style::default()
    }).into()
}

pub(super) fn warning_badge<'a>(w: &Words, code: &str, k: f32) -> Element<'a, Message> {
    let (label, colour) = match code {
        "ar_high" => (w.t("desk-warn-ar-high"), BAD),
        "cs_low" => (w.t("desk-warn-cs-low"), BAD),
        "trimmed" => (w.t("desk-warn-trimmed"), BAD),
        "short" => (w.t("desk-warn-short"), UNSURE),
        "spiky" => (w.t("desk-warn-spiky"), UNSURE),
        "off_feedback" => (w.t("desk-warn-off-feedback"), UNSURE),
        other => (other.to_owned(), UNSURE),
    };
    let fill = ui::faded(Color { a: 0.14, ..colour });
    let edge = ui::faded(Color { a: 0.28, ..colour });
    container(strong(label, 11.0 * k, colour))
        .padding([2.5 * k, 7.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 6.0.into() },
            ..container::Style::default()
        })
        .into()
}

pub(super) fn status_banner<'a>(said: String, tone: Color, press: Option<Message>, k: f32) -> Element<'a, Message> {
    let dot_col = ui::faded(tone);
    let dot = container(Space::new().width(7.0 * k).height(7.0 * k)).style(move |_| container::Style {
        background: Some(Background::Color(dot_col)),
        border: Border { radius: 999.0.into(), ..Border::default() },
        ..container::Style::default()
    });
    let inside = row![dot, words(said, 12.5 * k, tone)].spacing(8).align_y(Alignment::Center);
    let make_style = move |hovered: bool| {
        let bg = Color::from_rgba(tone.r, tone.g, tone.b, if hovered { 0.16 } else { 0.10 });
        let border = Color::from_rgba(tone.r, tone.g, tone.b, if hovered { 0.42 } else { 0.26 });
        (bg, border)
    };
    if let Some(message) = press {
        button(container(inside).padding([8.0 * k, 11.0 * k]).width(Length::Fill))
            .width(Length::Fill)
            .padding(0)
            .style(ui::button_faded(move |_, status| {
                let (bg, border) = make_style(matches!(status, button::Status::Hovered | button::Status::Pressed));
                button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border { color: border, width: 1.0, radius: 10.0.into() },
                    text_color: tone,
                    ..button::Style::default()
                }
            }))
            .on_press(message)
            .into()
    } else {
        let (bg, border) = make_style(false);
        let bg = ui::faded(bg);
        let border = ui::faded(border);
        container(inside)
            .padding([8.0 * k, 11.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border, width: 1.0, radius: 10.0.into() },
                ..container::Style::default()
            })
            .into()
    }
}

pub(super) fn process_button<'a>(w: &Words, state: &State, label: String, press: Option<Message>, k: f32) -> Element<'a, Message> {
    // Keep the label's intrinsic width while the request is in flight.
    let action = if state.posting {
        let footprint = tight(label, theme::BODY * k, Color::TRANSPARENT);
        let spinner = container(busy(w, state, k)).center(Length::Fill).id("desk-process-spinner");
        primary_action(stack![footprint, spinner].into(), None, k)
    } else {
        main_button_k(label, press, k)
    };
    container(action).id("desk-process-action").into()
}

pub(super) fn busy<'a>(_w: &Words, state: &State, k: f32) -> Element<'a, Message> {
    if !state.posting && !state.loading && state.inspecting.is_none() { return Space::new().into(); }
    ui::loading(18.0 * k)
}

pub(super) fn tabs<'a>(w: &Words, state: &State, roles: &[String], k: f32) -> Element<'a, Message> {
    let mut line = row![].spacing(4).align_y(Alignment::Center);
    for tab in Tab::ALL.into_iter().filter(|tab| tab.open(roles)) {
        let on = tab == state.tab;
        let mut inside = row![strong(w.t(tab.key()), 15.0 * k, if on { INK } else { MUTED })].spacing(8).align_y(Alignment::Center);
        let count = match tab {
            Tab::Queue => state.tasks().len(),
            Tab::Duels => state.desk.stuck.iter().filter(|duel| duel.stuck).count(),
            _ => 0,
        };
        if count > 0 {
            let fill = ui::faded(ACCENT);
            inside = inside.push(container(strong(count.to_string(), 12.0 * k, Color::WHITE)).padding([1.0 * k, 7.0 * k]).style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { radius: 9.0.into(), ..Border::default() },
                ..container::Style::default()
            }));
        }
        let made = button(container(inside).center_y(40.0 * k)).padding([0.0, 14.0 * k]).on_press(Message::Tab(tab)).style(ui::button_faded(move |theme, status| { let mut style = workspace::choice(on)(theme, status); style.border.width = 0.0; style }));
        line = line.push(occupancy::mark(state, made.into(), on, 8.0, |person| person.section == tab.key().trim_start_matches("desk-tab-")));
    }
    container(container(line.wrap().vertical_spacing(6)).id(iced::widget::Id::new("desk-tabs"))).center_x(Length::Fill).into()
}

pub(super) fn workers<'a>(w: &Words, state: &State, k: f32) -> Element<'a, Message> {
    let context = state.presence_context().0;
    let section = context.split(':').next().unwrap_or_default();
    let mut line = row![].spacing(8).align_y(Alignment::Center);
    for person in state.presence.iter().filter(|person| !person.mine && person.section == section) {
        let colour = occupancy::colour(person.player);
        let edge = ui::faded(colour);
        let name = container(strong(person.name.clone(), 13.0 * k, colour)).padding([4, 9]).style(move |_| container::Style { border: Border { color: edge, width: 1.0, radius: 8.0.into() }, ..Default::default() });
        line = line.push(name);
    }
    if state.server_offline() { line = line.push(words(w.t("desk-server-offline"), 12.0 * k, MUTED)); }
    line.wrap().into()
}
