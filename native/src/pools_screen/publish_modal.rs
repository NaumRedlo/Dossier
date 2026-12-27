use crate::button::button;
use iced::widget::{column, container, row, text, text_input, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use super::{style, Message};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::pools::{Pool, MAX_POOL_TAGS, POOL_CATEGORIES, TAG_PRESETS};
use crate::theme::{self, FAINT, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub pool_id: String,
    pub is_collection: bool,
    pub already_published: bool,
    pub code: String,
    pub private: bool,
    pub scheduled: bool,
    pub date_input: String,
    pub time_input: String,
    pub category: String,
    pub tags: Vec<String>,
    pub tag_input: String,
    pub error: Option<&'static str>,
}

impl Draft {
    pub fn from_pool(pool: &Pool) -> Self {
        let saved = pool.saved.as_ref();
        let already_published = pool.published_revision > 0 || saved.is_some_and(|s| !s.code.is_empty());
        let private = saved.is_some_and(|s| s.visibility == "private");
        let existing_iso = saved.and_then(|s| s.publish_at.as_deref());
        let scheduled = style::is_scheduled_future(existing_iso);
        let (date_input, time_input) = default_schedule_inputs(existing_iso);
        Self {
            pool_id: pool.id.clone(),
            is_collection: pool.collection,
            already_published,
            code: saved.map(|s| s.code.clone()).unwrap_or_default(),
            private,
            scheduled,
            date_input,
            time_input,
            category: saved.map(|s| s.category.clone()).unwrap_or_default(),
            tags: saved.map(|s| s.tags.clone()).unwrap_or_default(),
            tag_input: String::new(),
            error: None,
        }
    }

    pub fn apply_preset(&mut self, preset: u8) {
        let (d, t) = preset_schedule_inputs(preset);
        self.date_input = d;
        self.time_input = t;
        self.scheduled = true;
        self.error = None;
    }

    pub fn toggle_tag(&mut self, raw: &str) {
        let Some(tag) = sanitize_tag(raw) else {
            return;
        };
        if let Some(pos) = self.tags.iter().position(|t| t == &tag) {
            self.tags.remove(pos);
        } else if self.tags.len() < MAX_POOL_TAGS {
            self.tags.push(tag);
        }
        self.error = None;
    }

    pub fn add_custom_tag(&mut self) {
        let Some(tag) = sanitize_tag(&self.tag_input) else {
            self.tag_input.clear();
            return;
        };
        if !self.tags.iter().any(|t| t == &tag) && self.tags.len() < MAX_POOL_TAGS {
            self.tags.push(tag);
        }
        self.tag_input.clear();
        self.error = None;
    }
}

pub fn sanitize_tag(raw: &str) -> Option<String> {
    let collapsed: String = raw
        .trim()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let count = collapsed.chars().count();
    if count == 0 || count > 20 {
        return None;
    }
    let mut chars = collapsed.chars();
    let first = chars.next()?;
    if !first.is_alphanumeric() {
        return None;
    }
    if !chars.all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')) {
        return None;
    }
    Some(collapsed)
}

pub fn default_schedule_inputs(existing_iso: Option<&str>) -> (String, String) {
    if let Some(raw) = existing_iso.filter(|s| !s.is_empty()) {
        if let Ok(ts) = raw.parse::<jiff::Timestamp>() {
            if ts > jiff::Timestamp::now() {
                let z = ts.to_zoned(jiff::tz::TimeZone::system());
                return (
                    format!("{:02}.{:02}.{:04}", z.day(), z.month(), z.year()),
                    format!("{:02}:{:02}", z.hour(), z.minute()),
                );
            }
        }
    }
    preset_schedule_inputs(2)
}

pub fn preset_schedule_inputs(preset: u8) -> (String, String) {
    let now = jiff::Zoned::now();
    let target = match preset {
        0 => now
            .timestamp()
            .checked_add(jiff::SignedDuration::from_secs(3600))
            .map(|ts| ts.to_zoned(jiff::tz::TimeZone::system()))
            .unwrap_or(now),
        1 => now
            .timestamp()
            .checked_add(jiff::SignedDuration::from_secs(3 * 3600))
            .map(|ts| ts.to_zoned(jiff::tz::TimeZone::system()))
            .unwrap_or(now),
        _ => {
            let tomorrow = now.date().tomorrow().unwrap_or_else(|_| now.date());
            tomorrow
                .at(18, 0, 0, 0)
                .to_zoned(jiff::tz::TimeZone::system())
                .unwrap_or(now)
        }
    };
    (
        format!("{:02}.{:02}.{:04}", target.day(), target.month(), target.year()),
        format!("{:02}:{:02}", target.hour(), target.minute()),
    )
}

