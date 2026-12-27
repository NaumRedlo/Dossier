//! Overlay, popover, interaction-gating, hover-glow, tooltip, and bounds-tracking widgets.
use std::collections::{HashMap, VecDeque};

use crate::button;
use iced::widget::{container, row};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use super::fade::{elapsed, fade, toward};
use crate::theme;

const NOTED_CAP: usize = 256;

#[derive(Default)]
struct NotedCache {
    bounds: HashMap<u64, Rectangle>,
    order: VecDeque<u64>,
}

impl NotedCache {
    fn insert(&mut self, key: u64, rect: Rectangle) {
        if let Some(slot) = self.bounds.get_mut(&key) {
            *slot = rect;
            return;
        }
        while self.bounds.len() >= NOTED_CAP {
            if let Some(old) = self.order.pop_front() {
                self.bounds.remove(&old);
            } else {
                break;
            }
        }
        self.bounds.insert(key, rect);
        self.order.push_back(key);
    }

    fn get(&self, key: u64) -> Option<Rectangle> {
        self.bounds.get(&key).copied()
    }

    fn clear(&mut self) {
        self.bounds.clear();
        self.order.clear();
    }
}

thread_local! {
    static PRESSED: std::cell::Cell<Option<(Rectangle, Point)>> = const { std::cell::Cell::new(None) };
    static NOTED: std::cell::RefCell<NotedCache> = std::cell::RefCell::new(NotedCache::default());
}

pub fn forget_noted() {
    NOTED.with(|noted| noted.borrow_mut().clear());
}

pub fn noted_place(key: u64) -> Option<Rectangle> {
    NOTED.with(|noted| noted.borrow().get(key))
}

pub fn noted<'a, Message: 'a>(key: u64, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Noted { key, content: content.into() })
}

struct Noted<'a, Message> {
    key: u64,
    content: Element<'a, Message>,
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for Noted<'_, Message> {
    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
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
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
    }

    fn draw(&self, tree: &iced::advanced::widget::Tree, renderer: &mut Renderer, theme: &Theme, style: &iced::advanced::renderer::Style, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        NOTED.with(|noted| noted.borrow_mut().insert(self.key, layout.bounds()));
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

pub struct Inert<'a, Message> {
    content: Element<'a, Message>,
    still: bool,
}

pub fn inert<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, still: bool) -> Element<'a, Message> {
    Element::new(Inert { content: content.into(), still })
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for Inert<'_, Message> {
    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        if !self.still {
            self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
        }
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
        if !self.still || matches!(event, iced::Event::Window(_)) {
            let cursor = if self.still { mouse::Cursor::Unavailable } else { cursor };
            self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        }
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        if self.still {
            return mouse::Interaction::None;
        }
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        let cursor = if self.still { mouse::Cursor::Unavailable } else { cursor };
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        if self.still {
            return None;
        }
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

pub struct Under<'a, Message> {
    anchor: Element<'a, Message>,
    sheet: Option<Element<'a, Message>>,
    gap: f32,
    lean: Lean,
    dismiss: Option<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lean {
    Left(f32),
    Right,
}

pub fn under<'a, Message: Clone + 'a>(anchor: impl Into<Element<'a, Message>>, sheet: Option<Element<'a, Message>>, dismiss: Message) -> Element<'a, Message> {
    Element::new(Under { anchor: anchor.into(), sheet, gap: 6.0, lean: Lean::Left(0.0), dismiss: Some(dismiss) })
}

pub fn under_leaning<'a, Message: Clone + 'a>(anchor: impl Into<Element<'a, Message>>, sheet: Option<Element<'a, Message>>, dismiss: Message, lean: Lean, gap: f32) -> Element<'a, Message> {
    Element::new(Under { anchor: anchor.into(), sheet, gap, lean, dismiss: Some(dismiss) })
}

