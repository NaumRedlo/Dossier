//! Shared UI primitives used across Dossier screens.
use crate::button::{self, button};
use iced::widget::{container, row, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::lang::Words;
use crate::theme::{self, SANS_SEMI};
use crate::ui;

/// Rectangular slot badge styled in the unified Duels/Balance/Pools slot palette.
pub fn slot_badge<'a, M: 'a>(
    label: impl Into<String>,
    color: Color,
    width: f32,
    font_size: f32,
) -> Element<'a, M> {
    let k = ui::fade();
    let ground = theme::ground();
    let fill = Color { a: k, ..ui::mix(color, ground, 0.74) };
    let ink = Color { a: k, ..ui::mix(color, Color::WHITE, 0.45) };
    let pad_v = (font_size * 0.25).clamp(2.0, 4.0);
    container(
        text(label.into())
            .font(SANS_SEMI)
            .size(font_size)
            .wrapping(text::Wrapping::None)
            .color(ink),
    )
    .center_x(width)
    .padding([pad_v, 0.0])
    .style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 6.0.into(), ..Border::default() },
        ..container::Style::default()
    })
    .into()
}

/// Canonical slot badge resolved directly from a slot code (e.g. "NM1", "HR2", "TB").
pub fn slot_badge_code<'a, M: 'a>(slot: &str) -> Element<'a, M> {
    slot_badge(slot.to_owned(), theme::slot_color(slot), 42.0, 12.0)
}

/// Locale-aware osu! star rating pill using the shared difficulty spectrum.
pub fn star_pill<'a, M: 'a>(words: &Words, stars: f32, size: f32) -> Element<'a, M> {
    crate::dossier::star_pill(words.decimal(f64::from(stars), 2), stars, size)
}

/// Rounded tonal pill badge respecting active theme and container fade.
pub fn pill_badge<'a, M: 'a>(label: impl Into<String>, ink: Color, fill: Color) -> Element<'a, M> {
    let k = ui::fade();
    let bg = Color { a: fill.a * k, ..theme::live(fill) };
    container(
        text(label.into())
            .font(SANS_SEMI)
            .size(13.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(ink)),
    )
    .padding([4, 11])
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: 13.0.into(), ..Border::default() },
        ..container::Style::default()
    })
    .into()
}

/// Horizontal proportional progress bar with rounded track and fill.
pub fn progress_bar<'a, M: 'a>(fraction: f32, colour: Color, height: f32) -> Element<'a, M> {
    let k = ui::fade();
    let track = Color::from_rgba(1.0, 1.0, 1.0, 0.08 * k);
    let fill = Color { a: colour.a * k, ..theme::live(colour) };
    let share = (fraction.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let radius = (height / 2.0).max(2.0);
    let inner: Element<'a, M> = if share == 0 {
        Space::new().width(Length::Fill).height(height).into()
    } else if share >= 1000 {
        container(Space::new().width(Length::Fill).height(height))
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { radius: radius.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into()
    } else {
        row![
            container(Space::new().width(Length::Fill).height(height))
                .width(Length::FillPortion(share))
                .style(move |_| container::Style {
                    background: Some(Background::Color(fill)),
                    border: Border { radius: radius.into(), ..Border::default() },
                    ..container::Style::default()
                }),
            Space::new().width(Length::FillPortion(1000 - share)),
        ]
        .height(height)
        .into()
    };
    container(inner)
        .width(Length::Fill)
        .height(height)
        .style(move |_| container::Style {
            background: Some(Background::Color(track)),
            border: Border { radius: radius.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}

/// Tonal segmented tab control inside a dark recessed well.
pub fn segmented_tabs<'a, M: Clone + 'a>(
    items: Vec<(String, bool, M)>,
    text_size: f32,
    pad: [u16; 2],
) -> Element<'a, M> {
    let k = ui::fade();
    let p = theme::palette();
    let active_bg = Color { a: 0.78 * k, ..p.item };
    let hover_bg = Color { a: 0.72 * k, ..p.surface };
    let active_fg = Color { a: k, ..p.ink };
    let idle_fg = Color { a: k, ..p.faint };
    let well = Color::from_rgba(0.0, 0.0, 0.0, 0.34 * k);

    let mut line = row![].spacing(4.0).align_y(Alignment::Center);
    for (label, active, msg) in items {
        line = line.push(
            button(text(label).font(SANS_SEMI).size(text_size))
                .padding(Padding::from(pad))
                .on_press(msg)
                .style(move |_, status| {
                    let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                    button::Style {
                        background: if active {
                            Some(Background::Color(active_bg))
                        } else if hovered {
                            Some(Background::Color(hover_bg))
                        } else {
                            None
                        },
                        text_color: if active || hovered { active_fg } else { idle_fg },
                        border: Border { radius: 8.0.into(), ..Border::default() },
                        ..button::Style::default()
                    }
                }),
        );
    }

    container(line)
        .padding(3.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(well)),
            border: Border { radius: 12.0.into(), ..Border::default() },
            ..container::Style::default()
        })
        .into()
}
