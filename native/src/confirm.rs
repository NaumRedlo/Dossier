use crate::button::{self, button};
use iced::widget::{checkbox, column, container, mouse_area, row, scrollable, text, Id};
use iced::{Background, Border, Color, Element, Length};

use crate::glyphs::{glyph, Icon};
use crate::theme::{self, workspace, INK, MUTED, SANS, SANS_SEMI};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Warn,
    Danger,
}

pub type Check<'a, M> = (String, bool, Box<dyn Fn(bool) -> M + 'a>);

pub struct Spec<'a, M> {
    pub tone: Tone,
    pub title: String,
    pub body: String,
    pub confirm_label: String,
    pub cancel_label: String,
    pub checkboxes: Vec<Check<'a, M>>,
    pub on_confirm: M,
    pub on_cancel: M,
}

/// Presentation options for confirmations with a preview or a pending action.
/// Existing pool confirmations can pass their Spec directly.
pub struct Dialog<'a, M> {
    spec: Spec<'a, M>,
    pub(crate) preview: Option<Element<'a, M>>,
    pub(crate) detail: Option<Element<'a, M>>,
    pub(crate) id: Option<&'static str>,
    pub(crate) tap: Option<M>,
    pub(crate) busy: bool,
    pub(crate) scale: f32,
}

impl<'a, M> From<Spec<'a, M>> for Dialog<'a, M> {
    fn from(spec: Spec<'a, M>) -> Self {
        Self {
            spec,
            preview: None,
            detail: None,
            id: None,
            tap: None,
            busy: false,
            scale: 1.,
        }
    }
}

impl<'a, M> Dialog<'a, M> {
    pub(crate) fn new(
        tone: Tone,
        title: String,
        body: String,
        confirm: (String, M),
        cancel: (String, M),
    ) -> Self {
        Spec {
            tone,
            title,
            body,
            confirm_label: confirm.0,
            on_confirm: confirm.1,
            cancel_label: cancel.0,
            on_cancel: cancel.1,
            checkboxes: Vec::new(),
        }
        .into()
    }
}

fn action<'a, M: Clone + 'a>(
    label: String,
    message: Option<M>,
    tone: Option<Tone>,
) -> Element<'a, M> {
    let line = text(label)
        .font(SANS_SEMI)
        .size(theme::BODY)
        .wrapping(text::Wrapping::WordOrGlyph)
        .align_x(iced::Center);
    let mut button = button(
        container(line)
            .center_x(Length::Fill)
            .center_y(workspace::CONTROL),
    )
    .padding([0, 8])
    .width(Length::Fill)
    .style(ui::button_faded(move |theme, status| {
        let mut style = match (tone, status) {
            (None, _) | (_, button::Status::Disabled) => theme::quiet(theme, status),
            (Some(Tone::Warn), _) => theme::primary(theme, status),
            (Some(Tone::Danger), _) => {
                let mut style = theme::quiet(theme, status);
                let hot = matches!(status, button::Status::Hovered | button::Status::Pressed);
                style.background = Some(Background::Color(ui::dim(
                    theme::DANGER,
                    if hot { 0.32 } else { 0.2 },
                )));
                style.text_color = ui::mix(theme::DANGER, theme::palette().ink, 0.52);
                style
            }
        };
        style.border.radius = theme::CONTROL_RADIUS.into();
        style
    }));
    if let Some(message) = message {
        button = button.on_press(message);
    }
    button.into()
}

