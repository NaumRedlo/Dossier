//! Frosted glass surfaces backed by cropped backdrop cuts and live theme tinting.
use iced::widget::{container, image};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use super::fade;
use crate::theme;

pub struct Glass<'a, Message> {
    content: Element<'a, Message>,
    picture: Option<image::Handle>,
    window: Size,
    tint: Color,
    edge: Color,
    radius: f32,
    alpha: f32,
    depth: f32,
}

pub fn glass<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, picture: Option<image::Handle>, window: Size) -> Element<'a, Message> {
    glass_of(content, picture, window, 0.74)
}

pub fn glass_deep<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, picture: Option<image::Handle>, window: Size) -> Element<'a, Message> {
    glass_of(content, picture, window, 0.86)
}

pub fn glass_clear<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let alpha = fade();
    let base = theme::palette().bubble;
    container(content).style(move |_| container::Style {
        background: Some(iced::Background::Color(Color { a: alpha, ..base })),
        border: iced::Border { radius: 18.0.into(), ..iced::Border::default() },
        shadow: iced::Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.2 * alpha), offset: iced::Vector::new(0.0, 4.0), blur_radius: 16.0 },
        ..container::Style::default()
    }).into()
}

pub fn glass_dense<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, picture: Option<image::Handle>, window: Size) -> Element<'a, Message> {
    glass_of(content, picture, window, 0.93)
}

pub fn glass_warm<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, picture: Option<image::Handle>, window: Size) -> Element<'a, Message> {
    let alpha = fade();
    let tint = theme::mix_color(
        Color::from_rgba(0.16, 0.04, 0.055, 0.86 * alpha),
        Color::from_rgba(0.04, 0.14, 0.17, 0.86 * alpha),
        theme::winter_t(),
    );
    Element::new(Glass { content: content.into(), picture, window, tint, edge: theme::accent_alpha(0.45 * alpha), radius: 18.0, alpha, depth: 0.86 })
}

fn glass_of<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, picture: Option<image::Handle>, window: Size, depth: f32) -> Element<'a, Message> {
    let depth = if picture.is_some() { depth } else { 0.95 };
    let alpha = fade();
    let base = theme::palette().room_ground;
    Element::new(Glass {
        content: content.into(),
        picture,
        window,
        tint: Color { a: depth * alpha, ..base },
        edge: Color::TRANSPARENT,
        radius: 18.0,
        alpha,
        depth,
    })
}

pub fn glass_piece(pixels: &[u8], wide: u32, high: u32, bounds: Rectangle, window: Size, radius: f32, tint: [f32; 3], depth: f32) -> Option<(u32, u32, Vec<u8>)> {
    if wide == 0 || high == 0 || pixels.len() < (wide as usize) * (high as usize) * 4 || bounds.width < 1.0 || bounds.height < 1.0 {
        return None;
    }
    let out_wide = (bounds.width.round() as u32).clamp(1, 4096);
    let out_high = (bounds.height.round() as u32).clamp(1, 4096);
    let cover = glass_cover(Size::new(wide as f32, high as f32), window);
    let r = radius.min(bounds.width / 2.0).min(bounds.height / 2.0).max(0.0);
    let along = |count: u32, length: f32, start: f32, origin: f32, span: f32, size: u32| -> Vec<(usize, usize, f32, f32)> {
        (0..count)
            .map(|at| {
                let local = (at as f32 + 0.5) * length / count as f32;
                let source = ((start + local - origin) / span.max(1.0) * size as f32 - 0.5).clamp(0.0, size as f32 - 1.0);
                let low = source.floor() as usize;
                (low, (low + 1).min(size as usize - 1), source - low as f32, local.min(length - local))
            })
            .collect()
    };
    let columns = along(out_wide, bounds.width, bounds.x, cover.x, cover.width, wide);
    let rows = along(out_high, bounds.height, bounds.y, cover.y, cover.height, high);
    let mut out = Vec::with_capacity(out_wide as usize * out_high as usize * 4);
    let line = wide as usize * 4;
    for (top, bottom, down, near_y) in &rows {
        for (left, right, across, near_x) in &columns {
            for channel in 0..3 {
                let a = pixels[top * line + left * 4 + channel] as f32;
                let b = pixels[top * line + right * 4 + channel] as f32;
                let c = pixels[bottom * line + left * 4 + channel] as f32;
                let d = pixels[bottom * line + right * 4 + channel] as f32;
                let upper = a + (b - a) * across;
                let lower = c + (d - c) * across;
                let seen = upper + (lower - upper) * down;
                out.push((seen * (1.0 - depth) + tint[channel] * 255.0 * depth).round().clamp(0.0, 255.0) as u8);
            }
            let distance = if *near_x < r && *near_y < r {
                r - (r - near_x).hypot(r - near_y)
            } else {
                near_x.min(*near_y)
            };
            let inside = (distance + 0.5).clamp(0.0, 1.0);
            out.push((inside * 255.0).round() as u8);
        }
    }
    Some((out_wide, out_high, out))
}