pub fn parse_schedule_utc(date_str: &str, time_str: &str) -> Result<String, &'static str> {
    let d = date_str.trim();
    let (year, month, day) = if let Some((a, rest)) = d.split_once('.') {
        let (b, c) = rest.split_once('.').ok_or("pools-publish-err-date")?;
        (
            c.parse::<i16>().map_err(|_| "pools-publish-err-date")?,
            b.parse::<i8>().map_err(|_| "pools-publish-err-date")?,
            a.parse::<i8>().map_err(|_| "pools-publish-err-date")?,
        )
    } else if let Some((a, rest)) = d.split_once('-') {
        let (b, c) = rest.split_once('-').ok_or("pools-publish-err-date")?;
        (
            a.parse::<i16>().map_err(|_| "pools-publish-err-date")?,
            b.parse::<i8>().map_err(|_| "pools-publish-err-date")?,
            c.parse::<i8>().map_err(|_| "pools-publish-err-date")?,
        )
    } else {
        return Err("pools-publish-err-date");
    };

    let (hh_s, mm_s) = time_str.trim().split_once(':').ok_or("pools-publish-err-time")?;
    let hour = hh_s.parse::<i8>().map_err(|_| "pools-publish-err-time")?;
    let minute = mm_s.parse::<i8>().map_err(|_| "pools-publish-err-time")?;
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
        return Err("pools-publish-err-time");
    }

    let date = jiff::civil::Date::new(year, month, day).map_err(|_| "pools-publish-err-date")?;
    let zoned = date
        .at(hour, minute, 0, 0)
        .to_zoned(jiff::tz::TimeZone::system())
        .map_err(|_| "pools-publish-err-date")?;
    let ts = zoned.timestamp();
    if ts <= jiff::Timestamp::now() {
        return Err("pools-publish-err-past");
    }
    let utc = ts.to_zoned(jiff::tz::TimeZone::UTC);
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00Z",
        utc.year(),
        utc.month(),
        utc.day(),
        utc.hour(),
        utc.minute()
    ))
}

