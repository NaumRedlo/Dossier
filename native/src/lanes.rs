use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

use iced::advanced::layout::{self, Layout, Node};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{overlay, renderer, Clipboard, Shell};
use iced::{mouse, Element, Length, Point, Rectangle, Size, Theme, Transformation, Vector};

use crate::ui::panels::{Spot, FLOW};

type Renderer = iced::Renderer;

const LINE: f32 = 84.0;
const RATE: f32 = 13.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Lane<K> {
    pub x: f32,
    pub width: f32,
    pub keys: Vec<K>,
    pub fill: bool,
}

impl<K> Lane<K> {
    pub fn stack(x: f32, width: f32, keys: impl Into<Vec<K>>) -> Self {
        Lane { x, width, keys: keys.into(), fill: false }
    }

    pub fn fill(x: f32, width: f32, key: K) -> Self {
        Lane { x, width, keys: vec![key], fill: true }
    }
}

pub fn width_of<K: PartialEq>(lanes: &[Lane<K>], key: K) -> Option<f32> {
    lanes.iter().find(|lane| lane.keys.contains(&key)).map(|lane| lane.width)
}

pub struct Lanes<'a, Message, K> {
    pieces: Vec<(K, Element<'a, Message>)>,
    inset: f32,
    plan: Box<dyn Fn(f32) -> Vec<Lane<K>> + 'a>,
    spacing: f32,
    top: f32,
    bottom: f32,
}

pub fn lanes<'a, Message: 'a, K: Copy + Eq + Hash + 'static>(pieces: Vec<(K, Element<'a, Message>)>, plan: impl Fn(f32) -> Vec<Lane<K>> + 'a) -> Lanes<'a, Message, K> {
    Lanes { pieces, inset: 0., plan: Box::new(plan), spacing: 12.0, top: 0.0, bottom: 0.0 }
}

