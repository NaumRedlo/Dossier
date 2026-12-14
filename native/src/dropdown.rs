//! Shared right-aligned choice menu for settings and community sorting.
use crate::{
    button::{button, Status, Style},
    glyphs::{glyph, Icon},
    theme, ui,
};
use iced::{
    widget::{column, container, row, text, Space},
    Border, Color, Element, Length, Shadow, Vector,
};

const TEXT: Color = Color::from_rgb8(245, 238, 235);
const MUTED: Color = Color::from_rgb8(190, 174, 179);
const ACTIVE: Color = Color::from_rgb8(255, 112, 122);
const FIELD: Color = Color::from_rgb8(33, 30, 34);
const HOVER: Color = Color::from_rgb8(48, 43, 50);
const SELECTED: Color = Color::from_rgb8(55, 20, 29);

pub(crate) fn choices<'a, M: Clone + 'a>(
    anchor: Element<'a, M>,
    entries: impl Iterator<Item = (String, bool, M)>,
    min_width: f32,
    cursor: Option<usize>,
    dismiss: M,
    open: bool,
) -> Element<'a, M> {
    if !open {
        return ui::under_leaning(anchor, None, dismiss, ui::Lean::Right, 6.);
    }
    let mut list = column![].spacing(3);
    let mut width = min_width.max(166.);
    for (index, (name, on, msg)) in entries.enumerate() {
        width = width.max(ui::text_width(&name, theme::SANS_SEMI, 15.) + 68.);
        let focused = cursor == Some(index);
        let mut line = row![
            text(name)
                .font(theme::SANS_SEMI)
                .size(15)
                .color(if on { ACTIVE } else { TEXT })
                .wrapping(text::Wrapping::None),
            Space::new().width(Length::Fill)
        ]
        .spacing(8)
        .align_y(iced::Center);
        if on {
            line = line.push(glyph(Icon::Check, 17., ACTIVE));
        }
        list = list.push(
            button(container(line).center_y(38))
                .width(Length::Fill)
                .padding([0, 12])
                .style(move |_, status| {
                    let hover = matches!(status, Status::Hovered | Status::Pressed);
                    let bg = match (on, hover || focused) {
                        (true, true) => Color::from_rgb8(75, 27, 37),
                        (true, false) => SELECTED,
                        (false, true) => HOVER,
                        _ => Color::TRANSPARENT,
                    };
                    Style {
                        background: Some(bg.into()),
                        border: Border::default().rounded(8),
                        text_color: TEXT,
                        ..Default::default()
                    }
                })
                .on_press(msg),
        );
    }
    let pane = container(list)
        .width(width)
        .padding(6)
        .style(|_| container::Style {
            background: Some(Color::from_rgb8(22, 19, 25).into()),
            border: Border::default().rounded(12),
            shadow: shadow(),
            ..Default::default()
        });
    ui::under_leaning(anchor, Some(pane.into()), dismiss, ui::Lean::Right, 6.)
}

pub(crate) fn field<'a, M: Clone + 'a>(
    caption: String,
    width: f32,
    open: bool,
    msg: M,
) -> Element<'a, M> {
    let arrow = glyph(Icon::Chevron, 14., if open { ACTIVE } else { MUTED });
    let line = row![
        text(caption)
            .font(theme::SANS_SEMI)
            .size(15)
            .color(ui::faded(TEXT))
            .wrapping(text::Wrapping::None),
        Space::new().width(Length::Fill),
        arrow
    ]
    .align_y(iced::Center);
    button(container(line).center_y(38))
        .padding([0, 12])
        .width(width)
        .style(ui::button_faded(move |_, status| Style {
            background: Some(
                if open {
                    SELECTED
                } else if matches!(status, Status::Hovered | Status::Pressed) {
                    HOVER
                } else {
                    FIELD
                }
                .into(),
            ),
            text_color: TEXT,
            border: Border::default().rounded(8),
            ..Default::default()
        }))
        .on_press(msg)
        .into()
}

pub(crate) fn shadow() -> Shadow {
    Shadow {
        color: Color::from_rgba8(0, 0, 0, 0.36),
        offset: Vector::new(0., 7.),
        blur_radius: 20.,
    }
}

#[cfg(feature = "gpu-tests")]
#[test]
fn dropdown_selection_and_dismissal_at_different_scales() {
    use iced::{Point, Size};
    for factor in [0.85, 1., 1.5, 2.] {
        for (x, y, expected) in [(105., 153., 1), (310., 180., 9)] {
            let anchor = field("Русский".into(), 110., true, 9);
            let menu = choices(
                anchor,
                [("Русский".into(), true, 0), ("English".into(), false, 1)].into_iter(),
                110.,
                None,
                9,
                true,
            );
            let mut screen = iced_test::Simulator::with_size(
                crate::settings(),
                Size::new(800., 500.),
                ui::scaled(container(menu).padding([44, 80]), factor),
            );
            let position = Point::new(x * factor, y * factor);
            screen.point_at(position);
            let _ = screen.simulate([iced::Event::Mouse(iced::mouse::Event::CursorMoved {
                position,
            })]);
            let _ = screen.simulate(iced_test::simulator::click());
            assert_eq!(screen.into_messages().collect::<Vec<_>>(), [expected]);
        }
    }
}