pub fn overlay<'a>(draft: &'a Draft, publishing: bool, words: &'a Words) -> Element<'a, Message> {
    let k = ui::fade();
    let title_key = if draft.is_collection {
        "pools-publish-col-title"
    } else {
        "pools-publish-title"
    };

    let mut header = row![
        text(words.t(title_key))
            .font(SANS_SEMI)
            .size(19.0)
            .color(ui::faded(theme::live(INK))),
        Space::new().width(Length::Fill),
    ]
    .spacing(10.0)
    .align_y(Alignment::Center);
    if !draft.code.is_empty() {
        let code_bg = style::surface_2(k);
        header = header.push(
            container(
                text(draft.code.clone())
                    .font(theme::MONO_BOLD)
                    .size(12.0)
                    .color(ui::faded(theme::live(MUTED))),
            )
            .padding(Padding::from([4, 9]))
            .style(move |_| container::Style {
                background: Some(Background::Color(code_bg)),
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            }),
        );
    }
    header = header.push(ui::close_square(Some(Message::ClosePublishModal), 28.0));

    // Visibility (Public / Private) — crisp single-line descriptions
    let vis_row = row![
        mode_tile(
            Icon::Globe,
            words.t("pools-vis-public"),
            words.t("pools-vis-public-sub"),
            !draft.private,
            Message::PublishVisibility(false),
            k,
        ),
        mode_tile(
            Icon::Lock,
            words.t("pools-vis-private"),
            words.t("pools-vis-private-sub"),
            draft.private,
            Message::PublishVisibility(true),
            k,
        ),
    ]
    .spacing(10.0)
    .width(Length::Fill);

    // Compact grouped card for Release Timing + Category
    let when_tabs = ui::primitives::segmented_tabs(
        vec![
            (words.t("pools-when-now"), !draft.scheduled, Message::PublishScheduleMode(false)),
            (words.t("pools-when-schedule"), draft.scheduled, Message::PublishScheduleMode(true)),
        ],
        12.5,
        [6, 13],
    );
    let when_row = row![
        section_label(words.t("pools-publish-when")),
        Space::new().width(Length::Fill),
        when_tabs,
    ]
    .spacing(12.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let mut settings_col = column![when_row].spacing(10.0).width(Length::Fill);
    if draft.scheduled {
        let sched_row = row![
            text_input("28.12.2026", &draft.date_input)
                .on_input(Message::PublishDate)
                .size(13.0)
                .padding(Padding::from([7, 10]))
                .width(Length::Fixed(118.0))
                .style(style::tonal_input(k, 9.0)),
            text_input("18:00", &draft.time_input)
                .on_input(Message::PublishTime)
                .size(13.0)
                .padding(Padding::from([7, 10]))
                .width(Length::Fixed(74.0))
                .style(style::tonal_input(k, 9.0)),
            Space::new().width(Length::Fill),
            quick_chip(words.t("pools-sched-1h"), Message::PublishSchedulePreset(0), k),
            quick_chip(words.t("pools-sched-3h"), Message::PublishSchedulePreset(1), k),
            quick_chip(words.t("pools-sched-tomorrow"), Message::PublishSchedulePreset(2), k),
        ]
        .spacing(7.0)
        .align_y(Alignment::Center)
        .width(Length::Fill);
        let note = text(words.t("pools-sched-note"))
            .font(SANS)
            .size(11.5)
            .color(ui::faded(theme::live(FAINT)));
        settings_col = settings_col.push(sched_row).push(note);
    }

    let mut cat_chips = row![].spacing(6.0).align_y(Alignment::Center);
    for code in POOL_CATEGORIES {
        let active = draft.category == code;
        cat_chips = cat_chips.push(choice_chip(
            style::category_label(words, code),
            active,
            Message::PublishCategory(code.to_owned()),
            k,
        ));
    }
    let cat_row = row![
        section_label(words.t("pools-publish-category")),
        Space::new().width(Length::Fill),
        cat_chips,
    ]
    .spacing(10.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let div_col = Color { a: 0.06 * k, ..theme::live(INK) };
    settings_col = settings_col
        .push(
            container(Space::new().width(Length::Fill).height(1.0)).style(move |_| container::Style {
                background: Some(Background::Color(div_col)),
                ..Default::default()
            }),
        )
        .push(cat_row);

    let panel_bg = style::surface_1(k);
    let settings_card = container(settings_col)
        .width(Length::Fill)
        .padding(Padding::from([12, 14]))
        .style(move |_| container::Style {
            background: Some(Background::Color(panel_bg)),
            border: Border { radius: 13.0.into(), ..Default::default() },
            ..Default::default()
        });

    // Tags — header + inline custom input on one row, clean chips below
    let mut tags_head = row![
        section_label(words.t("pools-publish-tags")),
        text(format!("{}/{}", draft.tags.len(), MAX_POOL_TAGS))
            .font(SANS)
            .size(12.0)
            .color(ui::faded(theme::live(FAINT))),
        Space::new().width(Length::Fill),
    ]
    .spacing(8.0)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if draft.tags.len() < MAX_POOL_TAGS {
        tags_head = tags_head
            .push(
                text_input(&words.t("pools-publish-tag-placeholder"), &draft.tag_input)
                    .on_input(Message::PublishTagInput)
                    .on_submit(Message::PublishTagAdd)
                    .size(12.5)
                    .padding(Padding::from([5, 10]))
                    .width(Length::Fixed(170.0))
                    .style(style::tonal_input(k, 8.0)),
            )
            .push(
                button(glyph(Icon::Plus, 13.5, theme::live(INK)))
                    .padding(Padding::from([6, 9]))
                    .on_press(Message::PublishTagAdd)
                    .style(style::pill_soft(k, 8.0)),
            );
    }

    let mut chips_row = row![].spacing(6.0);
    for preset in TAG_PRESETS {
        let active = draft.tags.iter().any(|t| t == preset);
        chips_row = chips_row.push(choice_chip(
            format!("#{preset}"),
            active,
            Message::PublishToggleTag(preset.to_owned()),
            k,
        ));
    }
    for tag in draft.tags.iter().filter(|t| !TAG_PRESETS.contains(&t.as_str())) {
        chips_row = chips_row.push(choice_chip(
            format!("#{tag} ×"),
            true,
            Message::PublishToggleTag(tag.clone()),
            k,
        ));
    }
    let tags_block = column![tags_head, chips_row.wrap()].spacing(9.0).width(Length::Fill);

    let mut body = column![header, vis_row, settings_card, tags_block]
        .spacing(14.0)
        .width(Length::Fill);

    if let Some(err_key) = draft.error {
        body = body.push(
            text(words.t(err_key))
                .font(SANS_SEMI)
                .size(12.5)
                .color(Color { a: k, ..theme::DANGER }),
        );
    }

    let submit_label = if publishing {
        words.t("pools-publishing")
    } else if draft.scheduled {
        words.t("pools-publish-schedule-btn")
    } else if draft.already_published {
        words.t("pools-publish-update")
    } else {
        words.t("pools-publish")
    };

    let mut footer = row![].spacing(8.0).align_y(Alignment::Center).width(Length::Fill);
    if draft.already_published {
        footer = footer.push(
            button(
                row![
                    glyph(Icon::Trash, 13.0, theme::DANGER),
                    text(words.t("pools-delete-server"))
                        .font(SANS_SEMI)
                        .size(12.5)
                        .color(Color { a: k, ..theme::DANGER }),
                ]
                .spacing(6.0)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([8, 12]))
            .on_press_maybe((!publishing).then(|| Message::WithdrawPool(draft.pool_id.clone())))
            .style(style::pill_danger(k, 9.0)),
        );
    }
    footer = footer
        .push(Space::new().width(Length::Fill))
        .push(
            button(text(words.t("pools-confirm-cancel")).font(SANS_SEMI).size(13.0))
                .padding(Padding::from([9, 15]))
                .on_press(Message::ClosePublishModal)
                .style(style::pill_soft(k, 10.0)),
        )
        .push(
            button(
                text(submit_label)
                    .font(SANS_SEMI)
                    .size(13.0)
                    .color(Color::from_rgba(1.0, 1.0, 1.0, k)),
            )
            .padding(Padding::from([9, 18]))
            .on_press_maybe((!publishing).then_some(Message::PublishSubmit))
            .style(style::toggle_pill_style(!publishing, k, 10.0)),
        );

    body = body.push(footer);

    let bg = style::drawer_bg(k);
    let card = container(body)
        .width(Length::Fixed(560.0))
        .max_width(560.0)
        .padding(Padding::from([20, 24]))
        .style(move |_| container::Style {
            background: Some(Background::Color(bg)),
            border: Border { radius: 18.0.into(), ..Default::default() },
            shadow: iced::Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55 * k),
                offset: iced::Vector::new(0.0, 18.0),
                blur_radius: 44.0,
            },
            ..Default::default()
        });

    let scrim = Color::from_rgba(0.0, 0.0, 0.0, 0.62 * k);
    ui::patterns::modal_shell(card, scrim, Message::ClosePublishModal)
}

