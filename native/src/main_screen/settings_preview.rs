use super::{live, prefs, render, Main, Message, Overlay, Side, Task};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Default)]
pub(super) struct Sample {
    serial: u64,
    control: Option<Arc<live::Control>>,
    source: Option<PathBuf>,
    style: Option<(Option<PathBuf>, render::Play)>,
    changed: Option<Instant>,
    position: f64,
    pub title: Option<String>,
    pub frame: Option<crate::film::Frame>,
    pub failed: bool,
}

impl Sample {
    pub fn active(&self) -> bool {
        self.source.is_some()
    }

    pub fn suspend(&self, suspended: bool) {
        if let Some(control) = &self.control {
            control.suspend(suspended);
        }
    }

    fn stop(&mut self) {
        self.serial += 1;
        if let Some(control) = self.control.take() {
            control.stop();
        }
    }

    pub fn clear(&mut self) {
        self.stop();
        *self = Self {
            serial: self.serial,
            ..Default::default()
        };
    }

    pub fn receive(&mut self, serial: u64, picture: live::Frame) {
        if self.serial != serial || self.control.is_none() {
            return;
        }
        match picture {
            live::Frame::Picture {
                frame,
                at_ms,
                from_ms,
                to_ms,
            } => {
                self.position = ((at_ms - from_ms) / (to_ms - from_ms).max(1.)).clamp(0., 1.);
                self.frame = Some(frame);
            }
            live::Frame::Failed(_) | live::Frame::Ended => {
                self.stop();
                self.frame = None;
                self.failed = true;
            }
        }
    }
}

impl Main {
    pub(super) fn preview_open(&self) -> bool {
        !self.gallery
            && self.overlay == Overlay::Settings
            && self.side == Side::App
            && !self.skin_room
            && matches!(self.prefs_page, prefs::Page::Skins | prefs::Page::Render)
    }

    pub(super) fn preview_visible(&self) -> bool {
        self.preview_open()
            && !self.hidden
            && !self.minimized
            && (!self.settings.pause_unfocused || self.focus_lost.is_none()
                || crate::REHEARSAL.get().is_some_and(|r| r.snap_to.is_some()))
    }

    pub(super) fn preview_pulse(&mut self) -> Task<Message> {
        if !self.preview_visible() {
            return Task::none();
        }
        let Some(entry) = self
            .chosen_entry()
            .filter(|e| e.map.is_some())
            .or_else(|| self.entries().iter().find(|e| e.map.is_some()))
        else {
            if self.sample.active() {
                self.sample.clear();
            }
            return Task::none();
        };
        let play = render::Play::of(&self.settings);
        let selected = self.settings.skin.as_ref().filter(|_| self.prefs_page != prefs::Page::Render || self.settings.skin_export);
        let same = self.sample.source.as_ref() == Some(&entry.path);
        if !same
            || !self
                .sample
                .style
                .as_ref()
                .is_some_and(|(skin, p)| skin.as_ref() == selected && *p == play)
        {
            let source = entry.path.clone();
            let title = entry.map_line();
            if !same {
                self.sample.clear();
                self.sample.position = 0.35;
            } else {
                self.sample.stop();
            }
            self.sample.source = Some(source);
            self.sample.title = title;
            self.sample.style = Some((selected.cloned(), play));
            self.sample.changed = Some(Instant::now());
            self.sample.failed = false;
            return Task::none();
        }
        if let Some(control) = &self.sample.control {
            control.request();
            return Task::none();
        }
        if self.sample.failed
            || self
                .sample
                .changed
                .is_some_and(|at| at.elapsed() < Duration::from_millis(100))
        {
            return Task::none();
        }
        let ask = live::Ask {
            replay: entry.path.clone(),
            map: entry.map.as_ref().unwrap().file.clone(),
            map_hash: entry.map_hash.clone(),
            skin: selected.cloned(),
            start: self.sample.position,
            once: false,
        };
        let serial = self.sample.serial;
        let control = Arc::new(live::Control::preview(play));
        self.sample.control = Some(control.clone());
        live::play(ask, control).map(move |frame| Message::PreviewPicture(serial, frame))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_rejects_stale_frames_and_keeps_position() {
        let control = Arc::new(live::Control::preview(render::Play::default()));
        let mut sample = Sample {
            control: Some(control.clone()),
            serial: 4,
            ..Default::default()
        };
        sample.receive(3, live::Frame::Failed("old".into()));
        assert!(!sample.failed);
        sample.receive(
            4,
            live::Frame::Picture {
                frame: crate::film::Frame::new(1, 1, 1, vec![0; 4]),
                at_ms: 125.,
                from_ms: 100.,
                to_ms: 200.,
            },
        );
        assert_eq!(sample.position, 0.25);
        sample.suspend(true);
        assert!(control.suspended() && sample.frame.is_some());
        sample.suspend(false);
        assert!(!control.suspended());
        sample.stop();
        assert!(sample.frame.is_some());
        sample.clear();
        assert!(sample.frame.is_none());
        assert_ne!(sample.serial, 4);
    }
}
