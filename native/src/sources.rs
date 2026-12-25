use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Stable,
    Lazer,
    Folder,
    Own,
    Found,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Kind::Stable => "stable",
            Kind::Lazer => "lazer",
            Kind::Folder => "folder",
            Kind::Own => "dossier",
            Kind::Found => "found",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Source {
    pub kind: Kind,
    pub root: PathBuf,
    pub songs: Option<PathBuf>,
    pub skins: Option<PathBuf>,
    pub replays: Option<PathBuf>,
    pub maps: Option<u64>,
    pub skin_count: u64,
    pub replay_count: u64,
    #[serde(default)]
    pub scores: u64,
    pub on: bool,
}

impl Source {
    pub fn shown(&self) -> String {
        shortened(&self.root)
    }

    pub fn is_shared(&self) -> bool {
        self.root == shared_root()
    }

    pub fn is_witnessed(&self) -> bool {
        self.root == witnessed_root()
    }
}

pub fn shared_root() -> PathBuf {
    own_root().join("Shared")
}

pub fn witnessed_root() -> PathBuf {
    own_root().join("Witnessed")
}

pub fn shared(on: bool) -> Source {
    kept_in(shared_root(), on)
}

pub fn witnessed(on: bool) -> Source {
    kept_in(witnessed_root(), on)
}

fn kept_in(root: PathBuf, on: bool) -> Source {
    Source {
        kind: Kind::Folder,
        songs: None,
        skins: None,
        replays: Some(root.clone()),
        maps: None,
        skin_count: 0,
        replay_count: count_files(&root, "osr"),
        scores: 0,
        root,
        on,
    }
}

pub fn shortened(path: &Path) -> String {
    let home = client_home();
    let shown = path.display().to_string();
    match home.to_str() {
        Some(prefix) if shown.starts_with(prefix) => format!("~{}", &shown[prefix.len()..]),
        _ => shown,
    }
}

static STAGE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn stage() {
    STAGE.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("dossier-stage-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    });
}

// A development wizard keeps its own settings, caches and binaries, while
// discovery still inspects the user's normal client locations.
pub(crate) fn setup_home() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        std::env::var_os("DOSSIER_SETUP_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
    } else {
        None
    }
}

pub fn home() -> PathBuf {
    setup_home().unwrap_or_else(client_home)
}

fn client_home() -> PathBuf {
    if let Some(dir) = STAGE.get() {
        return dir.clone();
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn count_dirs(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| e.file_type().is_ok_and(|kind| kind.is_dir())).count() as u64)
        .unwrap_or(0)
}

fn count_files(dir: &Path, extension: &str) -> u64 {
    std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| {
                    e.path()
                        .extension()
                        .and_then(|x| x.to_str())
                        .map(|x| x.eq_ignore_ascii_case(extension))
                        .unwrap_or(false)
                })
                .count() as u64
        })
        .unwrap_or(0)
}

fn stable_config(root: &Path) -> Option<String> {
    let entries = std::fs::read_dir(root).ok()?;
    let mut best: Option<(u64, PathBuf)> = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("osu!.") && name.ends_with(".cfg")) {
            continue;
        }
        let stamp = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if best.as_ref().map_or(true, |(when, _)| stamp >= *when) {
            best = Some((stamp, entry.path()));
        }
    }
    best.and_then(|(_, path)| std::fs::read_to_string(path).ok())
}

pub fn beatmap_directory(config: &str) -> Option<String> {
    config.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "BeatmapDirectory").then(|| value.trim().to_owned())
    })
}

