//! Text shaping shared by repeated labels, measurements and marquees.
//! Colours are applied at draw time, so fading a page never reshapes its text.
use super::Paragraph;
use iced::advanced::graphics::text::{font_system, Version};
use iced::advanced::text::{Paragraph as _, Text};
use iced::advanced::{layout, renderer, widget::{self, tree, Tree}, Layout, Widget};
use iced::widget::text;
use iced::{mouse, Color, Element, Font, Length, Pixels, Rectangle, Renderer, Size, Theme};
use std::borrow::Cow;
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

const SLOTS: usize = 512;
const WAYS: usize = 4;
const MAX_BYTES: usize = 256;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Measure,
    Single,
    Wrapped,
}

#[derive(Clone, Copy, PartialEq)]
struct Style {
    font: Font,
    size: f32,
    bounds: Size,
    kind: Kind,
    version: Version,
}

impl Style {
    fn shape(self, words: &str) -> Paragraph {
        Paragraph::with_text(Text {
            content: words,
            bounds: self.bounds,
            size: Pixels(self.size),
            line_height: text::LineHeight::default(),
            font: self.font,
            align_x: if self.kind == Kind::Measure { text::Alignment::Left } else { text::Alignment::Default },
            align_y: iced::alignment::Vertical::Top,
            shaping: text::Shaping::default(),
            wrapping: if self.kind == Kind::Wrapped { text::Wrapping::default() } else { text::Wrapping::None },
        })
    }
}

struct Label {
    words: Box<str>,
    style: Style,
    paragraph: Paragraph,
}

thread_local! {
    // Bounded per UI thread. Nearby slots absorb hash collisions without a
    // global eviction scan. Always check the full key, including loaded fonts.
    static LABELS: RefCell<Vec<Option<Rc<Label>>>> = RefCell::new(vec![None; SLOTS]);
}

pub(super) fn version() -> Version {
    font_system().read().expect("font system").version()
}

fn cached(words: &str, style: Style) -> Rc<Label> {
    let shape = || Rc::new(Label { words: words.into(), style, paragraph: style.shape(words) });
    if words.len() > MAX_BYTES {
        return shape();
    }
    let mut hash = DefaultHasher::new();
    (words, style.font, style.size.to_bits(), style.kind,
        style.bounds.width.to_bits(), style.bounds.height.to_bits()).hash(&mut hash);
    let start = hash.finish() as usize % (SLOTS / WAYS) * WAYS;
    LABELS.with_borrow_mut(|labels| {
        let bucket = &mut labels[start..start + WAYS];
        let slot = bucket.iter().position(|entry| entry.as_ref().is_some_and(|label|
            label.style == style && &*label.words == words));
        if let Some(i) = slot {
            bucket[..=i].rotate_right(1);
        } else {
            bucket.rotate_right(1);
            bucket[0] = Some(shape());
        }
        Rc::clone(bucket[0].as_ref().unwrap())
    })
}

fn style(font: Font, size: f32, version: Version) -> Style {
    Style { font, size, bounds: Size::INFINITE, kind: Kind::Measure, version }
}

pub(super) fn line(words: &str, font: Font, size: f32, version: Version) -> Paragraph {
    let style = style(font, size, version);
    if words.len() > MAX_BYTES { return style.shape(words); }
    cached(words, style).paragraph.clone()
}

struct Caption<'a> {
    words: Cow<'a, str>,
    font: Font,
    size: f32,
    kind: Kind,
    colour: Color,
}

