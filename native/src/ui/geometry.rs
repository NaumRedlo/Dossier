//! Keep one local-space drawing per canvas. The canvas owns the cache, so
//! removing the widget releases it along with its geometry.
use iced::widget::canvas::{Cache, Frame, Geometry};
use iced::{Renderer, Size};
use std::cell::Cell;

pub(crate) struct Drawing<K> {
    key: Cell<Option<K>>,
    cache: Cache,
}

impl<K> Default for Drawing<K> {
    fn default() -> Self {
        Self { key: Cell::new(None), cache: Cache::new() }
    }
}

impl<K: Copy + PartialEq> Drawing<K> {
    /// Include every paint input in the key. Iced tracks changes to size.
    pub(crate) fn draw(
        &self,
        renderer: &Renderer,
        size: Size,
        key: K,
        paint: impl FnOnce(&mut Frame),
    ) -> Geometry {
        if self.key.replace(Some(key)) != Some(key) {
            self.cache.clear();
        }
        self.cache.draw(renderer, size, paint)
    }
}

#[cfg(all(test, feature = "gpu-tests"))]
mod tests {
    use super::*;
    use iced::advanced::renderer::Headless;

    #[test]
    fn a_canvas_reuses_geometry_until_the_size_or_style_changes() {
        let renderer = iced_test::futures::futures::executor::block_on(
            <Renderer as Headless>::new(iced::Font::DEFAULT, iced::Pixels(14.), Some("wgpu")),
        ).unwrap();
        let drawing = Drawing::default();
        let painted = Cell::new(0);
        let render = |width, alpha| {
            let _ = drawing.draw(&renderer, Size::new(width, 30.), alpha, |_| {
                painted.set(painted.get() + 1);
            });
        };
        render(120., 1.);
        render(120., 1.);
        assert_eq!(painted.get(), 1);
        render(120., 0.5);
        render(80., 0.5);
        assert_eq!(painted.get(), 3);
    }
}