fn holds_beatmaps(songs: &Path) -> bool {
    std::fs::read_dir(songs)
        .map(|entries| {
            entries.flatten().take(64).any(|set| {
                std::fs::read_dir(set.path())
                    .map(|inner| {
                        inner.flatten().any(|f| {
                            f.path()
                                .extension()
                                .and_then(|x| x.to_str())
                                .map(|x| x.eq_ignore_ascii_case("osu"))
                                .unwrap_or(false)
                        })
                    })
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

pub fn lazer_install(root: &Path) -> bool {
    root.join("Update.exe").is_file()
        || std::fs::read_dir(root).is_ok_and(|entries| {
            entries.flatten().any(|e| e.file_type().is_ok_and(|kind| kind.is_dir()) && e.file_name().to_string_lossy().starts_with("app-") && e.path().join("osu!.exe").is_file())
        })
}

fn stable_songs(root: &Path) -> Option<PathBuf> {
    if root.join("client.realm").is_file() || lazer_install(root) {
        return None;
    }
    let config = stable_config(root);
    let evidence = root.join("osu!.db").is_file() || config.is_some() || (root.join("osu!.exe").is_file() && root.join("Songs").is_dir());
    if !evidence && !holds_beatmaps(&root.join("Songs")) {
        return None;
    }
    let songs = config
        .and_then(|config| beatmap_directory(&config))
        .map(|dir| {
            let path = PathBuf::from(&dir);
            if path.is_absolute() {
                path
            } else {
                root.join(dir)
            }
        })
        .filter(|path| path.is_dir())
        .unwrap_or_else(|| root.join("Songs"));
    Some(songs)
}

pub fn stable_at(root: &Path) -> Option<Source> {
    let mut source = stable_root(root)?;
    scan_stable(&mut source, &mut |_, _| {});
    Some(source)
}

fn scan_stable(source: &mut Source, report: &mut dyn FnMut(&Source, u64)) {
    if let Some(entries) = source.songs.as_ref().and_then(|path| std::fs::read_dir(path).ok()) {
        let mut maps = 0;
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                maps += 1;
                source.maps = Some(maps);
                if maps % 256 == 0 {
                    report(source, maps);
                }
            }
        }
    }
    source.skin_count = source.skins.as_deref().map_or(0, count_dirs);
    source.replay_count = count_files(&source.root.join("Replays"), "osr");
    report(source, source.maps.unwrap_or(0));
    source.scores = crate::scores::with_replays(&source.root).len() as u64;
}

fn stable_root(root: &Path) -> Option<Source> {
    let songs = stable_songs(root)?;
    let skins = root.join("Skins");
    let replays = root.join("Replays");
    Some(Source {
        kind: Kind::Stable,
        maps: Some(0),
        skin_count: 0,
        replay_count: 0,
        scores: 0,
        songs: Some(songs),
        skins: skins.is_dir().then_some(skins),
        replays: replays.is_dir().then_some(replays),
        root: root.to_path_buf(),
        on: true,
    })
}

pub fn storage_redirect(ini: &str) -> Option<PathBuf> {
    ini.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "FullPath").then(|| PathBuf::from(value.trim()))
    })
}

pub const LAZER_VERSIONS: i32 = 30_000_000;

pub fn is_osr(head: &[u8]) -> bool {
    head.len() >= 39
        && head[0] <= 3
        && head[5] == 0x0b
        && head[6] == 0x20
        && head[7..39].iter().all(|b| b.is_ascii_hexdigit())
        && {
            let version = i32::from_le_bytes([head[1], head[2], head[3], head[4]]);
            (2007_00_00..=2099_12_31).contains(&version) || (LAZER_VERSIONS..LAZER_VERSIONS + 10_000_000).contains(&version)
        }
}

const SMALLEST_REPLAY: u64 = 100;
const BIGGEST_REPLAY: u64 = 64 * 1024 * 1024;

static STORE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn key(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3))
}

fn store_memory(files: &Path) -> PathBuf {
    own_root().join("cache").join(format!("store-{:016x}.bin", key(&files.to_string_lossy())))
}

fn recall(at: &Path) -> Option<(std::collections::HashSet<u64>, std::collections::HashSet<u64>)> {
    let bytes = std::fs::read(at).ok()?;
    let words: Vec<u64> = bytes.chunks_exact(8).map(|chunk| u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8]))).collect();
    let (&count, rest) = words.split_first()?;
    let count = (count as usize).min(rest.len());
    Some((rest[..count].iter().copied().collect(), rest[count..].iter().copied().collect()))
}

fn remember(at: &Path, replays: &[u64], others: &[u64]) {
    let mut bytes = Vec::with_capacity(8 * (1 + replays.len() + others.len()));
    bytes.extend((replays.len() as u64).to_le_bytes());
    for word in replays.iter().chain(others) {
        bytes.extend(word.to_le_bytes());
    }
    if let Some(dir) = at.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let fresh = at.with_extension("new");
    if std::fs::write(&fresh, bytes).is_ok() {
        let _ = std::fs::rename(&fresh, at);
    }
}

#[derive(Clone, Copy)]
enum StoredFile { Replay, Beatmap, Other }

