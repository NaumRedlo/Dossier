use crate::button::{self, button};
use iced::widget::{checkbox, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use crate::glyphs::{glyph, Icon};
use crate::theme::{self, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Warn,
    Danger,
}

pub struct Spec<'a, M> {
    pub tone: Tone,
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub checkbox: Option<(String, bool, Box<dyn Fn(bool) -> M + 'a>)>,
    pub on_confirm: M,
    pub on_cancel: M,
}

/// Minimalist centered confirmation dialog used across Dossier.
pub fn overlay<'a, M: Clone + 'a>(spec: Spec<'a, M>) -> Element<'a, M> {
    let k = ui::fade();
    let p = theme::palette();

    let card_bg = Color { a: 0.96 * k, ..p.surface };

    let (badge_bg, badge_fg, icon) = match spec.tone {
        Tone::Warn => (
            Color::from_rgba(0.906, 0.643, 0.329, 0.16 * k),
            Color::from_rgb8(231, 164, 84),
            Icon::Warn,
        ),
        Tone::Danger => (
            Color::from_rgba(0.914, 0.196, 0.251, 0.16 * k),
            Color::from_rgb8(255, 130, 140),
            Icon::Close,
        ),
    };

    let badge = container(glyph(icon, 22.0, badge_fg))
        .width(44.0)
        .height(44.0)
        .center_x(44.0)
        .center_y(44.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(badge_bg)),
            border: Border { radius: 14.0.into(), ..Default::default() },
            ..Default::default()
        });

    let title = text(spec.title)
        .font(SANS_SEMI)
        .size(16.0)
        .color(ui::faded(theme::live(INK)))
        .align_x(Alignment::Center);

    let body = text(spec.body)
        .font(SANS)
        .size(12.5)
        .color(ui::faded(theme::live(MUTED)))
        .align_x(Alignment::Center);

    let mut content = column![badge, column![title, body].spacing(6.0).align_x(Alignment::Center)]
        .spacing(16.0)
        .align_x(Alignment::Center);

    if let Some((label, checked, on_toggle)) = spec.checkbox {
        let cb = checkbox(checked)
            .label(label)
            .on_toggle(on_toggle)
            .size(16.0)
            .text_size(12.5);
        content = content.push(cb);
    }

    let soft_fill = Color { a: 0.78 * k, ..p.item };
    let soft_hover = Color { a: 0.92 * k, ..p.hover };
    let ink_c = ui::faded(INK);

    let cancel_btn = button(
        text(spec.cancel_label)
            .font(SANS_SEMI)
            .size(12.5)
            .color(ink_c)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([9, 14]))
    .on_press(spec.on_cancel.clone())
    .style(move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => soft_hover,
            _ => soft_fill,
        })),
        text_color: ink_c,
        border: Border { radius: 12.0.into(), ..Default::default() },
        ..Default::default()
    });

    let (action_fill, action_hover, action_text) = match spec.tone {
        Tone::Warn => (
            Color { a: k, ..p.control_fill },
            Color { a: k, ..p.control_fill_hover },
            Color::from_rgba(1.0, 1.0, 1.0, k),
        ),
        Tone::Danger => (
            Color::from_rgba(0.914, 0.196, 0.251, 0.22 * k),
            Color::from_rgba(0.914, 0.196, 0.251, 0.32 * k),
            Color::from_rgba(1.0, 0.55, 0.59, k),
        ),
    };

    let confirm_btn = button(
        text(spec.confirm_label)
            .font(SANS_SEMI)
            .size(12.5)
            .color(action_text)
            .align_x(Alignment::Center)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .padding(Padding::from([9, 14]))
    .on_press(spec.on_confirm)
    .style(move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => action_hover,
            _ => action_fill,
        })),
        text_color: action_text,
        border: Border { radius: 12.0.into(), ..Default::default() },
        ..Default::default()
    });

    content = content.push(row![cancel_btn, confirm_btn].spacing(8.0).width(Length::Fill));

    let card = container(content)
        .max_width(360.0)
        .width(Length::Fill)
        .padding(24.0)
        .style(move |_| container::Style {
            background: Some(Background::Color(card_bg)),
            border: Border { radius: 22.0.into(), ..Default::default() },
            shadow: Shadow {
                color: Color::from_rgba(0.0, 0.0, 0.0, 0.55 * k),
                offset: Vector::new(0.0, 18.0),
                blur_radius: 42.0,
            },
            ..Default::default()
        });

    ui::patterns::modal_shell(card, p.scrim, spec.on_cancel)
}
