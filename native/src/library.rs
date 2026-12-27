use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::sources::{Kind, Source};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grade {
    Ss,
    S,
    A,
    B,
    C,
    D,
    F,
}

impl Grade {
    pub fn letter(self) -> &'static str {
        match self {
            Grade::Ss => "SS",
            Grade::S => "S",
            Grade::A => "A",
            Grade::B => "B",
            Grade::C => "C",
            Grade::D => "D",
            Grade::F => "F",
        }
    }

    pub fn of_mania(accuracy: f64, failed: bool) -> Grade {
        if failed {
            Grade::F
        } else if accuracy >= 100.0 {
            Grade::Ss
        } else if accuracy > 95.0 {
            Grade::S
        } else if accuracy > 90.0 {
            Grade::A
        } else if accuracy > 80.0 {
            Grade::B
        } else if accuracy > 70.0 {
            Grade::C
        } else {
            Grade::D
        }
    }

    pub fn of(counts: [u16; 4], failed: bool) -> Grade {
        if failed {
            return Grade::F;
        }
        let [c300, _c100, c50, miss] = counts;
        let total = counts.iter().map(|c| *c as u32).sum::<u32>().max(1) as f64;
        let r300 = c300 as f64 / total;
        let r50 = c50 as f64 / total;
        if c300 as f64 == total {
            Grade::Ss
        } else if r300 > 0.9 && r50 <= 0.01 && miss == 0 {
            Grade::S
        } else if (r300 > 0.8 && miss == 0) || r300 > 0.9 {
            Grade::A
        } else if (r300 > 0.7 && miss == 0) || r300 > 0.8 {
            Grade::B
        } else if r300 > 0.6 {
            Grade::C
        } else {
            Grade::D
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    FullCombo,
    SliderBreak,
    Misses(u16),
    Fail,
}

impl Outcome {
    pub fn mark(self) -> String {
        match self {
            Outcome::FullCombo => "FC".to_owned(),
            Outcome::SliderBreak => "SB".to_owned(),
            Outcome::Misses(n) => format!("×{n}"),
            Outcome::Fail => "F".to_owned(),
        }
    }

    pub fn is_bad(self) -> bool {
        matches!(self, Outcome::Misses(_) | Outcome::Fail)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Map {
    #[serde(default)]
    pub set_id: Option<u64>,
    #[serde(default)]
    pub mode: u8,
    pub file: PathBuf,
    pub artist: String,
    pub title: String,
    pub version: String,
    pub background: Option<PathBuf>,
}

impl Map {
    pub fn folder(&self) -> PathBuf {
        self.file.parent().map(Path::to_path_buf).unwrap_or_default()
    }

    pub fn line(&self) -> String {
        format!("{} — {} [{}]", self.artist, self.title, self.version)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub artist: String,
    pub title: String,
    pub version: String,
}

impl Named {
    pub fn line(&self) -> String {
        format!("{} — {} [{}]", self.artist, self.title, self.version)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Client {
    Stable,
    Lazer,
}

impl Client {
    pub fn tag(self) -> &'static str {
        match self {
            Client::Stable => "stable",
            Client::Lazer => "lazer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ManiaHits {
    pub max: u16,
    pub good: u16,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub path: PathBuf,
    pub kind: Kind,
    pub client: Client,
    pub player: String,
    pub replay_hash: String,
    pub map_hash: String,
    pub mods: Vec<String>,
    pub combo: u16,
    pub counts: [u16; 4],
    pub mania: Option<ManiaHits>,
    pub accuracy: f64,
    pub grade: Grade,
    pub outcome: Outcome,
    pub played_at: i64,
    pub named: Option<Named>,
    pub map: Option<Map>,
}

impl Entry {
    pub fn map_line(&self) -> Option<String> {
        self.map.as_ref().map(Map::line).or_else(|| self.named.as_ref().map(Named::line))
    }

    pub fn title(&self) -> Option<String> {
        self.map.as_ref().map(|m| m.title.clone()).or_else(|| self.named.as_ref().map(|n| n.title.clone()))
    }

    pub fn song(&self) -> Option<String> {
        self.map
            .as_ref()
            .map(|m| format!("{} — {}", m.artist, m.title))
            .or_else(|| self.named.as_ref().map(|n| format!("{} — {}", n.artist, n.title)))
    }

    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return true;
        }
        let mods: Vec<String> = self.mods.iter().map(|m| m.to_lowercase()).collect();
        let mut hay = vec![self.player.to_lowercase()];
        if let Some(line) = self.map_line() {
            hay.push(line.to_lowercase());
        }
        hay.extend(mods.iter().cloned());
        hay.push(if self.mania.is_some() { "mania" } else { "osu" }.to_owned());
        match self.outcome {
            Outcome::FullCombo => hay.push("fc".to_owned()),
            Outcome::Misses(_) => hay.push("miss".to_owned()),
            _ => {}
        }
        query.split_whitespace().all(|word| match word.strip_prefix('+') {
            Some("nm") => mods.is_empty(),
            Some(wanted) if !wanted.is_empty() => {
                let letters: Vec<char> = wanted.chars().collect();
                letters.len() % 2 == 0 && letters.chunks(2).all(|pair| mods.iter().any(|m| m.chars().eq(pair.iter().copied())))
            }
            _ => hay.iter().any(|h| h.contains(word)),
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct Library {
    pub entries: Vec<Entry>,
    pub maps: usize,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reading {
    pub maps: (usize, usize),
    pub replays: (usize, usize),
}

pub fn read(sources: &[Source]) -> Library {
    read_with(sources, &mut |_| {})
}

/// An explicit render must open the named file, even if a sibling has the
/// same replay hash. A one-folder lookup must not replace the library index.
pub fn open_replay(path: &Path) -> Option<Entry> {
    if !path.is_file() || !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("osr")) {
        return None;
    }
    let parent = path.parent().filter(|dir| !dir.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let source = crate::sources::folder_at(parent)?;
    let index = Index::scan(source.songs.as_slice(), &mut |_, _| {}, &cache_path(), false);
    entry(path, source.kind, &index)
}

pub fn songs_of(sources: &[Source]) -> Vec<PathBuf> {
    let live: Vec<&Source> = sources.iter().filter(|s| s.on).collect();
    let mut songs: Vec<PathBuf> = live.iter().filter_map(|s| s.songs.clone()).collect();
    if live.iter().any(|s| s.kind == Kind::Found) {
        for dir in crate::scan::songs_beside(&crate::scan::remembered()) {
            if !songs.contains(&dir) {
                songs.push(dir);
            }
        }
    }
    songs
}

pub fn read_with(sources: &[Source], report: &mut dyn FnMut(Reading)) -> Library {
    let live: Vec<&Source> = sources.iter().filter(|s| s.on).collect();
    let songs = songs_of(sources);
    let mut maps = (0, 0);
    let index = Index::load_with(&songs, &mut |done, total| {
        maps = (done, total);
        report(Reading { maps, replays: (0, 0) });
    });
    let mut entries: Vec<Entry> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let files: Vec<(Kind, Vec<PathBuf>)> = live.iter().map(|source| (source.kind, replay_files(source))).collect();
    let scores: Vec<(Kind, Vec<(PathBuf, dossier_replay::Replay)>)> =
        live.iter().filter(|source| source.kind == Kind::Stable && !exported_only()).map(|source| (source.kind, crate::scores::with_replays(&source.root))).collect();
    let total = files.iter().map(|(_, list)| list.len()).sum::<usize>() + scores.iter().map(|(_, list)| list.len()).sum::<usize>();
    let mut done = 0;
    let mut told = std::time::Instant::now();
    let mut tell = |done: usize, report: &mut dyn FnMut(Reading)| {
        if done == total || told.elapsed() >= std::time::Duration::from_millis(100) {
            told = std::time::Instant::now();
            report(Reading { maps, replays: (done, total) });
        }
    };
    for (kind, list) in files {
        for path in list {
            if let Some(entry) = entry(&path, kind, &index) {
                if seen.insert(entry.replay_hash.clone()) {
                    entries.push(entry);
                }
            }
            done += 1;
            tell(done, report);
        }
    }
    for (kind, list) in scores {
        for (path, replay) in list {
            if let Some(entry) = entry_of(&replay, &path, kind, &index) {
                if seen.insert(entry.replay_hash.clone()) {
                    entries.push(entry);
                }
            }
            done += 1;
            tell(done, report);
        }
    }
    entries.sort_by(|a, b| b.played_at.cmp(&a.played_at).then_with(|| a.path.cmp(&b.path)));
    Library { entries, maps: index.by_hash.len() }
}

static EXPORTED_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn only_exported(on: bool) {
    EXPORTED_ONLY.store(on, std::sync::atomic::Ordering::Relaxed);
}

fn exported_only() -> bool {
    EXPORTED_ONLY.load(std::sync::atomic::Ordering::Relaxed)
}

fn replay_files(source: &Source) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = &source.replays {
        if let Ok(read) = std::fs::read_dir(dir) {
            out.extend(
                read.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("osr"))),
            );
        }
    }
    if source.kind == Kind::Lazer && !exported_only() {
        out.extend(crate::sources::store_replays(&source.root.join("files")));
    }
    if source.kind == Kind::Found {
        out.extend(crate::scan::remembered());
    }
    out
}

fn entry(path: &Path, kind: Kind, index: &Index) -> Option<Entry> {
    let bytes = std::fs::read(path).ok()?;
    let replay = dossier_replay::Replay::heading(&bytes).ok()?;
    entry_of(&replay, path, kind, index)
}

fn entry_of(replay: &dossier_replay::Replay, path: &Path, kind: Kind, index: &Index) -> Option<Entry> {
    let mania = match replay.mode {
        dossier_replay::GameMode::Standard => None,
        dossier_replay::GameMode::Mania => Some(ManiaHits { max: replay.hits.count_geki, good: replay.hits.count_katu }),
        _ => return None,
    };
    let counts = [replay.hits.count_300, replay.hits.count_100, replay.hits.count_50, replay.hits.count_miss];
    let failed = failed(&replay.life_bar);
    let accuracy = if mania.is_some() { mania_accuracy(replay.hits) } else { replay.accuracy_std() };
    let outcome = if failed {
        Outcome::Fail
    } else if replay.hits.count_miss > 0 {
        Outcome::Misses(replay.hits.count_miss)
    } else if replay.perfect_combo {
        Outcome::FullCombo
    } else {
        Outcome::SliderBreak
    };
    let mut mods: Vec<String> = replay.mods.acronyms().into_iter().map(str::to_owned).collect();
    for item in replay.lazer_mods() {
        if !mods.contains(&item.acronym) {
            mods.push(item.acronym.clone());
        }
    }
    let played_at = match replay.played_at_unix() {
        t if t > 0 => t,
        _ => std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs() as i64),
    };
    let map_hash = replay.beatmap_hash.to_ascii_lowercase();
    let map = index.by_hash.get(&map_hash).cloned();
    Some(Entry {
        path: path.to_path_buf(),
        kind,
        client: if kind == Kind::Lazer || replay.game_version >= crate::sources::LAZER_VERSIONS || replay.score_info.is_some() { Client::Lazer } else { Client::Stable },
        player: replay.player.clone(),
        replay_hash: if replay.replay_hash.is_empty() { path.display().to_string() } else { replay.replay_hash.clone() },
        map_hash,
        mods,
        combo: replay.max_combo,
        counts,
        mania,
        accuracy,
        grade: if mania.is_some() { Grade::of_mania(accuracy, failed) } else { Grade::of(counts, failed) },
        outcome,
        played_at,
        named: path.file_stem().and_then(|s| named(&s.to_string_lossy())),
        map,
    })
}

pub fn mania_accuracy(hits: dossier_replay::HitCounts) -> f64 {
    let total = u32::from(hits.count_geki) + u32::from(hits.count_300) + u32::from(hits.count_katu) + u32::from(hits.count_100) + u32::from(hits.count_50) + u32::from(hits.count_miss);
    if total == 0 {
        return 100.0;
    }
    let weighted = 300.0 * f64::from(u32::from(hits.count_geki) + u32::from(hits.count_300)) + 200.0 * f64::from(hits.count_katu) + 100.0 * f64::from(hits.count_100) + 50.0 * f64::from(hits.count_50);
    weighted / (300.0 * f64::from(total)) * 100.0
}

fn failed(life_bar: &str) -> bool {
    let last = life_bar.trim_end_matches(',').rsplit(',').next().unwrap_or("");
    let value = last.split('|').nth(1).and_then(|v| v.trim().parse::<f32>().ok());
    !life_bar.is_empty() && value.is_some_and(|v| v <= 0.0)
}

pub(crate) fn split_difficulty(line: &str) -> Option<(&str, &str)> {
    let body = line.strip_suffix(']')?;
    let mut depth = 0;
    for (at, ch) in body.char_indices().rev() {
        match ch {
            ']' => depth += 1,
            '[' if depth == 0 => return Some((body[..at].strip_suffix(' ')?, &body[at + 1..])),
            '[' => depth -= 1,
            _ => {}
        }
    }
    None
}

pub fn named(stem: &str) -> Option<Named> {
    let stem = stem.trim();
    let (_, rest) = stem.split_once(" - ")?;
    let (song, difficulty) = split_difficulty(&rest[..=rest.rfind(']')?])?;
    let version = difficulty.trim().to_owned();
    let (artist, title) = song.split_once(" - ")?;
    if artist.trim().is_empty() || title.trim().is_empty() || version.is_empty() {
        return None;
    }
    Some(Named { artist: artist.trim().to_owned(), title: title.trim().to_owned(), version })
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct Remembered {
    modified: u64,
    hash: String,
    map: Map,
    #[serde(default)]
    sought: u32,
}

const SOUGHT: u32 = 5;

#[derive(Debug, Default)]
pub struct Index {
    pub by_hash: HashMap<String, Map>,
}

fn cache_path() -> PathBuf {
    crate::sources::own_root().join("maps.json")
}

// Keep the on-disk path keys even if several files share the same hash.
// Borrow descriptions for the write, then move them into the playback index.
fn save_maps(path: &Path, maps: &[Remembered]) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};

    let dir = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir)?;
    let by_file: HashMap<_, _> = maps.iter().map(|m| (&m.map.file, m)).collect();
    {
        let mut writer = BufWriter::with_capacity(64 * 1024, temp.as_file_mut());
        serde_json::to_writer(&mut writer, &by_file)?;
        writer.flush()?;
    }
    temp.persist(path)?;
    Ok(())
}

impl Index {
    pub fn load(songs: &[PathBuf]) -> Index {
        Index::load_with(songs, &mut |_, _| {})
    }

    pub fn load_with(songs: &[PathBuf], report: &mut dyn FnMut(usize, usize)) -> Index {
        Self::scan(songs, report, &cache_path(), true)
    }

    fn scan(songs: &[PathBuf], report: &mut dyn FnMut(usize, usize), cache: &Path, save: bool) -> Index {
        let found: Vec<(PathBuf, u64)> = songs.iter().flat_map(|root| osu_files(root)).collect();
        let total = found.len();
        report(0, total);
        if total == 0 && !save {
            return Index::default();
        }
        let cached: Option<HashMap<PathBuf, Remembered>> = std::fs::File::open(cache)
            .ok().and_then(|file| serde_json::from_reader(std::io::BufReader::with_capacity(64 * 1024, file)).ok());
        let mut dirty = cached.is_none();
        let mut remembered = cached.unwrap_or_default();
        let mut maps = Vec::with_capacity(total);
        let mut unknown = Vec::new();
        for (file, modified) in found {
            match remembered.remove(&file) {
                Some(seen) if seen.modified == modified && seen.sought >= SOUGHT && seen.map.file == file => {
                    maps.push(seen);
                }
                _ => unknown.push((file, modified)),
            }
        }
        dirty |= !remembered.is_empty() || !unknown.is_empty();
        drop(remembered);
        let known = maps.len();
        report(known, total);
        describe_into(unknown, &mut maps, &mut |done| report(known + done, total));
        if save && dirty {
            let _ = save_maps(cache, &maps);
        }
        let by_hash = maps.into_iter().map(|item| (item.hash, item.map)).collect();
        Index { by_hash }
    }
}

fn osu_files(root: &Path) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        // Adding a cover changes the folder timestamp even if the .osu file stays untouched.
        let folder_stamp = std::fs::metadata(&dir).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos() as u64);
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osu")) {
                let modified = entry
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_nanos() as u64);
                out.push((path, modified ^ folder_stamp.rotate_left(23)));
            }
        }
    }
    out
}

