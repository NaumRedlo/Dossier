use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout, Node};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{overlay, renderer, Clipboard, Shell};
use iced::{mouse, Background, Border, Color, Element, Length, Point, Rectangle, Shadow, Size, Theme, Transformation, Vector};

type Renderer = iced::Renderer;

const SLACK: f32 = 6.0;
const DWELL: Duration = Duration::from_millis(50);
const SHOWN_FOR: Duration = Duration::from_millis(700);
const RADIUS: f32 = 16.0;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Spring {
    x: f32,
    v: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Feel {
    omega: f32,
    zeta: f32,
}

pub(crate) const FLOW: Feel = Feel { omega: 15.0, zeta: 0.92 };
const FOLLOW: Feel = Feel { omega: 26.0, zeta: 0.8 };
const LAND: Feel = Feel { omega: 17.0, zeta: 0.86 };
const LIFT: Feel = Feel { omega: 16.0, zeta: 1.0 };
const FADE: Feel = Feel { omega: 13.0, zeta: 1.0 };

impl Spring {
    fn at(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }

    fn step(&mut self, target: f32, dt: f32, feel: Feel) -> bool {
        let slices = (dt / (1.0 / 240.0)).ceil().max(1.0) as usize;
        let h = dt / slices as f32;
        for _ in 0..slices {
            let pull = feel.omega * feel.omega * (target - self.x) - 2.0 * feel.zeta * feel.omega * self.v;
            self.v += pull * h;
            self.x += self.v * h;
        }
        let resting = (target - self.x).abs() < 0.05 && self.v.abs() < 0.5;
        if resting {
            self.x = target;
            self.v = 0.0;
        }
        !resting
    }

    fn step_fraction(&mut self, target: f32, dt: f32, feel: Feel) -> bool {
        let slices = (dt / (1.0 / 240.0)).ceil().max(1.0) as usize;
        let h = dt / slices as f32;
        for _ in 0..slices {
            let pull = feel.omega * feel.omega * (target - self.x) - 2.0 * feel.zeta * feel.omega * self.v;
            self.v += pull * h;
            self.x += self.v * h;
        }
        let resting = (target - self.x).abs() < 0.001 && self.v.abs() < 0.01;
        if resting {
            self.x = target;
            self.v = 0.0;
        }
        !resting
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Spot {
    x: Spring,
    y: Spring,
}

impl Spot {
    pub(crate) fn at(p: Point) -> Self {
        Spot { x: Spring::at(p.x), y: Spring::at(p.y) }
    }

    pub(crate) fn point(&self) -> Point {
        Point::new(self.x.x, self.y.x)
    }

    pub(crate) fn moved_by(&mut self, by: Vector) {
        self.x.x += by.x;
        self.y.x += by.y;
    }

    pub(crate) fn step(&mut self, target: Point, dt: f32, feel: Feel) -> bool {
        let a = self.x.step(target.x, dt, feel);
        let b = self.y.step(target.y, dt, feel);
        a || b
    }
}

#[derive(Debug, Clone, Copy)]
struct Press<K> {
    key: K,
    from: Point,
    grab: Vector,
}

#[derive(Debug, Clone, Copy)]
struct Held<K> {
    key: K,
    grab: Vector,
    pointer: Point,
    screen: Point,
    released: bool,
    lift: Spring,
}

struct State<K> {
    keys: Vec<K>,
    identity: Option<String>,
    sizes: HashMap<K, Size>,
    width: f32,
    targets: HashMap<K, Point>,
    spots: HashMap<K, Spot>,
    order: Option<Vec<K>>,
    press: Option<Press<K>>,
    held: Option<Held<K>>,
    pending: Option<(Vec<K>, Instant)>,
    frame: Spot,
    frame_seen: Spring,
    shown: Spring,
    showing: bool,
    shown_until: Option<Instant>,
    last: Option<Instant>,
    window_shift: Vector,
}

impl<K: Copy + Eq + Hash> State<K> {
    fn new(keys: Vec<K>) -> Self {
        State {
            keys,
            identity: None,
            sizes: HashMap::new(),
            width: 0.0,
            targets: HashMap::new(),
            spots: HashMap::new(),
            order: None,
            press: None,
            held: None,
            window_shift: Vector::ZERO,
            pending: None,
            frame: Spot::default(),
            frame_seen: Spring::default(),
            shown: Spring::default(),
            showing: false,
            shown_until: None,
            last: None,
        }
    }

    fn shown_order(&self) -> Vec<K> {
        match &self.order {
            Some(order) if order.len() == self.keys.len() && self.keys.iter().all(|k| order.contains(k)) => order.clone(),
            _ => self.keys.clone(),
        }
    }

    fn step(&mut self, now: Instant) -> bool {
        let dt = match self.last {
            Some(last) if now < last => return true,
            Some(last) => now.duration_since(last).as_secs_f32().min(0.05),
            None => 1.0 / 60.0,
        };
        self.last = Some(now);
        let mut moving = false;
        let held = self.held.map(|held| held.key);
        for (key, spot) in self.spots.iter_mut() {
            let Some(target) = self.targets.get(key).copied() else {
                continue;
            };
            if Some(*key) == held {
                continue;
            }
            moving |= spot.step(target, dt, FLOW);
        }
        if let Some(held) = self.held.as_mut() {
            let slot = self.targets.get(&held.key).copied().unwrap_or(Point::ORIGIN);
            let (aim, feel) = match held.released {
                false => (held.pointer - held.grab, FOLLOW),
                true => (slot, LAND),
            };
            let lifted = if held.released { 0.0 } else { 1.0 };
            if let Some(spot) = self.spots.get_mut(&held.key) {
                moving |= spot.step(aim, dt, feel);
            }
            moving |= held.lift.step_fraction(lifted, dt, LIFT);
            moving |= self.frame.step(slot, dt, FLOW);
            moving |= self.frame_seen.step_fraction(if held.released { 0.0 } else { 1.0 }, dt, FADE);
            let landed = held.released
                && self.spots.get(&held.key).is_none_or(|spot| (spot.point() - slot).x.abs() < 0.05 && (spot.point() - slot).y.abs() < 0.05)
                && held.lift.x <= 0.0005
                && self.frame_seen.x <= 0.0005;
            if landed {
                self.held = None;
            } else {
                moving = true;
            }
        }
        if self.shown_until.is_some_and(|until| now >= until) {
            self.shown_until = None;
            self.showing = false;
        }
        moving |= self.shown.step_fraction(if self.showing { 1.0 } else { 0.0 }, dt, FADE);
        moving || self.shown_until.is_some()
    }
}

fn flow<K: Copy + Eq + Hash>(order: &[K], sizes: &HashMap<K, Size>, width: f32, spacing: f32) -> (HashMap<K, Point>, f32) {
    let mut at = HashMap::with_capacity(order.len());
    let (mut x, mut y, mut row) = (0.0f32, 0.0f32, 0.0f32);
    for key in order {
        let size = sizes.get(key).copied().unwrap_or(Size::ZERO);
        if x > 0.0 && x + size.width > width + 0.5 {
            x = 0.0;
            y += row + spacing;
            row = 0.0;
        }
        at.insert(*key, Point::new(x, y));
        x += size.width + spacing;
        row = row.max(size.height);
    }
    let height = if order.is_empty() { 0.0 } else { y + row };
    (at, height)
}

fn centre<K: Copy + Eq + Hash>(targets: &mut HashMap<K, Point>, sizes: &HashMap<K, Size>, width: f32) {
    let mut rows: Vec<(f32, f32)> = Vec::new();
    for (key, at) in targets.iter() {
        let right = at.x + sizes.get(key).map_or(0.0, |size| size.width);
        match rows.iter_mut().find(|(y, _)| (*y - at.y).abs() < 0.5) {
            Some((_, most)) => *most = most.max(right),
            None => rows.push((at.y, right)),
        }
    }
    for at in targets.values_mut() {
        if let Some((_, most)) = rows.iter().find(|(y, _)| (*y - at.y).abs() < 0.5) {
            at.x += ((width - most) / 2.0).max(0.0);
        }
    }
}

fn aimed<K: Copy + Eq + Hash>(order: &[K], held: K, targets: &HashMap<K, Point>, sizes: &HashMap<K, Size>, pointer: Point, vertical: bool) -> Option<Vec<K>> {
    let others: Vec<K> = order.iter().copied().filter(|k| *k != held).collect();
    let rect = |key: &K| Some(Rectangle::new(*targets.get(key)?, *sizes.get(key)?));
    let placed = |at: usize| {
        let mut next = others.clone();
        next.insert(at.min(next.len()), held);
        next
    };
    if rect(&held).is_some_and(|own| own.contains(pointer)) {
        return None;
    }
    for (at, key) in others.iter().enumerate() {
        let Some(bounds) = rect(key) else {
            continue;
        };
        if bounds.contains(pointer) {
            let after = if vertical { pointer.y > bounds.center_y() } else { pointer.x > bounds.center_x() };
            return Some(placed(at + usize::from(after)));
        }
    }
    if vertical {
        let top = others.iter().filter_map(|key| rect(key)).map(|bounds| bounds.y).reduce(f32::min);
        if top.is_some_and(|top| pointer.y < top) {
            return Some(placed(0));
        }
    }
    let row_end = others
        .iter()
        .enumerate()
        .filter_map(|(at, key)| rect(key).map(|bounds| (at, bounds)))
        .filter(|(_, bounds)| pointer.y >= bounds.y && pointer.y <= bounds.y + bounds.height && pointer.x > bounds.x + bounds.width)
        .max_by(|a, b| (a.1.x + a.1.width).total_cmp(&(b.1.x + b.1.width)));
    if let Some((at, _)) = row_end {
        return Some(placed(at + 1));
    }
    let bottom = others.iter().filter_map(|key| rect(key)).map(|bounds| bounds.y + bounds.height).fold(0.0f32, f32::max);
    (pointer.y > bottom && !others.is_empty()).then(|| placed(others.len()))
}

fn aim_at<K: Copy + Eq + Hash>(state: &mut State<K>, origin: Vector, fixed: Option<K>, vertical: bool) {
    let Some(held) = state.held.as_mut() else {
        return;
    };
    held.pointer = held.screen - origin;
    let (key, pointer) = (held.key, held.pointer);
    let order = state.shown_order();
    match aimed(&order, key, &state.targets, &state.sizes, pointer, vertical) {
        Some(mut next) if next != order => {
            if let Some(key) = fixed { next.retain(|item| *item != key); next.insert(0, key); }
            if next == order { state.pending = None; return; }
            if state.pending.as_ref().is_none_or(|(waiting, _)| *waiting != next) {
                let since = state.last.unwrap_or_else(Instant::now);
                state.pending = Some((next, since));
            }
        }
        Some(_) => state.pending = None,
        None => state.pending = None,
    }
}

fn shifted(cursor: mouse::Cursor, by: Vector) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(p - by),
        other => other,
    }
}

fn about(bounds: Rectangle, scale: f32) -> Transformation {
    let (cx, cy) = (bounds.center_x(), bounds.center_y());
    Transformation::translate(cx, cy) * Transformation::scale(scale) * Transformation::translate(-cx, -cy)
}

fn outline(renderer: &mut Renderer, bounds: Rectangle, radius: f32, width: f32, colour: Color) {
    use iced::advanced::Renderer as _;
    if colour.a <= 0.002 {
        return;
    }
    renderer.fill_quad(
        renderer::Quad { bounds, border: Border { color: colour, width, radius: radius.into() }, ..renderer::Quad::default() },
        Background::Color(Color::TRANSPARENT),
    );
}

pub struct Board<'a, Message, K> {
    pieces: Vec<(K, Element<'a, Message>)>,
    spacing: f32,
    on_move: Option<Box<dyn Fn(K, Option<K>) -> Message + 'a>>,
    across: Option<usize>,
    anywhere: bool,
    grab_high: Option<f32>,
    grab_from: f32,
    radius: f32,
    on_tap: Option<Box<dyn Fn(K, Rectangle) -> Message + 'a>>,
    fade: f32,
    solid: Option<Color>,
    hidden: Option<K>,
    fixed_first: Option<K>,
    identity: Option<String>,
    centred: bool,
}

pub fn board<'a, Message: 'a, K: Copy + Eq + Hash + 'static>(
    pieces: Vec<(K, Element<'a, Message>)>,
    spacing: f32,
    on_move: impl Fn(K, Option<K>) -> Message + 'a,
) -> Board<'a, Message, K> {
    Board { pieces, spacing, on_move: Some(Box::new(on_move)), on_tap: None, across: None, anywhere: false, grab_high: None, grab_from: 0.0, radius: RADIUS, fade: crate::ui::fade(), solid: None, hidden: None, fixed_first: None, identity: None, centred: false }
}