pub fn under_staying<'a, Message: Clone + 'a>(anchor: impl Into<Element<'a, Message>>, sheet: Option<Element<'a, Message>>, lean: Lean, gap: f32) -> Element<'a, Message> {
    Element::new(Under { anchor: anchor.into(), sheet, gap, lean, dismiss: None })
}

const UNDER_EDGE: f32 = 8.0;
const DROP_TIME: f32 = 0.18;

#[derive(Debug, Default)]
struct Dropping {
    since: Option<std::time::Instant>,
    shown: Option<f32>,
    was_shut: bool,
}

impl Dropping {
    fn eased(&self) -> f32 {
        let x = self.shown.unwrap_or(1.0).clamp(0.0, 1.0);
        1.0 - (1.0 - x).powi(3)
    }
}

pub(crate) fn under_place(anchor: Rectangle, sheet: Size, window: Size, gap: f32, lean: Lean) -> Point {
    let from = match lean {
        Lean::Left(shift) => anchor.x + shift,
        Lean::Right => anchor.x + anchor.width - sheet.width,
    };
    let x = from.min(window.width - sheet.width - UNDER_EDGE).max(UNDER_EDGE);
    let below = anchor.y + anchor.height + gap;
    let y = if below + sheet.height <= window.height - UNDER_EDGE { below } else { (anchor.y - gap - sheet.height).max(UNDER_EDGE) };
    Point::new(x, y)
}

impl<Message: Clone> iced::advanced::Widget<Message, Theme, Renderer> for Under<'_, Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<Dropping>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(Dropping::default())
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.anchor), self.sheet.as_ref().map_or_else(iced::advanced::widget::Tree::empty, iced::advanced::widget::Tree::new)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        if tree.children.len() != 2 {
            tree.children = self.children();
            return;
        }
        tree.children[0].diff(&self.anchor);
        match &self.sheet {
            Some(sheet) => tree.children[1].diff(sheet),
            None => tree.children[1] = iced::advanced::widget::Tree::empty(),
        }
    }

    fn size(&self) -> Size<Length> {
        self.anchor.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.anchor.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.anchor.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.anchor.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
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
        self.anchor.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.anchor.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        self.anchor.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        let iced::advanced::widget::Tree { state, children, .. } = tree;
        let dropping = state.downcast_mut::<Dropping>();
        let (first, second) = children.split_at_mut(1);
        match self.sheet.as_mut() {
            Some(sheet) => Some(iced::advanced::overlay::Element::new(Box::new(UnderSheet { sheet, tree: &mut second[0], dropping, anchor: layout.bounds() + translation, gap: self.gap, lean: self.lean, dismiss: self.dismiss.clone() }))),
            None => {
                *dropping = Dropping { was_shut: true, ..Dropping::default() };
                self.anchor.as_widget_mut().overlay(&mut first[0], layout, renderer, viewport, translation)
            }
        }
    }
}

struct UnderSheet<'a, 'b, Message> {
    sheet: &'b mut Element<'a, Message>,
    tree: &'b mut iced::advanced::widget::Tree,
    dropping: &'b mut Dropping,
    anchor: Rectangle,
    gap: f32,
    lean: Lean,
    dismiss: Option<Message>,
}