fn describe_into(unknown: Vec<(PathBuf, u64)>, maps: &mut Vec<Remembered>, report: &mut dyn FnMut(usize)) {
    if unknown.is_empty() {
        return;
    }
    let lanes = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    let share = unknown.len().div_ceil(lanes);
    let done = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        let lanes: Vec<_> = unknown
            .chunks(share)
            .map(|chunk| {
                let done = &done;
                scope.spawn(move || {
                    chunk
                        .iter()
                        .filter_map(|(file, modified)| {
                            let described = describe(file);
                            done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            let (hash, map) = described?;
                            Some(Remembered { modified: *modified, hash, map, sought: SOUGHT })
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        while lanes.iter().any(|lane| !lane.is_finished()) {
            report(done.load(std::sync::atomic::Ordering::Relaxed));
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        report(done.load(std::sync::atomic::Ordering::Relaxed));
        for lane in lanes {
            maps.extend(lane.join().unwrap_or_default());
        }
    })
}

pub fn describe(file: &Path) -> Option<(String, Map)> {
    let bytes = std::fs::read(file).ok()?;
    let hash = md5_hex(&bytes);
    let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes));
    let (mut artist, mut title, mut version, mut background) = (String::new(), String::new(), String::new(), None);
    let mut set_id = None;
    let mut mode: u8 = 0;
    let mut section = "";
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
            if section == "[HitObjects]" {
                break;
            }
            continue;
        }
        match section {
            "[General]" => {
                if let Some((key, value)) = line.split_once(':') {
                    if key.trim() == "Mode" {
                        mode = value.trim().parse::<u8>().unwrap_or(0);
                    }
                }
            }
            "[Metadata]" => {
                if let Some((key, value)) = line.split_once(':') {
                    match key.trim() {
                        "Artist" if artist.is_empty() => artist = value.trim().to_owned(),
                        "Title" if title.is_empty() => title = value.trim().to_owned(),
                        "Version" => version = value.trim().to_owned(),
                        "BeatmapSetID" => set_id = value.trim().parse::<u64>().ok().filter(|id| *id > 0),
                        _ => {}
                    }
                }
            }
            "[Events]" if background.is_none() => {
                if let Some(name) = dossier_beatmap::parse_background(line) {
                    background = file.parent().and_then(|dir| found_in(dir, &name.replace('\\', "/")));
                }
            }
            _ => {}
        }
    }
    if title.is_empty() {
        return None;
    }
    let background = background.or_else(|| file.parent().and_then(largest_picture));
    Some((hash, Map { set_id, mode, file: file.to_path_buf(), artist, title, version, background }))
}

fn found_in(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_file() {
        return Some(exact);
    }
    let mut at = dir.to_path_buf();
    for part in Path::new(name).components() {
        let part = part.as_os_str().to_string_lossy().to_lowercase();
        let next = at.join(&part);
        at = if next.exists() {
            next
        } else {
            std::fs::read_dir(&at).ok()?.flatten().find(|entry| entry.file_name().to_string_lossy().to_lowercase() == part)?.path()
        };
    }
    at.is_file().then_some(at)
}

fn largest_picture(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            [".jpg", ".jpeg", ".png"].iter().any(|ext| name.ends_with(ext))
        })
        .filter_map(|entry| entry.metadata().ok().filter(|m| m.is_file() && m.len() >= 40 * 1024).map(|m| (m.len(), entry.path())))
        .max_by_key(|(size, _)| *size)
        .map(|(_, path)| path)
}

