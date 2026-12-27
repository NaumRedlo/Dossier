use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::library::{self, Map};

pub struct Mirror {
    pub name: &'static str,
    pub api: &'static str,
    pub look_up: &'static str,
    pub download: &'static str,
    pub tail: &'static str,
}

pub const MIRRORS: [Mirror; 4] = [
    Mirror { name: "osu.direct", api: "https://osu.direct/api/v2/", look_up: "https://osu.direct/api/v2/md5/", download: "https://osu.direct/api/d/", tail: "" },
    Mirror { name: "nekoha.moe", api: "", look_up: "", download: "https://mirror.nekoha.moe/api4/download/", tail: "" },
    Mirror { name: "beatconnect.io", api: "", look_up: "", download: "https://beatconnect.io/b/", tail: "/" },
    Mirror { name: "sayobot.cn", api: "", look_up: "", download: "https://dl.sayobot.cn/beatmaps/download/novideo/", tail: "" },
];

const MIRROR_REST: Duration = Duration::from_secs(600);
const MIRROR_HALF_LIFE_SECS: f64 = 24.0 * 3600.0;

static RESTING: std::sync::Mutex<Vec<(&'static str, Instant)>> = std::sync::Mutex::new(Vec::new());
static QUALITY: std::sync::Mutex<Option<MirrorBook>> = std::sync::Mutex::new(None);

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MirrorRecord {
    #[serde(default)]
    pub ok: u32,
    #[serde(default)]
    pub refusals: u32,
    #[serde(default)]
    pub stale: u32,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MirrorBook {
    #[serde(default)]
    mirrors: std::collections::HashMap<String, MirrorRecord>,
}

impl MirrorBook {
    pub fn file() -> PathBuf {
        crate::sources::own_root().join("cache").join("mirrors.json")
    }

    pub fn load(file: &Path) -> MirrorBook {
        std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string(self) {
            let _ = std::fs::write(file, text);
        }
    }

    fn decayed(record: &MirrorRecord, now: i64) -> (f64, f64, f64) {
        let age = (now - record.updated_at).max(0) as f64;
        let weight = 0.5_f64.powf(age / MIRROR_HALF_LIFE_SECS);
        (f64::from(record.ok) * weight, f64::from(record.refusals) * weight, f64::from(record.stale) * weight)
    }

    pub fn score(&self, name: &str, now: i64) -> f64 {
        let Some(record) = self.mirrors.get(name) else {
            return 1.0;
        };
        let (ok, refusals, stale) = Self::decayed(record, now);
        (ok + 2.0) / (ok + 2.0 + refusals * 1.5 + stale * 2.5)
    }

    pub fn note_ok(&mut self, name: &str, now: i64) {
        let record = self.mirrors.entry(name.to_owned()).or_default();
        Self::refresh(record, now);
        record.ok = record.ok.saturating_add(1);
    }

    pub fn note_refusal(&mut self, name: &str, now: i64) {
        let record = self.mirrors.entry(name.to_owned()).or_default();
        Self::refresh(record, now);
        record.refusals = record.refusals.saturating_add(1);
    }

    pub fn note_stale(&mut self, name: &str, now: i64) {
        let record = self.mirrors.entry(name.to_owned()).or_default();
        Self::refresh(record, now);
        record.stale = record.stale.saturating_add(1);
    }

    fn refresh(record: &mut MirrorRecord, now: i64) {
        if record.updated_at > 0 && now > record.updated_at {
            let (ok, refusals, stale) = Self::decayed(record, now);
            record.ok = ok.round() as u32;
            record.refusals = refusals.round() as u32;
            record.stale = stale.round() as u32;
        }
        record.updated_at = now;
    }

    pub fn ranked(&self, prefer: Option<&str>, now: i64) -> Vec<&'static Mirror> {
        let mut items: Vec<(usize, f64, &'static Mirror)> = MIRRORS
            .iter()
            .enumerate()
            .map(|(idx, mirror)| {
                let bonus = if prefer == Some(mirror.name) { 0.03 } else { 0.0 };
                (idx, self.score(mirror.name, now) + bonus, mirror)
            })
            .collect();
        items.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        items.into_iter().map(|(_, _, mirror)| mirror).collect()
    }
}

fn mirror_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn with_quality<R>(save: bool, f: impl FnOnce(&mut MirrorBook, i64) -> R) -> R {
    let mut guard = QUALITY.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let book = guard.get_or_insert_with(|| MirrorBook::load(&MirrorBook::file()));
    let now = mirror_now();
    let out = f(book, now);
    if save {
        book.save(&MirrorBook::file());
    }
    out
}

fn awake(name: &str) -> bool {
    let mut held = RESTING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    held.retain(|(_, until)| *until > Instant::now());
    !held.iter().any(|(rests, _)| *rests == name)
}

fn turned_away(name: &'static str, status: reqwest::StatusCode) {
    if status == reqwest::StatusCode::FORBIDDEN || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        RESTING.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push((name, Instant::now() + MIRROR_REST));
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub from: &'static str,
    pub set: u64,
    pub map: u64,
    pub artist: String,
    pub title: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Known {
    pub set: u64,
    pub artist: String,
    pub title: String,
    #[serde(default)]
    pub version: String,
}

impl Known {
    pub fn cover(&self) -> String {
        format!("https://assets.ppy.sh/beatmaps/{}/covers/cover.jpg", self.set)
    }
}

static KNOWN: std::sync::Mutex<Option<std::collections::HashMap<String, Option<Known>>>> = std::sync::Mutex::new(None);

fn known_file() -> std::path::PathBuf {
    crate::sources::own_root().join("cache").join("sets.json")
}

pub fn known(hash: &str) -> Option<Known> {
    let normalized = hex(hash).ok()?;
    let hash = normalized.as_str();
    {
        let mut book = KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let book = book.get_or_insert_with(|| std::fs::read(known_file()).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default());
        if let Some(said) = book.get(hash) {
            return said.clone();
        }
    }
    let mut answer: Option<Option<Known>> = None;
    let ranked = with_quality(false, |book, now| book.ranked(None, now));
    for mirror in ranked.into_iter().filter(|mirror| !mirror.look_up.is_empty() && awake(mirror.name)) {
        match ask(mirror, hash) {
            Answer::Found(found) => {
                answer = Some(Some(Known { set: found.set, artist: found.artist, title: found.title, version: found.version }));
                break;
            }
            Answer::Unknown => answer = Some(answer.flatten()),
            Answer::Silent(_) => with_quality(true, |book, now| book.note_refusal(mirror.name, now)),
        }
    }
    let answer = answer?;
    let mut book = KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let book = book.get_or_insert_with(Default::default);
    book.insert(hash.to_owned(), answer.clone());
    if let Some(dir) = known_file().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_vec(&*book) {
        let _ = std::fs::write(known_file(), text);
    }
    answer
}

impl Found {
    pub fn line(&self) -> String {
        match (self.artist.is_empty(), self.title.is_empty()) {
            (false, false) => format!("{} — {}", self.artist, self.title),
            (true, false) => self.title.clone(),
            _ => format!("#{}", self.set),
        }
    }

    pub fn folder(&self) -> String {
        let name = if self.artist.is_empty() && self.title.is_empty() {
            format!("{}", self.set)
        } else {
            format!("{} {} - {}", self.set, self.artist, self.title)
        };
        tidy(&name)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Looking,
    Found(Found),
    Downloading { from: &'static str, done: u64, total: Option<u64> },
    Unpacking,
    Checking,
    Done(Map),
    Nowhere,
    Stopped,
    Failed(String),
}

impl Step {
    pub fn is_last(&self) -> bool {
        matches!(self, Step::Done(_) | Step::Nowhere | Step::Stopped | Step::Failed(_))
    }
}

const BIGGEST: u64 = 512 * 1024 * 1024;
const EVERY: Duration = Duration::from_millis(120);
const SET_BUSY: Duration = Duration::from_millis(200);

static SETS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

struct Claim(u64);

impl Claim {
    fn take(set: u64) -> Option<Claim> {
        let mut held = SETS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if held.contains(&set) {
            return None;
        }
        held.push(set);
        Some(Claim(set))
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        SETS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).retain(|held| *held != self.0);
    }
}

pub(crate) enum Trace {
    Progress(Step),
    Waiting,
    Existing,
    Connecting(&'static str),
    Retry(&'static str),
}

struct Leash<'a> {
    stop: &'a AtomicBool,
    report: &'a mut dyn FnMut(Trace) -> bool,
    cut: bool,
}

impl Leash<'_> {
    fn tell(&mut self, step: Step) {
        self.trace(Trace::Progress(step));
    }

    fn trace(&mut self, event: Trace) {
        if !(self.report)(event) {
            self.cut = true;
        }
    }

    fn stopped(&self) -> bool {
        self.cut || self.stop.load(Ordering::SeqCst)
    }
}

pub fn tidy(text: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            other if other.is_control() => ' ',
            other => other,
        })
        .collect();
    let squeezed = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    if squeezed.chars().all(|c| c == '.') {
        String::new()
    } else {
        squeezed
    }
}

fn hex(hash: &str) -> Result<String, String> {
    let clean = hash.trim().to_ascii_lowercase();
    if clean.len() == 32 && clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(clean)
    } else {
        Err("the replay names no map".to_owned())
    }
}

fn client(seconds: u64) -> Result<reqwest::blocking::Client, String> {
    crate::net::client(20, seconds, &format!("Dossier/{}", crate::bot::BUILD), None)
}

fn said(value: &serde_json::Value, paths: &[&[&str]]) -> String {
    for path in paths {
        let mut at = value;
        let mut whole = true;
        for step in *path {
            match at.get(step) {
                Some(next) => at = next,
                None => {
                    whole = false;
                    break;
                }
            }
        }
        if whole {
            if let Some(text) = at.as_str() {
                if !text.is_empty() {
                    return text.to_owned();
                }
            }
        }
    }
    String::new()
}

pub fn parse_look_up(mirror: &'static Mirror, body: &serde_json::Value) -> Option<Found> {
    found_from(mirror.name, body)
}

fn found_from(from: &'static str, body: &serde_json::Value) -> Option<Found> {
    let set = body.get("beatmapset_id").and_then(serde_json::Value::as_u64)?;
    Some(Found {
        from,
        set,
        map: body.get("id").and_then(serde_json::Value::as_u64).unwrap_or(0),
        artist: tidy(&said(body, &[&["beatmapset", "artist"], &["set", "artist"], &["artist"]])),
        title: tidy(&said(body, &[&["beatmapset", "title"], &["set", "title"], &["title"]])),
        version: said(body, &[&["version"]]).trim().to_owned(),
    })
}

enum Answer {
    Found(Found),
    Unknown,
    Silent(String),
}

fn ask(mirror: &'static Mirror, hash: &str) -> Answer {
    let Ok(http) = client(30) else {
        return Answer::Silent("no way to the network".to_owned());
    };
    let reply = match http.get(format!("{}{hash}", mirror.look_up)).send() {
        Ok(reply) => reply,
        Err(why) => return Answer::Silent(why.to_string()),
    };
    if reply.status() == reqwest::StatusCode::NOT_FOUND {
        return Answer::Unknown;
    }
    if !reply.status().is_success() {
        turned_away(mirror.name, reply.status());
        return Answer::Silent(format!("{} answered {}", mirror.name, reply.status()));
    }
    match crate::net::json::<serde_json::Value>(reply) {
        Ok(body) => match parse_look_up(mirror, &body) {
            Some(found) => Answer::Found(found),
            None => Answer::Silent(format!("{} answered without a set number", mirror.name)),
        },
        Err(why) => Answer::Silent(why.to_string()),
    }
}

fn download(mirror: &'static Mirror, set: u64, into: &Path, leash: &mut Leash) -> Result<(), String> {
    let http = client(1800)?;
    let mut reply = http.get(format!("{}{set}{}", mirror.download, mirror.tail)).send().map_err(|e| e.to_string())?;
    if !reply.status().is_success() {
        turned_away(mirror.name, reply.status());
        return Err(format!("{} answered {}", mirror.name, reply.status()));
    }
    let total = reply.content_length();
    if total.is_some_and(|t| t > BIGGEST) {
        return Err("too big".to_owned());
    }
    let mut file = std::fs::File::create(into).map_err(|e| e.to_string())?;
    let mut done = 0u64;
    let mut chunk = [0u8; 64 * 1024];
    let mut told = Instant::now() - EVERY;
    leash.tell(Step::Downloading { from: mirror.name, done, total });
    loop {
        if leash.stopped() {
            return Err("stopped".to_owned());
        }
        let n = reply.read(&mut chunk).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&chunk[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if done > BIGGEST {
            return Err("too big".to_owned());
        }
        if told.elapsed() >= EVERY {
            told = Instant::now();
            leash.tell(Step::Downloading { from: mirror.name, done, total });
        }
    }
    leash.tell(Step::Downloading { from: mirror.name, done, total });
    file.flush().map_err(|e| e.to_string())?;
    if done < 1024 {
        return Err(format!("{} gave an empty file", mirror.name));
    }
    Ok(())
}

fn set_folders(songs: &Path, found: &Found) -> Vec<PathBuf> {
    let wanted = found.folder();
    std::iter::once(songs.join(&wanted))
        .chain((2..100).map(|n| songs.join(format!("{wanted} ({n})"))))
        .take_while(|folder| folder.is_dir())
        .collect()
}

fn already(songs: &Path, found: &Found, hash: &str) -> Option<Map> {
    set_folders(songs, found).into_iter().find_map(|folder| difficulty_in(&folder, hash))
}

const ONE_DIFFICULTY: [&str; 2] = ["https://osu.direct/api/osu/", "https://mirror.nekoha.moe/api4/osu/"];
const ONE_DIFFICULTY_MOST: u64 = 16 * 1024 * 1024;

fn exact_difficulty(map: u64, hash: &str, folder: &Path) -> Option<Map> {
    if map == 0 || !folder.is_dir() {
        return None;
    }
    let http = client(60).ok()?;
    let bytes = ONE_DIFFICULTY.iter().find_map(|from| {
        let reply = http.get(format!("{from}{map}")).send().ok().filter(|reply| reply.status().is_success())?;
        if reply.content_length().is_some_and(|size| size > ONE_DIFFICULTY_MOST) {
            return None;
        }
        let bytes = crate::net::body(reply, ONE_DIFFICULTY_MOST).ok()?;
        (crate::library::md5_hex(&bytes) == hash).then_some(bytes)
    })?;
    let file = folder.join(format!("{map} {hash}.osu"));
    std::fs::write(&file, &bytes).ok()?;
    match difficulty_in(folder, hash) {
        Some(found) => Some(found),
        None => {
            let _ = std::fs::remove_file(&file);
            None
        }
    }
}

fn free_folder(songs: &Path, wanted: &str) -> PathBuf {
    let first = songs.join(wanted);
    if !first.exists() {
        return first;
    }
    (2..100)
        .map(|n| songs.join(format!("{wanted} ({n})")))
        .find(|p| !p.exists())
        .unwrap_or_else(|| songs.join(format!("{wanted} ({})", std::process::id())))
}

pub fn unpack(archive: &Path, into: &Path) -> Result<usize, String> {
    crate::unzip::unpack(archive, into, crate::unzip::MAP_SET)
}

fn difficulty_in(folder: &Path, hash: &str) -> Option<Map> {
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osu")) {
                continue;
            }
            if let Some((found, map)) = library::describe(&path) {
                if found == hash {
                    return Some(map);
                }
            }
        }
    }
    None
}

