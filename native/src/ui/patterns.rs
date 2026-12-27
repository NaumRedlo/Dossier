//! Shared layout patterns: modal shells and popover frames.
use iced::widget::{container, mouse_area, opaque, stack};
use iced::{Background, Border, Color, Element, Length, Padding};

use crate::theme;
use crate::ui;

/// Full-window opaque modal shell with dismissible scrim and centered opaque card.
pub fn modal_shell<'a, M: Clone + 'a>(
    card: impl Into<Element<'a, M>>,
    scrim: Color,
    on_dismiss: M,
) -> Element<'a, M> {
    let backdrop = opaque(mouse_area(ui::veil(scrim)).on_press(on_dismiss));
    let centered = container(opaque(card))
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .padding(16.0);
    stack![backdrop, centered]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Full-window opaque modal shell with dismissible scrim and a top-offset column card.
pub fn modal_shell_top<'a, M: Clone + 'a>(
    card: impl Into<Element<'a, M>>,
    width: f32,
    top_offset: f32,
    scrim: Color,
    on_dismiss: M,
) -> Element<'a, M> {
    let backdrop = opaque(mouse_area(ui::veil(scrim)).on_press(on_dismiss));
    let placed = container(
        container(opaque(card))
            .width(width)
            .padding(Padding::ZERO.top(top_offset)),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill);
    stack![backdrop, placed]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Opaque live-themed popover surface with unified elevation shadow.
pub fn popover_frame<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    width: f32,
    radius: f32,
) -> Element<'a, M> {
    let k = ui::fade();
    let bg = Color { a: k, ..theme::palette().popover };
    let mut shadow = crate::dropdown::shadow();
    shadow.color = Color { a: shadow.color.a * k, ..shadow.color };
    opaque(
        container(content)
            .width(width)
            .padding(6.0)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border { radius: radius.into(), ..Border::default() },
                shadow,
                ..container::Style::default()
            }),
    )
    .into()
}