impl<'a, Message, K> Lanes<'a, Message, K> {
    /// Move tile centres with the parent frame without scaling their glyphs.
    pub fn frame_scale(mut self, scale: f32) -> Self {
        self.inset = 1.0 - scale;
        self
    }

    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    pub fn room(mut self, top: f32, bottom: f32) -> Self {
        self.top = top;
        self.bottom = bottom;
        self
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Roll {
    at: f32,
    pending: f32,
    most: f32,
}

struct State<K> {
    keys: Vec<K>,
    lanes: Vec<Lane<K>>,
    rolls: Vec<Roll>,
    targets: HashMap<K, (usize, Point)>,
    spots: HashMap<K, Spot>,
    last: Option<Instant>,
}

impl<K: Copy + Eq + Hash> State<K> {
    fn new(keys: Vec<K>) -> Self {
        State { keys, lanes: Vec::new(), rolls: Vec::new(), targets: HashMap::new(), spots: HashMap::new(), last: None }
    }

    fn rolled(&self, key: &K) -> f32 {
        self.targets.get(key).and_then(|(lane, _)| self.rolls.get(*lane)).map_or(0.0, |roll| roll.at)
    }

    fn shown(&self, key: &K) -> Option<Point> {
        let spot = self.spots.get(key)?.point();
        Some(Point::new(spot.x, spot.y - self.rolled(key)))
    }

    /// Drawing, hit testing, redraw requests and overlays must agree while
    /// the profile is entering or a column has scrolled.
    fn offset(&self, key: &K, frame: Rectangle, panel: Rectangle, inset: f32) -> Option<Vector> {
        let mut by = self.shown(key)? + Vector::new(frame.x, frame.y) - panel.position();
        if inset > 0.0 {
            let shift = (frame.center() - (panel.center() + by)) * inset;
            by += Vector::new(shift.x.round(), shift.y.round());
        }
        Some(by)
    }

    fn replan(&mut self, lanes: Vec<Lane<K>>, targets: HashMap<K, (usize, Point)>, mosts: Vec<f32>) {
        let same_shape = self.lanes.len() == lanes.len()
            && self.lanes.iter().zip(&lanes).all(|(old, new)| old.keys == new.keys && old.fill == new.fill);
        if !same_shape {
            for (key, spot) in self.spots.iter_mut() {
                let rolled = self.targets.get(key).and_then(|(lane, _)| self.rolls.get(*lane)).map_or(0.0, |roll| roll.at);
                spot.moved_by(Vector::new(0.0, -rolled));
            }
            self.rolls = vec![Roll::default(); lanes.len()];
        }
        for (roll, most) in self.rolls.iter_mut().zip(mosts) {
            roll.most = most;
            roll.at = roll.at.clamp(0.0, most);
        }
        self.spots.retain(|key, _| targets.contains_key(key));
        for (key, (_, target)) in &targets {
            self.spots.entry(*key).or_insert_with(|| Spot::at(*target));
        }
        self.targets = targets;
        self.lanes = lanes;
    }

    fn step(&mut self, now: Instant) -> bool {
        let Some(dt) = crate::motion::frame_seconds(self.last, now) else { return true };
        let mut moving = false;
        for (key, spot) in self.spots.iter_mut() {
            if let Some((_, target)) = self.targets.get(key) {
                moving |= spot.step(*target, dt, FLOW);
            }
        }
        for roll in self.rolls.iter_mut() {
            if roll.pending.abs() > 0.25 {
                let step = roll.pending * (1.0 - (-RATE * dt).exp());
                roll.pending -= step;
                let before = roll.at;
                roll.at = (roll.at + step).clamp(0.0, roll.most);
                if roll.at == before {
                    roll.pending = 0.0;
                }
                moving = true;
            } else {
                roll.pending = 0.0;
            }
        }
        self.last = if moving { Some(now) } else { None };
        moving
    }

    fn lane_under(&self, x: f32) -> Option<usize> {
        self.lanes.iter().position(|lane| !lane.fill && x >= lane.x && x <= lane.x + lane.width)
    }
}

fn shifted(cursor: mouse::Cursor, by: Vector) -> mouse::Cursor {
    match cursor {
        mouse::Cursor::Available(p) => mouse::Cursor::Available(p - by),
        other => other,
    }
}

impl<Message, K: Copy + Eq + Hash + 'static> Lanes<'_, Message, K> {
    fn keys(&self) -> Vec<K> {
        self.pieces.iter().map(|(key, _)| *key).collect()
    }
}

impl<Message, K: Copy + Eq + Hash + 'static> Widget<Message, Theme, Renderer> for Lanes<'_, Message, K> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<K>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.keys()))
    }

    fn children(&self) -> Vec<Tree> {
        self.pieces.iter().map(|(_, piece)| Tree::new(piece)).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State<K>>();
        crate::ui::panels::reconcile(&mut state.keys, &mut tree.children, &self.pieces, false);
    }

    fn size(&self) -> Size<Length> {
        Size { width: Length::Fill, height: Length::Fill }
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> Node {
        let size = limits.max();
        let lanes: Vec<Lane<K>> = (self.plan)(size.width)
            .into_iter()
            .map(|mut lane| {
                lane.keys.retain(|key| self.pieces.iter().any(|(own, _)| own == key));
                lane
            })
            .collect();
        let mut nodes: Vec<Node> = self.pieces.iter().map(|_| Node::new(Size::ZERO)).collect();
        let mut targets = HashMap::new();
        let mut mosts = Vec::with_capacity(lanes.len());
        for (at, lane) in lanes.iter().enumerate() {
            let mut y = if lane.fill { 0.0 } else { self.top };
            for key in &lane.keys {
                let Some(index) = self.pieces.iter().position(|(own, _)| own == key) else {
                    continue;
                };
                let fits = if lane.fill {
                    layout::Limits::new(Size::new(lane.width, size.height), Size::new(lane.width, size.height))
                } else {
                    layout::Limits::new(Size::new(lane.width, 0.0), Size::new(lane.width, f32::INFINITY))
                };
                let node = self.pieces[index].1.as_widget_mut().layout(&mut tree.children[index], renderer, &fits);
                let height = node.size().height;
                let target = Point::new(lane.x, y);
                nodes[index] = node.move_to(target);
                targets.insert(*key, (at, target));
                y += height + self.spacing;
                if lane.fill {
                    break;
                }
            }
            let content = if lane.keys.is_empty() || lane.fill { 0.0 } else { y - self.spacing + self.bottom };
            mosts.push((content - size.height).max(0.0));
        }
        tree.state.downcast_mut::<State<K>>().replan(lanes, targets, mosts);
        Node::with_children(size, nodes)
    }

    fn operate(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        let state = tree.state.downcast_ref::<State<K>>();
        for (((key, piece), child), place) in self.pieces.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            if state.targets.contains_key(key) {
                piece.as_widget_mut().operate(child, place, renderer, operation);
            }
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
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State<K>>();
        if let iced::Event::Window(iced::window::Event::RedrawRequested(now)) = event {
            if state.step(*now) {
                shell.request_redraw();
            }
        }
        let inside = if cursor.is_over(bounds) { cursor } else { mouse::Cursor::Unavailable };
        let clip = bounds.intersection(viewport).unwrap_or_default();
        for (((key, piece), child), place) in self.pieces.iter_mut().zip(tree.children.iter_mut()).zip(layout.children()) {
            let Some(by) = state.offset(key, bounds, place.bounds(), self.inset) else { continue };
            piece.as_widget_mut().update(child, event, place, shifted(inside, by), renderer, clipboard, shell, &(clip - by));
        }
        if shell.is_event_captured() {
            return;
        }
        let iced::Event::Mouse(mouse::Event::WheelScrolled { delta }) = event else {
            return;
        };
        let Some(at) = cursor.position_in(bounds) else {
            return;
        };
        let state = tree.state.downcast_mut::<State<K>>();
        let Some(lane) = state.lane_under(at.x) else {
            return;
        };
        let roll = &mut state.rolls[lane];
        if roll.most <= 0.0 {
            return;
        }
        match *delta {
            mouse::ScrollDelta::Lines { y, .. } => roll.pending -= y * LINE,
            mouse::ScrollDelta::Pixels { y, .. } => {
                roll.pending = 0.0;
                roll.at = (roll.at - y).clamp(0.0, roll.most);
            }
        }
        state.last = None;
        shell.capture_event();
        shell.request_redraw();
    }

    fn mouse_interaction(&self, tree: &Tree, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction {
        let bounds = layout.bounds();
        if !cursor.is_over(bounds) {
            return mouse::Interaction::None;
        }
        let state = tree.state.downcast_ref::<State<K>>();
        self.pieces
            .iter()
            .zip(tree.children.iter())
            .zip(layout.children())
            .filter_map(|(((key, piece), child), place)| {
                let by = state.offset(key, bounds, place.bounds(), self.inset)?;
                Some(piece.as_widget().mouse_interaction(child, place, shifted(cursor, by), &(*viewport - by), renderer))
            })
            .max()
            .unwrap_or_default()
    }

    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) {
        use iced::advanced::Renderer as _;
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };
        let state = tree.state.downcast_ref::<State<K>>();
        let inside = if cursor.is_over(bounds) { cursor } else { mouse::Cursor::Unavailable };
        let mut order = Vec::with_capacity(self.pieces.len());
        for (index, ((key, _), place)) in self.pieces.iter().zip(layout.children()).enumerate() {
            let Some((lane, target)) = state.targets.get(key) else { continue };
            let Some(by) = state.offset(key, bounds, place.bounds(), self.inset) else { continue };
            if !crate::ui::panels::visible(place.bounds() + by, &clip) {
                continue;
            }
            let distance = state.spots[key].point() - *target;
            let moving = distance.x.abs() >= 0.5 || distance.y.abs() >= 0.5;
            let layer = if state.lanes[*lane].fill { 0 } else if moving { 2 } else { 1 };
            order.push((layer, index, place, by));
        }
        order.sort_unstable_by_key(|&(layer, index, _, _)| (layer, index));
        renderer.with_layer(clip, |renderer| {
            for (_, index, place, by) in order {
                let (_, piece) = &self.pieces[index];
                let moved = Transformation::translate(by.x, by.y);
                renderer.with_transformation(moved, |renderer| {
                    piece.as_widget().draw(&tree.children[index], renderer, theme, style, place, shifted(inside, by), &(clip * moved.inverse()));
                });
            }
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let bounds = layout.bounds();
        let state = tree.state.downcast_ref::<State<K>>();
        let inset = self.inset;
        let overlays: Vec<_> = self.pieces.iter_mut()
            .zip(tree.children.iter_mut())
            .zip(layout.children())
            .filter_map(|(((key, piece), child), place)| {
                let by = state.offset(key, bounds, place.bounds(), inset)?;
                piece.as_widget_mut().overlay(child, place, renderer, viewport, translation + by)
            })
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }
}

impl<'a, Message: 'a, K: Copy + Eq + Hash + 'static> From<Lanes<'a, Message, K>> for Element<'a, Message> {
    fn from(lanes: Lanes<'a, Message, K>) -> Element<'a, Message> {
        Element::new(lanes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets(pairs: &[(u8, usize, f32, f32)]) -> HashMap<u8, (usize, Point)> {
        pairs.iter().map(|(key, lane, x, y)| (*key, (*lane, Point::new(*x, *y)))).collect()
    }

    #[test]
    fn a_panel_moving_to_another_lane_glides_from_where_it_was_seen() {
        let mut state = State::new(vec![0u8, 1]);
        state.replan(vec![Lane::stack(0.0, 100.0, [0u8]), Lane::stack(200.0, 100.0, [1u8])], targets(&[(0, 0, 0.0, 0.0), (1, 1, 200.0, 0.0)]), vec![0.0, 300.0]);
        state.rolls[1].at = 120.0;
        assert_eq!(state.shown(&1), Some(Point::new(200.0, -120.0)));
        state.replan(vec![Lane::stack(0.0, 300.0, [0u8, 1])], targets(&[(0, 0, 0.0, 0.0), (1, 0, 0.0, 140.0)]), vec![0.0]);
        assert_eq!(state.shown(&1), Some(Point::new(200.0, -120.0)), "the panel jumped when the lanes changed");
        let start = Instant::now();
        for frame in 1..=120 {
            state.step(start + std::time::Duration::from_millis(frame * 16));
        }
        assert_eq!(state.shown(&1), Some(Point::new(0.0, 140.0)), "the panel never arrived");
    }

    #[test]
    fn profile_tiles_use_the_same_position_while_zooming_and_scrolling() {
        let mut state = State::new(vec![0u8]);
        state.replan(vec![Lane::stack(0., 200., [0u8])], targets(&[(0, 0, 0., 100.)]), vec![90.]);
        state.rolls[0].at = 50.;
        let frame = Rectangle::new(Point::new(30., 20.), Size::new(600., 400.));
        let tile = Rectangle::new(Point::new(30., 120.), Size::new(200., 100.));
        assert_eq!(state.offset(&0, frame, tile, 0.), Some(Vector::new(0., -50.)));
        assert_eq!(state.offset(&0, frame, tile, 0.1), Some(Vector::new(20., -40.)));
    }

    #[test]
    fn a_lane_scrolls_no_further_than_its_panels() {
        let mut state = State::new(vec![0u8]);
        state.replan(vec![Lane::stack(0.0, 100.0, [0u8])], targets(&[(0, 0, 0.0, 0.0)]), vec![80.0]);
        state.rolls[0].pending = 500.0;
        let start = Instant::now();
        for frame in 1..=60 {
            state.step(start + std::time::Duration::from_millis(frame * 16));
        }
        assert_eq!(state.rolls[0].at, 80.0);
        state.replan(vec![Lane::stack(0.0, 100.0, [0u8])], targets(&[(0, 0, 0.0, 0.0)]), vec![30.0]);
        assert_eq!(state.rolls[0].at, 30.0, "a taller window left the lane scrolled past its end");
    }
}