type GlassCut = (iced::advanced::image::Id, [i32; 11]);

fn glass_cut(picture: &image::Handle, bounds: Rectangle, window: Size, radius: f32, tint: [f32; 3], depth: f32) -> Option<image::Handle> {
    static KEPT: std::sync::Mutex<Vec<(GlassCut, image::Handle)>> = std::sync::Mutex::new(Vec::new());
    let half = |value: f32| (value * 2.0).round() as i32;
    let key: GlassCut = (picture.id(), [half(bounds.x), half(bounds.y), half(bounds.width), half(bounds.height), half(window.width), half(window.height), half(radius), half(tint[0] * 500.0), half(tint[1] * 500.0), half(tint[2] * 500.0), half(depth * 500.0)]);
    let mut kept = KEPT.lock().ok()?;
    if let Some((_, made)) = kept.iter().find(|(other, _)| *other == key) {
        return Some(made.clone());
    }
    let image::Handle::Rgba { width, height, pixels, .. } = picture else {
        return None;
    };
    let (wide, high, cut) = glass_piece(pixels, *width, *height, bounds, window, radius, tint, depth)?;
    let made = image::Handle::from_rgba(wide, high, cut);
    if kept.len() >= 24 {
        kept.remove(0);
    }
    kept.push((key, made.clone()));
    Some(made)
}