impl<Message: Clone> iced::advanced::Overlay<Message, Theme, Renderer> for UnderSheet<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> iced::advanced::layout::Node {
        let limits = iced::advanced::layout::Limits::new(Size::ZERO, Size::new((bounds.width - 2.0 * UNDER_EDGE).max(0.0), (bounds.height - 2.0 * UNDER_EDGE).max(0.0)));
        let node = self.sheet.as_widget_mut().layout(self.tree, renderer, &limits);
        let at = under_place(self.anchor, node.size(), bounds, self.gap, self.lean);
        node.move_to(at)
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &iced::advanced::renderer::Style, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor) {
        use iced::advanced::Renderer as _;
        let eased = self.dropping.eased();
        if eased >= 0.999 {
            self.sheet.as_widget().draw(self.tree, renderer, theme, style, layout, cursor, &layout.bounds());
            return;
        }
        let bounds = layout.bounds();
        self.sheet.as_widget().draw(self.tree, renderer, theme, style, layout, cursor, &bounds);
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(iced::advanced::renderer::Quad { bounds, border: iced::Border { radius: 14.0.into(), ..iced::Border::default() }, ..iced::advanced::renderer::Quad::default() }, Color { a: 1.0 - eased, ..theme::ground() });
        });
    }

    fn operate(&mut self, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.sheet.as_widget_mut().operate(self.tree, layout, renderer, operation);
    }

    fn update(&mut self, event: &iced::Event, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn iced::advanced::Clipboard, shell: &mut iced::advanced::Shell<'_, Message>) {
        if let (true, iced::Event::Window(iced::window::Event::RedrawRequested(now))) = (self.dropping.was_shut, event) {
            let since = *self.dropping.since.get_or_insert(*now);
            let shown = (now.saturating_duration_since(since).as_secs_f32() / DROP_TIME).min(1.0);
            self.dropping.shown = Some(shown);
            if shown < 1.0 {
                shell.request_redraw();
            }
        }
        let viewport = layout.bounds();
        self.sheet.as_widget_mut().update(self.tree, event, layout, cursor, renderer, clipboard, shell, &viewport);
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                if cursor.is_over(viewport) {
                    shell.capture_event();
                } else if let Some(dismiss) = self.dismiss.clone().filter(|_| !cursor.is_over(self.anchor)) {
                    shell.publish(dismiss);
                    shell.capture_event();
                }
            }
            iced::Event::Mouse(mouse::Event::WheelScrolled { .. }) if cursor.is_over(viewport) => {
                shell.capture_event();
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape),
                ..
            }) => {
                if let Some(dismiss) = self.dismiss.clone() {
                    shell.publish(dismiss);
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer) -> mouse::Interaction {
        let inside = self.sheet.as_widget().mouse_interaction(self.tree, layout, cursor, &layout.bounds(), renderer);
        if inside == mouse::Interaction::None && cursor.is_over(layout.bounds()) { mouse::Interaction::Idle } else { inside }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Glow {
    pub radius: f32,
    pub edge: Color,
    pub wash: Color,
    pub shadow: Color,
    pub scale: f32,
}

impl Glow {
    pub fn card(radius: f32) -> Glow {
        Glow { radius, edge: Color::from_rgba(1.0, 1.0, 1.0, 0.08), wash: Color::TRANSPARENT, shadow: Color::from_rgba(0.0, 0.0, 0.0, 0.45), scale: 1.0 }
    }

    pub fn row(radius: f32) -> Glow {
        Glow { radius, edge: Color::TRANSPARENT, wash: Color::from_rgba(1.0, 1.0, 1.0, 0.035), shadow: Color::TRANSPARENT, scale: 1.0 }
    }

    pub fn tile(radius: f32) -> Glow {
        Glow { radius, edge: Color::from_rgba(1.0, 1.0, 1.0, 0.06), wash: Color::from_rgba(1.0, 1.0, 1.0, 0.025), shadow: Color::TRANSPARENT, scale: 1.0 }
    }

    pub fn edge(mut self, colour: Color) -> Glow {
        self.edge = colour;
        self
    }

    pub fn shadow(mut self, colour: Color) -> Glow {
        self.shadow = colour;
        self
    }

    pub fn scale(mut self, scale: f32) -> Glow {
        self.scale = scale.max(1.0);
        self
    }
}

pub fn calm(style: impl Fn(&Theme, button::Status) -> button::Style + 'static) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| match status {
        button::Status::Hovered | button::Status::Pressed => style(theme, button::Status::Active),
        other => style(theme, other),
    }
}

pub struct Hover<'a, Message> {
    content: Element<'a, Message>,
    glow: Glow,
}

pub fn tip<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, words: String) -> Element<'a, Message> {
    crate::tip::Tip::new(content, words).into()
}