fn section_label<'a, M: 'a>(label: String) -> Element<'a, M> {
    text(label)
        .font(SANS_SEMI)
        .size(13.0)
        .color(ui::faded(theme::live(MUTED)))
        .into()
}

fn mode_tile<'a>(
    icon: Icon,
    title: String,
    sub: String,
    active: bool,
    on_press: Message,
    k: f32,
) -> Element<'a, Message> {
    let accent = theme::accent();
    let ground = theme::live(theme::workspace::SURFACE);
    let bg = if active {
        Color { a: 0.96 * k, ..ui::mix(accent, ground, 0.84) }
    } else {
        style::surface_1(k)
    };
    let bg_hover = if active {
        Color { a: 0.98 * k, ..ui::mix(accent, ground, 0.78) }
    } else {
        style::surface_hover(k)
    };
    let fg = ui::faded(theme::live(INK));
    let sub_fg = ui::faded(theme::live(MUTED));
    let icon_col = if active { accent } else { theme::live(MUTED) };
    let border_col = if active {
        Color { a: 0.50 * k, ..accent }
    } else {
        Color::TRANSPARENT
    };

    let dot = if active {
        let c = Color { a: k, ..accent };
        Some(
            container(Space::new().width(6.0).height(6.0)).style(move |_| container::Style {
                background: Some(Background::Color(c)),
                border: Border { radius: 999.0.into(), ..Default::default() },
                ..Default::default()
            }),
        )
    } else {
        None
    };

    let mut head = row![
        glyph(icon, 15.0, icon_col),
        text(title).font(SANS_SEMI).size(14.0).color(fg),
        Space::new().width(Length::Fill),
    ]
    .spacing(7.0)
    .align_y(Alignment::Center);
    if let Some(dot) = dot {
        head = head.push(dot);
    }

    button(
        column![
            head,
            text(sub)
                .font(SANS)
                .size(12.0)
                .wrapping(text::Wrapping::None)
                .color(sub_fg),
        ]
        .spacing(3.0)
        .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([10, 13]))
    .on_press(on_press)
    .style(move |_, status| {
        let hovered = matches!(status, crate::button::Status::Hovered | crate::button::Status::Pressed);
        crate::button::Style {
            background: Some(Background::Color(if hovered { bg_hover } else { bg })),
            text_color: fg,
            border: Border {
                color: border_col,
                width: if active { 1.0 } else { 0.0 },
                radius: 12.0.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

fn choice_chip<'a>(label: String, active: bool, on_press: Message, k: f32) -> Element<'a, Message> {
    let accent = theme::accent();
    let ground = theme::live(theme::workspace::SURFACE);
    let bg = if active {
        Color { a: 0.96 * k, ..ui::mix(accent, ground, 0.78) }
    } else {
        style::surface_2(k)
    };
    let bg_hover = if active {
        Color { a: 0.98 * k, ..ui::mix(accent, ground, 0.70) }
    } else {
        style::surface_hover(k)
    };
    let fg = if active {
        Color::from_rgba(1.0, 1.0, 1.0, k)
    } else {
        ui::faded(theme::live(MUTED))
    };
    button(text(label).font(SANS_SEMI).size(12.5).color(fg))
        .padding(Padding::from([5, 11]))
        .on_press(on_press)
        .style(move |_, status| {
            let hovered = matches!(status, crate::button::Status::Hovered | crate::button::Status::Pressed);
            crate::button::Style {
                background: Some(Background::Color(if hovered { bg_hover } else { bg })),
                text_color: fg,
                border: Border { radius: 8.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

fn quick_chip<'a>(label: String, on_press: Message, k: f32) -> Element<'a, Message> {
    button(
        text(label)
            .font(SANS_SEMI)
            .size(12.0)
            .color(ui::faded(theme::live(MUTED))),
    )
    .padding(Padding::from([6, 9]))
    .on_press(on_press)
    .style(style::pill_soft(k, 8.0))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_tag_normalizes_and_rejects_bad_input() {
        assert_eq!(sanitize_tag("  Streams  ").as_deref(), Some("streams"));
        assert_eq!(sanitize_tag("4-Digit").as_deref(), Some("4-digit"));
        assert_eq!(sanitize_tag("Турнир 2026").as_deref(), Some("турнир 2026"));
        assert_eq!(sanitize_tag("   "), None);
        assert_eq!(sanitize_tag("!bad"), None);
        assert_eq!(sanitize_tag(&"a".repeat(21)), None);
    }

    #[test]
    fn schedule_parser_rejects_past_and_formats_future_utc() {
        assert_eq!(parse_schedule_utc("01.01.2020", "12:00"), Err("pools-publish-err-past"));
        assert_eq!(parse_schedule_utc("not-a-date", "12:00"), Err("pools-publish-err-date"));
        assert_eq!(parse_schedule_utc("01.01.2099", "25:00"), Err("pools-publish-err-time"));
        let ok = parse_schedule_utc("15.06.2099", "18:30").expect("future date parses");
        assert!(ok.ends_with('Z') && ok.contains("2099-06-"));
    }
}