pub fn md5_hex(bytes: &[u8]) -> String {
    use md5::Digest;
    let digest = md5::Md5::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_keeps_both_paths_for_one_hash_and_skips_an_unchanged_write() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("cache/maps.json");
        let songs = dir.path().join("Songs");
        std::fs::create_dir(&songs).unwrap();
        let first = songs.join("one.osu");
        let second = songs.join("two.osu");
        for path in [&first, &second] {
            std::fs::write(path, "[Metadata]\nTitle:Same\nArtist:A\nVersion:Normal\n").unwrap();
        }
        let roots = [songs];
        let cold = Index::scan(&roots, &mut |_, _| {}, &cache, true);
        assert_eq!(cold.by_hash.len(), 1);
        let saved: HashMap<PathBuf, Remembered> = serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[&first].map.file, first);
        assert_eq!(saved[&second].map.file, second);

        // A trailing newline is valid JSON and survives only when the file is left alone.
        let mut original = std::fs::read(&cache).unwrap();
        original.push(b'\n');
        std::fs::write(&cache, &original).unwrap();
        let mut progress = Vec::new();
        let warm = Index::scan(&roots, &mut |done, total| progress.push((done, total)), &cache, true);
        assert_eq!(progress, [(0, 2), (2, 2)]);
        assert_eq!(warm.by_hash, cold.by_hash);
        assert_eq!(std::fs::read(&cache).unwrap(), original);

        std::fs::remove_file(first).unwrap();
        let left = Index::scan(&roots, &mut |_, _| {}, &cache, true);
        assert_eq!(left.by_hash.values().next().unwrap().file, second);
        let saved: HashMap<PathBuf, Remembered> = serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[&second].map.file, second);
    }

    #[test]
    fn partial_scans_leave_the_cache_alone_and_full_scans_repair_it() {
        let dir = tempfile::tempdir().unwrap();
        let cache = dir.path().join("maps.json");
        let songs = dir.path().join("Songs");
        std::fs::create_dir(&songs).unwrap();
        let map = songs.join("song.osu");
        std::fs::write(&map, "[Metadata]\nTitle:New\nVersion:Hard\n").unwrap();
        std::fs::write(songs.join("invalid.osu"), b"").unwrap();
        std::fs::write(&cache, b"{").unwrap();
        let roots = [songs];
        let partial = Index::scan(&roots, &mut |_, _| {}, &cache, false);
        assert_eq!(partial.by_hash.len(), 1);
        assert_eq!(std::fs::read(&cache).unwrap(), b"{");
        let mut progress = Vec::new();
        let full = Index::scan(&roots, &mut |done, total| progress.push((done, total)), &cache, true);
        assert_eq!(progress.last(), Some(&(2, 2)));
        assert_eq!(full.by_hash, partial.by_hash);
        let saved: HashMap<PathBuf, Remembered> = serde_json::from_slice(&std::fs::read(&cache).unwrap()).unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[&map].map.title, "New");
        assert_eq!(saved[&map].sought, SOUGHT);
    }

    #[test]
    fn grades_follow_the_game_s_table() {
        assert_eq!(Grade::of([100, 0, 0, 0], false), Grade::Ss);
        assert_eq!(Grade::of([95, 5, 0, 0], false), Grade::S);
        assert_eq!(Grade::of([95, 3, 2, 0], false), Grade::A);
        assert_eq!(Grade::of([85, 15, 0, 0], false), Grade::A);
        assert_eq!(Grade::of([85, 10, 0, 5], false), Grade::B);
        assert_eq!(Grade::of([65, 35, 0, 0], false), Grade::C);
        assert_eq!(Grade::of([50, 50, 0, 0], false), Grade::D);
        assert_eq!(Grade::of([100, 0, 0, 0], true), Grade::F);
    }

    #[test]
    fn a_stable_file_name_names_its_map() {
        let got = named("-legusshhka- - xi - FREEDOM DiVE [Extra] (2026-08-02) Osu").expect("named");
        assert_eq!(got.artist, "xi");
        assert_eq!(got.title, "FREEDOM DiVE");
        assert_eq!(got.version, "Extra");
        assert!(named("Deeo_XD_15_Voices_Non_breath_oblige_2026").is_none());
        assert!(named("a1b2c3d4").is_none());
        let nested = named("Player - Artist - Song (Remix) [Hard [v2]]").unwrap();
        assert_eq!(nested.title, "Song (Remix)");
        assert_eq!(nested.version, "Hard [v2]");
    }

    #[test]
    fn a_life_bar_that_ends_at_zero_is_a_fail() {
        assert!(failed("1000|1,2000|0.5,3000|0,"));
        assert!(!failed("1000|1,2000|0.5,"));
        assert!(!failed(""));
    }

    #[test]
    fn a_map_is_described_by_its_header_alone() {
        let dir = std::env::temp_dir().join(format!("dossier-lib-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("bg.jpg"), b"jpg").expect("written");
        let file = dir.join("x.osu");
        std::fs::write(&file, "osu file format v14\n\n[Metadata]\nTitle:Blue Zenith\nArtist:xi\nVersion:FOUR DIMENSIONS\nBeatmapSetID:123456\n\n[Events]\n//Background and Video events\n0,0,\"bg.jpg\",0,0\n\n[HitObjects]\n1,2,3\n").expect("written");
        let (hash, map) = describe(&file).expect("described");
        assert_eq!(hash.len(), 32);
        assert_eq!(map.line(), "xi — Blue Zenith [FOUR DIMENSIONS]");
        assert_eq!(map.background, Some(dir.join("bg.jpg")));
        assert_eq!(map.set_id, Some(123456));
        let mut old = serde_json::to_value(&map).unwrap();
        old.as_object_mut().unwrap().remove("set_id");
        assert_eq!(serde_json::from_value::<Map>(old).unwrap().set_id, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_background_is_found_whatever_its_case_or_slashes_or_else_the_largest_picture_stands_in() {
        let dir = std::env::temp_dir().join(format!("dossier-bg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("SB")).unwrap();
        std::fs::write(dir.join("SB").join("Back.JPG"), vec![0u8; 50 * 1024]).unwrap();
        std::fs::write(dir.join("hitcircle.png"), vec![0u8; 900]).unwrap();
        let found = found_in(&dir, "sb/back.jpg").expect("the background");
        assert!(found.is_file());
        assert_eq!(found.file_name().map(|n| n.to_string_lossy().to_lowercase()), Some("back.jpg".to_owned()));
        assert_eq!(found_in(&dir, "missing.jpg"), None);
        assert_eq!(largest_picture(&dir), None, "a small skin picture is not a background");
        std::fs::write(dir.join("wide.jpg"), vec![0u8; 80 * 1024]).unwrap();
        assert_eq!(largest_picture(&dir), Some(dir.join("wide.jpg")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_mania_play_counts_max_as_three_hundred_and_is_graded_by_accuracy() {
        let hits = dossier_replay::HitCounts { count_geki: 900, count_300: 80, count_katu: 10, count_100: 6, count_50: 2, count_miss: 2 };
        let accuracy = mania_accuracy(hits);
        assert!((accuracy - (300.0 * 980.0 + 200.0 * 10.0 + 100.0 * 6.0 + 50.0 * 2.0) / (300.0 * 1000.0) * 100.0).abs() < 1e-9);
        assert_eq!(Grade::of_mania(accuracy, false), Grade::S);
        assert_eq!(Grade::of_mania(100.0, false), Grade::Ss);
        assert_eq!(Grade::of_mania(93.0, false), Grade::A);
        assert_eq!(Grade::of_mania(99.0, true), Grade::F);
        assert_eq!(mania_accuracy(dossier_replay::HitCounts::default()), 100.0);
    }

    #[test]
    fn search_reads_the_player_the_map_the_mods_and_the_outcome() {
        let entry = Entry {
            path: PathBuf::from("a.osr"),
            kind: Kind::Own,
            client: Client::Stable,
            player: "Guest".into(),
            replay_hash: "r".into(),
            map_hash: String::new(),
            mods: vec!["HD".into(), "DT".into()],
            combo: 1,
            counts: [1, 0, 0, 0],
            mania: None,
            accuracy: 1.0,
            grade: Grade::Ss,
            outcome: Outcome::FullCombo,
            played_at: 0,
            named: named("Guest - xi - Blue Zenith [Hard] (2026-08-14) Osu"),
            map: None,
        };
        assert!(entry.matches("zenith"));
        assert!(entry.matches("guest hd"));
        assert!(entry.matches("fc"));
        assert!(!entry.matches("miss"));
        assert!(!entry.matches("freedom"));
        assert!(entry.matches(""));
        assert!(entry.matches("+hddt"));
        assert!(entry.matches("+DT"));
        assert!(entry.matches("guest +hd"));
        assert!(!entry.matches("+hdhr"));
        assert!(!entry.matches("+hdd"));
        assert!(!entry.matches("+nm"));
        let plain = Entry { mods: Vec::new(), ..entry.clone() };
        assert!(plain.matches("+nm"));
    }
}
