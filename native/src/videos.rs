use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::library::Entry;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Video {
    pub path: PathBuf,
    pub replay: PathBuf,
    pub replay_hash: String,
    pub map_hash: String,
    pub player: String,
    pub song: String,
    pub version: String,
    pub mods: Vec<String>,
    pub length_ms: i64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub size: u64,
    pub made_at: i64,
    pub sent_at: Option<i64>,
    pub background: Option<PathBuf>,
    #[serde(default)]
    pub remote: Option<u64>,
    #[serde(default)]
    pub look: Option<crate::inbox::Look>,
}

impl Video {
    pub fn from_render(entry: &Entry, path: PathBuf, length_ms: i64, width: u32, height: u32, fps: f64) -> Video {
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let (song, version, background) = match &entry.map {
            Some(map) => (format!("{} — {}", map.artist, map.title), map.version.clone(), map.background.clone()),
            None => match &entry.named {
                Some(named) => (format!("{} — {}", named.artist, named.title), named.version.clone(), None),
                None => (String::new(), String::new(), None),
            },
        };
        Video {
            path,
            replay: entry.path.clone(),
            replay_hash: entry.replay_hash.clone(),
            map_hash: entry.map_hash.clone(),
            player: entry.player.clone(),
            song,
            version,
            mods: entry.mods.clone(),
            length_ms,
            width,
            height,
            fps,
            size,
            made_at: crate::clock::now(),
            sent_at: None,
            background,
            remote: None,
            look: None,
        }
    }

    pub fn map_line(&self) -> String {
        if self.version.is_empty() {
            self.song.clone()
        } else {
            format!("{} [{}]", self.song, self.version)
        }
    }

    pub fn thumb_key(&self) -> String {
        if !self.map_hash.is_empty() {
            self.map_hash.clone()
        } else {
            format!("video:{}", self.path.display())
        }
    }

