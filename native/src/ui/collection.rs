//! Controls shared by browsable lists. The screen owns selection, query,
//! loading and navigation. These views only emit the screen's messages.
use crate::button::{self, button};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, workspace, FAINT, INK, MUTED};
use crate::ui;
use iced::widget::{column, container, row, stack, text, text_input, Id};
use iced::{Border, Element, Length, Padding};
use std::time::Instant;

const GAP: f32 = 8.;

/// Prepare the query once per list, including any rows fading out of it.
/// The text in the input stays exactly as typed.
pub(crate) struct Query(String);

impl Query {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.trim().to_lowercase())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn matches(&self, text: &str) -> bool {
        self.is_empty() || self.matches_lowercase(&text.to_lowercase())
    }

    pub(crate) fn matches_lowercase(&self, text: &str) -> bool {
        text.contains(&self.0)
    }
}

/// One short response per content change. The app supplies display ticks.
/// A rapid second selection keeps the existing fade instead of flashing.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Reveal(Option<Instant>);

impl Reveal {
    pub(crate) fn begin(&mut self, now: Instant) {
        if !self.active(now) {
            self.0 = Some(now);
        }
    }

    pub(crate) fn active(&self, now: Instant) -> bool {
        self.0
            .is_some_and(|start| now.saturating_duration_since(start) < crate::motion::STATE)
    }

    fn opacity(&self, now: Instant) -> f32 {
        let Some(start) = self.0 else { return 1. };
        let elapsed = now.saturating_duration_since(start);
        if elapsed >= crate::motion::STATE {
            return 1.;
        }
        0.55 + 0.45 * crate::motion::curve(elapsed.as_secs_f32() / crate::motion::STATE.as_secs_f32())
    }

    pub(crate) fn view<'a, M: 'a>(&self, build: impl FnOnce() -> Element<'a, M>) -> Element<'a, M> {
        ui::appearing(self.opacity(Instant::now()), build)
    }
}

/// Keep the same two children in both arrangements so a focused search
/// field keeps its cursor when the window crosses the breakpoint.
pub(crate) fn toolbar<'a, M: 'a>(filters: Element<'a, M>, tools: Element<'a, M>, stacked: bool) -> Element<'a, M> {
    let tools = container(tools).width(Length::Fill);
    if stacked {
        column![filters, tools].spacing(GAP).into()
    } else {
        row![filters, tools.align_x(iced::Right)]
            .spacing(12)
            .align_y(iced::Center)
            .into()
    }
}

pub(crate) fn tabs<'a, M: Clone + 'a>(parts: impl IntoIterator<Item = (String, bool, M)>) -> Element<'a, M> {
    segments(parts, Length::Shrink)
}

pub(crate) fn segments<'a, M: Clone + 'a>(parts: impl IntoIterator<Item = (String, bool, M)>, width: Length) -> Element<'a, M> {
    let mut line = row![].spacing(2);
    let mut active = None;
    for (index, (label, selected, message)) in parts.into_iter().enumerate() {
        if selected {
            active = Some(index);
        }
        let label = text(label).font(theme::SANS_SEMI).size(14).wrapping(text::Wrapping::None);
        let choice = button(container(label).center_x(width).center_y(workspace::CONTROL))
            .padding([0, if width == Length::Shrink { 14 } else { 0 }])
            .on_press(message)
            .style(ui::button_faded(move |_, _| button::Style {
                text_color: if selected { INK } else { MUTED },
                ..Default::default()
            }));
        line = line.push(ui::hover(choice, ui::Glow::row(theme::CONTROL_RADIUS)));
    }
    let line = line.wrap().vertical_spacing(4);
    let inside = match active {
        Some(index) => ui::sliding(
            line,
            index,
            ui::Pill {
                fill: theme::accent_alpha(0.20),
                edge: theme::accent_alpha(0.50),
                radius: theme::CONTROL_RADIUS,
                underline: None,
            },
        ),
        None => line.into(),
    };
    container(inside).padding(4).style(ui::box_faded(workspace::panel)).into()
}

