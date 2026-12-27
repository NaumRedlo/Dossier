//! Positions of games and date headings in the scrollable timeline.
use super::{when, Running, Words};
use std::sync::Arc;

pub(super) const DAY: f32 = 34.;
pub(super) const CARD: f32 = 78.;
pub(super) const STRIDE: f32 = CARD + 9.;

#[derive(Debug, Clone, Copy)]
pub(super) struct Band {
    pub(super) top: f32,
    pub(super) heading: Option<i64>,
}

impl Band {
    pub(super) fn end(&self) -> f32 {
        self.top + if self.heading.is_some() { DAY } else { 0. } + STRIDE
    }
}

pub(super) fn bands<'a>(rows: impl IntoIterator<Item = &'a Running>, w: &Words, now: i64) -> Arc<[Band]> {
    let mut previous = None;
    let mut top = 0.;
    rows.into_iter()
        .map(|duel| {
            let heading = when(duel, now).filter(|&at| {
                let day = w.days_back(at, now);
                let changed = previous != Some(day);
                previous = Some(day);
                changed
            });
            let band = Band { top, heading };
            top = band.end();
            band
        })
        .collect()
}

pub(super) fn visible_bands(layout: &[Band], offset: f32, height: f32) -> std::ops::Range<usize> {
    let first = layout.partition_point(|band| band.end() <= offset);
    let last = layout.partition_point(|band| band.top < offset + height);
    first..last.max(first)
}

#[cfg(test)]
#[test]
fn only_visible_games_and_their_neighbours_are_built_without_losing_day_headers() {
    use super::state::BUFFER;
    use crate::ui::collection;
    let w = Words::new(crate::lang::Lang::Ru);
    let rows = (0..1000)
        .map(|id| Running {
            seconds_ago: Some((id / 5) * 86_400),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    let bands = bands(&rows, &w, 1_800_000_000);
    assert!(bands[0].heading.is_some());
    assert!(bands[1].heading.is_none());
    assert_eq!(bands[5].top, DAY + 5. * STRIDE);
    assert_eq!(bands[999].end(), 200. * DAY + 1000. * STRIDE);
    for first in [0, 3, 5, 401, 995] {
        let visible = visible_bands(&bands, bands[first].top, 600.);
        assert_eq!(visible.start, first);
        let built = collection::window(rows.len(), visible.start, visible.len(), BUFFER);
        assert!(built.len() <= 7 + 2 * BUFFER);
        assert!(built.start <= visible.start && visible.end <= built.end);
        let before = bands[built.start].top;
        let actual: f32 = bands[built.clone()].iter().map(|b| b.end() - b.top).sum();
        let after = bands.last().unwrap().end() - bands[built.end - 1].end();
        assert_eq!(before + actual + after, bands.last().unwrap().end());
    }
}