fn identify(path: &Path) -> Option<StoredFile> {
    use std::io::Read;
    let file = std::fs::File::open(path).ok()?;
    let mut head = Vec::with_capacity(40);
    file.take(40).read_to_end(&mut head).ok()?;
    let bytes = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&head);
    Some(if is_osr(&head) {
        StoredFile::Replay
    } else if bytes.starts_with(b"osu file format v") {
        StoredFile::Beatmap
    } else {
        StoredFile::Other
    })
}

fn judge(unknown: &[(PathBuf, u64)]) -> Vec<(PathBuf, u64, Option<StoredFile>)> {
    if unknown.is_empty() {
        return Vec::new();
    }
    let lanes = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8);
    let share = unknown.len().div_ceil(lanes);
    std::thread::scope(|scope| {
        let lanes: Vec<_> = unknown
            .chunks(share)
            .map(|chunk| scope.spawn(move || chunk.iter().map(|(path, word)| (path.clone(), *word, identify(path))).collect::<Vec<_>>()))
            .collect();
        lanes.into_iter().flat_map(|lane| lane.join().unwrap_or_default()).collect()
    })
}

pub fn store_known(files: &Path) -> Option<u64> {
    recall(&store_memory(files)).map(|(replays, _)| replays.len() as u64)
}

pub fn store_replays(files: &Path) -> Vec<PathBuf> {
    store_replays_minding(files, &store_memory(files))
}

fn store_replays_minding(files: &Path, memory: &Path) -> Vec<PathBuf> {
    scan_store(files, memory, false, &mut |_, _| {})
}

fn scan_store(files: &Path, memory: &Path, count_maps: bool, report: &mut dyn FnMut(u64, u64)) -> Vec<PathBuf> {
    let mut checked = 0_u64;
    let mut maps = 0_u64;
    let _walking = STORE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (replays, others) = recall(memory).unwrap_or_default();
    let mut found = Vec::new();
    let mut unknown = Vec::new();
    let (mut kept_replays, mut kept_others) = (Vec::new(), Vec::new());
    let mut stack = vec![files.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                stack.push(entry.path());
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let word = key(&entry.file_name().to_string_lossy());
            if replays.contains(&word) {
                found.push(entry.path());
                kept_replays.push(word);
            } else if !count_maps && others.contains(&word) {
                kept_others.push(word);
            } else if entry.metadata().is_ok_and(|m| (SMALLEST_REPLAY..=BIGGEST_REPLAY).contains(&m.len())) {
                unknown.push((entry.path(), word));
                continue;
            } else {
                kept_others.push(word);
            }
            checked += 1;
            if checked % 1024 == 0 {
                report(maps, found.len() as u64);
            }
        }
    }
    report(maps, found.len() as u64);
    for (path, word, verdict) in unknown.chunks(4096).flat_map(judge) {
        match verdict {
            Some(StoredFile::Replay) => {
                found.push(path);
                kept_replays.push(word);
            }
            Some(StoredFile::Beatmap) => {
                maps += 1;
                kept_others.push(word);
            }
            Some(StoredFile::Other) => kept_others.push(word),
            None => {}
        }
        checked += 1;
        if checked % 1024 == 0 {
            report(maps, found.len() as u64);
        }
    }
    report(maps, found.len() as u64);
    remember(memory, &kept_replays, &kept_others);
    found
}

pub fn watched(source: &Source) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = [source.replays.clone(), source.songs.clone()].into_iter().flatten().collect();
    match source.kind {
        Kind::Stable => {
            out.push(source.root.join("scores.db"));
            out.push(source.root.join("Data").join("r"));
        }
        Kind::Lazer => out.push(source.root.join("client.realm")),
        Kind::Own | Kind::Folder | Kind::Found => out.push(source.root.clone()),
    }
    out
}

pub fn signature(sources: &[Source]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut mix = |bytes: &[u8]| {
        for byte in bytes {
            hash = (hash ^ *byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    };
    for source in sources.iter().filter(|s| s.on) {
        for path in watched(source) {
            mix(path.to_string_lossy().as_bytes());
            if let Ok(meta) = std::fs::metadata(&path) {
                let stamp = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64);
                mix(&stamp.to_le_bytes());
                mix(&meta.len().to_le_bytes());
            }
        }
    }
    hash
}

pub const WATCH_EVERY: std::time::Duration = std::time::Duration::from_secs(4);

#[derive(Debug, Clone)]
pub struct Watch(Vec<Source>);

impl Watch {
    pub fn of(sources: &[Source]) -> Self {
        Self(sources.iter().filter(|source| source.on).cloned().collect())
    }
}

impl std::hash::Hash for Watch {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for source in &self.0 {
            watched(source).hash(state);
        }
    }
}

