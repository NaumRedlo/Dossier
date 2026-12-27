use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use iced::widget::image;
use iced::{mouse, Background, Border, Color, Element, Length, Point, Radians, Rectangle, Renderer, Shadow, Size, Theme, Vector};

use super::style;

const TILE_TEX_W: u32 = 296;
const TILE_TEX_H: u32 = 168;
const TILE_TEX_RADIUS: f32 = 20.0;
const TILE_CACHE_CAP: usize = 96;

fn tile_cache() -> &'static Mutex<HashMap<iced::advanced::image::Id, image::Handle>> {
    static CACHE: OnceLock<Mutex<HashMap<iced::advanced::image::Id, image::Handle>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

fn rounded_tile(handle: &image::Handle) -> Option<image::Handle> {
    let id = handle.id();
    {
        let cache = tile_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(found) = cache.get(&id) {
            return Some(found.clone());
        }
    }
    let mut img = crate::ui::media::cover_rgba(handle, TILE_TEX_W, TILE_TEX_H)?;
    let (w, h) = (TILE_TEX_W as f32, TILE_TEX_H as f32);
    let r = TILE_TEX_RADIUS;
    let raw = img.as_mut();
    for y in 0..TILE_TEX_H {
        let py = y as f32 + 0.5;
        let near_y = py.min(h - py) - 1.0;
        let row = (y * TILE_TEX_W) as usize;
        for x in 0..TILE_TEX_W {
            let px = x as f32 + 0.5;
            let near_x = px.min(w - px) - 1.0;
            let dist = if near_x < r && near_y < r {
                r - (r - near_x).hypot(r - near_y)
            } else {
                near_x.min(near_y)
            };
            let mask = (dist + 0.5).clamp(0.0, 1.0);
            let i = (row + x as usize) * 4;
            raw[i] = ((raw[i] as u32 * 82) / 100) as u8;
            raw[i + 1] = ((raw[i + 1] as u32 * 82) / 100) as u8;
            raw[i + 2] = ((raw[i + 2] as u32 * 82) / 100) as u8;
            raw[i + 3] = ((raw[i + 3] as f32) * mask).round() as u8;
        }
    }
    let rounded = image::Handle::from_rgba(TILE_TEX_W, TILE_TEX_H, img.into_raw());
    let mut cache = tile_cache().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if cache.len() >= TILE_CACHE_CAP {
        let keys: Vec<iced::advanced::image::Id> = cache.keys().copied().take(TILE_CACHE_CAP / 2).collect();
        for key in keys {
            cache.remove(&key);
        }
    }
    cache.insert(id, rounded.clone());
    Some(rounded)
}

