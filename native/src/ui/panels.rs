//! Shared operations for keyed panels in grids and independently scrolling lanes.
use iced::advanced::widget::Tree;
use iced::{Element, Point, Rectangle, Vector};
use std::collections::HashMap;
use std::hash::Hash;

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Spring {
    pub(crate) x: f32,
    v: f32,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Feel {
    pub(crate) omega: f32,
    pub(crate) zeta: f32,
}

pub(crate) const FLOW: Feel = Feel { omega: 15.0, zeta: 0.92 };
impl Spring {
    pub(crate) fn at(x: f32) -> Self {
        Spring { x, v: 0.0 }
    }

    pub(crate) fn step(&mut self, target: f32, dt: f32, feel: Feel) -> bool {
        self.advance(target, dt, feel, 0.05)
    }

    pub(crate) fn step_fraction(&mut self, target: f32, dt: f32, feel: Feel) -> bool {
        self.advance(target, dt, feel, 0.001)
    }

    fn advance(&mut self, target: f32, dt: f32, feel: Feel, tolerance: f32) -> bool {
        if self.x == target && self.v == 0.0 {
            return false;
        }
        let slices = (dt / (1.0 / 240.0)).ceil().max(1.0) as usize;
        let h = dt / slices as f32;
        for _ in 0..slices {
            let pull = feel.omega * feel.omega * (target - self.x) - 2.0 * feel.zeta * feel.omega * self.v;
            self.v += pull * h;
            self.x += self.v * h;
        }
        let resting = (target - self.x).abs() < tolerance && self.v.abs() < 10.0 * tolerance;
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Change {
    Stable,
    Reordered,
    Replaced,
}

/// Keys are unique within a collection. A new collection must not inherit
/// widget state even if its keys happen to match the previous ones.
pub(crate) fn reconcile<K: Copy + Eq + Hash, M>(
    keys: &mut Vec<K>,
    children: &mut Vec<Tree>,
    panels: &[(K, Element<'_, M>)],
    reset: bool,
) -> Change {
    if !reset && keys.iter().copied().eq(panels.iter().map(|(key, _)| *key)) {
        for (child, (_, panel)) in children.iter_mut().zip(panels) {
            child.diff(panel);
        }
        return Change::Stable;
    }

    if reset {
        keys.clear();
        children.clear();
        for (key, panel) in panels {
            keys.push(*key);
            children.push(Tree::new(panel));
        }
        return Change::Replaced;
    }

    let mut previous: HashMap<_, _> = keys.drain(..).zip(children.drain(..)).collect();
    let mut change = Change::Reordered;
    for (key, panel) in panels {
        keys.push(*key);
        children.push(match previous.remove(key) {
            Some(mut child) => {
                child.diff(panel);
                child
            }
            None => {
                change = Change::Replaced;
                Tree::new(panel)
            }
        });
    }
    if previous.is_empty() { change } else { Change::Replaced }
}

/// Test the animated bounds, leaving room for shadows and hover highlights.
/// Overlays (including a dragged panel) have their own draw pass.
pub(crate) fn visible(bounds: Rectangle, viewport: &Rectangle) -> bool {
    bounds.expand(24.0).intersection(viewport).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::widget::Space;

    #[test]
    fn stable_and_moved_panels_keep_their_own_tree_but_a_new_collection_resets_it() {
        let panels = |keys: &[u8]| keys.iter().map(|k| (*k, Element::<()>::from(Space::new()))).collect::<Vec<_>>();
        let mut keys = vec![];
        let mut children = vec![];
        let original = panels(&[1, 2]);
        assert_eq!(reconcile(&mut keys, &mut children, &original, false), Change::Replaced);
        children[0].state = iced::advanced::widget::tree::State::new(42u8);
        assert_eq!(reconcile(&mut keys, &mut children, &original, false), Change::Stable);
        assert_eq!(reconcile(&mut keys, &mut children, &panels(&[2, 1]), false), Change::Reordered);
        assert_eq!(*children[1].state.downcast_ref::<u8>(), 42);
        assert_eq!(reconcile(&mut keys, &mut children, &panels(&[1]), false), Change::Replaced);
        assert_eq!(*children[0].state.downcast_ref::<u8>(), 42);
        assert_eq!(reconcile(&mut keys, &mut children, &panels(&[1]), true), Change::Replaced);
        assert!(matches!(children[0].state, iced::advanced::widget::tree::State::None));
    }

    #[test]
    fn panels_just_outside_the_viewport_can_still_cast_shadows() {
        let viewport = Rectangle::with_size(iced::Size::new(300., 200.));
        let panel = |y| Rectangle { y, height: 50., ..viewport };
        assert!(visible(panel(-55.), &viewport));
        assert!(visible(panel(205.), &viewport));
        assert!(!visible(panel(300.), &viewport));
        assert!(!visible(panel(-150.), &viewport));
    }
}