pub fn fresh(told: &mut Option<u64>, seen: u64) -> bool {
    if *told == Some(seen) {
        return false;
    }
    *told = Some(seen);
    true
}

pub fn watching(watch: &Watch) -> impl iced::futures::Stream<Item = u64> {
    watching_every(watch, WATCH_EVERY)
}

fn watching_every(watch: &Watch, pause: std::time::Duration) -> impl iced::futures::Stream<Item = u64> {
    let sources = watch.0.clone();
    iced::stream::channel(4, async move |out: iced::futures::channel::mpsc::Sender<u64>| {
        std::thread::spawn(move || {
            let mut out = out;
            let mut told = None;
            while !out.is_closed() {
                let seen = signature(&sources);
                let mut next = told;
                if fresh(&mut next, seen) && out.try_send(seen).is_ok() {
                    told = next;
                }
                std::thread::sleep(pause);
            }
        });
    })
}

pub fn counted(source: &Source) -> Source {
    let mut out = source.clone();
    if source.kind == Kind::Lazer {
        out.replay_count = count_files(&source.root.join("exports"), "osr") + store_replays(&source.root.join("files")).len() as u64;
    }
    out
}

fn lazer_storage(root: &Path) -> Option<PathBuf> {
    let root = std::fs::read_to_string(root.join("storage.ini"))
        .ok()
        .and_then(|ini| storage_redirect(&ini))
        .filter(|redirect| redirect.is_dir())
        .unwrap_or_else(|| root.to_path_buf());
    if !(root.join("client.realm").is_file() && root.join("files").is_dir()) {
        return None;
    }
    Some(root)
}

pub fn lazer_at(root: &Path) -> Option<Source> {
    let mut source = lazer_root(root)?;
    let exports = source.root.join("exports");
    source.skin_count = count_files(&exports, "osk");
    source.replay_count = count_files(&exports, "osr") + store_known(&source.root.join("files")).unwrap_or(0);
    Some(source)
}

fn lazer_root(root: &Path) -> Option<Source> {
    let root = lazer_storage(root)?;
    let exports = root.join("exports");
    Some(Source {
        kind: Kind::Lazer,
        maps: None,
        skin_count: 0,
        replay_count: 0,
        scores: 0,
        songs: None,
        skins: exports.is_dir().then_some(exports.clone()),
        replays: exports.is_dir().then_some(exports),
        root,
        on: true,
    })
}

pub fn folder_at(root: &Path) -> Option<Source> {
    let replays = count_files(root, "osr");
    let songs = ["Songs", "Beatmap", "Beatmaps"]
        .iter()
        .map(|name| root.join(name))
        .find(|dir| dir.is_dir());
    (replays > 0).then(|| Source {
        kind: Kind::Folder,
        maps: songs.as_deref().map(count_dirs),
        skin_count: 0,
        replay_count: replays,
        scores: 0,
        songs,
        skins: None,
        replays: Some(root.to_path_buf()),
        root: root.to_path_buf(),
        on: true,
    })
}

pub fn own_root() -> PathBuf {
    home().join(".dossier")
}

pub fn own() -> Result<Source, String> {
    let root = own_root();
    let songs = root.join("Songs");
    let skins = root.join("Skins");
    let replays = root.join("Replays");
    for dir in [&songs, &skins, &replays] {
        std::fs::create_dir_all(dir).map_err(|why| format!("{}: {why}", dir.display()))?;
    }
    Ok(Source {
        kind: Kind::Own,
        maps: Some(count_dirs(&songs)),
        skin_count: count_dirs(&skins),
        replay_count: count_files(&replays, "osr"),
        scores: 0,
        songs: Some(songs),
        skins: Some(skins),
        replays: Some(replays),
        root,
        on: true,
    })
}

pub(crate) fn probe(root: &Path) -> Option<Source> {
    stable_root(root)
        .or_else(|| lazer_root(root))
        .or_else(|| lazer_install(root).then(|| lazer_roots().iter().find_map(|data| lazer_root(data))).flatten())
        .or_else(|| folder_at(root))
}

