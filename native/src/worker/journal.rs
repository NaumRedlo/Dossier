use super::{Getting, Step};
use std::path::Path;
use std::time::Instant;

const LIMIT: usize = 100;

pub const CYCLE: &[&str] = &[
    "worker-taken", "worker-getting-replay", "worker-getting-map", "worker-getting-skin",
    "worker-read-replay", "worker-read-map", "worker-judge", "worker-prepare",
    "worker-drawing", "worker-check-render", "worker-polishing", "worker-fit",
    "worker-verify", "worker-sending", "worker-confirm", "worker-accepted",
];

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Phase {
    pub key: String,
    pub elapsed_ms: u64,
    pub progress: Option<(u64, u64)>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

impl Phase {
    pub fn rate(&self) -> Option<u64> {
        let (done, _) = self.progress?;
        (self.elapsed_ms >= 100 && done > 0).then(|| done.saturating_mul(1000) / self.elapsed_ms)
    }

    pub fn warning(&self) -> bool {
        matches!(self.key.as_str(), "worker-mirror-error" | "worker-archive-error" | "worker-map-mismatch" | "worker-retry-skin" | "worker-retry-replay")
    }
}

fn phase(step: &Step) -> Option<&'static str> {
    Some(match step {
        Step::Taken { .. } => "worker-taken",
        Step::Getting { what: Getting::Replay, .. } => "worker-getting-replay",
        Step::Getting { what: Getting::Map, .. } => "worker-getting-map",
        Step::Getting { what: Getting::Skin, .. } => "worker-getting-skin",
        Step::Stage { key, .. } | Step::Detail { key, .. } => key,
        Step::Drawing { .. } => "worker-drawing",
        Step::Polishing { .. } => "worker-polishing",
        Step::Sending { .. } => "worker-sending",
        Step::Delivered { .. } => "worker-accepted",
        _ => return None,
    })
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Entry {
    pub time: String,
    pub title: String,
    pub stage: String,
    pub seconds: Option<u64>,
    pub reason: Option<String>,
    #[serde(default)]
    pub phases: Vec<Phase>,
}

#[derive(Debug, Default, Clone)]
pub struct Journal {
    pub entries: Vec<Entry>,
    pub returns_only: bool,
    pub page: usize,
    pub storage_error: bool,
    started: Option<Instant>,
    phase_started: Option<Instant>,
    pub phases: Vec<Phase>,
    pub expanded: bool,
    pub expanded_entry: Option<usize>,
}

impl Journal {
    pub fn load() -> Self {
        Self::read(&crate::sources::own_root().join("worker-history.json"))
    }

    fn read(path: &Path) -> Self {
        let mut journal = Self::default();
        match std::fs::read(path) {
            Ok(data) => match serde_json::from_slice::<Vec<Entry>>(&data) {
                Ok(mut entries) => {
                    entries.truncate(LIMIT);
                    journal.entries = entries;
                }
                Err(_) => journal.storage_error = true,
            },
            Err(e) => journal.storage_error = e.kind() != std::io::ErrorKind::NotFound,
        }
        journal
    }

    pub fn visible(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|entry| !self.returns_only || entry.reason.is_some())
    }

    fn track(&mut self, now: Instant, step: &Step) {
        if matches!(step, Step::Taken { .. }) {
            self.started = Some(now);
            self.phases.clear();
        }
        if let (Some(last), Some(start)) = (self.phases.last_mut(), self.phase_started) {
            last.elapsed_ms = now.duration_since(start).as_millis() as u64;
        }
        if let Some(key) = phase(step) {
            if self.phases.last().is_none_or(|last| last.key != key) {
                self.phase_started = Some(now);
                self.phases.push(Phase { key: key.into(), elapsed_ms: 0, progress: None, detail: String::new() });
            }
            if let Step::Detail { detail, progress, .. } = step {
                let last = self.phases.last_mut().unwrap();
                last.detail.clone_from(detail);
                last.progress = *progress;
            }
            if let Step::Drawing { done, of, .. } | Step::Sending { done, of, .. } = step {
                self.phases.last_mut().unwrap().progress = Some((*done, *of));
            }
        }
    }

    pub fn observe(&mut self, now: Instant, step: &Step) {
        self.track(now, step);
        let (title, reason) = match step {
            Step::Delivered { title } => (title, None),
            Step::HandedBack { title, reason } => (title, Some(reason.chars().take(500).collect())),
            _ => return,
        };
        let stage = self.phases.last().map_or("worker-taken", |p| p.key.as_str());
        let entry = Entry {
            time: jiff::Zoned::now().strftime("%d.%m.%Y %H:%M:%S").to_string(),
            title: title.chars().take(300).collect(),
            stage: stage.into(),
            seconds: self.started.take().map(|start| now.duration_since(start).as_secs()),
            reason,
            phases: std::mem::take(&mut self.phases),
        };
        self.expanded_entry = self.expanded.then_some(0);
        self.append(entry, &crate::sources::own_root().join("worker-history.json"));
    }

    fn append(&mut self, entry: Entry, path: &Path) {
        self.entries.insert(0, entry);
        self.entries.truncate(LIMIT);
        self.page = 0;
        let temp = path.with_extension(format!("{}.tmp", std::process::id()));
        self.storage_error = serde_json::to_vec(&self.entries)
            .map_err(std::io::Error::other)
            .and_then(|data| std::fs::write(&temp, data))
            .and_then(|_| std::fs::rename(temp, path))
            .is_err();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_history_without_details_or_phases_still_loads() {
        let old = r#"[{"time":"00:00","title":"A","stage":"worker-accepted","seconds":5,"reason":null},
            {"time":"00:01","title":"B","stage":"worker-sending","seconds":7,"reason":"409",
             "phases":[{"key":"worker-sending","elapsed_ms":2000,"progress":[4096,8192]}]}]"#;
        let entries: Vec<Entry> = serde_json::from_str(old).unwrap();
        assert!(entries[0].phases.is_empty());
        assert_eq!(entries[1].phases[0].detail, "");
        assert_eq!(entries[1].phases[0].rate(), Some(2048));
    }

    #[test]
    fn download_without_content_length_keeps_mirror_and_measured_rate_after_reload() {
        use crate::maps::{Trace, Step as M};
        let mut log = Journal::default();
        let start = Instant::now();
        for (ms, done) in [(0, 0), (500, 300), (2000, 1000)] {
            let event = Trace::Progress(M::Downloading { from: "osu.direct", done, total: None });
            let step = super::super::map_event("test", event).unwrap();
            log.track(start + std::time::Duration::from_millis(ms), &step);
        }
        let saved = serde_json::to_string(&log.phases).unwrap();
        let phases: Vec<Phase> = serde_json::from_str(&saved).unwrap();
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0].detail, "osu.direct");
        assert_eq!(phases[0].progress, Some((1000, 0)));
        assert_eq!(phases[0].rate(), Some(500));
    }

    #[test]
    fn mirror_retry_keeps_first_attempt_separate() {
        use crate::maps::Trace;
        let mut log = Journal::default();
        for event in [Trace::Connecting("first"), Trace::Retry("worker-mirror-error"), Trace::Connecting("second")] {
            log.track(Instant::now(), &super::super::map_event("test", event).unwrap());
        }
        assert_eq!(log.phases[0].detail, "first");
        assert!(log.phases[1].warning());
        assert_eq!(log.phases[2].detail, "second");
        assert_eq!(log.phases[2].rate(), None);
    }

    #[test]
    fn repeated_progress_updates_one_phase_and_new_task_resets_it() {
        let mut log = Journal::default();
        let start = Step::Taken { title: "test".into() };
        log.track(Instant::now(), &start);
        for done in [0, 25, 100] {
            log.track(Instant::now(), &Step::Sending { title: "test".into(), done, of: 100 });
        }
        log.track(Instant::now(), &Step::Stage { title: "test".into(), key: "worker-confirm" });
        assert_eq!(log.phases.len(), 3);
        assert_eq!(log.phases[1].progress, Some((100, 100)));
        assert_eq!(log.phases[2].key, "worker-confirm");
        log.track(Instant::now(), &start);
        assert_eq!(log.phases.len(), 1);
    }

    #[test]
    fn history_survives_restart_and_filters_returns_without_losing_successes() {
        let path = std::env::temp_dir().join(format!("worker-history-{}.json", std::process::id()));
        let mut journal = Journal::default();
        let mut entry = Entry { time: String::new(), title: "ok".into(), stage: "worker-sending".into(), seconds: Some(50), reason: None, phases: vec![] };
        journal.entries = vec![entry.clone(); LIMIT];
        entry.title = "Nhelv".into();
        entry.reason = Some("409".into());
        journal.append(entry, &path);
        assert!(!journal.storage_error);
        let mut loaded = Journal::read(&path);
        std::fs::remove_file(path).unwrap();
        assert_eq!(loaded.visible().count(), LIMIT);
        loaded.returns_only = true;
        assert_eq!(loaded.visible().count(), 1);
        assert_eq!(loaded.visible().next().unwrap().title, "Nhelv");
    }
}
