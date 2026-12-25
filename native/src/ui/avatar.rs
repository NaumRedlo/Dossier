//! Visible avatars drive their own frames. The image shelf holds the first frame
//! throughout the animation so updates never invalidate the page or its fade.
use iced::advanced::{
    layout, renderer,
    widget::{tree, Tree},
    Clipboard, Layout, Shell, Widget,
};
use iced::widget::image;
use iced::{mouse, window, ContentFit, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Moving {
    pub frames: Vec<image::Handle>,
    pub ends_ms: Vec<u32>,
}

impl Moving {
    pub fn at(&self, ms: u64) -> usize {
        self.sample(ms).0
    }

    fn sample(&self, ms: u64) -> (usize, Option<u64>) {
        let Some(&total) = self.ends_ms.last().filter(|&&end| end > 0) else {
            return (0, None);
        };
        let into = (ms % u64::from(total)) as u32;
        let index = self.ends_ms.partition_point(|&end| end <= into);
        let remaining = self.ends_ms[index] - into;
        (index, ms.checked_add(u64::from(remaining)))
    }
}

// A shared epoch keeps duplicate portraits in sync, including after scrolling or
// skipping several frames. Deadlines stay aligned even when a draw runs late.
fn epoch(now: Instant) -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(|| now)
}

struct Frame(usize);

struct Portrait<'a> {
    still: &'a image::Handle,
    animation: Option<&'a Moving>,
    side: f32,
    opacity: f32,
}

pub(crate) fn portrait<'a, M: 'a>(
    still: &'a image::Handle,
    animation: Option<&'a Moving>,
    side: f32,
    opacity: f32,
) -> Element<'a, M> {
    Element::new(Portrait {
        still,
        animation,
        side,
        opacity,
    })
}

impl<M> Widget<M, Theme, Renderer> for Portrait<'_> {
    fn tag(&self) -> tree::Tag {
        if self.animation.is_some() {
            tree::Tag::of::<Frame>()
        } else {
            tree::Tag::stateless()
        }
    }

    fn state(&self) -> tree::State {
        if self.animation.is_some() {
            tree::State::new(Frame(0))
        } else {
            tree::State::None
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fixed(self.side), Length::Fixed(self.side))
    }

    fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let side = Length::Fixed(self.side);
        layout::Node::new(limits.resolve(side, side, Size::ZERO))
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        _: mouse::Cursor,
        _: &Renderer,
        _: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        let (Some(animation), Event::Window(window::Event::RedrawRequested(now))) =
            (self.animation, event)
        else {
            return;
        };
        if self.opacity <= 0.0 || !viewport.intersects(&layout.bounds()) {
            return;
        }
        let start = epoch(*now);
        let elapsed = now.saturating_duration_since(start).as_millis() as u64;
        let (index, next) = animation.sample(elapsed);
        tree.state.downcast_mut::<Frame>().0 = index;
        if let Some(when) = next.and_then(|ms| start.checked_add(Duration::from_millis(ms))) {
            shell.request_redraw_at(when);
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _: &Theme,
        _: &renderer::Style,
        layout: Layout<'_>,
        _: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.opacity <= 0.0 || !viewport.intersects(&layout.bounds()) {
            return;
        }
        let handle = self
            .animation
            .and_then(|animation| animation.frames.get(tree.state.downcast_ref::<Frame>().0))
            .unwrap_or(self.still);
        let circle = crate::crops::circle(handle);
        image::draw(
            renderer,
            layout,
            &circle,
            None,
            Default::default(),
            ContentFit::Cover,
            Default::default(),
            Default::default(),
            self.opacity,
            1.0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_keep_their_own_durations_across_wraps_and_missed_draws() {
        let animation = Moving {
            frames: vec![],
            ends_ms: vec![40, 160, 220],
        };
        for (at, frame, next) in [
            (0, 0, 40),
            (39, 0, 40),
            (40, 1, 160),
            (159, 1, 160),
            (160, 2, 220),
            (220, 0, 260),
            (219_999, 2, 220_000),
            (220_094, 1, 220_160),
        ] {
            assert_eq!(animation.sample(at), (frame, Some(next)));
        }
        let empty = Moving {
            frames: vec![],
            ends_ms: vec![],
        };
        assert_eq!(empty.sample(1), (0, None));
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn only_visible_animations_schedule_a_redraw_without_a_message() {
        use iced::advanced::renderer::Headless;
        use window::RedrawRequest::{At, Wait};
        let renderer = iced_test::futures::futures::executor::block_on(
            <Renderer as Headless>::new(crate::theme::SANS, iced::Pixels(14.0), Some("wgpu")),
        )
        .unwrap();
        let animation = Moving {
            frames: (0..3)
                .map(|i| image::Handle::from_rgba(1, 1, vec![i, 1, 2, 255]))
                .collect(),
            ends_ms: vec![40, 160, 220],
        };
        let visible = Rectangle::with_size(Size::new(30., 30.));
        let outside = visible + iced::Vector::new(0., 31.);
        let start = epoch(Instant::now());
        let time = |ms| start + Duration::from_millis(ms);
        let render = |ms, viewport: Rectangle, opacity, animate: bool| {
            let mut widget: Element<'_, ()> = portrait(
                &animation.frames[0],
                animate.then_some(&animation),
                30.,
                opacity,
            );
            let mut tree = Tree::new(&widget);
            let layout = widget.as_widget_mut().layout(
                &mut tree,
                &renderer,
                &layout::Limits::new(Size::ZERO, visible.size()),
            );
            let mut messages = vec![];
            let mut shell = Shell::new(&mut messages);
            widget.as_widget_mut().update(
                &mut tree,
                &Event::Window(window::Event::RedrawRequested(time(ms))),
                Layout::new(&layout),
                mouse::Cursor::Unavailable,
                &renderer,
                &mut iced::advanced::clipboard::Null,
                &mut shell,
                &viewport,
            );
            let redraw = shell.redraw_request();
            assert!(messages.is_empty());
            (
                redraw,
                animate.then(|| tree.state.downcast_ref::<Frame>().0),
            )
        };
        assert_eq!(render(39, visible, 1., true), (At(time(40)), Some(0)));
        assert_eq!(render(43, visible, 1., true), (At(time(160)), Some(1)));
        assert_eq!(render(90, outside, 1., true).0, Wait);
        assert_eq!(render(160, visible, 0., true).0, Wait);
        assert_eq!(render(380, visible, 1., true), (At(time(440)), Some(2)));
        assert_eq!(render(380, visible, 1., false), (Wait, None));
    }
}