    pub fn set_id_hint(&self) -> Option<u64> {
        let dir = self.background.as_deref()?.parent()?.file_name()?.to_str()?;
        let digits: String = dir.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        let rest = &dir[digits.len()..];
        if !rest.is_empty() && !rest.starts_with(' ') {
            return None;
        }
        digits.parse::<u64>().ok().filter(|id| *id > 0)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Store {
    pub videos: Vec<Video>,
    #[serde(default)]
    pub deliveries: Deliveries,
    #[serde(skip)]
    at: PathBuf,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Deliveries {
    pub count: u64,
    pub bytes: u64,
    #[serde(default)]
    migrated: bool,
}

pub fn index_path() -> PathBuf {
    crate::settings::Settings::load().renders_dir().join("videos.json")
}

impl Store {
    pub fn load() -> Store {
        Store::at(index_path())
    }

    pub fn at(index: PathBuf) -> Store {
        let mut store: Store = std::fs::read(&index)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        store.at = index;
        if !store.deliveries.migrated {
            for video in store.videos.iter().filter(|v| v.sent_at.is_some()) {
                store.deliveries.count += 1;
                store.deliveries.bytes = store.deliveries.bytes.saturating_add(video.size);
            }
            store.deliveries.migrated = true;
        }
        store.videos.retain(|v| v.path.exists());
        store.videos.sort_by_key(|v| std::cmp::Reverse(v.made_at));
        store
    }

    pub fn save(&self) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(0);

        if self.at.as_os_str().is_empty() {
            return;
        }
        let Some(dir) = self.at.parent() else {
            return;
        };
        let _ = std::fs::create_dir_all(dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let seq = SEQ.fetch_add(1, Ordering::Relaxed);
            let tmp = dir.join(format!("videos.json.{}.{}.part", std::process::id(), seq));
            if std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.at)).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
    }

    pub fn add(&mut self, video: Video) {
        self.videos.retain(|v| v.path != video.path);
        self.videos.insert(0, video);
        self.save();
    }

    pub fn forget(&mut self, path: &Path) {
        self.videos.retain(|v| v.path != path);
        self.save();
    }

    pub fn mark_sent(&mut self, path: &Path, at: i64, bytes: u64) {
        if let Some(video) = self.videos.iter_mut().find(|v| v.path == path) {
            video.sent_at = Some(at);
        }
        self.deliveries.count = self.deliveries.count.saturating_add(1);
        self.deliveries.bytes = self.deliveries.bytes.saturating_add(bytes);
        self.deliveries.migrated = true;
        self.save();
    }

    pub fn remember_remote(&mut self, path: &Path, remote: u64) {
        if let Some(video) = self.videos.iter_mut().find(|v| v.path == path) {
            video.remote = Some(remote);
            self.save();
        }
    }

    pub fn marry(&mut self, entries: &[Entry]) {
        let clean = |s: &str| -> String {
            s.chars()
                .map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                .collect()
        };
        let mut changed = false;
        for video in &mut self.videos {
            if !video.replay_hash.is_empty() {
                if !video.map_hash.is_empty() && video.background.as_deref().is_none_or(|p| !p.is_file()) {
                    if let Some(bg) = entries
                        .iter()
                        .filter(|e| e.map_hash == video.map_hash)
                        .find_map(|e| e.map.as_ref().and_then(|m| m.background.as_ref()).filter(|p| p.is_file()))
                    {
                        video.background = Some(bg.clone());
                        changed = true;
                    }
                }
                continue;
            }
            let Some(entry) = entries.iter().find(|e| {
                (e.player == video.player || clean(&e.player) == video.player)
                    && e.song().is_some_and(|song| song == video.song || clean(&song) == video.song)
            }) else {
                continue;
            };
            video.replay = entry.path.clone();
            video.replay_hash = entry.replay_hash.clone();
            video.map_hash = entry.map_hash.clone();
            video.mods = entry.mods.clone();
            video.background = entry.map.as_ref().and_then(|m| m.background.clone());
            changed = true;
        }
        if changed {
            self.save();
        }
    }

    pub fn total_size(&self) -> u64 {
        self.videos.iter().map(|v| v.size).sum()
    }

    pub fn delivery_totals(&self) -> (u64, u64) {
        if self.deliveries.count > 0 || self.deliveries.bytes > 0 {
            return (self.deliveries.count, self.deliveries.bytes);
        }
        self.videos
            .iter()
            .filter(|video| video.sent_at.is_some())
            .fold((0, 0), |(count, bytes), video| (count.saturating_add(1), bytes.saturating_add(video.size)))
    }

    pub fn refresh_media(&mut self, path: &Path, media: Probe) {
        if let Some(video) = self.videos.iter_mut().find(|v| v.path == path) {
            video.length_ms = media.length_ms;
            video.width = media.width;
            video.height = media.height;
            video.fps = media.fps;
            self.save();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Probe {
    pub length_ms: i64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
}

pub fn probe(ffmpeg: &Path, path: &Path) -> Option<Probe> {
    let out = crate::checks::quiet(ffmpeg).args(["-hide_banner", "-i"]).arg(path).output().ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    read_probe(&text)
}

pub fn read_probe(text: &str) -> Option<Probe> {
    let mut length_ms = None;
    let mut size = None;
    let mut fps = None;
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("Duration: ") {
            let stamp = rest.split(',').next()?.trim();
            let mut parts = stamp.split(':');
            let h: f64 = parts.next()?.parse().ok()?;
            let m: f64 = parts.next()?.parse().ok()?;
            let s: f64 = parts.next()?.parse().ok()?;
            length_ms = Some(((h * 3600.0 + m * 60.0 + s) * 1000.0) as i64);
        }
        if size.is_none() && line.contains("Video:") && !line.contains("(attached pic)") {
            fps = None;
            for part in line.split(',') {
                let part = part.trim();
                if let Some(rate) = part.strip_suffix(" fps") {
                    fps = rate.trim().parse::<f64>().ok().filter(|f| f.is_finite() && *f > 0.0);
                }
                let dims = part.split(' ').next().unwrap_or("");
                if let Some((w, h)) = dims.split_once('x') {
                    if let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>()) {
                        if size.is_none() && w > 0 && h > 0 {
                            size = Some((w, h));
                        }
                    }
                }
            }
        }
    }
    let (width, height) = size?;
    Some(Probe { length_ms: length_ms?, width, height, fps: fps.unwrap_or(60.0) })
}

pub fn named_from_file(stem: &str) -> (String, String, String) {
    let (player, rest) = match stem.split_once(" - ") {
        Some((p, r)) => (p.trim().to_owned(), r.trim()),
        None => (stem.to_owned(), ""),
    };
    let rest = rest.strip_suffix(')').and_then(|line| line.rsplit_once(" ("))
        .filter(|(base, n)| base.ends_with(']') && n.parse::<u32>().is_ok_and(|n| n >= 2))
        .map_or(rest, |(base, _)| base);
    let (song, version) = match crate::library::split_difficulty(rest) {
        Some((song, version)) => (song.trim().to_owned(), version.to_owned()),
        _ => (rest.to_owned(), String::new()),
    };
    (player, song, version)
}

pub fn strays(known: &[Video], dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")))
        .filter(|p| !known.iter().any(|v| &v.path == p))
        .collect();
    found.sort();
    found
}

pub fn adopt(ffmpeg: &Path, path: &Path) -> Option<Video> {
    let probe = probe(ffmpeg, path)?;
    let stem = path.file_stem()?.to_string_lossy();
    let (player, song, version) = named_from_file(&stem);
    let meta = std::fs::metadata(path).ok()?;
    let made_at = meta
        .modified()
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64);
    Some(Video {
        path: path.to_path_buf(),
        replay: PathBuf::new(),
        replay_hash: String::new(),
        map_hash: String::new(),
        player,
        song,
        version,
        mods: Vec::new(),
        length_ms: probe.length_ms,
        width: probe.width,
        height: probe.height,
        fps: probe.fps,
        size: meta.len(),
        made_at,
        sent_at: None,
        background: None,
        remote: None,
        look: None,
    })
}

pub fn to_bin(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_banner_gives_length_size_and_rate() {
        let text = "  Duration: 00:03:51.20, start: 0.000000, bitrate: 3373 kb/s\n  Stream #0:0[0x1](und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709/unknown/unknown, progressive), 1920x1080, 3153 kb/s, 60 fps, 60 tbr, 15360 tbn (default)\n";
        let probe = read_probe(text).unwrap();
        assert_eq!((probe.length_ms, probe.width, probe.height, probe.fps), (231_200, 1920, 1080, 60.0));
    }

    #[test]
    fn dimensions_and_rate_come_from_the_same_stream() {
        let media = read_probe("Duration: 00:01:00.00\nVideo: h264, 1920x1080, 60 fps\nVideo: h264, 640x360, 24 fps").unwrap();
        assert_eq!((media.width, media.height, media.fps), (1920, 1080, 60.0));
    }

    #[test]
    fn fractional_frame_rates_are_not_rounded() {
        let media = read_probe("Duration: 00:00:02.00, start: 0.0\nStream #0:0: Video: h264, yuv420p, 1280x720, 59.94 fps").unwrap();
        assert!((media.fps - 59.94).abs() < 0.0001);
    }

    #[test]
    fn a_render_file_name_splits_into_player_song_and_version() {
        assert_eq!(named_from_file("P - Song [Hard [v2]] (2)"), ("P".into(), "Song".into(), "Hard [v2]".into()));
        let (p, s, v) = named_from_file("NaumRedlo - Y&Co. — Daisuke [moph's Expert]");
        assert_eq!((p.as_str(), s.as_str(), v.as_str()), ("NaumRedlo", "Y&Co. — Daisuke", "moph's Expert"));
        assert_eq!(named_from_file("P - Song [Hard [v2]]"), ("P".into(), "Song".into(), "Hard [v2]".into()));
        let (p, s, v) = named_from_file("just a file");
        assert_eq!((p.as_str(), s.as_str(), v.as_str()), ("just a file", "", ""));
    }

    #[test]
    fn the_store_keeps_newest_first_and_drops_missing_files() {
        let dir = std::env::temp_dir().join(format!("dossier-videos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let here = dir.join("a.mp4");
        std::fs::write(&here, b"x").unwrap();
        let gone = dir.join("b.mp4");
        let video = |path: PathBuf, made_at: i64| Video {
            path,
            replay: PathBuf::new(),
            replay_hash: String::new(),
            map_hash: String::new(),
            player: "p".into(),
            song: "s".into(),
            version: String::new(),
            mods: vec![],
            length_ms: 0,
            width: 1920,
            height: 1080,
            fps: 60.0,
            size: 1,
            made_at,
            sent_at: None,
            background: None,
            remote: None,
            look: None,
        };
        let index = dir.join("videos.json");
        let mut first = Store::at(index.clone());
        first.add(video(here.clone(), 1));
        first.add(video(gone, 2));
        assert_eq!(first.videos[0].made_at, 2);
        let store = Store::at(index.clone());
        assert_eq!(store.videos.len(), 1);
        assert_eq!(store.videos[0].path, here);
        let mut again = Store::at(index);
        again.add(video(here.clone(), 3));
        assert_eq!(again.videos.len(), 1);
        assert_eq!(again.videos[0].made_at, 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deliveries_survive_deletion_replacement_and_restart() {
        let dir = std::env::temp_dir().join(format!("dossier-deliveries-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("already-deleted.mp4");
        let index = dir.join("videos.json");
        let mut store = Store::at(index.clone());
        store.mark_sent(&path, 100, 400);
        store.mark_sent(&path, 200, 600);
        store.forget(&path);
        let store = Store::at(index.clone());
        assert!(store.videos.is_empty());
        assert_eq!((store.deliveries.count, store.deliveries.bytes), (2, 1000));
        let again = Store::at(index);
        assert_eq!(again.deliveries, store.deliveries);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn delivery_totals_can_read_legacy_sent_marks_before_migration() {
        let mut store = Store::default();
        store.videos = vec![Video {
            path: PathBuf::from("old.mp4"),
            replay: PathBuf::new(),
            replay_hash: String::new(),
            map_hash: String::new(),
            player: "p".into(),
            song: "s".into(),
            version: String::new(),
            mods: Vec::new(),
            length_ms: 0,
            width: 1920,
            height: 1080,
            fps: 60.0,
            size: 1234,
            made_at: 0,
            sent_at: Some(1),
            background: None,
            remote: None,
            look: None,
        }];
        assert_eq!(store.delivery_totals(), (1, 1234));
    }

    #[test]
    fn legacy_sent_files_are_counted_before_missing_files_are_pruned() {
        let dir = std::env::temp_dir().join(format!("dossier-delivery-migration-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let index = dir.join("videos.json");
        let legacy = serde_json::json!({"videos": [{
            "path": dir.join("missing.mp4"), "replay": "", "replay_hash": "", "map_hash": "",
            "player": "p", "song": "s", "version": "", "mods": [], "length_ms": 1000,
            "width": 1920, "height": 1080, "fps": 60, "size": 1234, "made_at": 1,
            "sent_at": 2, "background": null
        }]});
        std::fs::write(&index, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let mut store = Store::at(index.clone());
        assert!(store.videos.is_empty());
        assert_eq!((store.deliveries.count, store.deliveries.bytes), (1, 1234));
        store.mark_sent(&dir.join("missing.mp4"), 3, 50);
        let again = Store::at(index);
        assert_eq!((again.deliveries.count, again.deliveries.bytes), (2, 1284));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn set_id_hint_and_thumb_key_cover_cached_and_adopted_videos() {
        let mut video = Video {
            path: PathBuf::from("/renders/a.mp4"),
            replay: PathBuf::new(),
            replay_hash: String::new(),
            map_hash: "abc123".into(),
            player: "p".into(),
            song: "s".into(),
            version: String::new(),
            mods: Vec::new(),
            length_ms: 0,
            width: 1920,
            height: 1080,
            fps: 60.0,
            size: 1,
            made_at: 0,
            sent_at: None,
            background: Some(PathBuf::from("/Users/none/.dossier/Songs/2639302/bg.jpg")),
            remote: None,
            look: None,
        };
        assert_eq!(video.set_id_hint(), Some(2639302));
        assert_eq!(video.thumb_key(), "abc123");

        video.background = Some(PathBuf::from("/Songs/2283475 Dj Grimoire - Astral/bg.jpg"));
        assert_eq!(video.set_id_hint(), Some(2283475));

        video.background = Some(PathBuf::from("/Songs/2026-custom/bg.jpg"));
        assert_eq!(video.set_id_hint(), None);

        video.background = None;
        video.map_hash.clear();
        assert_eq!(video.set_id_hint(), None);
        assert_eq!(video.thumb_key(), "video:/renders/a.mp4");
    }

    #[test]
    fn marry_repairs_stale_background_for_existing_renders() {
        let dir = tempfile::tempdir().unwrap();
        let fresh_bg = dir.path().join("bg.jpg");
        std::fs::write(&fresh_bg, b"img").unwrap();
        let entry = Entry {
            path: dir.path().join("r.osr"),
            kind: crate::sources::Kind::Own,
            client: crate::library::Client::Stable,
            player: "p".into(),
            replay_hash: "rh".into(),
            map_hash: "mh".into(),
            mods: Vec::new(),
            combo: 1,
            counts: [1, 0, 0, 0],
            mania: None,
            accuracy: 100.0,
            grade: crate::library::Grade::Ss,
            outcome: crate::library::Outcome::FullCombo,
            played_at: 0,
            named: None,
            map: Some(crate::library::Map {
                set_id: Some(42),
                mode: 0,
                file: dir.path().join("m.osu"),
                artist: "A".into(),
                title: "T".into(),
                version: "V".into(),
                background: Some(fresh_bg.clone()),
            }),
        };
        let mut store = Store::default();
        store.videos.push(Video {
            path: dir.path().join("v.mp4"),
            replay: dir.path().join("r.osr"),
            replay_hash: "rh".into(),
            map_hash: "mh".into(),
            player: "p".into(),
            song: "A — T".into(),
            version: "V".into(),
            mods: Vec::new(),
            length_ms: 1000,
            width: 1920,
            height: 1080,
            fps: 60.0,
            size: 10,
            made_at: 1,
            sent_at: None,
            background: Some(dir.path().join("deleted/bg.jpg")),
            remote: None,
            look: None,
        });
        store.marry(&[entry]);
        assert_eq!(store.videos[0].background.as_deref(), Some(fresh_bg.as_path()));
    }

}