pub(crate) fn discover(mut emit: impl FnMut(Source)) {
    for root in lazer_roots() {
        if let Some(source) = lazer_root(&root) {
            emit(source);
        }
    }
    for root in stable_roots() {
        if let Some(source) = stable_root(&root) {
            emit(source);
        }
    }
}

pub(crate) fn analyze(mut source: Source, mut report: impl FnMut(&Source, u64)) -> Source {
    match source.kind {
        Kind::Stable => scan_stable(&mut source, &mut report),
        Kind::Lazer => {
            let exports = source.root.join("exports");
            let files = source.root.join("files");
            source.skin_count = count_files(&exports, "osk");
            let exported = count_files(&exports, "osr");
            source.maps = Some(0);
            source.replay_count = exported;
            report(&source, 0);
            let replays = scan_store(&files, &store_memory(&files), true, &mut |maps, found| {
                source.maps = Some(maps);
                source.replay_count = exported + found;
                report(&source, maps);
            });
            source.replay_count = exported + replays.len() as u64;
        }
        _ => {}
    }
    source
}

pub fn read(root: &Path) -> Option<Source> {
    stable_at(root)
        .or_else(|| lazer_at(root))
        .or_else(|| lazer_install(root).then(|| lazer_roots().iter().find_map(|data| lazer_at(data))).flatten())
        .or_else(|| folder_at(root))
}

pub fn stable_roots() -> Vec<PathBuf> {
    let home = client_home();
    let mut out = vec![
        home.join("osu!"),
        home.join("osu"),
        home.join("Games").join("osu!"),
        home.join(".local").join("share").join("osu-stable"),
        home.join(".local").join("share").join("osu-wine").join("osu!"),
    ];
    for key in ["LOCALAPPDATA", "PROGRAMFILES", "PROGRAMFILES(X86)"] {
        if let Some(base) = std::env::var_os(key) {
            out.push(PathBuf::from(base).join("osu!"));
        }
    }
    let mut prefixes = vec![home.join(".wine"), home.join(".local").join("share").join("wineprefixes").join("osu")];
    if let Ok(bottles) = std::fs::read_dir(home.join("Library").join("Application Support").join("CrossOver").join("Bottles")) {
        prefixes.extend(bottles.flatten().map(|bottle| bottle.path()));
    }
    for prefix in prefixes {
        let users = prefix.join("drive_c").join("users");
        if let Ok(names) = std::fs::read_dir(&users) {
            for name in names.flatten() {
                out.push(name.path().join("AppData").join("Local").join("osu!"));
            }
        }
    }
    out
}

fn lazer_roots() -> Vec<PathBuf> {
    lazer_roots_in(&client_home())
}

fn lazer_roots_in(home: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "macos")]
    out.push(home.join("Library/Application Support/osu"));
    out.push(home.join(".local/share/osu"));
    if let Some(appdata) = std::env::var_os("APPDATA") {
        out.push(PathBuf::from(appdata).join("osu"));
    }
    out
}

// Skin refreshes only need directories. Avoid reading scores.db and enumerating replays.
pub(crate) fn skin_roots() -> impl Iterator<Item = PathBuf> {
    let stable = stable_roots().into_iter().filter_map(|root| {
        let skins = root.join("Skins");
        (skins.is_dir() && stable_songs(&root).is_some()).then_some(skins)
    });
    let lazer = lazer_roots().into_iter().filter_map(|root| lazer_storage(&root))
        .map(|root| root.join("exports")).filter(|path| path.is_dir());
    stable.chain(lazer)
}