pub(crate) fn search<'a, M: Clone + 'a>(
    words: &Words,
    id: &'static str,
    hint: &str,
    value: &str,
    change: fn(String) -> M,
) -> Element<'a, M> {
    let fill = ui::faded(workspace::ITEM);
    let highlight = theme::accent_alpha(0.65 * ui::fade());
    let bare = ui::bare_input(ui::fade());
    let line = 18.;
    let padding = (workspace::CONTROL - line) / 2.;
    // Include the icon and the space around the text in the click target.
    // Keep the input at the same place in the widget tree as Clear appears.
    let entry = text_input(&words.t(hint), value)
        .id(Id::new(id))
        .on_input(change)
        .font(theme::SANS)
        .size(14)
        .line_height(text::LineHeight::Absolute(iced::Pixels(line)))
        .style(move |theme, status| {
            let mut style = bare(theme, status);
            if matches!(status, text_input::Status::Focused { .. }) {
                style.border = theme::edge(highlight, 1., theme::CONTROL_RADIUS);
            }
            style
        })
        .padding(
            Padding::from([padding, 0.])
                .left(36)
                .right(if value.is_empty() { 12 } else { 40 }),
        )
        .width(Length::Fill);
    let mut field = stack![entry];
    if !value.is_empty() {
        let clear = container(ui::close_square(Some(change(String::new())), 28.)).id(Id::from(format!("{id}-clear")));
        field = field.push(
            container(crate::tip::Tip::new(clear, words.t("clear")))
                .padding(Padding::ZERO.right(4))
                .align_right(Length::Fill)
                .center_y(workspace::CONTROL),
        );
    }
    let ground = container(glyph(Icon::Search, 16., MUTED))
        .padding(Padding::ZERO.left(12))
        .center_y(workspace::CONTROL)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(fill.into()),
            border: Border::default().rounded(theme::CONTROL_RADIUS),
            ..Default::default()
        });
    ui::behind(field, ground)
}

pub(crate) fn order<'a, M: Clone + 'a>(
    label: String,
    current: String,
    choices: impl Iterator<Item = (String, bool, M)>,
    open: bool,
    toggle: fn(bool) -> M,
) -> Element<'a, M> {
    let anchor = row![
        text(label)
            .font(theme::SANS)
            .size(14)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(FAINT)),
        text(current)
            .font(theme::SANS_SEMI)
            .size(14)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(INK)),
        glyph(Icon::Chevron, 14., MUTED),
    ]
    .spacing(GAP)
    .align_y(iced::Center);
    let anchor = button(container(anchor).center_y(workspace::CONTROL))
        .padding([0, 14])
        .style(ui::button_faded(ui::calm(theme::row(open))))
        .on_press(toggle(!open));
    crate::dropdown::choices(anchor.into(), choices, 240., None, toggle(false), open)
}

/// Clamp old scroll positions when an update shortens the list. The buffer
/// keeps a few neighbouring rows ready on either side of the viewport.
pub(crate) fn window(total: usize, first: usize, visible: usize, buffer: usize) -> std::ops::Range<usize> {
    let first = first.min(total.saturating_sub(visible));
    first.saturating_sub(buffer)..total.min(first.saturating_add(visible).saturating_add(buffer))
}

pub(crate) enum Notice {
    Loading,
    Empty(Icon),
    Error,
}

impl Notice {
    pub(crate) fn view<'a, M: Clone + 'a>(
        self,
        title: String,
        note: Option<String>,
        action: Option<Element<'a, M>>,
    ) -> Element<'a, M> {
        let mark = match self {
            Self::Loading => ui::loading(24.),
            Self::Empty(icon) => glyph(icon, 22., MUTED),
            Self::Error => glyph(Icon::Warn, 22., theme::GRADE_S),
        };
        let mut body = column![
            container(mark).center(32),
            text(title)
                .font(theme::SANS_SEMI)
                .size(16)
                .color(ui::faded(INK))
                .align_x(iced::Center),
        ]
        .spacing(GAP)
        .align_x(iced::Center);
        if let Some(note) = note {
            body = body.push(
                text(note)
                    .font(theme::SANS)
                    .size(14)
                    .color(ui::faded(MUTED))
                    .align_x(iced::Center),
            );
        }
        if let Some(action) = action {
            body = body.push(container(action).padding(iced::Padding::ZERO.top(4)));
        }
        container(container(body).max_width(360))
            .padding([20, 16])
            .center_x(Length::Fill)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_query_uses_the_same_unicode_matching_for_names_and_titles() {
        let query = Query::new("  Ки  ");
        assert!(query.matches("Скины"));
        assert!(query.matches_lowercase("никита"));
        assert!(!query.matches("Игры"));
        assert!(Query::new(" ").matches("anything"));
    }