pub fn first_sentence(words: &str) -> (&str, Option<&str>) {
    let dot = words.find(". ");
    let nl = words.find('\n');
    match (dot, nl) {
        (Some(d), Some(n)) if n < d => (words[..n].trim(), Some(words[n + 1..].trim()).filter(|s| !s.is_empty())),
        (None, Some(n)) => (words[..n].trim(), Some(words[n + 1..].trim()).filter(|s| !s.is_empty())),
        (Some(at), _) => (&words[..=at], Some(words[at + 2..].trim()).filter(|s| !s.is_empty())),
        (None, None) => (words, None),
    }
}

pub fn explained<'a, Message: 'a>(words: String, side: f32) -> Element<'a, Message> {
    let mark = container(crate::glyphs::glyph(crate::glyphs::Icon::Help, side, theme::FAINT)).padding(2);
    let (lead, rest) = first_sentence(&words);
    let tip = crate::tip::Tip::new(mark, lead);
    match rest {
        Some(rest) => tip.under(rest).into(),
        None => tip.into(),
    }
}

pub fn told<'a, Message: 'a>(title: impl Into<Element<'a, Message>>, words: String, side: f32) -> Element<'a, Message> {
    row![title.into(), explained(words, side)].spacing(6).align_y(iced::Center).into()
}

pub fn hover<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, glow: Glow) -> Element<'a, Message> {
    let k = fade();
    let dim = |colour: Color| Color { a: colour.a * k, ..colour };
    Element::new(Hover { content: content.into(), glow: Glow { edge: theme::outline(dim(glow.edge)), wash: dim(glow.wash), shadow: dim(glow.shadow), ..glow } })
}

#[derive(Debug, Default)]
struct HoverState {
    over: bool,
    lit: f32,
    last: Option<std::time::Instant>,
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for Hover<'_, Message> {
    fn tag(&self) -> iced::advanced::widget::tree::Tag {
        iced::advanced::widget::tree::Tag::of::<HoverState>()
    }