pub fn glass_cover(picture: Size, window: Size) -> Rectangle {
    let scale = (window.width / picture.width.max(1.0)).max(window.height / picture.height.max(1.0));
    let size = Size::new(picture.width * scale, picture.height * scale);
    Rectangle::new(Point::new((window.width - size.width) / 2.0, (window.height - size.height) / 2.0), size)
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for Glass<'_, Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag { self.content.as_widget().tag() }
    fn state(&self) -> iced::advanced::widget::tree::State { self.content.as_widget().state() }
    fn children(&self) -> Vec<iced::advanced::widget::Tree> { self.content.as_widget().children() }
    fn diff(&self, tree: &mut iced::advanced::widget::Tree) { self.content.as_widget().diff(tree); }
    fn size(&self) -> Size<Length> { self.content.as_widget().size() }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(&mut self, tree: &mut iced::advanced::widget::Tree, event: &iced::Event, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn iced::advanced::Clipboard, shell: &mut iced::advanced::Shell<'_, Message>, viewport: &Rectangle) {
        self.content.as_widget_mut().update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &iced::advanced::widget::Tree, renderer: &mut Renderer, theme: &Theme, style: &iced::advanced::renderer::Style, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        use iced::advanced::image::Renderer as _;
        use iced::advanced::Renderer as _;
        let bounds = layout.bounds();
        let baked = self.picture.as_ref().and_then(|picture| glass_cut(picture, bounds, self.window, self.radius, [self.tint.r, self.tint.g, self.tint.b], self.depth.clamp(0.0, 1.0)));
        let fill = if baked.is_some() { Color::TRANSPARENT } else { self.tint };
        if let Some(piece) = baked {
            renderer.with_layer(bounds, |renderer| {
                renderer.draw_image(
                    iced::advanced::image::Image { handle: piece, filter_method: image::FilterMethod::Linear, rotation: iced::Radians(0.0), border_radius: 0.0.into(), opacity: self.alpha, snap: true },
                    bounds,
                    bounds,
                );
            });
        }
        renderer.with_layer(bounds, |renderer| {
            if fill.a > 0.0 || self.edge.a > 0.0 {
                renderer.fill_quad(
                    iced::advanced::renderer::Quad { bounds, border: theme::edge(self.edge, 1.0, self.radius), ..iced::advanced::renderer::Quad::default() },
                    fill,
                );
            }
            self.content.as_widget().draw(tree, renderer, theme, style, layout, cursor, viewport);
        });
    }

    fn overlay<'b>(&'b mut self, tree: &'b mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'b>, renderer: &Renderer, viewport: &Rectangle, translation: iced::Vector) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod glass_tests {
    use super::*;
    use iced::widget::Space;

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn panels_keep_their_fill_at_the_edge_and_draw_coloured_borders() {
        use iced::Background;

        let fill = Color::from_rgb(0.65, 0.36, 0.25);
        let gradient = iced::gradient::Linear::new(0.0).add_stop(0.0, fill).add_stop(1.0, fill);
        let panel = |background, edge| {
            container(Space::new().width(56).height(48)).style(move |_| container::Style {
                background: Some(background),
                border: iced::Border { color: edge, width: 3.0, radius: 12.0.into() },
                ..container::Style::default()
            })
        };
        let size = Size::new(264.0, 64.0);
        let white = image::Handle::from_rgba(8, 8, vec![255; 8 * 8 * 4]);
        let page: Element<'_, ()> = container(iced::widget::row![
            panel(Background::Color(fill), Color::TRANSPARENT),
            panel(Background::Gradient(gradient.into()), Color::TRANSPARENT),
            panel(Background::Color(fill), theme::ACCENT),
            glass(Space::new().width(56).height(48), Some(white), size),
        ].spacing(8)).padding(8).style(|_| container::Style {
            background: Some(Background::Color(theme::GROUND)),
            ..container::Style::default()
        }).into();
        let mut screen = iced_test::Simulator::with_size(crate::settings(), size, page);
        let directory = tempfile::tempdir().expect("a folder for the panel snapshot");
        let shot = screen.snapshot(&theme::theme()).expect("a GPU snapshot");
        let file = crate::gallery::write_snapshot(&shot, &directory.path().join("panels")).expect("the panel snapshot");
        let picture = ::image::open(file).expect("the panel pixels").to_rgba8();
        let scale = picture.width() / size.width as u32;
        let at = |x, y| *picture.get_pixel(x * scale, y * scale);
        for left in [8, 72, 200] {
            let centre = at(left + 8, 32);
            let edge = at(left + 1, 32);
            assert!(edge.0.into_iter().zip(centre.0).all(|(a, b)| a.abs_diff(b) <= 1), "panel at {left} has a rim: {edge:?} over {centre:?}");
            assert_ne!(at(left, 8), centre, "panel at {left} lost its rounded corner");
        }
        assert_ne!(at(137, 32), at(144, 32), "the coloured border is still visible");
    }

    #[test]
    fn the_picture_in_a_glass_panel_is_cut_to_its_rounded_shape_and_taken_from_where_the_panel_stands() {
        let (wide, high) = (96u32, 60u32);
        let mut pixels = Vec::with_capacity((wide * high * 4) as usize);
        for _ in 0..high {
            for x in 0..wide {
                pixels.extend_from_slice(if x < wide / 2 { &[200, 20, 20, 255] } else { &[20, 20, 200, 255] });
            }
        }
        let window = Size::new(1280.0, 800.0);
        let at = |cut: &(u32, u32, Vec<u8>), x: u32, y: u32| -> [u8; 4] {
            let from = ((y * cut.0 + x) * 4) as usize;
            [cut.2[from], cut.2[from + 1], cut.2[from + 2], cut.2[from + 3]]
        };
        let left = glass_piece(&pixels, wide, high, Rectangle::new(Point::new(40.0, 84.0), Size::new(420.0, 200.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!((left.0, left.1, left.2.len()), (420, 200, 420 * 200 * 4), "one picture point for each point of the panel");
        for corner in [(0, 0), (419, 0), (0, 199), (419, 199)] {
            assert_eq!(at(&left, corner.0, corner.1)[3], 0, "the very corner at {corner:?} is outside the rounded shape");
        }
        for inside in [(210, 1), (1, 100), (418, 100), (210, 198), (18, 18), (401, 181), (6, 6)] {
            assert_eq!(at(&left, inside.0, inside.1)[3], 255, "{inside:?} is inside the rounded shape");
        }
        let edge = at(&left, 5, 5);
        assert!(edge[3] > 0 && edge[3] < 255 && edge[0] > 150, "the edge of the corner is soft and keeps its colour: {edge:?}");
        assert_eq!((at(&left, 4, 4)[3], at(&left, 210, 0)[3], at(&left, 419, 100)[3]), (0, 255, 255), "the straight sides keep their fill and the corners stay rounded");
        assert!(at(&left, 210, 100)[0] > 150 && at(&left, 210, 100)[2] < 60, "a panel on the left shows the left of the scene");
        let right = glass_piece(&pixels, wide, high, Rectangle::new(Point::new(820.0, 84.0), Size::new(420.0, 200.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).unwrap();
        assert!(at(&right, 210, 100)[2] > 150 && at(&right, 210, 100)[0] < 60, "a panel on the right shows the right of the scene");
        let across = glass_piece(&pixels, wide, high, Rectangle::new(Point::new(430.0, 84.0), Size::new(420.0, 200.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).unwrap();
        assert!(at(&across, 40, 100)[0] > 150 && at(&across, 380, 100)[2] > 150, "a panel over the middle shows both");
        let small = glass_piece(&pixels, wide, high, Rectangle::new(Point::ORIGIN, Size::new(20.0, 10.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).unwrap();
        assert_eq!((small.0, small.1), (20, 10));
        assert_eq!(at(&small, 10, 5)[3], 255, "a panel smaller than its rounding still has a middle");
        assert!(glass_piece(&pixels, wide, high, Rectangle::new(Point::ORIGIN, Size::new(0.0, 10.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).is_none());
        assert!(glass_piece(&pixels[..16], wide, high, Rectangle::new(Point::ORIGIN, Size::new(20.0, 10.0)), window, 18.0, [0.0, 0.0, 0.0], 0.0).is_none());
        let dark = glass_piece(&pixels, wide, high, Rectangle::new(Point::new(40.0, 84.0), Size::new(420.0, 200.0)), window, 18.0, [0.086, 0.039, 0.059], 0.74).unwrap();
        let seen = at(&dark, 210, 100);
        assert!(seen[0] > 55 && seen[0] < 80 && seen[2] < 30 && seen[3] == 255, "the dark tint is mixed into the picture itself, so no renderer can lighten it: {seen:?}");
        let cover = glass_cover(Size::new(96.0, 54.0), Size::new(1280.0, 800.0));
        assert!(cover.width >= 1280.0 && cover.height >= 800.0 && cover.x <= 0.0 && cover.y <= 0.0, "the picture covers the window like the scene behind it");
        let _ = Space::new();
    }
}