    #[cfg(feature = "gpu-tests")]
    fn sample_bar(stacked: bool, value: &str) -> Element<'static, String> {
        let w = Words::new(crate::lang::Lang::En);
        let choices = tabs([
            ("All".into(), true, "all".into()),
            ("Friends".into(), false, "friends".into()),
        ]);
        let entry = search(&w, "sample-search", "people-search", value, std::convert::identity);
        toolbar(choices, container(entry).width(210).into(), stacked)
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn moving_the_search_below_filters_and_showing_clear_keep_keyboard_focus() {
        use iced::advanced::{
            layout::Limits,
            renderer::Headless,
            widget::{operation, Operation, Tree},
            Layout,
        };
        use iced::{Renderer, Size};
        let renderer = iced_test::futures::futures::executor::block_on(<Renderer as Headless>::new(
            theme::SANS,
            iced::Pixels(14.),
            Some("wgpu"),
        ))
        .unwrap();
        let id = Id::new("sample-search");
        let mut tree = Tree::new(&sample_bar(false, ""));
        for (index, (stacked, query)) in [(false, ""), (true, "z"), (false, "zo"), (true, "")].into_iter().enumerate() {
            let mut view = sample_bar(stacked, query);
            tree.diff(&view);
            let size = Size::new(if stacked { 260. } else { 720. }, 180.);
            let widget = view.as_widget_mut();
            let node = widget.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
            let layout = Layout::new(&node);
            if index == 0 {
                widget.operate(&mut tree, layout, &renderer, &mut operation::focusable::focus(id.clone()));
            }
            let mut status = operation::focusable::is_focused(id.clone());
            widget.operate(&mut tree, layout, &renderer, &mut operation::black_box(&mut status));
            assert!(
                matches!(status.finish(), operation::Outcome::Some(true)),
                "search lost focus at step {index}"
            );
        }
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn search_accepts_clicks_on_the_icon_and_clear_produces_one_empty_query() {
        for stacked in [false, true] {
            let size = iced::Size::new(if stacked { 260. } else { 720. }, 180.);
            let make = |query| iced_test::Simulator::with_size(crate::gallery::settings_once(), size, sample_bar(stacked, query));
            let mut screen = make("");
            let field = screen.find(Id::new("sample-search")).unwrap().bounds();
            assert_eq!(field.height, workspace::CONTROL);
            let tab = screen.find("Friends").unwrap().bounds();
            if stacked {
                assert!(tab.y + tab.height < field.y);
            } else {
                assert!(tab.x + tab.width < field.x);
            }
            screen.point_at(iced::Point::new(field.x + 12., field.y + 4.));
            let _ = screen.simulate(iced_test::simulator::click());
            let _ = screen.typewrite("a");
            assert_eq!(screen.into_messages().collect::<Vec<_>>(), ["a"]);

            let mut screen = make("aaa");
            let filled = screen.find(Id::new("sample-search")).unwrap().bounds();
            assert_eq!(field, filled);
            screen.point_at(iced::Point::new(field.x + field.width - 18., field.center_y()));
            let _ = screen.simulate(iced_test::simulator::click());
            assert_eq!(screen.into_messages().collect::<Vec<_>>(), [""]);

            let mut screen = make("");
            screen.click("Friends").unwrap();
            assert_eq!(screen.into_messages().collect::<Vec<_>>(), ["friends"]);
        }
    }

    #[test]
    fn rapid_reselection_keeps_content_visible_and_does_not_extend_the_frame_clock() {
        let mut reveal = Reveal::default();
        let now = Instant::now();
        let half = now + crate::motion::STATE / 2;
        assert_eq!(reveal.opacity(now), 1.);
        reveal.begin(now);
        assert!(reveal.active(now));
        let seen = reveal.opacity(half);
        assert!(seen > reveal.opacity(now) && seen < 1.);
        reveal.begin(half);
        assert_eq!(reveal.opacity(half), seen);
        assert!(!reveal.active(now + crate::motion::STATE));
        assert_eq!(reveal.opacity(now + crate::motion::STATE), 1.);
    }

    #[test]
    fn a_shorter_list_keeps_a_whole_last_page_and_the_buffer() {
        assert_eq!(window(0, 900, 12, 4), 0..0);
        assert_eq!(window(24, 900, 12, 4), 8..24);
        assert_eq!(window(24, 0, 12, 4), 0..16);
        assert_eq!(window(1000, 500, 12, 4), 496..516);
    }
}