pub fn overlay<'a, M: Clone + 'a>(dialog: impl Into<Dialog<'a, M>>) -> Element<'a, M> {
    let Dialog {
        spec,
        preview,
        detail,
        id,
        tap,
        busy,
        scale,
    } = dialog.into();
    let k = ui::fade();
    let p = theme::palette();
    let card_bg = ui::dim(p.slab_solid, k);
    let icon = match spec.tone {
        Tone::Warn => p.warn,
        Tone::Danger => theme::DANGER,
    };
    let badge_bg = ui::dim(icon, 0.16 * k);
    let leading = preview.unwrap_or_else(|| {
        container(glyph(Icon::Warn, theme::TITLE, icon))
            .center(44)
            .style(move |_| container::Style {
                background: Some(Background::Color(badge_bg)),
                border: Border {
                    radius: theme::CARD_RADIUS.into(),
                    ..Border::default()
                },
                ..Default::default()
            })
            .into()
    });
    let mut content = column![
        leading,
        text(spec.title)
            .font(SANS_SEMI)
            .size(theme::TITLE)
            .wrapping(text::Wrapping::WordOrGlyph)
            .color(ui::faded(INK))
            .align_x(iced::Center),
    ]
    .spacing(12)
    .align_x(iced::Center)
    .width(Length::Fill);
    for line in spec.body.lines().filter(|s| !s.is_empty()) {
        content = content.push(
            text(line.to_owned())
                .font(SANS)
                .size(theme::BODY)
                .wrapping(text::Wrapping::WordOrGlyph)
                .color(ui::faded(MUTED))
                .align_x(iced::Center),
        );
    }
    if let Some(detail) = detail {
        content = content.push(detail);
    }
    if !spec.checkboxes.is_empty() {
        let mut checks = column![].spacing(8);
        for (label, checked, on_toggle) in spec.checkboxes {
            let ink = ui::faded(INK);
            let cb = checkbox(checked)
                .label(label)
                .on_toggle(on_toggle)
                .size(18)
                .font(SANS)
                .text_size(theme::BODY)
                .style(move |_, status| {
                    let hovered = matches!(status, checkbox::Status::Hovered { .. });
                    let fill = match (checked, hovered) {
                        (true, true) => p.control_fill_hover,
                        (true, false) => p.control_fill,
                        (false, true) => p.hover,
                        _ => p.item,
                    };
                    checkbox::Style {
                        background: ui::dim(fill, k).into(),
                        icon_color: ui::dim(theme::ON_ACCENT, k),
                        text_color: Some(ink),
                        border: theme::edge(
                            ui::dim(p.accent, if checked { 0.0 } else { 0.65 * k }),
                            1.,
                            5.,
                        ),
                    }
                });
            checks = checks.push(cb);
        }
        content = content.push(checks);
    }
    let mut actions = row![].spacing(8).width(Length::Fill);
    if !spec.cancel_label.is_empty() {
        actions = actions.push(action(
            spec.cancel_label,
            (!busy).then(|| spec.on_cancel.clone()),
            None,
        ));
    }
    let mut confirm = container(action(
        spec.confirm_label,
        (!busy).then_some(spec.on_confirm),
        Some(spec.tone),
    ))
    .width(Length::Fill);
    if let Some(id) = id {
        confirm = confirm.id(Id::new(id));
    }
    let body = column![
        scrollable(content)
            .height(Length::Shrink)
            .direction(ui::hidden_bar()),
        actions.push(confirm),
    ]
    .spacing(workspace::GAP);
    let mut shadow = crate::dropdown::shadow();
    shadow.color = ui::dim(shadow.color, k);
    let card = container(body)
        .max_width(480)
        .width(Length::Fill)
        .padding(workspace::INSET)
        .style(move |_| container::Style {
            background: Some(Background::Color(card_bg)),
            border: Border {
                radius: theme::CARD_RADIUS.into(),
                ..Border::default()
            },
            shadow,
            ..Default::default()
        });
    let mut panel = mouse_area(card);
    let dismiss = if busy {
        tap.clone().unwrap_or_else(|| spec.on_cancel.clone())
    } else {
        spec.on_cancel
    };
    if let Some(tap) = tap {
        panel = panel.on_press(tap);
    }
    ui::patterns::modal_shell(
        ui::grown(panel, iced::Point::new(0.5, 0.5), 0., scale),
        p.deep_scrim,
        dismiss,
    )
}