struct HeroPanel<'a, Message> {
    content: Element<'a, Message>,
    handles: Vec<image::Handle>,
    elapsed: f32,
    radius: f32,
    alpha: f32,
    card_bg: Color,
    card_solid: Color,
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for HeroPanel<'_, Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget_mut()
            .update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::image::Renderer as _;
        use iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        let Some(visible) = bounds.intersection(viewport) else {
            return;
        };
        let k = self.alpha;
        if k > 0.001 {
            // Base card surface + shadow
            renderer.fill_quad(
                iced::advanced::renderer::Quad {
                    bounds,
                    border: Border { radius: self.radius.into(), ..Default::default() },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.24 * k),
                        offset: Vector::new(0.0, 10.0),
                        blur_radius: 26.0,
                    },
                    ..Default::default()
                },
                Background::Color(self.card_bg),
            );

            // Infinite tilted map covers behind the dark gradient veil
            if !self.handles.is_empty() && bounds.width > 32.0 && bounds.height > 32.0 {
                let inset = 8.0_f32;
                let clip = Rectangle::new(
                    Point::new(bounds.x + inset, bounds.y + inset),
                    Size::new(
                        (bounds.width - inset * 2.0).max(1.0),
                        (bounds.height - inset * 2.0).max(1.0),
                    ),
                );
                let angle = -14.0_f32.to_radians();
                let cos_a = angle.cos();
                let sin_a = angle.sin();
                let cx = bounds.x + bounds.width * 0.64;
                let cy = bounds.y + bounds.height * 0.50;

                let tile_w = 148.0_f32;
                let tile_h = 84.0_f32;
                let gap = 10.0_f32;
                let step_x = tile_w + gap;
                let step_y = tile_h + gap;
                let speeds = [14.0_f32, -10.5, 16.5];
                let n = self.handles.len();
                let cycle_items = n.max(6);
                let cycle_w = cycle_items as f32 * step_x;
                let span_left = -(bounds.width * 0.85) - step_x;
                let span_right = bounds.width * 0.65 + step_x;

                if let Some(tile_clip) = clip.intersection(viewport) {
                    renderer.with_layer(tile_clip, |renderer| {
                        for (lane, speed) in speeds.iter().enumerate() {
                            let ly = (lane as f32 - 1.0) * step_y;
                            let offset = (self.elapsed * *speed).rem_euclid(cycle_w);
                            let start_idx = ((span_left - offset) / step_x).floor() as isize;
                            let end_idx = ((span_right - offset) / step_x).ceil() as isize;

                            for i in start_idx..=end_idx {
                                let lx = i as f32 * step_x + offset;
                                let wx = cx + lx * cos_a - ly * sin_a;
                                let wy = cy + lx * sin_a + ly * cos_a;
                                let tile_bounds = Rectangle::new(
                                    Point::new(wx - tile_w * 0.5, wy - tile_h * 0.5),
                                    Size::new(tile_w, tile_h),
                                );
                                let pick = (i.rem_euclid(cycle_items as isize) as usize + lane * 3) % n;
                                renderer.draw_image(
                                    iced::advanced::image::Image {
                                        handle: self.handles[pick].clone(),
                                        filter_method: image::FilterMethod::Linear,
                                        rotation: Radians(angle),
                                        border_radius: 8.0.into(),
                                        opacity: 0.72 * k,
                                        snap: false,
                                    },
                                    tile_bounds,
                                    tile_clip,
                                );
                            }
                        }
                    });
                }

                // Horizontal + vertical dark veils so edges melt seamlessly into the rounded card
                let solid = self.card_solid;
                let horiz = iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                    .add_stop(0.0, Color { a: 1.0 * k, ..solid })
                    .add_stop(0.30, Color { a: 0.96 * k, ..solid })
                    .add_stop(0.56, Color { a: 0.80 * k, ..solid })
                    .add_stop(0.82, Color { a: 0.64 * k, ..solid })
                    .add_stop(0.95, Color { a: 0.90 * k, ..solid })
                    .add_stop(1.0, Color { a: 1.0 * k, ..solid });
                let vert = iced::gradient::Linear::new(Radians(std::f32::consts::PI))
                    .add_stop(0.0, Color { a: 1.0 * k, ..solid })
                    .add_stop(0.14, Color { a: 0.24 * k, ..solid })
                    .add_stop(0.50, Color { a: 0.06 * k, ..solid })
                    .add_stop(0.86, Color { a: 0.28 * k, ..solid })
                    .add_stop(1.0, Color { a: 1.0 * k, ..solid });

                let quad = iced::advanced::renderer::Quad {
                    bounds,
                    border: Border { radius: self.radius.into(), ..Default::default() },
                    ..Default::default()
                };
                let rim = iced::advanced::renderer::Quad {
                    bounds,
                    border: Border {
                        color: Color { a: k, ..solid },
                        width: 2.0,
                        radius: self.radius.into(),
                    },
                    ..Default::default()
                };
                renderer.with_layer(visible, |renderer| {
                    renderer.fill_quad(quad, Background::Gradient(iced::Gradient::Linear(horiz)));
                    renderer.fill_quad(quad, Background::Gradient(iced::Gradient::Linear(vert)));
                    renderer.fill_quad(rim, Background::Color(Color::TRANSPARENT));
                });
                renderer.with_layer(visible, |renderer| {
                    self.content
                        .as_widget()
                        .draw(tree, renderer, theme, style, layout, cursor, viewport);
                });
                return;
            }
        }

        // Foreground UI strictly on top when there are no covers
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

pub fn panel<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    hashes: &[&str],
    thumbs: &'a HashMap<String, image::Handle>,
    elapsed: f32,
    radius: f32,
    k: f32,
) -> Element<'a, M> {
    let mut handles: Vec<image::Handle> = Vec::new();
    let mut seen_ids = std::collections::HashSet::new();
    for hash in hashes {
        if let Some(raw) = thumbs.get(*hash) {
            if seen_ids.insert(raw.id()) {
                if let Some(tile) = rounded_tile(raw) {
                    handles.push(tile);
                    if handles.len() >= 18 {
                        break;
                    }
                }
            }
        }
    }
    Element::new(HeroPanel {
        content: content.into(),
        handles,
        elapsed,
        radius,
        alpha: k,
        card_bg: style::card_bg(k),
        card_solid: style::card_solid_rgb(),
    })
}