pub fn find() -> Vec<Source> {
    let mut found = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for root in stable_roots() {
        if let Some(source) = stable_at(&root) {
            if seen.insert(source.root.clone()) {
                found.push(source);
            }
        }
    }
    for root in lazer_roots() {
        if let Some(source) = lazer_at(&root) {
            if seen.insert(source.root.clone()) {
                found.push(source);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dossier-native-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_folder_signature_is_told_once_and_again_only_when_it_changes() {
        let mut told = None;
        assert!(fresh(&mut told, 5));
        assert!(!fresh(&mut told, 5));
        assert!(fresh(&mut told, 6));
        assert!(fresh(&mut told, 5));
    }

    #[test]
    fn the_watcher_speaks_when_a_folder_changes_and_keeps_quiet_otherwise() {
        use iced::futures::StreamExt;
        let root = scratch("watcher");
        let watch = Watch::of(&[kept_in(root.clone(), true)]);
        let mut heard = Box::pin(watching_every(&watch, std::time::Duration::from_millis(20)));
        let first = iced::futures::executor::block_on(heard.next()).unwrap();
        assert_eq!(first, signature(&watch.0));
        std::thread::sleep(std::time::Duration::from_millis(200));
        std::fs::write(root.join("new.osr"), b"replay").unwrap();
        let second = iced::futures::executor::block_on(heard.next()).unwrap();
        assert_ne!(second, first, "ten silent readings came before the change and none of them was told");
        assert_eq!(second, signature(&watch.0));
    }

    #[test]
    fn folders_watched_alike_share_one_watcher_and_a_switched_off_source_is_not_watched() {
        use std::hash::{Hash, Hasher};
        let key = |watch: &Watch| {
            let mut state = std::collections::hash_map::DefaultHasher::new();
            watch.hash(&mut state);
            state.finish()
        };
        let mut sources = vec![witnessed(true)];
        let on = key(&Watch::of(&sources));
        sources[0].replay_count += 1;
        assert_eq!(key(&Watch::of(&sources)), on, "a count that changed does not restart the watcher");
        sources[0].on = false;
        assert_ne!(key(&Watch::of(&sources)), on);
    }

    #[test]
    fn a_stable_install_is_read_through_its_own_config() {
        let root = scratch("stable");
        std::fs::create_dir_all(root.join("Elsewhere")).unwrap();
        std::fs::create_dir_all(root.join("Elsewhere").join("1 - a")).unwrap();
        std::fs::create_dir_all(root.join("Elsewhere").join("2 - b")).unwrap();
        std::fs::create_dir_all(root.join("Songs")).unwrap();
        std::fs::create_dir_all(root.join("Skins").join("one")).unwrap();
        std::fs::create_dir_all(root.join("Replays")).unwrap();
        std::fs::write(root.join("Replays").join("x.osr"), b"").unwrap();
        std::fs::write(root.join("osu!.naum.cfg"), "Skin = one\nBeatmapDirectory = Elsewhere\n").unwrap();
        let source = stable_at(&root).expect("a stable install");
        assert_eq!(source.kind, Kind::Stable);
        assert_eq!(source.songs, Some(root.join("Elsewhere")));
        assert_eq!(source.maps, Some(2));
        assert_eq!(source.skin_count, 1);
        assert_eq!(source.replay_count, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn replay_head() -> Vec<u8> {
        let mut head = vec![0u8, 0x1d, 0x2d, 0x33, 0x01, 0x0b, 0x20];
        head.extend(b"0123456789abcdef0123456789abcdef");
        head.resize(160, 7);
        head
    }

    fn shelve(files: &Path, name: &str, bytes: &[u8]) -> PathBuf {
        let dir = files.join(&name[..1]).join(&name[..2]);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn setup_counts_lazer_maps_even_after_a_replay_only_scan() {
        let root = scratch("setup-counts");
        let files = root.join("files");
        let memory = root.join("memory.bin");
        shelve(&files, "a1replay", &replay_head());
        shelve(&files, "b2map", &format!("\u{feff}osu file format v14\n{}", " ".repeat(128)).into_bytes());
        shelve(&files, "c3audio", &[9; 4096]);
        store_replays_minding(&files, &memory);
        let mut totals = (0, 0);
        scan_store(&files, &memory, true, &mut |maps, plays| totals = (maps, plays));
        assert_eq!(totals, (1, 1));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_store_is_walked_once_and_then_trusted_by_name() {
        let root = scratch("store");
        let files = root.join("files");
        let memory = root.join("memory.bin");
        assert!(is_osr(&replay_head()));
        let replay = shelve(&files, "a1replay", &replay_head());
        let audio = shelve(&files, "b2audio", &[9u8; 4096]);
        shelve(&files, "c3tiny", b"[General]");
        let first = store_replays_minding(&files, &memory);
        assert_eq!(first, vec![replay.clone()]);
        std::fs::write(&audio, replay_head()).unwrap();
        let later = shelve(&files, "d4later", &replay_head());
        let mut second = store_replays_minding(&files, &memory);
        second.sort();
        assert_eq!(second, vec![replay.clone(), later.clone()], "a file judged once keeps its verdict, a new one is read");
        std::fs::remove_file(&replay).unwrap();
        assert_eq!(store_replays_minding(&files, &memory), vec![later]);
        assert_eq!(recall(&memory).map(|(replays, _)| replays.len()), Some(1), "a file gone from the store leaves the memory");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "writes a hundred thousand files"]
    fn a_large_store_is_quick_the_second_time() {
        let root = scratch("store-large");
        let files = root.join("files");
        let memory = root.join("memory.bin");
        let head = replay_head();
        for n in 0..100_000u32 {
            let name = format!("{:08x}{n}", n.wrapping_mul(2_654_435_761));
            shelve(&files, &name, if n % 500 == 0 { &head } else { b"[General]\nAudioFilename: a.mp3\n..................................................................................................." });
        }
        let started = std::time::Instant::now();
        let first = store_replays_minding(&files, &memory).len();
        let cold = started.elapsed();
        let started = std::time::Instant::now();
        let second = store_replays_minding(&files, &memory).len();
        let warm = started.elapsed();
        println!("{first} replays, first walk {cold:.2?}, second {warm:.2?}");
        assert_eq!(first, 200);
        assert_eq!(second, 200);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn lazer_is_never_taken_for_stable() {
        let install = scratch("lazer-install");
        std::fs::write(install.join("osu!.exe"), b"").unwrap();
        std::fs::write(install.join("Update.exe"), b"").unwrap();
        std::fs::create_dir_all(install.join("app-2025.912.0")).unwrap();
        std::fs::write(install.join("app-2025.912.0").join("osu!.exe"), b"").unwrap();
        assert_eq!(stable_at(&install), None);
        let data = scratch("lazer-data");
        std::fs::write(data.join("client.realm"), b"").unwrap();
        std::fs::create_dir_all(data.join("files")).unwrap();
        std::fs::create_dir_all(data.join("Songs")).unwrap();
        std::fs::write(data.join("osu!.exe"), b"").unwrap();
        assert_eq!(stable_at(&data), None);
        assert_eq!(read(&data).map(|s| s.kind), Some(Kind::Lazer));
        let _ = std::fs::remove_dir_all(&install);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn a_lazer_replay_carries_a_version_past_thirty_million() {
        let mut head = vec![0u8];
        head.extend(30_000_016i32.to_le_bytes());
        head.extend([0x0b, 0x20]);
        head.extend(b"0123456789abcdef0123456789abcdef");
        assert!(is_osr(&head));
        head[1..5].copy_from_slice(&40_000_001i32.to_le_bytes());
        assert!(!is_osr(&head));
    }

    #[test]
    fn a_new_replay_changes_the_signature_and_nothing_else_does() {
        let root = scratch("watch");
        std::fs::create_dir_all(root.join("Replays")).unwrap();
        let source = folder_at(&root).map_or_else(
            || Source { kind: Kind::Folder, root: root.clone(), songs: None, skins: None, replays: Some(root.join("Replays")), maps: None, skin_count: 0, replay_count: 0, scores: 0, on: true },
            |s| s,
        );
        let before = signature(std::slice::from_ref(&source));
        assert_eq!(before, signature(std::slice::from_ref(&source)));
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(root.join("Replays").join("new.osr"), b"x").unwrap();
        assert_ne!(before, signature(std::slice::from_ref(&source)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn probing_stable_defers_counts_until_analysis() {
        let root = scratch("probe");
        std::fs::create_dir_all(root.join("Songs/1")).unwrap();
        std::fs::write(root.join("osu!.exe"), b"").unwrap();
        std::fs::create_dir_all(root.join("Replays")).unwrap();
        std::fs::write(root.join("Replays/play.osr"), b"").unwrap();
        let source = probe(&root).unwrap();
        assert_eq!((source.maps, source.replay_count), (Some(0), 0));
        let mut progress = Vec::new();
        let counted = analyze(source, |_, count| progress.push(count));
        assert_eq!((counted.maps, counted.replay_count), (Some(1), 1));
        assert_eq!(progress, [1]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_missing_replays_folder_is_none_rather_than_a_failure() {
        let root = scratch("bare");
        std::fs::create_dir_all(root.join("Songs")).unwrap();
        std::fs::write(root.join("osu!.exe"), b"").unwrap();
        let source = stable_at(&root).expect("a stable install");
        assert_eq!(source.replays, None);
        assert_eq!(source.replay_count, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn mac_lazer_finds_application_support_and_redirected_storage() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("Library/Application Support/osu");
        let candidates = lazer_roots_in(home.path());
        assert_eq!(candidates.first(), Some(&root));
        assert!(candidates.contains(&home.path().join(".local/share/osu")));
        std::fs::create_dir_all(root.join("files")).unwrap();
        assert!(lazer_at(&root).is_none());
        std::fs::write(root.join("client.realm"), []).unwrap();
        assert_eq!(lazer_at(&root).unwrap().root, root);
        let moved = home.path().join("Game data");
        std::fs::create_dir_all(moved.join("files")).unwrap();
        std::fs::write(moved.join("client.realm"), []).unwrap();
        std::fs::write(root.join("storage.ini"), format!("FullPath = {}", moved.display())).unwrap();
        assert_eq!(lazer_at(&root).unwrap().root, moved);
    }

    #[test]
    fn lazer_is_found_at_once_through_its_redirect_and_its_replays_are_found_by_content() {
        let old = scratch("lazer-old");
        let new = scratch("lazer-new");
        std::fs::write(old.join("storage.ini"), format!("FullPath = {}\n", new.display())).unwrap();
        std::fs::write(new.join("client.realm"), b"").unwrap();
        std::fs::create_dir_all(new.join("files").join("ab").join("abc")).unwrap();
        std::fs::create_dir_all(new.join("exports")).unwrap();
        std::fs::write(new.join("exports").join("my.osk"), b"").unwrap();
        let mut replay = vec![0u8, 0x8a, 0x1e, 0x35, 0x01, 0x0b, 0x20];
        replay.extend_from_slice(b"0123456789abcdef0123456789abcdef");
        replay.extend_from_slice(&[0x0b, 0x04]);
        replay.resize(200, 0);
        std::fs::write(new.join("files").join("ab").join("abc").join("abcdef"), &replay).unwrap();
        std::fs::write(new.join("files").join("ab").join("song.mp3"), [b'I'; 300]).unwrap();
        let source = lazer_at(&old).expect("a lazer install");
        assert_eq!(source.kind, Kind::Lazer);
        assert_eq!(source.root, new);
        assert_eq!(source.maps, None);
        assert_eq!(source.skin_count, 1);
        assert_eq!(source.replay_count, 0, "finding does not walk the store");
        let found = store_replays_minding(&new.join("files"), &old.join("memory.bin"));
        assert_eq!(found, vec![new.join("files").join("ab").join("abc").join("abcdef")]);
        let _ = std::fs::remove_dir_all(&old);
        let _ = std::fs::remove_dir_all(&new);
    }

    #[test]
    fn the_replay_signature_is_strict_about_its_shape() {
        let mut good = vec![0u8, 0x8a, 0x1e, 0x35, 0x01, 0x0b, 0x20];
        good.extend_from_slice(b"0123456789abcdef0123456789abcdef");
        assert!(is_osr(&good));
        let mut bad_mode = good.clone();
        bad_mode[0] = 7;
        assert!(!is_osr(&bad_mode));
        let mut bad_hash = good.clone();
        bad_hash[10] = b'z';
        assert!(!is_osr(&bad_hash));
        assert!(!is_osr(&good[..20]));
    }

    #[test]
    fn an_empty_songs_folder_alone_is_not_a_game() {
        let root = scratch("not-a-game");
        std::fs::create_dir_all(root.join("Songs")).unwrap();
        assert!(stable_at(&root).is_none());
        std::fs::create_dir_all(root.join("Songs").join("1 - a")).unwrap();
        assert!(stable_at(&root).is_none());
        std::fs::write(root.join("Songs").join("1 - a").join("a.osu"), b"osu file format v14").unwrap();
        assert_eq!(stable_at(&root).and_then(|s| s.maps), Some(1));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_plain_folder_counts_only_if_it_holds_replays() {
        let root = scratch("folder");
        assert!(folder_at(&root).is_none());
        std::fs::write(root.join("a.OSR"), b"").unwrap();
        assert_eq!(folder_at(&root).map(|s| s.replay_count), Some(1));
        let _ = std::fs::remove_dir_all(&root);
    }
}
