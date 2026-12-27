//! A single presentation for lists, detail panels and compact status rows.
use iced::widget::{column, container, row, text};
use iced::{Element, Length, Padding};

use crate::glyphs::{glyph, Icon};
use crate::theme::{self, workspace, INK, MUTED};
use crate::ui;

pub(crate) enum Notice {
    Loading,
    Empty(Icon),
    Error,
}

impl Notice {
    fn mark<'a, M: 'a>(self, size: f32) -> Element<'a, M> {
        match self {
            Self::Loading => ui::loading(size),
            Self::Empty(icon) => glyph(icon, size, MUTED),
            Self::Error => glyph(Icon::Warn, size, theme::palette().warn),
        }
    }

    pub(crate) fn view<'a, M: 'a>(
        self,
        title: String,
        note: Option<String>,
        action: Option<Element<'a, M>>,
    ) -> Element<'a, M> {
        self.padded(title, note, action, workspace::INSET)
    }

    fn padded<'a, M: 'a>(
        self,
        title: String,
        note: Option<String>,
        action: Option<Element<'a, M>>,
        pad: f32,
    ) -> Element<'a, M> {
        let mut body = column![
            container(self.mark(22.)).center(32),
            text(title)
                .font(theme::SANS_SEMI)
                .size(theme::LEAD)
                .color(ui::faded(INK))
                .align_x(iced::Center),
        ]
        .spacing(8)
        .align_x(iced::Center);
        if let Some(note) = note.filter(|note| !note.is_empty()) {
            body = body.push(
                text(note)
                    .font(theme::SANS)
                    .size(theme::BODY)
                    .color(ui::faded(MUTED))
                    .align_x(iced::Center),
            );
        }
        if let Some(action) = action {
            body = body.push(container(action).padding(Padding::ZERO.top(4)));
        }
        container(container(body).max_width(360))
            .padding([pad, workspace::GAP])
            .center_x(Length::Fill)
            .into()
    }

    /// Keep a short message in an existing row, without a second panel.
    pub(crate) fn line<'a, M: 'a>(self, title: String, scale: f32) -> Element<'a, M> {
        row![
            self.mark(theme::LEAD * scale),
            text(title)
                .font(theme::SANS)
                .size(theme::BODY * scale)
                .color(ui::faded(MUTED)),
        ]
        .spacing(8. * scale)
        .align_y(iced::Center)
        .into()
    }
}

pub(crate) fn action<'a, M: Clone + 'a>(label: String, message: M) -> Element<'a, M> {
    ui::quiet(label, Some(message))
}

pub(crate) fn empty_notice<'a, M: 'a>(
    icon: Icon,
    title: String,
    subtitle: String,
    action: Option<Element<'a, M>>,
    pad_v: u16,
) -> Element<'a, M> {
    Notice::Empty(icon).padded(title, Some(subtitle), action, pad_v.into())
}

pub(crate) fn loading_notice<'a, M: 'a>(size: f32, pad_v: u16) -> Element<'a, M> {
    container(Notice::Loading.mark(size))
        .padding([pad_v, 0])
        .center_x(Length::Fill)
        .into()
}

pub(crate) fn error_notice<'a, M: Clone + 'a>(
    title: String,
    subtitle: String,
    retry_label: String,
    on_retry: M,
    pad_v: u16,
) -> Element<'a, M> {
    Notice::Error.padded(
        title,
        Some(subtitle),
        Some(action(retry_label, on_retry)),
        pad_v.into(),
    )
}
