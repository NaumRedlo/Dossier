//! Fade only on a new picture or stream, independently of page transitions.
use iced::advanced::{
    layout, renderer,
    widget::{tree, Tree},
    Clipboard, Layout, Shell, Widget,
};
use iced::widget::image;
use iced::{border, mouse, ContentFit, Element, Event, Length, Rectangle, Renderer, Size, Theme};
use std::time::Instant;

#[derive(Default)]
pub(crate) struct Arrival<T> {
    started: Option<(T, Instant)>,
    progress: f32,
}

impl<T: PartialEq> Arrival<T> {
    pub fn tick(&mut self, key: T, now: Instant) -> bool {
        if self.started.as_ref().is_none_or(|(id, _)| *id != key) {
            self.started = Some((key, now));
            self.progress = 0.;
        }
        let elapsed = now.saturating_duration_since(self.started.as_ref().unwrap().1);
        self.progress = self.progress.max((elapsed.as_secs_f32() / 0.18).min(1.));
        self.progress < 1.
    }

    pub fn alpha(&self) -> f32 {
        // Static screenshots and exports do not run a window clock.
        if self.started.is_none() {
            1.
        } else {
            self.progress * (2. - self.progress)
        }
    }
}

pub struct Picture {
    handle: image::Handle,
    width: Length,
    height: Length,
    fit: ContentFit,
    crop: Option<Rectangle<u32>>,
    radius: border::Radius,
    opacity: f32,
}

pub fn picture(handle: image::Handle) -> Picture {
    Picture {
        handle,
        width: Length::Shrink,
        height: Length::Shrink,
        fit: ContentFit::default(),
        crop: None,
        radius: Default::default(),
        opacity: 1.,
    }
}

impl Picture {
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
    pub fn border_radius(mut self, radius: impl Into<border::Radius>) -> Self {
        self.radius = radius.into();
        self
    }
    pub fn content_fit(mut self, fit: ContentFit) -> Self {
        self.fit = fit;
        self
    }
    pub fn crop(mut self, region: Rectangle<u32>) -> Self {
        self.crop = Some(region);
        self
    }
    pub fn opacity(mut self, opacity: f32) -> Self {
        self.opacity = opacity;
        self
    }
}

type Clock = Arrival<Option<iced::advanced::image::Id>>;

impl<M> Widget<M, Theme, Renderer> for Picture {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Clock>()
    }
    fn state(&self) -> tree::State {
        tree::State::new(Clock::default())
    }
    fn layout(&mut self, _: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        image::layout(
            renderer,
            limits,
            &self.handle,
            self.width,
            self.height,
            self.crop,
            self.fit,
            Default::default(),
            false,
        )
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
        if let Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if layout.bounds().intersects(viewport) && tree.state.downcast_mut::<Clock>().tick(Some(self.handle.id()), *now) {
                shell.request_redraw();
            }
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
        if !layout.bounds().intersects(viewport) {
            return;
        }
        let alpha = tree.state.downcast_ref::<Clock>().alpha();
        image::draw(
            renderer,
            layout,
            &self.handle,
            self.crop,
            self.radius,
            self.fit,
            Default::default(),
            Default::default(),
            self.opacity * alpha,
            1.,
        );
    }
}
impl<'a, M: 'a> From<Picture> for Element<'a, M> {
    fn from(p: Picture) -> Self {
        Element::new(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_media_fades_once_and_stops_requesting_frames() {
        let mut clock = Arrival::<u64>::default();
        let now = Instant::now();
        assert_eq!(clock.alpha(), 1.);
        assert!(clock.tick(42, now));
        assert_eq!(clock.alpha(), 0.);
        assert!(clock.tick(42, now + std::time::Duration::from_millis(90)));
        assert!((clock.alpha() - 0.75).abs() < 0.001);
        assert!(!clock.tick(42, now + std::time::Duration::from_millis(200)));
        assert_eq!(clock.alpha(), 1.);
        assert!(!clock.tick(42,now));
        assert!(clock.tick(43, now + std::time::Duration::from_millis(210)));
        assert_eq!(clock.alpha(), 0.);
    }
}