pub fn flowing<'a, Message: 'a, K: Copy + Eq + Hash + 'static>(pieces: Vec<(K, Element<'a, Message>)>, spacing: f32) -> Board<'a, Message, K> {
    Board { pieces, spacing, on_move: None, on_tap: None, across: None, anywhere: false, grab_high: None, grab_from: 0.0, radius: RADIUS, fade: crate::ui::fade(), solid: None, hidden: None, fixed_first: None, identity: None, centred: false }
}

impl<'a, Message, K: Copy + Eq + Hash + 'static> Board<'a, Message, K> {
    pub fn identity(mut self, identity: String) -> Self {
        self.identity = Some(identity);
        self
    }

    pub fn across(mut self, columns: usize) -> Self {
        self.across = Some(columns.max(1));
        self
    }

    pub fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    pub fn anywhere(mut self) -> Self {
        self.anywhere = true;
        self
    }

    pub fn grab_high(mut self, high: f32) -> Self {
        self.grab_high = Some(high.max(0.0));
        self
    }

    pub fn grab_from(mut self, top: f32) -> Self {
        self.grab_from = top.max(0.0);
        self
    }

    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = radius;
        self
    }

    pub fn fixed_first(mut self, key: K) -> Self {
        self.fixed_first = Some(key);
        self
    }
    pub fn on_tap(mut self, tapped: impl Fn(K, Rectangle) -> Message + 'a) -> Self {
        self.on_tap = Some(Box::new(tapped));
        self
    }

    pub fn hidden(mut self, key: Option<K>) -> Self {
        self.hidden = key;
        self
    }

    pub fn solid(mut self, colour: Color) -> Self {
        self.solid = Some(colour);
        self
    }

    fn backing(&self, renderer: &mut Renderer, bounds: Rectangle) {
        use iced::advanced::Renderer as _;
        let Some(colour) = self.solid else {
            return;
        };
        renderer.fill_quad(
            renderer::Quad { bounds, border: Border { radius: self.radius.into(), ..Border::default() }, ..renderer::Quad::default() },
            Background::Color(Color { a: colour.a * self.fade, ..colour }),
        );
    }

    fn keys(&self) -> Vec<K> {
        self.pieces.iter().map(|(key, _)| *key).collect()
    }
}