pub const NOT_THIS_MAP: &str = "not this map";

pub const MISSED_LASTING: i64 = 30 * 24 * 3600;
pub const MISSED_PASSING: i64 = 24 * 3600;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Missed {
    #[serde(default)]
    maps: std::collections::HashMap<String, (i64, bool)>,
}

impl Missed {
    pub fn file() -> PathBuf {
        crate::sources::own_root().join("maps-missed.json")
    }

    pub fn load(file: &Path) -> Missed {
        std::fs::read_to_string(file).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
    }

    pub fn save(&self, file: &Path) {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string(self) {
            let _ = std::fs::write(file, text);
        }
    }

    pub fn note(&mut self, hash: &str, step: &Step, now: i64) -> bool {
        let lasting = match step {
            Step::Nowhere => true,
            Step::Failed(why) => why == NOT_THIS_MAP,
            _ => return false,
        };
        self.maps.insert(hash.to_owned(), (now, lasting));
        true
    }

    pub fn forget(&mut self, hash: &str) -> bool {
        self.maps.remove(hash).is_some()
    }

    pub fn rests(&self, hash: &str, now: i64) -> bool {
        self.maps.get(hash).is_some_and(|(at, lasting)| now - at < if *lasting { MISSED_LASTING } else { MISSED_PASSING })
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    let limits = crate::unzip::MAP_SET;
    let (mut entries, mut bytes) = (limits.files, limits.bytes);
    let mut pending = vec![(from.to_owned(), to.to_owned(), 0)];
    while let Some((source, dest, depth)) = pending.pop() {
        for entry in std::fs::read_dir(source)? {
            entries = entries.checked_sub(1).ok_or_else(|| std::io::Error::other(crate::unzip::TOO_MANY_FILES))?;
            let entry = entry?;
            let path = entry.path();
            let meta = path.symlink_metadata()?;
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 { return Err(std::io::Error::other(crate::unzip::LINK)); }
            }
            let target = dest.join(entry.file_name());
            if meta.is_dir() && depth < 64 {
                std::fs::create_dir(&target)?;
                pending.push((path, target, depth + 1));
            } else if meta.is_file() {
                if meta.len() > bytes { return Err(std::io::Error::other(crate::unzip::TOO_LARGE)); }
                let mut out = std::fs::File::create_new(target)?;
                let written = std::io::copy(&mut std::fs::File::open(path)?.take(bytes + 1), &mut out)?;
                bytes = bytes.checked_sub(written).ok_or_else(|| std::io::Error::other(crate::unzip::TOO_LARGE))?;
            } else {
                return Err(std::io::Error::other(crate::unzip::LINK));
            }
        }
    }
    Ok(())
}

