// Each resolve occupies a whole physical viewport. Keep the busiest frame
// of two consecutive windows, so a short transition cannot cause allocation
// churn. If the window stays much smaller, retire the attachment as well.
const WINDOW: u8 = 24;

#[derive(Default, Debug)]
pub(super) struct Retention {
    frames: u8,
    groups: usize,
    fits: bool,
    previous: Option<(usize, bool)>,
}

impl Retention {
    pub(super) fn used(&mut self, group: usize) {
        self.groups = self.groups.max(group + 1);
    }

    // None keeps the allocation. Zero releases the entire set of targets.
    pub(super) fn finish(&mut self, pixels: u64, allocated: u64) -> Option<usize> {
        self.fits |= pixels > allocated / 2;
        self.frames += 1;
        if self.frames < WINDOW {
            return None;
        }
        self.frames = 0;
        let current = (
            std::mem::take(&mut self.groups),
            std::mem::take(&mut self.fits),
        );
        let previous = self.previous.replace(current)?;
        Some(if current.1 || previous.1 {
            current.0.max(previous.0)
        } else {
            0
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(history: &mut Retention, groups: usize, area: u64) -> Option<usize> {
        for _ in 1..WINDOW {
            assert_eq!(history.finish(area, 100), None);
        }
        if groups > 0 {
            history.used(groups - 1);
        }
        history.finish(area, 100)
    }

    #[test]
    fn transient_groups_are_reused_then_released() {
        let mut state = Retention::default();
        state.used(5);
        assert_eq!(window(&mut state, 2, 100), None);
        assert_eq!(window(&mut state, 1, 100), Some(6));
        assert_eq!(window(&mut state, 2, 100), Some(2));
        assert_eq!(window(&mut state, 0, 100), Some(2));
        assert_eq!(window(&mut state, 0, 100), Some(0));
    }

    #[test]
    fn shrinking_must_last_across_frames() {
        let mut state = Retention::default();
        assert_eq!(window(&mut state, 1, 51), None);
        assert_eq!(window(&mut state, 1, 40), Some(1));
        assert_eq!(window(&mut state, 2, 100), Some(2));
        assert_eq!(window(&mut state, 2, 50), Some(2));
        assert_eq!(window(&mut state, 2, 50), Some(0));
    }
}
