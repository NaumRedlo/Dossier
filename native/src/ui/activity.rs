//! Track pointer activity without a page update for every cursor event.
//! Widgets still receive the original events from iced, including during drags.
use iced::{mouse, Event, Point, Subscription};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
struct Motion {
    latest: Option<(Point, Instant)>,
    wake: bool,
}

#[derive(Default)]
pub(crate) struct Pointer(Arc<Mutex<Motion>>);

// A cloned screen has its own idle timer. Only its subscription shares the clock.
impl Clone for Pointer {
    fn clone(&self) -> Self {
        Self(Arc::new(Mutex::new(self.0.lock().unwrap().clone())))
    }
}

#[derive(Clone)]
struct Observer(Arc<Mutex<Motion>>);

impl Hash for Observer {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Changes in position must not cause iced to restart this subscription.
        std::ptr::hash(Arc::as_ptr(&self.0), state);
    }
}

impl Motion {
    // None for duplicate events, Some(true) only for the first move after rest.
    fn record(&mut self, position: Point, now: Instant) -> Option<bool> {
        if self.latest.is_some_and(|(last, _)| last == position) {
            return None;
        }
        self.latest = Some((position, now));
        Some(std::mem::take(&mut self.wake))
    }
}

impl Pointer {
    pub(crate) fn wakeups(&self) -> Subscription<()> {
        iced::event::listen_with(|event, _, _| match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => Some(position),
            _ => None,
        })
        .with(Observer(self.0.clone()))
        .filter_map(|(observer, position)| {
            let wake = observer
                .0
                .lock()
                .unwrap()
                .record(position, Instant::now())?;
            crate::updates::touched();
            wake.then_some(())
        })
    }

    pub(crate) fn moved(&self, position: Point, now: Instant) -> bool {
        self.0.lock().unwrap().record(position, now).is_some()
    }

    pub(crate) fn latest(&self) -> Option<Instant> {
        self.0.lock().unwrap().latest.map(|(_, at)| at)
    }

    // Check the threshold and arm the wakeup under one lock. A move concurrent
    // with going idle must either prevent rest or immediately wake the screen.
    pub(crate) fn arm_if_idle(&self, now: Instant, after: Duration) -> bool {
        let mut motion = self.0.lock().unwrap();
        if motion
            .latest
            .is_some_and(|(_, at)| now.saturating_duration_since(at) < after)
        {
            return false;
        }
        motion.wake = true;
        true
    }

    pub(crate) fn disarm(&self) {
        self.0.lock().unwrap().wake = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::subscription::{self, Event as RuntimeEvent};
    use iced::futures::{executor::block_on, stream, StreamExt};

    fn send(pointer: &Pointer, points: impl IntoIterator<Item = Point>) -> usize {
        let recipe = subscription::into_recipes(pointer.wakeups())
            .into_iter()
            .next()
            .unwrap();
        let window = iced::window::Id::unique();
        let events: Vec<_> = points
            .into_iter()
            .enumerate()
            .map(|(i, position)| RuntimeEvent::Interaction {
                window,
                event: Event::Mouse(mouse::Event::CursorMoved { position }),
                status: if i % 2 == 0 {
                    iced::event::Status::Captured
                } else {
                    iced::event::Status::Ignored
                },
            })
            .collect();
        block_on(recipe.stream(Box::pin(stream::iter(events))).count())
    }

    #[test]
    fn a_sweep_never_rebuilds_an_awake_page_and_wakes_a_sleeping_one_once() {
        let pointer = Pointer::default();
        let sweep = || (0..1_000).map(|x| Point::new(x as f32, 80.));
        assert_eq!(send(&pointer, sweep()), 0);
        let last = pointer.latest().unwrap();
        let after = Duration::from_secs(120);
        assert!(!pointer.arm_if_idle(last + after - Duration::from_millis(1), after));
        assert!(pointer.arm_if_idle(last + after, after));
        assert_eq!(send(&pointer, [Point::new(999., 80.); 10]), 0);
        assert_eq!(pointer.latest(), Some(last));
        assert_eq!(send(&pointer, sweep()), 1);
        assert_eq!(send(&pointer, sweep()), 0);
    }

    #[test]
    fn waking_by_keyboard_disarms_the_pointer_of_only_that_window() {
        let one = Pointer::default();
        assert!(one.arm_if_idle(Instant::now(), Duration::from_secs(1)));
        let other = one.clone();
        one.disarm();
        assert_eq!(send(&one, [Point::ORIGIN]), 0);
        assert_eq!(send(&other, [Point::ORIGIN]), 1);
    }
}
