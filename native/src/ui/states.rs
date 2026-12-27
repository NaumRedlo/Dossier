//! Shared empty, loading, and error state blocks.
use iced::widget::{column, container, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::glyphs::{glyph, Icon};
use crate::theme::{self, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

/// Centered empty/placeholder notice with icon badge, heading, subtitle, and optional CTA.
pub fn empty_notice<'a, M: 'a>(
    icon: Icon,
    title: String,
    subtitle: String,
    action: Option<Element<'a, M>>,
    pad_v: u16,
) -> Element<'a, M> {
    let k = ui::fade();
    let p = theme::palette();
    let badge_bg = Color { a: 0.78 * k, ..p.item };
    let mut inner = column![
        container(glyph(icon, 20.0, MUTED))
            .width(46.0)
            .height(46.0)
            .center_x(46.0)
            .center_y(46.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(badge_bg)),
                border: Border { radius: 14.0.into(), ..Border::default() },
                ..container::Style::default()
            }),
        text(title)
            .font(SANS_SEMI)
            .size(15.0)
            .align_x(Alignment::Center)
            .color(ui::faded(INK)),
        container(
            text(subtitle)
                .font(SANS)
                .size(12.5)
                .align_x(Alignment::Center)
                .color(ui::faded(MUTED)),
        )
        .max_width(360.0),
    ]
    .spacing(12.0)
    .align_x(Alignment::Center);
    if let Some(btn) = action {
        inner = inner.push(container(btn).padding(Padding::ZERO.top(4.0)));
    }
    container(inner)
        .width(Length::Fill)
        .padding(Padding::from([pad_v, 16]))
        .center_x(Length::Fill)
        .into()
}

/// Centered loading indicator state.
pub fn loading_notice<'a, M: 'a>(size: f32, pad_v: u16) -> Element<'a, M> {
    container(ui::loading(size))
        .width(Length::Fill)
        .padding(Padding::from([pad_v, 16]))
        .center_x(Length::Fill)
        .into()
}

/// Centered error state with warning icon badge and retry action.
pub fn error_notice<'a, M: Clone + 'a>(
    title: String,
    subtitle: String,
    retry_label: String,
    on_retry: M,
    pad_v: u16,
) -> Element<'a, M> {
    let retry = ui::quiet(retry_label, Some(on_retry));
    empty_notice(Icon::Warn, title, subtitle, Some(retry), pad_v)
}
