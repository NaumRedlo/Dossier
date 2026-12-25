use iced::widget::{button, container};
use iced::{Background, Border, Color, Theme};

use super::{live, ACCENT, CARD_RADIUS, CONTROL_RADIUS, FAINT, GROUND, INK, MUTED};

pub const GAP: f32 = 16.0;
pub const INSET: f32 = 20.0;
pub const CONTROL: f32 = 36.0;
pub const SPLIT_MIN: f32 = 1200.0;
pub const SURFACE: Color = Color::from_rgba(0.036, 0.031, 0.034, 0.84);
pub const ITEM: Color = Color::from_rgba(0.085, 0.075, 0.080, 0.56);
pub const HOVER: Color = Color::from_rgba(0.14, 0.125, 0.13, 0.77);
pub const PANEL: Color = Color::from_rgba(0.028, 0.024, 0.026, 0.62);
pub const TILE: Color = PANEL;
pub const TILE_HOVER: Color = Color::from_rgba(0.11, 0.10, 0.105, 0.62);

pub fn surface(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(live(SURFACE))),
        text_color: Some(live(INK)),
        border: Border { radius: CARD_RADIUS.into(), ..Border::default() },
        ..container::Style::default()
    }
}

pub fn panel(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(live(PANEL))),
        border: Border { radius: CARD_RADIUS.into(), ..Border::default() },
        ..container::Style::default()
    }
}

pub fn choice(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let disabled = status == button::Status::Disabled;
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let acc = live(ACCENT);
        let fill = if disabled { live(ITEM) } else if selected {
            crate::ui::mix(acc, live(GROUND), if hovered { 0.65 } else { 0.78 })
        } else if hovered { live(HOVER) } else { live(ITEM) };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: live(if disabled { FAINT } else if selected || hovered { INK } else { MUTED }),
            border: Border {
                color: if selected && !disabled { Color { a: 0.8, ..acc } } else { Color::TRANSPARENT },
                width: if selected && !disabled { 1.0 } else { 0.0 },
                radius: CONTROL_RADIUS.into(),
            },
            ..button::Style::default()
        }
    }
}