struct BackdropHero<'a, Message> {
    content: Element<'a, Message>,
    handle: image::Handle,
    dim: u8,
    radius: f32,
    alpha: f32,
    card_bg: Color,
    card_solid: Color,
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for BackdropHero<'_, Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        renderer: &Renderer,
        limits: &iced::advanced::layout::Limits,
    ) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn iced::advanced::widget::Operation,
    ) {
        self.content.as_widget_mut().operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut iced::advanced::widget::Tree,
        event: &iced::Event,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn iced::advanced::Clipboard,
        shell: &mut iced::advanced::Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget_mut()
            .update(tree, event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(
        &self,
        tree: &iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &iced::advanced::widget::Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &iced::advanced::renderer::Style,
        layout: iced::advanced::Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::image::Renderer as _;
        use iced::advanced::Renderer as _;

        let bounds = layout.bounds();
        let Some(visible) = bounds.intersection(viewport) else {
            return;
        };
        let k = self.alpha;
        if k > 0.001 {
            renderer.fill_quad(
                iced::advanced::renderer::Quad {
                    bounds,
                    border: Border { radius: self.radius.into(), ..Default::default() },
                    shadow: Shadow {
                        color: Color::from_rgba(0.0, 0.0, 0.0, 0.24 * k),
                        offset: Vector::new(0.0, 10.0),
                        blur_radius: 26.0,
                    },
                    ..Default::default()
                },
                Background::Color(self.card_bg),
            );

            // Cover-fit image rectangle inset inside rounded card bounds so bright
            // image pixels never bleed past the rounded anti-aliased edge.
            let inset = 2.0_f32;
            let inner = Rectangle::new(
                Point::new(bounds.x + inset, bounds.y + inset),
                Size::new((bounds.width - inset * 2.0).max(1.0), (bounds.height - inset * 2.0).max(1.0)),
            );
            let inner_r = (self.radius - inset).max(0.0);
            let img_size = renderer.measure_image(&self.handle).unwrap_or(Size::new(16, 9));
            let iw = (img_size.width as f32).max(1.0);
            let ih = (img_size.height as f32).max(1.0);
            let scale = (inner.width / iw).max(inner.height / ih);
            let dw = iw * scale;
            let dh = ih * scale;
            let draw_bounds = Rectangle::new(
                Point::new(inner.x + (inner.width - dw) * 0.5, inner.y + (inner.height - dh) * 0.5),
                Size::new(dw, dh),
            );

            if let Some(inner_vis) = inner.intersection(viewport) {
                renderer.with_layer(inner_vis, |renderer| {
                    renderer.draw_image(
                        iced::advanced::image::Image {
                            handle: self.handle.clone(),
                            filter_method: image::FilterMethod::Linear,
                            rotation: Radians(0.0),
                            border_radius: inner_r.into(),
                            opacity: k,
                            snap: false,
                        },
                        draw_bounds,
                        inner_vis,
                    );
                });
            }

            let dim_f = ((self.dim as f32 / 100.0) * 0.65 + 0.30).clamp(0.62, 0.94);
            let solid = self.card_solid;
            let horiz = iced::gradient::Linear::new(Radians(std::f32::consts::FRAC_PI_2))
                .add_stop(0.0, Color { a: (dim_f + 0.28).min(0.98) * k, ..solid })
                .add_stop(0.45, Color { a: (dim_f + 0.14).min(0.92) * k, ..solid })
                .add_stop(0.80, Color { a: (dim_f - 0.04).max(0.56) * k, ..solid })
                .add_stop(0.95, Color { a: (dim_f + 0.16).min(0.92) * k, ..solid })
                .add_stop(1.0, Color { a: 0.98 * k, ..solid });
            let vert = iced::gradient::Linear::new(Radians(std::f32::consts::PI))
                .add_stop(0.0, Color { a: 0.78 * k, ..solid })
                .add_stop(0.22, Color { a: 0.24 * k, ..solid })
                .add_stop(0.62, Color { a: 0.18 * k, ..solid })
                .add_stop(0.86, Color { a: 0.58 * k, ..solid })
                .add_stop(1.0, Color { a: 0.94 * k, ..solid });
            let quad = iced::advanced::renderer::Quad {
                bounds,
                border: Border { radius: self.radius.into(), ..Default::default() },
                ..Default::default()
            };
            let rim = iced::advanced::renderer::Quad {
                bounds,
                border: Border {
                    color: Color { a: k, ..solid },
                    width: 2.5,
                    radius: self.radius.into(),
                },
                ..Default::default()
            };
            renderer.with_layer(visible, |renderer| {
                renderer.fill_quad(quad, Background::Gradient(iced::Gradient::Linear(horiz)));
                renderer.fill_quad(quad, Background::Gradient(iced::Gradient::Linear(vert)));
                renderer.fill_quad(rim, Background::Color(Color::TRANSPARENT));
            });
            renderer.with_layer(visible, |renderer| {
                self.content
                    .as_widget()
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            });
            return;
        }

        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

pub fn backdrop_panel<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    handle: image::Handle,
    dim: u8,
    radius: f32,
    k: f32,
) -> Element<'a, M> {
    Element::new(BackdropHero {
        content: content.into(),
        handle,
        dim,
        radius,
        alpha: k,
        card_bg: style::card_bg(k),
        card_solid: style::card_solid_rgb(),
    })
}