impl<Message, K: Copy + Eq + Hash + 'static> Widget<Message, Theme, Renderer> for Board<'_, Message, K> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<K>>()
    }

    fn state(&self) -> tree::State {
        let mut state = State::new(self.keys());
        state.identity = self.identity.clone();
        tree::State::new(state)
    }

    fn children(&self) -> Vec<Tree> {
        self.pieces.iter().map(|(_, piece)| Tree::new(piece)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let keys = self.keys();
        let state = tree.state.downcast_mut::<State<K>>();
        let replaced = state.identity != self.identity;
        state.identity = self.identity.clone();
        let before = std::mem::replace(&mut state.keys, keys.clone());
        if state.held.is_none_or(|held| held.released) {
            state.order = None;
            state.pending = None;
        }
        let changed_while_held = before != keys && state.held.is_some_and(|held| !held.released);
        if replaced || changed_while_held || before.len() != keys.len() || !keys.iter().all(|k| before.contains(k)) {
            state.order = None;
            state.held = None;
            state.press = None;
            state.pending = None;
            if replaced { state.spots.clear(); }
        }
        let mut old: HashMap<K, Tree> = before.into_iter().zip(tree.children.drain(..)).collect();
        if replaced { old.clear(); }
        tree.children = self
            .pieces
            .iter()
            .map(|(key, piece)| match old.remove(key) {
                Some(mut kept) => {
                    kept.diff(piece);
                    kept
                }
                None => Tree::new(piece),
            })
            .collect();
    }

    fn size(&self) -> Size<Length> {
        Size { width: Length::Fill, height: Length::Shrink }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> Node {
        let width = limits.max().width;
        let loose = match self.across {
            Some(columns) => {
                let each = ((width - self.spacing * (columns - 1) as f32) / columns as f32).max(0.0);
                layout::Limits::new(Size::new(each, 0.0), Size::new(each, f32::INFINITY))
            }
            None => layout::Limits::new(Size::ZERO, Size::new(width, f32::INFINITY)),
        };
        let nodes: Vec<Node> = self
            .pieces
            .iter_mut()
            .zip(tree.children.iter_mut())
            .map(|((_, piece), child)| piece.as_widget_mut().layout(child, renderer, &loose))
            .collect();
        let state = tree.state.downcast_mut::<State<K>>();
        state.sizes = self.pieces.iter().zip(&nodes).map(|((key, _), node)| (*key, node.size())).collect();
        state.width = width;
        let (mut targets, height) = flow(&state.shown_order(), &state.sizes, width, self.spacing);
        if self.centred {
            centre(&mut targets, &state.sizes, width);
        }
        for (key, target) in &targets {
            state.spots.entry(*key).or_insert_with(|| Spot::at(*target));
        }
        if state.held.is_none() {
            state.frame = Spot::default();
        }
        state.targets = targets;
        let placed = self
            .pieces
            .iter()
            .zip(nodes)
            .map(|((key, _), node)| node.move_to(state.targets.get(key).copied().unwrap_or(Point::ORIGIN)))
            .collect();
        Node::with_children(Size::new(width, height), placed)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn iced::advanced::widget::Operation) {
        for (((_, piece), child), place) in self.pieces.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            piece.as_widget_mut().operate(child, place, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &iced::Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let origin = layout.bounds().position();
        let origin_v = Vector::new(origin.x, origin.y);
        let state = tree.state.downcast_mut::<State<K>>();

        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if state.held.is_some_and(|held| !held.released) {
                if let (Some(held), Some(at)) = (state.held.as_mut(), cursor.land().position()) {
                    held.screen = at;
                }
                aim_at(state, origin_v, self.fixed_first, self.across == Some(1));
            }
            if state.step(*now) {
                shell.request_redraw();
            }
            if state.held.is_some_and(|held| !held.released) && state.pending.as_ref().is_some_and(|(_, since)| now.saturating_duration_since(*since) >= DWELL) {
                state.order = state.pending.take().map(|(next, _)| next);
                shell.invalidate_layout();
                shell.request_redraw();
            }
        }

        if let (iced::Event::Mouse(mouse::Event::CursorMoved { position }), Some(at)) = (event, cursor.land().position()) {
            state.window_shift = at - *position;
        }
        let dragging = state.held.is_some_and(|held| !held.released);
        if matches!(event, iced::Event::Window(iced::window::Event::Unfocused)) {
            state.press = None;
        }
        match event {
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if dragging => {
                if let (Some(held), Some(at)) = (state.held.as_mut(), cursor.land().position()) {
                    held.screen = at;
                }
                aim_at(state, origin_v, self.fixed_first, self.across == Some(1));
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key: iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape), .. })
            | iced::Event::Window(iced::window::Event::Unfocused) if dragging => {
                if let Some(held) = state.held.as_mut() {
                    held.released = true;
                }
                state.order = None;
                state.pending = None;
                state.press = None;
                shell.invalidate_layout();
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if dragging => {
                aim_at(state, origin_v, self.fixed_first, self.across == Some(1));
                if let Some((order, _)) = state.pending.take() {
                    state.order = Some(order);
                }
                let order = state.shown_order();
                if let Some(held) = state.held.as_mut() {
                    held.released = true;
                    if let (true, Some(on_move)) = (order != state.keys, self.on_move.as_ref()) {
                        let before = order.iter().position(|k| *k == held.key).and_then(|at| order.get(at + 1).copied());
                        shell.publish(on_move(held.key, before));
                    }
                }
                state.press = None;
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let (Some(press), Some(position)) = (state.press, cursor.land().position()) {
                    if (position.x - press.from.x).abs() + (position.y - press.from.y).abs() > SLACK {
                        state.press = None;
                        if Some(press.key) == self.fixed_first { return; }
                        let pointer = position - origin_v;
                        state.held = Some(Held { key: press.key, grab: press.grab, pointer, screen: position, released: false, lift: Spring::default() });
                        state.order = Some(state.shown_order());
                        let slot = state.targets.get(&press.key).copied().unwrap_or(Point::ORIGIN);
                        state.frame = Spot::at(slot);
                        state.frame_seen = Spring::default();
                        state.last = None;
                        if self.anywhere {
                            let lifted = self.pieces.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()).find(|(((key, _), _), _)| *key == press.key);
                            if let Some((((_, piece), child), place)) = lifted {
                                let let_go = iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left));
                                piece.as_widget_mut().update(child, &let_go, place, mouse::Cursor::Unavailable, renderer, clipboard, shell, viewport);
                            }
                        }
                        shell.capture_event();
                        shell.request_redraw();
                        return;
                    }
                }
            }
            _ => {}
        }

        let held = state.held.map(|held| held.key);
        let spots: HashMap<K, Point> = state.spots.iter().map(|(k, s)| (*k, s.point())).collect();
        for (((key, piece), child), place) in self.pieces.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            if (Some(*key) == held || Some(*key) == self.hidden) && !matches!(event, iced::Event::Window(_)) {
                continue;
            }
            let shown = spots.get(key).map_or(place.bounds().position(), |p| *p + origin_v);
            let by = shown - place.bounds().position();
            piece.as_widget_mut().update(child, event, place, shifted(cursor, by), renderer, clipboard, shell, viewport);
        }

        let state = tree.state.downcast_mut::<State<K>>();
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if self.on_move.is_some() && (self.anywhere || !shell.is_event_captured()) && state.held.is_none() => {
                let Some(at) = cursor.position() else {
                    return;
                };
                let hit = self.pieces.iter().find_map(|(key, _)| {
                    let spot = state.spots.get(key)?.point();
                    let size = state.sizes.get(key)?;
                    let rect = Rectangle::new(spot + origin_v, *size);
                    let remaining = (rect.height - self.grab_from).max(0.0);
                    let grab = Rectangle { y: rect.y + self.grab_from, height: self.grab_high.map_or(remaining, |high| high.min(remaining)), ..rect };
                    grab.contains(at).then_some((*key, rect))
                });
                match hit {
                    Some((key, rect)) => {
                        state.press = Some(Press { key, from: at, grab: at - rect.position() });
                        if self.on_tap.is_some() { shell.capture_event(); }
                    }
                    None if !self.anywhere && layout.bounds().contains(at) => {
                        state.showing = true;
                        state.shown_until = None;
                        shell.request_redraw();
                    }
                    None => {}
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let (Some(press), Some(tapped)) = (state.press.take(), self.on_tap.as_ref()) {
                    let spot = state.spots.get(&press.key).map_or(Point::ORIGIN, |spot| spot.point()) + origin_v;
                    let size = state.sizes.get(&press.key).copied().unwrap_or(Size::ZERO);
                    shell.publish(tapped(press.key, Rectangle::new(spot - state.window_shift, size)));
                }
                if state.showing && state.shown_until.is_none() {
                    state.shown_until = Some(Instant::now() + SHOWN_FOR);
                    shell.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State<K>>();
        if state.held.is_some_and(|held| !held.released) {
            return mouse::Interaction::Grabbing;
        }
        let origin = layout.bounds().position();
        let origin_v = Vector::new(origin.x, origin.y);
        self.pieces
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
            .map(|(((key, piece), child), place)| {
                let shown = state.spots.get(key).map_or(place.bounds().position(), |s| s.point() + origin_v);
                let by = shown - place.bounds().position();
                piece.as_widget().mouse_interaction(child, place, shifted(cursor, by), viewport, renderer)
            })
            .max()
            .unwrap_or_default()
            .max(if self.on_tap.is_some() && cursor.is_over(layout.bounds()) { mouse::Interaction::Pointer } else { mouse::Interaction::None })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        use iced::advanced::Renderer as _;
        let state = tree.state.downcast_ref::<State<K>>();
        let origin = layout.bounds().position();
        let origin_v = Vector::new(origin.x, origin.y);
        let shown = state.shown.x.clamp(0.0, 1.0);
        let fade = self.fade;
        let held = state.held;

        if shown > 0.0 {
            for (key, _) in &self.pieces {
                let (Some(target), Some(size)) = (state.targets.get(key), state.sizes.get(key)) else {
                    continue;
                };
                let slot = Rectangle::new(*target + origin_v, *size).expand(4.0);
                outline(renderer, slot, self.radius + 4.0, 1.0, Color::from_rgba(1.0, 1.0, 1.0, 0.2 * shown * fade));
            }
        }

        if let Some(held) = held {
            if let Some(size) = state.sizes.get(&held.key) {
                let seen = state.frame_seen.x.clamp(0.0, 1.0);
                let frame = Rectangle::new(state.frame.point() + origin_v, *size);
                outline(renderer, frame, self.radius, 1.5, Color::from_rgba(1.0, 1.0, 1.0, 0.22 * seen * fade));
            }
        }

        for (((key, piece), child), place) in self.pieces.iter().zip(tree.children.iter()).zip(layout.children()) {
            if held.is_some_and(|held| held.key == *key) || self.hidden == Some(*key) {
                continue;
            }
            let at = state.spots.get(key).map_or(place.bounds().position(), |s| s.point() + origin_v);
            let by = at - place.bounds().position();
            let calm = 1.0 - 0.025 * shown;
            let transformation = Transformation::translate(by.x, by.y) * about(place.bounds(), calm);
            let travelling = state.targets.get(key).is_some_and(|target| {
                let off = at - (*target + origin_v);
                off.x.abs() > 0.5 || off.y.abs() > 0.5
            });
            renderer.with_transformation(transformation, |renderer| {
                if travelling {
                    self.backing(renderer, place.bounds());
                }
                piece.as_widget().draw(child, renderer, theme, style, place, shifted(cursor, by), &(*viewport * transformation.inverse()));
            });
        }

    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_ref::<State<K>>();
        if let Some(held) = state.held {
            let origin = layout.bounds().position();
            let origin_v = Vector::new(origin.x, origin.y);
            if let Some(index) = self.pieces.iter().position(|(key, _)| *key == held.key) {
                let piece = &self.pieces[index].1;
                let child = &tree.children[index];
                let place = layout.children().nth(index)?;
                let at = state.spots.get(&held.key).map_or(place.bounds().position(), |spot| spot.point() + origin_v);
                return Some(overlay::Element::new(Box::new(DragPreview {
                    piece, child, place, at: at + translation,
                    lift: held.lift.x.clamp(0.0, 1.2), fade: self.fade, radius: self.radius, solid: self.solid,
                })));
            }
        }
        let overlays: Vec<_> = self
            .pieces
            .iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
            .filter_map(|(((_, piece), child), place)| piece.as_widget_mut().overlay(child, place, renderer, viewport, translation))
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }
}

impl<'a, Message: 'a, K: Copy + Eq + Hash + 'static> From<Board<'a, Message, K>> for Element<'a, Message> {
    fn from(board: Board<'a, Message, K>) -> Element<'a, Message> {
        Element::new(board)
    }
}

struct DragPreview<'a, Message> {
    piece: &'a Element<'a, Message>,
    child: &'a Tree,
    place: Layout<'a>,
    at: Point,
    lift: f32,
    fade: f32,
    radius: f32,
    solid: Option<Color>,
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for DragPreview<'_, Message> {
    fn layout(&mut self, _: &Renderer, bounds: Size) -> Node {
        Node::new(bounds)
    }

    fn draw(&self, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, _: mouse::Cursor) {
        use iced::advanced::Renderer as _;
        let lifted = Rectangle::new(self.at, self.place.bounds().size());
        let scale = 1.0 + 0.035 * self.lift;
        renderer.with_transformation(about(lifted, scale), |renderer| {
            renderer.fill_quad(renderer::Quad {
                bounds: lifted,
                border: Border { radius: self.radius.into(), ..Border::default() },
                shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.55 * self.lift * self.fade), offset: Vector::new(0.0, 6.0 + 10.0 * self.lift), blur_radius: 12.0 + 28.0 * self.lift },
                ..renderer::Quad::default()
            }, self.solid.map_or(Color::TRANSPARENT, |colour| Color { a: colour.a * self.fade, ..colour }));
        });
        let by = self.at - self.place.bounds().position();
        let transform = about(lifted, scale) * Transformation::translate(by.x, by.y);
        renderer.with_transformation(transform, |renderer| {
            self.piece.as_widget().draw(self.child, renderer, theme, style, self.place, mouse::Cursor::Unavailable, &(layout.bounds() * transform.inverse()));
        });
    }

    fn index(&self) -> f32 { 100.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fixed_first_tile_cannot_be_displaced_by_a_drag() {
        let mut state = State::new(vec![0u8, 1, 2]);
        state.sizes = [(0, Size::new(100.0, 100.0)), (1, Size::new(100.0, 100.0)), (2, Size::new(100.0, 100.0))].into();
        state.targets = flow(&state.keys, &state.sizes, 400.0, 10.0).0;
        state.held = Some(Held { key: 2, grab: Vector::ZERO, pointer: Point::new(10.0, 50.0), screen: Point::new(10.0, 50.0), released: false, lift: Spring::default() });
        aim_at(&mut state, Vector::ZERO, Some(0), false);
        assert_eq!(state.pending.as_ref().unwrap().0, vec![0, 2, 1]);
    }

    #[test]
    fn replacing_the_collection_cancels_a_drag_with_reused_numeric_keys() {
        let pieces = || vec![(0u8, Element::<()>::from(iced::widget::Space::new().width(100).height(100)))];
        let mut old = board(pieces(), 10.0, |_, _| ()).identity("Alpha".into());
        let mut tree = Tree::new(&mut old as &mut dyn Widget<(), Theme, Renderer>);
        let state = tree.state.downcast_mut::<State<u8>>();
        state.press = Some(Press { key: 0, from: Point::ORIGIN, grab: Vector::ZERO });
        state.order = Some(vec![0]);
        state.pending = Some((vec![0], Instant::now()));
        let next = board(pieces(), 10.0, |_, _| ()).identity("Beta".into());
        next.diff(&mut tree);
        let state = tree.state.downcast_ref::<State<u8>>();
        assert!(state.press.is_none());
        assert!(state.order.is_none());
        assert!(state.pending.is_none());
        assert_eq!(state.identity.as_deref(), Some("Beta"));
    }

    #[test]
    fn the_model_order_wins_after_a_released_drag_even_when_it_was_rejected() {
        for keys in [vec![0u8, 1, 2], vec![2, 0, 1]] {
            let pieces = |keys: &[u8]| keys.iter().map(|key| (*key, Element::<()>::from(iced::widget::Space::new().width(100).height(64)))).collect();
            let mut old = board(pieces(&[0, 1, 2]), 4.0, |_, _| ());
            let mut tree = Tree::new(&mut old as &mut dyn Widget<(), Theme, Renderer>);
            let state = tree.state.downcast_mut::<State<u8>>();
            state.order = Some(vec![2, 0, 1]);
            state.held = Some(Held { key: 2, grab: Vector::ZERO, pointer: Point::ORIGIN, screen: Point::ORIGIN, released: true, lift: Spring::default() });
            let next = board(pieces(&keys), 4.0, |_, _| ());
            next.diff(&mut tree);
            let state = tree.state.downcast_ref::<State<u8>>();
            assert_eq!(state.shown_order(), keys);
            assert!(state.order.is_none());
        }
    }

    #[test]
    fn vertical_rows_use_the_upper_and_lower_halves_regardless_of_horizontal_position() {
        let order = [1u8, 2, 3];
        let sizes: HashMap<u8, Size> = order.iter().map(|key| (*key, Size::new(500.0, 64.0))).collect();
        let (targets, _) = flow(&order, &sizes, 500.0, 4.0);
        for x in [10.0, 490.0] {
            assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(x, 140.0), true), Some(vec![2, 1, 3]));
            assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(x, 190.0), true), Some(vec![2, 3, 1]));
            assert_eq!(aimed(&order, 3, &targets, &sizes, Point::new(x, -10.0), true), Some(vec![3, 1, 2]));
        }
    }

    #[cfg(feature = "gpu-tests")]
    #[derive(Debug, Clone, PartialEq)]
    enum Action { Click(u8), Move(u8, Option<u8>) }

    #[cfg(feature = "gpu-tests")]
    fn rows() -> Board<'static, Action, u8> {
        let pieces = (0..3).map(|key| (key, crate::button::button(iced::widget::Space::new().width(Length::Fill).height(56)).padding(4).on_press(Action::Click(key)).into())).collect();
        board(pieces, 4.0, Action::Move).across(1).anywhere()
    }

    #[cfg(feature = "gpu-tests")]
    fn carry(screen: &mut iced_test::Simulator<'_, Action>) {
        screen.point_at(Point::new(30.0, 30.0));
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        let position = Point::new(30.0, 190.0);
        screen.point_at(position);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position })]);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn releasing_a_fast_drag_moves_a_row_and_does_not_click_it() {
        let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(500.0, 240.0), rows());
        carry(&mut screen);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        assert_eq!(screen.into_messages().collect::<Vec<_>>(), vec![Action::Move(0, None)]);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn a_dragged_tile_is_drawn_outside_its_scroll_viewport() {
        use iced::widget::{container, scrollable, Space};
        let tile = container(Space::new().width(120).height(60)).style(|_| container::Style {
            background: Some(Color::from_rgb(1.0, 0.0, 0.0).into()), ..container::Style::default()
        });
        let tiles = board(vec![(0u8, tile.into())], 4.0, Action::Move).anywhere();
        let wrapped = crate::ui::grown(tiles, Point::ORIGIN, 0.0, 1.0);
        let content = container(scrollable(wrapped).width(140).height(100))
            .padding(iced::Padding { left: 100.0, top: 20.0, ..iced::Padding::ZERO });
        let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(500.0, 400.0), content);
        screen.point_at(Point::new(130.0, 40.0));
        screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        let position = Point::new(30.0, 220.0);
        screen.point_at(position);
        screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position })]);
        let start = Instant::now();
        for frame in 0..60 {
            screen.simulate([iced::Event::Window(iced::window::Event::RedrawRequested(start + Duration::from_millis(frame * 16)))]);
        }
        let shot = screen.snapshot(&crate::theme::theme()).unwrap();
        let stem = std::env::temp_dir().join(format!("dossier-drag-outside-{}", std::process::id()));
        let file = crate::gallery::write_snapshot(&shot, &stem).unwrap();
        let pixels = image::open(&file).unwrap().into_rgba8();
        let _ = std::fs::remove_file(file);
        let pixel = pixels.get_pixel(40, 430);
        assert!(pixel[0] > 240 && pixel[1] < 10 && pixel[2] < 10, "the red tile must remain visible beyond both viewport edges: {pixel:?}");
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn a_small_pointer_motion_keeps_the_regular_click() {
        let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(500.0, 240.0), rows());
        screen.point_at(Point::new(30.0, 30.0));
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))]);
        let position = Point::new(32.0, 31.0);
        screen.point_at(position);
        let _ = screen.simulate([iced::Event::Mouse(mouse::Event::CursorMoved { position }), iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
        assert_eq!(screen.into_messages().collect::<Vec<_>>(), vec![Action::Click(0)]);
    }

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn escape_and_losing_focus_cancel_a_drag_without_moving_or_clicking() {
        for escape in [true, false] {
            let mut screen = iced_test::Simulator::with_size(iced::Settings::default(), Size::new(500.0, 240.0), rows());
            carry(&mut screen);
            if escape {
                screen.tap_key(iced::keyboard::key::Named::Escape);
            } else {
                let _ = screen.simulate([iced::Event::Window(iced::window::Event::Unfocused)]);
            }
            let _ = screen.simulate([iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))]);
            assert_eq!(screen.into_messages().collect::<Vec<_>>(), vec![]);
        }
    }

    #[test]
    fn a_spring_arrives_without_a_jump_and_comes_to_rest() {
        let mut spring = Spring::at(0.0);
        let mut last = 0.0;
        let mut largest_step = 0.0f32;
        let mut frames = 0;
        while spring.step(100.0, 1.0 / 120.0, FLOW) {
            largest_step = largest_step.max((spring.x - last).abs());
            last = spring.x;
            frames += 1;
            assert!(frames < 600, "the spring never settled");
        }
        assert_eq!(spring.x, 100.0);
        assert!(largest_step < 12.0, "a step of {largest_step} is a jump, not a glide");
        assert!(frames > 20, "{frames} frames is a snap");
    }

    #[test]
    fn the_flow_wraps_like_the_grid_it_replaces() {
        let sizes: HashMap<u8, Size> = [(1, Size::new(300.0, 100.0)), (2, Size::new(300.0, 80.0)), (3, Size::new(300.0, 50.0))].into();
        let (at, height) = flow(&[1, 2, 3], &sizes, 700.0, 10.0);
        assert_eq!(at[&1], Point::new(0.0, 0.0));
        assert_eq!(at[&2], Point::new(310.0, 0.0));
        assert_eq!(at[&3], Point::new(0.0, 110.0));
        assert_eq!(height, 160.0);
    }

    #[test]
    fn the_pointer_says_where_a_held_tile_goes() {
        let sizes: HashMap<u8, Size> = [(1, Size::new(300.0, 100.0)), (2, Size::new(300.0, 100.0)), (3, Size::new(200.0, 100.0))].into();
        let order = [1, 2, 3];
        let (targets, _) = flow(&order, &sizes, 700.0, 10.0);
        assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(100.0, 50.0), false), None, "over its own place it stays");
        assert_eq!(aimed(&order, 3, &targets, &sizes, Point::new(40.0, 50.0), false), Some(vec![3, 1, 2]), "the left half of a tile puts it before");
        assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(560.0, 50.0), false), Some(vec![2, 1, 3]), "the right half puts it after");
        assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(650.0, 150.0), false), Some(vec![2, 3, 1]), "the empty end of a row puts it last in the row");
        assert_eq!(aimed(&order, 3, &targets, &sizes, Point::new(100.0, 400.0), false), Some(vec![1, 2, 3]), "below everything puts it last");
        assert_eq!(aimed(&order, 1, &targets, &sizes, Point::new(305.0, 50.0), false), None, "the gap between tiles changes nothing");
    }
}