pub(crate) fn single<'a, M: 'a>(words: impl Into<Cow<'a, str>>, font: Font, size: f32, colour: Color) -> Element<'a, M> {
    Element::new(Caption { words: words.into(), font, size, kind: Kind::Single, colour: super::faded(colour) })
}

pub(crate) fn wrapped<'a, M: 'a>(words: impl Into<Cow<'a, str>>, font: Font, size: f32, colour: Color) -> Element<'a, M> {
    Element::new(Caption { words: words.into(), font, size, kind: Kind::Wrapped, colour: super::faded(colour) })
}

type Held = Option<Rc<Label>>;

impl<M> Widget<M, Theme, Renderer> for Caption<'_> {
    fn tag(&self) -> tree::Tag { tree::Tag::of::<Held>() }
    fn state(&self) -> tree::State { tree::State::new(Held::None) }
    fn size(&self) -> Size<Length> { Size::new(Length::Shrink, Length::Shrink) }

    fn layout(&mut self, tree: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
        let held = tree.state.downcast_mut::<Held>();
        layout::sized(limits, Length::Shrink, Length::Shrink, |limits| {
            let style = Style {
                font: self.font, size: self.size, kind: self.kind,
                bounds: limits.max(), version: version(),
            };
            if let Some(label) = held.as_ref() {
                if label.style == style && &*label.words == self.words.as_ref() {
                    return label.paragraph.min_bounds();
                }
            }
            held.insert(cached(&self.words, style)).paragraph.min_bounds()
        })
    }

    fn operate(&mut self, _: &mut Tree, layout: Layout<'_>, _: &Renderer, operation: &mut dyn widget::Operation) {
        operation.text(None, layout.bounds(), &self.words);
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, _: &Theme, style: &renderer::Style,
        layout: Layout<'_>, _: mouse::Cursor, viewport: &Rectangle) {
        if let Some(label) = tree.state.downcast_ref::<Held>() {
            text::draw(renderer, style, layout.bounds(), &label.paragraph,
                text::Style { color: Some(self.colour) }, viewport);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    #[test]
    fn repeated_labels_share_shaping_and_respect_text_font_and_size() {
        let version = version();
        let first = line("Досьер", theme::SANS, 14., version);
        let second = line("Досьер", theme::SANS, 14., version);
        assert!(std::ptr::eq(first.buffer(), second.buffer()));
        for (text, font, size) in [
            ("Dossier", theme::SANS, 14.),
            ("Досьер", theme::MONO_BOLD, 14.),
            ("Досьер", theme::SANS, 18.),
        ] {
            let altered = line(text, font, size, version);
            assert!(!std::ptr::eq(first.buffer(), altered.buffer()));
            assert_eq!(altered.min_bounds(), style(font, size, version).shape(text).min_bounds());
        }
    }

    #[test]
    fn oversized_text_bypasses_the_cache_and_collisions_do_not_reuse_the_wrong_label() {
        let version = version();
        let text = "x".repeat(MAX_BYTES + 1);
        let get = |text: &str| line(text, Font::DEFAULT, 13., version);
        let one = get(&text);
        assert!(!std::ptr::eq(one.buffer(), get(&text).buffer()));
        for n in 0..(SLOTS * 2) {
            let words = format!("player {n}");
            let label = get(&words);
            assert_eq!(label.buffer().lines[0].text(), words);
        }
        LABELS.with_borrow(|labels| assert_eq!(labels.len(), SLOTS));
    }

    #[test]
    fn a_mounted_label_keeps_its_layout_across_evictions_but_not_width_changes() {
        let words = "Победа в рейтинговой дуэли";
        let style = Style {
            bounds: Size::new(110., 250.),
            kind: Kind::Wrapped,
            ..style(theme::SANS, 13., version())
        };
        let first = cached(words, style);
        assert!(Rc::ptr_eq(&first, &cached(words, style)));
        let wide = cached(words, Style { bounds: Size::new(480., 250.), ..style });
        assert!(first.paragraph.min_height() > wide.paragraph.min_height());
        let line = cached(words, Style { kind: Kind::Single, ..style });
        assert!(line.paragraph.min_width() > first.paragraph.min_width());
        LABELS.with_borrow_mut(|labels| labels.fill(None));
        assert!(!Rc::ptr_eq(&first, &cached(words, style)));
        assert_eq!(first.paragraph.min_bounds(), style.shape(words).min_bounds());
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn cached_captions_match_iced_layout_and_pixels_during_resize_and_fade() {
        use iced::advanced::{Renderer as _, renderer::Headless};
        let mut renderer = iced_test::futures::futures::executor::block_on(
            <Renderer as Headless>::new(theme::SANS, Pixels(14.), Some("wgpu")),
        ).unwrap();
        let style = renderer::Style { text_color: Color::WHITE };
        let theme = theme::theme();
        let mut mounted = Tree::empty();
        for (width, scale, alpha, words, wrap) in [
            (91., 2., 1., "Победа в рейтинговой дуэли", true),
            (288., 1., 0.45, "Победа в рейтинговой дуэли", true),
            (91., 1.5, 0.55, "Победа в рейтинговой дуэли", false),
            (91., 2., 1., "A different title", false),
            (91., 2., 1., "Победа в рейтинговой дуэли", true),
        ] {
            let size = Size::new(width, 120.);
            let viewport = Rectangle::with_size(size);
            let limits = layout::Limits::new(Size::ZERO, size);
            let mut capture = |mut el: Element<'_, ()>, tree: &mut Tree| {
                tree.diff(&el);
                let node = el.as_widget_mut().layout(tree, &renderer, &limits);
                renderer.reset(viewport);
                el.as_widget().draw(tree, &mut renderer, &theme, &style, Layout::new(&node),
                    mouse::Cursor::Unavailable, &viewport);
                let image = Headless::screenshot(&mut renderer,
                    Size::new((width * scale) as u32, (size.height * scale) as u32), scale, Color::BLACK);
                (node.size(), image)
            };
            let (reference, test) = super::super::fading(alpha, || {
                let normal = iced::widget::text(words).font(theme::SANS).size(14.)
                    .color(super::super::faded(theme::INK))
                    .wrapping(if wrap { text::Wrapping::default() } else { text::Wrapping::None });
                let label = if wrap { wrapped(words, theme::SANS, 14., theme::INK) }
                    else { single(words, theme::SANS, 14., theme::INK) };
                (normal.into(), label)
            });
            let (expected, pixels) = capture(reference, &mut Tree::empty());
            let (actual, result) = capture(test, &mut mounted);
            assert_eq!(actual, expected);
            assert!(pixels.chunks_exact(4).any(|px| px[0] > 0));
            assert!(pixels == result, "pixels differ at width {width}, scale {scale}, wrap {wrap}");
        }
    }
}