    fn state(&self) -> iced::advanced::widget::tree::State {
        iced::advanced::widget::tree::State::new(HoverState::default())
    }

    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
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
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        if let iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) = event {
            if let Some(at) = cursor.position_over(layout.bounds()) {
                PRESSED.with(|pressed| pressed.set(Some((layout.bounds(), at))));
            }
        }
        let state = tree.state.downcast_mut::<HoverState>();
        match event {
            iced::Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft | mouse::Event::WheelScrolled { .. }) => {
                let over = matches!(event, iced::Event::Mouse(mouse::Event::CursorLeft)).then_some(false).unwrap_or_else(|| cursor.is_over(layout.bounds()));
                if over != state.over {
                    state.over = over;
                    state.last = None;
                    shell.request_redraw();
                }
            }
            iced::Event::Window(iced::window::Event::Unfocused) => {
                if state.over {
                    state.over = false;
                    state.last = None;
                    shell.request_redraw();
                }
            }
            iced::Event::Window(iced::window::Event::RedrawRequested(now)) => {
                let target = if state.over { 1.0 } else { 0.0 };
                if (state.lit - target).abs() < 0.003 {
                    state.lit = target;
                    state.last = None;
                } else {
                    let dt = elapsed(&mut state.last, *now);
                    state.lit = toward(state.lit, target, crate::motion::RESPONSE, dt);
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        use iced::advanced::Renderer as _;
        let lit = tree.state.downcast_ref::<HoverState>().lit;
        if lit < 0.002 {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
            return;
        }
        let glow = self.glow;
        let bounds = layout.bounds();
        let quad = |border: iced::Border, shadow: iced::Shadow| iced::advanced::renderer::Quad { bounds, border, shadow, snap: true };
        if glow.shadow.a > 0.0 {
            renderer.fill_quad(
                quad(iced::Border { radius: glow.radius.into(), ..iced::Border::default() }, iced::Shadow { color: Color { a: glow.shadow.a * lit, ..glow.shadow }, offset: iced::Vector::new(0.0, 8.0 * lit), blur_radius: 22.0 }),
                iced::Background::Color(Color::TRANSPARENT),
            );
        }
        if glow.wash.a > 0.0 {
            renderer.fill_quad(quad(iced::Border { radius: glow.radius.into(), ..iced::Border::default() }, iced::Shadow::default()), iced::Background::Color(Color { a: glow.wash.a * lit, ..glow.wash }));
        }
        if glow.scale > 1.0 {
            let centre = bounds.center();
            let transformation = iced::Transformation::translate(centre.x, centre.y)
                * iced::Transformation::scale(1.0 + (glow.scale - 1.0) * lit)
                * iced::Transformation::translate(-centre.x, -centre.y);
            renderer.with_transformation(transformation, |renderer| {
                self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
            });
        } else {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
        }
        if glow.edge.a > 0.0 {
            if let Some(reach) = bounds.expand(2.0).intersection(viewport) {
                renderer.with_layer(reach, |renderer| {
                    renderer.fill_quad(quad(iced::Border { color: Color { a: glow.edge.a * lit, ..glow.edge }, width: 1.0, radius: glow.radius.into() }, iced::Shadow::default()), iced::Background::Color(Color::TRANSPARENT));
                });
            }
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

pub struct Tapped<'a, Message> {
    content: Element<'a, Message>,
    on_tap: Box<dyn Fn(Point, Option<Rectangle>) -> Message + 'a>,
}

pub fn tapped<'a, Message: 'a>(content: impl Into<Element<'a, Message>>, on_tap: impl Fn(Point, Option<Rectangle>) -> Message + 'a) -> Element<'a, Message> {
    Element::new(Tapped { content: content.into(), on_tap: Box::new(on_tap) })
}

impl<Message> iced::advanced::Widget<Message, Theme, Renderer> for Tapped<'_, Message> {
    fn children(&self) -> Vec<iced::advanced::widget::Tree> {
        vec![iced::advanced::widget::Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut iced::advanced::widget::Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut iced::advanced::widget::Tree, renderer: &Renderer, limits: &iced::advanced::layout::Limits) -> iced::advanced::layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(&mut self, tree: &mut iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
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
        let press = matches!(event, iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)));
        if press {
            PRESSED.with(|pressed| pressed.set(None));
        }
        self.content.as_widget_mut().update(&mut tree.children[0], event, layout, cursor, renderer, clipboard, shell, viewport);
        if press {
            if let Some(at) = cursor.position_over(layout.bounds()) {
                let card = PRESSED.with(|pressed| pressed.take()).map(|(bounds, seen)| Rectangle { x: bounds.x + at.x - seen.x, y: bounds.y + at.y - seen.y, ..bounds });
                shell.publish((self.on_tap)(at, card));
            }
        }
    }

    fn mouse_interaction(&self, tree: &iced::advanced::widget::Tree, layout: iced::advanced::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        self.content.as_widget().draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut iced::advanced::widget::Tree,
        layout: iced::advanced::Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: iced::Vector,
    ) -> Option<iced::advanced::overlay::Element<'b, Message, Theme, Renderer>> {
        self.content.as_widget_mut().overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod overlay_tests {
    use super::*;

    #[test]
    fn noted_cache_evicts_oldest_entries_beyond_capacity() {
        let mut cache = NotedCache::default();
        let rect = Rectangle::new(Point::ORIGIN, Size::new(10.0, 10.0));
        for k in 0..(NOTED_CAP as u64 + 32) {
            cache.insert(k, rect);
        }
        assert_eq!(cache.bounds.len(), NOTED_CAP);
        assert!(cache.get(0).is_none());
        assert!(cache.get(31).is_none());
        assert_eq!(cache.get(32), Some(rect));
        assert_eq!(cache.get(NOTED_CAP as u64 + 31), Some(rect));
        cache.clear();
        assert!(cache.bounds.is_empty());
    }
}