pub fn import(from: &Path, songs: &Path, hash: &str) -> Step {
    let kind = from.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let (source, name) = match kind.as_str() {
        "osz" | "zip" => (from.to_path_buf(), from.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        "osu" => match from.parent() {
            Some(dir) => (dir.to_path_buf(), dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
            None => return Step::Failed("no folder around the map".to_owned()),
        },
        _ if from.is_dir() => (from.to_path_buf(), from.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        _ => return Step::Failed(NOT_THIS_MAP.to_owned()),
    };
    if from.symlink_metadata().is_ok_and(|m| m.is_symlink()) || source.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
        return Step::Failed(crate::unzip::LINK.to_owned());
    }
    let name = tidy(&name);
    let name = if name.is_empty() {
        let Ok(fallback) = hex(hash) else { return Step::Failed(NOT_THIS_MAP.to_owned()); };
        fallback
    } else {
        name
    };
    let folder = free_folder(songs, &name);
    if source.is_dir() {
        let canon_src = std::fs::canonicalize(&source).unwrap_or_else(|_| source.clone());
        let canon_songs = std::fs::canonicalize(songs).unwrap_or_else(|_| songs.to_path_buf());
        if canon_songs.starts_with(&canon_src) || folder.starts_with(&source) {
            return Step::Failed("cannot import a folder containing Songs into itself".to_owned());
        }
    }
    // Only clean up a destination we have atomically reserved ourselves.
    if let Err(why) = std::fs::create_dir_all(songs).and_then(|_| std::fs::create_dir(&folder)) {
        return Step::Failed(why.to_string());
    }
    let placed = if source.is_dir() { copy_all(&source, &folder).map_err(|e| e.to_string()) } else { unpack(&source, &folder).map(|_| ()) };
    if let Err(why) = placed {
        let _ = std::fs::remove_dir_all(&folder);
        return Step::Failed(why);
    }
    let found = std::fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osu")))
        .filter_map(|path| crate::library::describe(&path))
        .find(|(found, _)| found == hash);
    match found {
        Some((_, map)) => Step::Done(map),
        None => {
            let _ = std::fs::remove_dir_all(&folder);
            Step::Failed(NOT_THIS_MAP.to_owned())
        }
    }
}

pub fn fetch(hash: String, songs: PathBuf, stop: Arc<AtomicBool>) -> iced::Task<Step> {
    crate::ui::streamed(move |push| {
        let last = bring(&hash, &songs, &stop, push);
        push(last);
    })
}

fn by_the_bot(hash: &str) -> Option<Found> {
    let settings = crate::settings::Settings::load();
    if settings.token.is_empty() {
        return None;
    }
    let body = crate::bot::map_by_hash(&settings.server, &settings.token, &settings.device, hash).ok()?;
    found_from("osu!", &body)
}

pub fn bring(hash: &str, songs: &Path, stop: &AtomicBool, report: &mut dyn FnMut(Step) -> bool) -> Step {
    bring_from(hash, None, songs, stop, report)
}

pub fn bring_from(hash: &str, set: Option<u64>, songs: &Path, stop: &AtomicBool, report: &mut dyn FnMut(Step) -> bool) -> Step {
    bring_traced(hash, set, songs, stop, &mut |event| match event {
        Trace::Progress(step) => report(step),
        _ => true,
    })
}

pub(crate) fn bring_traced(hash: &str, set: Option<u64>, songs: &Path, stop: &AtomicBool, report: &mut dyn FnMut(Trace) -> bool) -> Step {
    let hash = match hex(hash) {
        Ok(hash) => hash,
        Err(why) => return Step::Failed(why),
    };
    let mut leash = Leash { stop, report, cut: false };
    leash.tell(Step::Looking);
    let mut found = None;
    let mut silence = None;
    let mut unknown = false;
    let lookup_order = with_quality(false, |book, now| book.ranked(None, now));
    for mirror in lookup_order.into_iter().filter(|mirror| !mirror.look_up.is_empty() && awake(mirror.name)) {
        if leash.stopped() {
            return Step::Stopped;
        }
        match ask(mirror, &hash) {
            Answer::Found(got) => {
                found = Some(got);
                break;
            }
            Answer::Unknown => unknown = true,
            Answer::Silent(why) => {
                with_quality(true, |book, now| book.note_refusal(mirror.name, now));
                silence = Some(why);
            }
        }
    }
    let found = found
        .or_else(|| by_the_bot(&hash))
        .or_else(|| set.filter(|set| *set > 0).map(|set| Found { from: "osu!", set, map: 0, artist: String::new(), title: String::new(), version: String::new() }));
    let Some(found) = found else {
        return match silence.filter(|_| !unknown) {
            Some(why) => Step::Failed(why),
            None => Step::Nowhere,
        };
    };
    leash.tell(Step::Found(found.clone()));

    if std::fs::create_dir_all(songs).is_err() {
        return Step::Failed(format!("cannot write to {}", songs.display()));
    }
    let mut waiting = false;
    let _claim = loop {
        if leash.stopped() {
            return Step::Stopped;
        }
        if let Some(claim) = Claim::take(found.set) {
            break claim;
        }
        if !waiting {
            leash.trace(Trace::Waiting);
            waiting = true;
        }
        std::thread::sleep(SET_BUSY);
    };
    leash.trace(Trace::Existing);
    if let Some(map) = already(songs, &found, &hash) {
        return Step::Done(map);
    }
    if let Some(map) = set_folders(songs, &found).into_iter().find_map(|folder| exact_difficulty(found.map, &hash, &folder)) {
        return Step::Done(map);
    }
    let archive = songs.join(format!(".{}.osz.download", found.set));
    let order: Vec<&'static Mirror> = with_quality(false, |book, now| book.ranked(Some(found.from), now))
        .into_iter()
        .filter(|mirror| awake(mirror.name))
        .collect();
    let mut last_error = "no mirror gave the map".to_owned();
    for mirror in order {
        if leash.stopped() {
            let _ = std::fs::remove_file(&archive);
            return Step::Stopped;
        }
        leash.trace(Trace::Connecting(mirror.name));
        if leash.stopped() { return Step::Stopped; }
        match download(mirror, found.set, &archive, &mut leash) {
            Ok(()) => {}
            Err(why) => {
                let _ = std::fs::remove_file(&archive);
                if leash.stopped() {
                    return Step::Stopped;
                }
                with_quality(true, |book, now| book.note_refusal(mirror.name, now));
                leash.trace(Trace::Retry("worker-mirror-error"));
                last_error = why;
                continue;
            }
        }

        leash.tell(Step::Unpacking);
        let into = free_folder(songs, &found.folder());
        if let Err(why) = std::fs::create_dir(&into) {
            let _ = std::fs::remove_file(&archive);
            return Step::Failed(why.to_string());
        }
        let unpacked = unpack(&archive, &into);
        let _ = std::fs::remove_file(&archive);
        if let Err(why) = unpacked {
            let _ = std::fs::remove_dir_all(&into);
            with_quality(true, |book, now| book.note_refusal(mirror.name, now));
            leash.trace(Trace::Retry("worker-archive-error"));
            last_error = why;
            continue;
        }

        leash.tell(Step::Checking);
        match difficulty_in(&into, &hash).or_else(|| exact_difficulty(found.map, &hash, &into)) {
            Some(map) => {
                with_quality(true, |book, now| book.note_ok(mirror.name, now));
                return Step::Done(map);
            }
            None => {
                let _ = std::fs::remove_dir_all(&into);
                with_quality(true, |book, now| book.note_stale(mirror.name, now));
                leash.trace(Trace::Retry("worker-map-mismatch"));
                last_error = "the set has no difficulty with the replay's hash".to_owned();
            }
        }
    }
    let _ = std::fs::remove_file(&archive);
    if leash.stopped() { Step::Stopped } else { Step::Failed(last_error) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_map_that_could_not_be_had_is_left_alone_for_a_while_and_then_tried_again() {
        let mut missed = super::Missed::default();
        assert!(!missed.rests("a", 100));
        assert!(missed.note("a", &super::Step::Nowhere, 100));
        assert!(missed.note("b", &super::Step::Failed("the mirror timed out".into()), 100));
        assert!(missed.note("c", &super::Step::Failed(super::NOT_THIS_MAP.into()), 100));
        assert!(!missed.note("d", &super::Step::Stopped, 100), "a download the person stopped is not a failure");
        assert!(missed.rests("a", 100 + super::MISSED_PASSING + 1) && missed.rests("c", 100 + super::MISSED_PASSING + 1));
        assert!(missed.rests("b", 100 + super::MISSED_PASSING - 1) && !missed.rests("b", 100 + super::MISSED_PASSING), "a passing fault is tried again the next day");
        assert!(!missed.rests("a", 100 + super::MISSED_LASTING) && !missed.rests("d", 101));
        let file = std::env::temp_dir().join(format!("dossier-missed-{}.json", std::process::id()));
        missed.save(&file);
        assert_eq!(super::Missed::load(&file), missed);
        assert!(missed.forget("a") && !missed.rests("a", 101));
        assert_eq!(super::Missed::load(&file.with_extension("none")), super::Missed::default());
        let _ = std::fs::remove_file(&file);
    }

    use super::*;

    #[test]
    fn a_map_from_the_players_own_disk_is_taken_in_only_if_it_is_the_one() {
        let root = std::env::temp_dir().join(format!("dossier-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let elsewhere = root.join("elsewhere").join("1 - a - b");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let text = "osu file format v14\n\n[Metadata]\nTitle:Blue Zenith\nArtist:xi\nVersion:FOUR DIMENSIONS\n";
        std::fs::write(elsewhere.join("map.osu"), text).unwrap();
        std::fs::write(elsewhere.join("audio.mp3"), b"sound").unwrap();
        let hash = crate::library::md5_hex(text.as_bytes());
        let songs = root.join("Songs");
        match import(&elsewhere.join("map.osu"), &songs, &hash) {
            Step::Done(map) => {
                assert_eq!(map.title, "Blue Zenith");
                assert!(map.file.starts_with(&songs));
                assert!(map.file.parent().unwrap().join("audio.mp3").is_file());
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(import(&elsewhere.join("map.osu"), &songs, "0123"), Step::Failed(why) if why == NOT_THIS_MAP));
        assert_eq!(std::fs::read_dir(&songs).unwrap().count(), 1, "a wrong map leaves nothing behind");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_mirror_s_answer_names_the_set_and_the_song() {
        let body: serde_json::Value = serde_json::from_str(
            r#"{"beatmapset_id": 292301, "version": "FOUR DIMENSIONS", "beatmapset": {"artist": "xi", "title": "Blue Zenith"}}"#,
        )
        .unwrap();
        let found = parse_look_up(&MIRRORS[0], &body).expect("found");
        assert_eq!(found.set, 292301);
        assert_eq!(found.line(), "xi — Blue Zenith");
        assert_eq!(found.folder(), "292301 xi - Blue Zenith");
        assert_eq!(found.from, "osu.direct");
        let bare: serde_json::Value = serde_json::from_str(r#"{"beatmapset_id": 7}"#).unwrap();
        assert_eq!(parse_look_up(&MIRRORS[1], &bare).unwrap().folder(), "7");
        assert!(parse_look_up(&MIRRORS[1], &serde_json::json!({"nothing": 1})).is_none());
    }

    #[test]
    fn a_mirror_that_turns_us_away_rests_and_the_others_stay_in_line() {
        assert!(MIRRORS.len() >= 4 && MIRRORS.iter().all(|mirror| mirror.name != "catboy.best"));
        assert!(MIRRORS.iter().all(|mirror| !mirror.download.contains("ppy.sh")));
        assert!(awake("test-mirror-a"));
        turned_away("test-mirror-a", reqwest::StatusCode::NOT_FOUND);
        assert!(awake("test-mirror-a"), "a map it does not have is no reason to rest");
        turned_away("test-mirror-a", reqwest::StatusCode::FORBIDDEN);
        assert!(!awake("test-mirror-a"));
        assert!(awake("test-mirror-b"));
    }

    #[test]
    fn names_are_kept_off_the_disk_s_forbidden_list() {
        assert_eq!(tidy("a/b:c*d?e\"f<g>h|i"), "a b c d e f g h i");
        assert_eq!(tidy("..."), "");
        assert!(hex("ZZ").is_err());
        assert_eq!(hex("0123456789ABCDEF0123456789abcdef").unwrap(), "0123456789abcdef0123456789abcdef");
    }

    #[test]
    fn an_archive_unpacks_into_the_folder_and_the_difficulty_is_found_by_hash() {
        let dir = std::env::temp_dir().join(format!("dossier-maps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let osu = "osu file format v14\n\n[Metadata]\nTitle:Blue Zenith\nArtist:xi\nVersion:Hard\n\n[HitObjects]\n1,2,3\n";
        let archive = dir.join("set.osz");
        {
            let file = std::fs::File::create(&archive).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            zip.start_file("xi - Blue Zenith (Asphyxia) [Hard].osu", options).unwrap();
            zip.write_all(osu.as_bytes()).unwrap();
            zip.start_file("audio.mp3", options).unwrap();
            zip.write_all(b"mp3").unwrap();
            zip.finish().unwrap();
        }
        let into = dir.join("292301 xi - Blue Zenith");
        assert_eq!(unpack(&archive, &into).unwrap(), 2);
        let hash = library::md5_hex(osu.as_bytes());
        let map = difficulty_in(&into, &hash).expect("the difficulty");
        assert_eq!(map.line(), "xi — Blue Zenith [Hard]");
        assert!(difficulty_in(&into, "0000").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_set_is_fetched_by_one_download_at_a_time_and_found_after_it() {
        let set = 4_000_000_000 + u64::from(std::process::id());
        let first = Claim::take(set).expect("a free set");
        assert!(Claim::take(set).is_none(), "two downloads took the same set");
        drop(first);
        assert!(Claim::take(set).is_some(), "a finished download kept its set");

        let songs = std::env::temp_dir().join(format!("dossier-sets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&songs);
        let found = Found { from: "osu.direct", set: 7, map: 0, artist: "xi".into(), title: "Blue Zenith".into(), version: String::new() };
        let osu = "osu file format v14\n\n[Metadata]\nTitle:Blue Zenith\nArtist:xi\nVersion:Another\n";
        let hash = library::md5_hex(osu.as_bytes());
        assert!(already(&songs, &found, &hash).is_none());
        std::fs::create_dir_all(songs.join(found.folder())).unwrap();
        let second = songs.join(format!("{} (2)", found.folder()));
        std::fs::create_dir_all(&second).unwrap();
        std::fs::write(second.join("another.osu"), osu).unwrap();
        assert_eq!(already(&songs, &found, &hash).map(|map| map.version), Some("Another".to_owned()));
        let _ = std::fs::remove_dir_all(&songs);
    }

    #[test]
    fn mirror_quality_ranks_healthier_mirrors_first_and_decays_old_faults() {
        let mut book = MirrorBook::default();
        let now = 1_700_000_000;
        let initial: Vec<&str> = book.ranked(Some("osu.direct"), now).into_iter().map(|m| m.name).collect();
        assert_eq!(initial[0], "osu.direct");

        book.note_stale("osu.direct", now);
        book.note_refusal("nekoha.moe", now);
        let after_faults: Vec<&str> = book.ranked(Some("osu.direct"), now).into_iter().map(|m| m.name).collect();
        assert_eq!(after_faults[0], "beatconnect.io", "clean mirrors outrank ones with refusals or stale archives");
        assert_eq!(after_faults[1], "sayobot.cn");
        assert!(
            book.score("nekoha.moe", now) > book.score("osu.direct", now),
            "stale archives penalise a mirror more strongly than a single refusal"
        );

        let before_recovery = book.score("osu.direct", now);
        book.note_ok("osu.direct", now + 60);
        book.note_ok("osu.direct", now + 120);
        assert!(book.score("osu.direct", now + 120) > before_recovery);

        let week_later = now + 7 * 24 * 3600;
        assert!(book.score("osu.direct", week_later) > 0.98, "old faults decay so a recovered mirror is not exiled forever");

        let file = std::env::temp_dir().join(format!("dossier-mirrors-{}.json", std::process::id()));
        book.save(&file);
        assert_eq!(MirrorBook::load(&file), book);
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn a_download_stops_when_asked_or_when_nobody_listens() {
        let stop = AtomicBool::new(false);
        let mut report = |_: Trace| true;
        let mut leash = Leash { stop: &stop, report: &mut report, cut: false };
        leash.tell(Step::Looking);
        assert!(!leash.stopped());
        stop.store(true, Ordering::SeqCst);
        assert!(leash.stopped(), "the stop button went unheard");

        let calm = AtomicBool::new(false);
        let mut gone = |_: Trace| false;
        let mut deaf = Leash { stop: &calm, report: &mut gone, cut: false };
        deaf.tell(Step::Looking);
        assert!(deaf.stopped(), "a download went on with nobody to tell");
    }

    #[test]
    fn empty_map_names_never_resolve_to_songs_or_an_unchecked_hash() {
        let root = tempfile::tempdir().unwrap();
        let marker = root.path().join("keep");
        std::fs::write(&marker, b"song").unwrap();
        let path = root.path().join("...osz");
        std::fs::write(&path, b"bad").unwrap();
        assert!(matches!(import(&path, root.path(), "../other"), Step::Failed(_)));
        assert!(matches!(import(&path, root.path(), "aabbccdd00112233aabbccdd00112233"), Step::Failed(_)));
        assert!(marker.exists());
    }

    #[test]
    fn a_mirror_lookup_requires_a_map_hash() {
        for name in ["", "not an md5", "//other", "../escape", "aabbccdd00112233aabbccdd0011223?"] {
            assert!(known(name).is_none());
        }
    }

    #[cfg(unix)]
    #[test]
    fn copying_a_map_refuses_linked_files_and_large_trees() {
        let root = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(root.path(), &link).unwrap();
        assert!(copy_all(root.path(), out.path()).is_err());
        assert!(!out.path().join("link").exists());
        std::fs::remove_file(link).unwrap();
        std::fs::File::create(root.path().join("huge")).unwrap().set_len(crate::unzip::MAP_SET.bytes + 1).unwrap();
        assert!(copy_all(root.path(), out.path()).is_err());
        assert!(!out.path().join("huge").exists());
    }

    #[test]
    fn importing_a_loose_osu_inside_songs_refuses_recursive_copy() {
        let dir = std::env::temp_dir().join(format!("dossier-maps-recurse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let loose = dir.join("loose.osu");
        std::fs::write(&loose, b"osu file format v14\n[Metadata]\nTitle:Test\n").unwrap();
        let step = import(&loose, &dir, "deadbeef");
        assert!(matches!(step, Step::Failed(_)));
        let step_dir = import(&dir, &dir, "deadbeef");
        assert!(matches!(step_dir, Step::Failed(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
