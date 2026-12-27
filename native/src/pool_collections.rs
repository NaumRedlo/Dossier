use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::sources::Source;

fn db_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Mutex::default)
}

fn next_staging(root: &Path) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    root.join(format!("collection.db.{}.{}.part", std::process::id(), seq))
}

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_COLLECTIONS: usize = 10_000;
const MAX_MAPS: usize = 100_000;
const MAX_NAME: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    // Only collections read from the game have a database and row identity.
    pub origin: Option<(PathBuf, usize)>,
    pub name: String,
    pub hashes: Vec<String>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(count).ok_or("length")?;
        let bytes = self.bytes.get(self.at..end).ok_or("end of file")?;
        self.at = end;
        Ok(bytes)
    }

    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn count(&mut self, most: usize) -> Result<usize, String> {
        let bytes: [u8; 4] = self.take(4)?.try_into().map_err(|_| "count")?;
        let count = i32::from_le_bytes(bytes);
        usize::try_from(count).ok().filter(|count| *count <= most).ok_or_else(|| "count".to_owned())
    }

    fn string(&mut self, most: usize) -> Result<String, String> {
        match self.byte()? {
            0 => Ok(String::new()),
            11 => {
                let mut length = 0usize;
                for shift in (0..35).step_by(7) {
                    let byte = self.byte()?;
                    length |= usize::from(byte & 127).checked_shl(shift).ok_or("length")?;
                    if byte & 128 == 0 {
                        if length > most {
                            return Err("length".to_owned());
                        }
                        return std::str::from_utf8(self.take(length)?).map(str::to_owned).map_err(|_| "text".to_owned());
                    }
                }
                Err("length".to_owned())
            }
            _ => Err("string".to_owned()),
        }
    }
}

pub fn parse(bytes: &[u8]) -> Result<Vec<Collection>, String> {
    let mut reader = Reader { bytes, at: 0 };
    reader.take(4)?;
    let count = reader.count(MAX_COLLECTIONS)?;
    let mut collections = Vec::with_capacity(count);
    for _ in 0..count {
        let name = reader.string(MAX_NAME)?;
        let total = reader.count(MAX_MAPS)?;
        let mut hashes = Vec::with_capacity(total);
        let mut seen = HashSet::new();
        for _ in 0..total {
            let hash = reader.string(32)?;
            if hash.len() == 32 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                let hash = hash.to_ascii_lowercase();
                if seen.insert(hash.clone()) {
                    hashes.push(hash);
                }
            }
        }
        collections.push(Collection { origin: None, name, hashes });
    }
    Ok(collections)
}

fn put_string(out: &mut Vec<u8>, value: &str) {
    if value.is_empty() {
        out.push(0);
        return;
    }
    out.push(11);
    let mut length = value.len();
    loop {
        let byte = (length & 127) as u8;
        length >>= 7;
        if length == 0 {
            out.push(byte);
            break;
        }
        out.push(byte | 128);
    }
    out.extend_from_slice(value.as_bytes());
}

pub fn compose(version: [u8; 4], collections: &[Collection]) -> Vec<u8> {
    let mut out = version.to_vec();
    out.extend_from_slice(&(collections.len() as i32).to_le_bytes());
    for collection in collections {
        put_string(&mut out, &collection.name);
        out.extend_from_slice(&(collection.hashes.len() as i32).to_le_bytes());
        for hash in &collection.hashes {
            put_string(&mut out, hash);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    NoGame,
    Running,
    Failed(String),
}

impl Refused {
    pub fn code(&self) -> String {
        match self {
            Refused::NoGame => "none".to_owned(),
            Refused::Running => "running".to_owned(),
            Refused::Failed(why) => format!("failed: {why}"),
        }
    }
}

fn game_version(mut game: impl std::io::Read) -> Result<[u8; 4], String> {
    let mut version = [0; 4];
    game.read_exact(&mut version).map_err(|_| "osu!.db is damaged")?;
    Ok(version)
}

pub fn add(root: &Path, name: &str, hashes: &[String]) -> Result<usize, String> {
    let _guard = db_lock().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let file = root.join("collection.db");
    let fresh = !file.exists();
    let (version, mut collections) = if fresh {
        let game = std::fs::File::open(root.join("osu!.db")).map_err(|why| format!("osu!.db: {why}"))?;
        (game_version(game)?, Vec::new())
    } else {
        if file.metadata().map_err(|why| why.to_string())?.len() > MAX_FILE {
            return Err("collection.db is too large".to_owned());
        }
        let bytes = std::fs::read(&file).map_err(|why| why.to_string())?;
        let version: [u8; 4] = bytes.get(..4).and_then(|head| head.try_into().ok()).ok_or("collection.db is damaged")?;
        (version, parse(&bytes)?)
    };
    let mut seen = HashSet::new();
    let wanted: Vec<String> = hashes.iter().map(|hash| hash.to_ascii_lowercase()).filter(|hash| hash.len() == 32 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()) && seen.insert(hash.clone())).collect();
    if wanted.is_empty() || name.trim().is_empty() || name.len() > MAX_NAME {
        return Err("nothing to write".to_owned());
    }
    if collections.iter().filter(|c| c.name == name).count() > 1 {
        return Err("Multiple collections have this name".into());
    }
    match collections.iter_mut().find(|collection| collection.name == name) {
        Some(held) => held.hashes = wanted.clone(),
        None => {
            if collections.len() >= MAX_COLLECTIONS {
                return Err("too many collections".to_owned());
            }
            collections.push(Collection { origin: None, name: name.to_owned(), hashes: wanted.clone() });
        }
    }
    let composed = compose(version, &collections);
    if parse(&composed)? != collections {
        return Err("the new file does not read back".to_owned());
    }
    let backup = root.join("collection.db.dossier-backup");
    if !fresh && !backup.exists() {
        std::fs::copy(&file, &backup).map_err(|why| why.to_string())?;
    }
    let staging = next_staging(root);
    let written = std::fs::write(&staging, &composed).and_then(|_| std::fs::rename(&staging, &file));
    if written.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    written.map_err(|why| why.to_string())?;
    Ok(wanted.len())
}

pub fn remove(root: &Path, name: &str) -> Result<bool, String> {
    remove_checked(root, name, None)
}

fn remove_checked(root: &Path, name: &str, selected: Option<&Collection>) -> Result<bool, String> {
    let _guard = db_lock().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let file = root.join("collection.db");
    if !file.exists() {
        return Ok(false);
    }
    if file.metadata().map_err(|why| why.to_string())?.len() > MAX_FILE {
        return Err("collection.db is too large".to_owned());
    }
    let bytes = std::fs::read(&file).map_err(|why| why.to_string())?;
    let version: [u8; 4] = bytes.get(..4).and_then(|head| head.try_into().ok()).ok_or("collection.db is damaged")?;
    let mut collections = parse(&bytes)?;
    let index = if let Some((_, index)) = selected.and_then(|c| c.origin.as_ref()) {
        *index
    } else {
        let mut matches = collections.iter().enumerate().filter(|(_, c)| c.name == name);
        let Some((index, _)) = matches.next() else { return Ok(false) };
        if matches.next().is_some() { return Err("Multiple collections have this name".into()); }
        index
    };
    if let Some(expected) = selected {
        if !collections.get(index).is_some_and(|c| c.name == expected.name && c.hashes == expected.hashes) {
            return Err("Collection changed. Refresh the list before deleting.".into());
        }
    }
    collections.remove(index);
    let composed = compose(version, &collections);
    if parse(&composed)? != collections {
        return Err("the new file does not read back".to_owned());
    }
    let backup = root.join("collection.db.dossier-backup");
    if !backup.exists() {
        std::fs::copy(&file, &backup).map_err(|why| why.to_string())?;
    }
    let staging = next_staging(root);
    let written = std::fs::write(&staging, &composed).and_then(|_| std::fs::rename(&staging, &file));
    if written.is_err() {
        let _ = std::fs::remove_file(&staging);
    }
    written.map_err(|why| why.to_string())?;
    Ok(true)
}

pub fn remove_from_game(sources: &[Source], selected: &Collection) -> Result<bool, Refused> {
    if game_running() {
        return Err(Refused::Running);
    }
    remove_from_roots(roots(sources), selected).map_err(Refused::Failed)
}

pub fn remove_from_game_force(sources: &[Source], selected: &Collection) -> Result<bool, Refused> {
    remove_from_roots(roots(sources), selected).map_err(Refused::Failed)
}

fn remove_from_roots(roots: Vec<PathBuf>, selected: &Collection) -> Result<bool, String> {
    if let Some((root, _)) = &selected.origin {
        if !roots.contains(root) { return Err("Collection source is no longer available".into()); }
        return remove_checked(root, &selected.name, Some(selected));
    }
    // Older saved pools lack a source. Never guess between matching installations.
    let mut found = None;
    for root in &roots {
        let path = root.join("collection.db");
        if !path.try_exists().map_err(|e| e.to_string())? { continue; }
        let all = from_file(&path).ok_or("Could not read collection.db")?;
        for item in all.iter().filter(|c| c.name == selected.name) {
            if found.is_some() || item.hashes != selected.hashes {
                return Err("Cannot uniquely identify the saved collection".into());
            }
            found = Some(root);
        }
    }
    match found {
        Some(root) => remove_checked(root, &selected.name, Some(selected)),
        None => Ok(false),
    }
}

pub fn game_runs(listed: &str) -> bool {
    listed.lines().any(|line| {
        let line = line.trim().to_lowercase();
        // tasklist starts with the image name; ps comm contains only the executable.
        if line.split_whitespace().next() == Some("osu!.exe") {
            return true;
        }
        let executable = line.trim_start_matches(|c: char| c.is_ascii_digit() || c.is_whitespace());
        executable.rsplit(['/', '\\']).next() == Some("osu!.exe")
    })
}

fn tasklist(system_root: Option<PathBuf>) -> PathBuf {
    system_root.filter(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
        .join("System32").join("tasklist.exe")
}

pub fn game_running() -> bool {
    let listed = if cfg!(windows) {
        std::process::Command::new(tasklist(std::env::var_os("SystemRoot").map(PathBuf::from))).args(["/FI", "IMAGENAME eq osu!.exe", "/NH"]).output()
    } else {
        std::process::Command::new("/bin/ps").args(["-axww", "-o", "pid=,comm="]).output()
    };
    listed.ok().is_some_and(|out| game_runs(&String::from_utf8_lossy(&out.stdout)))
}

pub fn add_to_game(sources: &[Source], name: &str, hashes: &[String]) -> Result<usize, Refused> {
    if hashes.iter().any(|hash| hash.len() != 32 || !hash.bytes().all(|c| c.is_ascii_hexdigit())) {
        return Err(Refused::Failed("Invalid map hash".into()));
    }
    let root = roots(sources).into_iter().next().ok_or(Refused::NoGame)?;
    if game_running() {
        return Err(Refused::Running);
    }
    add(&root, name, hashes).map_err(Refused::Failed)
}

pub fn add_to_game_force(sources: &[Source], name: &str, hashes: &[String]) -> Result<usize, Refused> {
    if hashes.iter().any(|hash| hash.len() != 32 || !hash.bytes().all(|c| c.is_ascii_hexdigit())) {
        return Err(Refused::Failed("Invalid map hash".into()));
    }
    let root = roots(sources).into_iter().next().ok_or(Refused::NoGame)?;
    add(&root, name, hashes).map_err(Refused::Failed)
}

fn from_file(path: &Path) -> Option<Vec<Collection>> {
    if path.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    parse(&std::fs::read(path).ok()?).ok()
}

pub fn roots(sources: &[Source]) -> Vec<PathBuf> {
    roots_with(sources, crate::sources::stable_roots())
}

fn roots_with(sources: &[Source], discovered: Vec<PathBuf>) -> Vec<PathBuf> {
    let normalize = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mut candidates = Vec::new();
    let mut disabled = HashSet::new();
    for source in sources {
        let mut paths = vec![source.root.clone()];
        for path in [Some(&source.root), source.songs.as_ref(), source.replays.as_ref()].into_iter().flatten() {
            if path.file_name().is_some_and(|name| ["songs", "replays"].iter().any(|folder| name.to_string_lossy().eq_ignore_ascii_case(folder))) {
                if let Some(parent) = path.parent() { paths.push(parent.to_path_buf()); }
            }
        }
        if source.on { candidates.extend(paths); } else { disabled.extend(paths.iter().map(|path| normalize(path))); }
    }
    candidates.extend(discovered);
    let mut seen = HashSet::new();
    candidates.into_iter().map(|path| normalize(&path)).filter(|root| {
        !disabled.contains(root) && (root.join("collection.db").is_file() || root.join("osu!.db").is_file()) && seen.insert(root.clone())
    }).collect()
}

pub fn read(sources: &[Source]) -> Vec<Collection> {
    read_roots(roots(sources))
}

fn read_roots(roots: Vec<PathBuf>) -> Vec<Collection> {
    let mut result = Vec::new();
    for root in roots {
        if let Some(mut rows) = from_file(&root.join("collection.db")) {
            for (index, row) in rows.iter_mut().enumerate() {
                row.origin = Some((root.clone(), index));
            }
            result.extend(rows);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_first_four_game_bytes_are_read() {
        let mut source = &b"1234rest"[..];
        assert_eq!(game_version(&mut source).unwrap(), *b"1234");
        assert_eq!(source, b"rest");
    }

    #[test]
    fn tasklist_never_uses_a_relative_system_root_or_searches_path() {
        let absolute = std::env::temp_dir();
        assert_eq!(tasklist(Some(absolute.clone())), absolute.join("System32").join("tasklist.exe"));
        assert_eq!(tasklist(Some("relative".into())), tasklist(None));
        assert!(tasklist(None).ends_with(Path::new("System32").join("tasklist.exe")));
        #[cfg(windows)]
        assert!(tasklist(None).is_absolute());
    }

    #[test]
    fn a_short_game_header_cannot_create_a_collection() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("osu!.db"), [1, 2, 3]).unwrap();
        assert!(add(dir.path(), "test", &["a".repeat(32)]).is_err());
        assert!(!dir.path().join("collection.db").exists());
    }

    use crate::sources::Kind;

    fn string(out: &mut Vec<u8>, value: &str) {
        out.push(11);
        let mut length = value.len();
        loop {
            let mut byte = (length & 127) as u8;
            length >>= 7;
            if length > 0 {
                byte |= 128;
            }
            out.push(byte);
            if length == 0 {
                break;
            }
        }
        out.extend(value.as_bytes());
    }

    #[test]
    fn collections_keep_order_and_normalize_hashes() {
        let mut bytes = Vec::new();
        bytes.extend(2024i32.to_le_bytes());
        bytes.extend(1i32.to_le_bytes());
        string(&mut bytes, "Турнир");
        bytes.extend(3i32.to_le_bytes());
        string(&mut bytes, "ABCDEF0123456789ABCDEF0123456789");
        string(&mut bytes, "abcdef0123456789abcdef0123456789");
        string(&mut bytes, "00112233445566778899AABBCCDDEEFF");
        assert_eq!(parse(&bytes).unwrap(), vec![Collection { origin: None,
            name: "Турнир".to_owned(),
            hashes: vec!["abcdef0123456789abcdef0123456789".to_owned(), "00112233445566778899aabbccddeeff".to_owned()],
        }]);
    }

    #[test]
    fn truncated_and_excessive_counts_are_rejected() {
        let mut bytes = Vec::new();
        bytes.extend(2024i32.to_le_bytes());
        bytes.extend(1i32.to_le_bytes());
        assert!(parse(&bytes).is_err());
        bytes[4..8].copy_from_slice(&i32::MAX.to_le_bytes());
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn collections_are_found_in_game_and_songs_folders_without_a_running_client() {
        let root = std::env::temp_dir().join(format!("dossier-collections-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut bytes = Vec::new();
        bytes.extend(2024i32.to_le_bytes());
        bytes.extend(1i32.to_le_bytes());
        string(&mut bytes, "Favorites");
        bytes.extend(1i32.to_le_bytes());
        string(&mut bytes, "0123456789abcdef0123456789abcdef");
        std::fs::write(root.join("collection.db"), bytes).unwrap();
        let source = Source { kind: Kind::Stable, root: root.clone(), ..crate::sources::shared(true) };
        assert_eq!(read_roots(roots_with(&[source.clone(), source.clone()], vec![root.clone()])).len(), 1);
        assert!(roots_with(&[Source { on: false, ..source.clone() }], vec![root.clone()]).is_empty());
        std::fs::create_dir_all(root.join("Songs")).unwrap();
        let folder = Source { kind: Kind::Folder, root: root.join("Songs"), ..source.clone() };
        assert_eq!(read_roots(roots_with(&[folder], Vec::new())).len(), 1);
        assert_eq!(read_roots(roots_with(&[], vec![root.clone()])).len(), 1);
        assert_eq!(read_roots(roots_with(&[Source { kind: Kind::Folder, ..source }], Vec::new())).len(), 1);
        let _ = std::fs::remove_dir_all(root);
    }
    #[test]
    fn a_pool_is_written_into_the_game_file_beside_what_is_there_and_reads_back() {
        let root = std::env::temp_dir().join(format!("dossier-collection-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (first, second, third) = ("a".repeat(32), "b".repeat(32), "c".repeat(32));
        let held = vec![Collection { origin: None, name: "Избранное".into(), hashes: vec![first.clone()] }, Collection { origin: None, name: String::new(), hashes: Vec::new() }];
        let version = 20_150_203_i32.to_le_bytes();
        let original = compose(version, &held);
        assert_eq!(parse(&original).unwrap(), held);
        std::fs::write(root.join("collection.db"), &original).unwrap();
        assert_eq!(add(&root, "Winter Cup", &[second.to_uppercase(), second.clone(), "junk".into(), third.clone()]), Ok(2));
        let bytes = std::fs::read(root.join("collection.db")).unwrap();
        assert_eq!(&bytes[..4], &version, "the version of the file is kept");
        let read = parse(&bytes).unwrap();
        assert_eq!(read.len(), 3);
        assert_eq!(read[..2], held[..], "what was there is untouched");
        assert_eq!(read[2], Collection { origin: None, name: "Winter Cup".into(), hashes: vec![second.clone(), third.clone()] });
        assert_eq!(std::fs::read(root.join("collection.db.dossier-backup")).unwrap(), original, "the first state is kept aside");
        assert_eq!(add(&root, "Winter Cup", &[first.clone()]), Ok(1));
        let again = parse(&std::fs::read(root.join("collection.db")).unwrap()).unwrap();
        assert_eq!((again.len(), again[2].hashes.clone()), (3, vec![first.clone()]), "the same name is replaced, not doubled");
        assert_eq!(std::fs::read(root.join("collection.db.dossier-backup")).unwrap(), original, "the backup is the state before Dossier touched the file");
        assert!(add(&root, "Empty", &["junk".into()]).is_err() && add(&root, " ", &[first.clone()]).is_err());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2, "no staging file is left");
        std::fs::write(root.join("collection.db"), b"\x01\x02").unwrap();
        assert!(add(&root, "Winter Cup", &[first]).is_err());
        assert_eq!(std::fs::read(root.join("collection.db")).unwrap(), b"\x01\x02", "a damaged file is left as it is");
        let long = "я".repeat(200);
        assert_eq!(parse(&compose(version, &[Collection { origin: None, name: long.clone(), hashes: Vec::new() }])).unwrap()[0].name, long);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_chosen_game_folder_wins_and_a_game_without_collections_gets_its_first() {
        let base = std::env::temp_dir().join(format!("dossier-collection-first-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (stale, chosen) = (base.join("stale"), base.join("chosen"));
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::create_dir_all(&chosen).unwrap();
        std::fs::write(stale.join("collection.db"), compose(20_150_203_i32.to_le_bytes(), &[])).unwrap();
        let version = 20_250_107_i32.to_le_bytes();
        let mut game = version.to_vec();
        game.extend([0u8; 16]);
        std::fs::write(chosen.join("osu!.db"), game).unwrap();
        let source = Source { kind: Kind::Stable, root: chosen.clone(), ..crate::sources::shared(true) };
        let found = roots_with(&[source], vec![stale.clone()]);
        assert_eq!(found.first(), Some(&chosen.canonicalize().unwrap()), "the folder picked in settings comes before one found on disk");
        let hash = "d".repeat(32);
        assert_eq!(add(&found[0], "Winter Cup", &[hash.clone()]), Ok(1));
        let bytes = std::fs::read(chosen.join("collection.db")).unwrap();
        assert_eq!(&bytes[..4], &version, "a new file takes the version of the game's own database");
        assert_eq!(parse(&bytes).unwrap(), vec![Collection { origin: None, name: "Winter Cup".into(), hashes: vec![hash] }]);
        assert!(!chosen.join("collection.db.dossier-backup").exists(), "there was nothing to keep aside");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_collection_is_taken_out_of_the_game_file_and_the_rest_stays() {
        let root = std::env::temp_dir().join(format!("dossier-collection-remove-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let version = 20_150_203_i32.to_le_bytes();
        let held = vec![Collection { origin: None, name: "Mine".into(), hashes: vec!["a".repeat(32)] }, Collection { origin: None, name: "Winter Cup".into(), hashes: vec!["b".repeat(32)] }];
        std::fs::write(root.join("collection.db"), compose(version, &held)).unwrap();
        assert_eq!(remove(&root, "Winter Cup"), Ok(true));
        let bytes = std::fs::read(root.join("collection.db")).unwrap();
        assert_eq!(&bytes[..4], &version);
        assert_eq!(parse(&bytes).unwrap(), held[..1].to_vec());
        assert_eq!(remove(&root, "Winter Cup"), Ok(false), "a name that is not there changes nothing");
        assert_eq!(remove(&root.join("nowhere"), "Mine"), Ok(false));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn deletion_checks_the_installation_and_exact_row_even_for_identical_names() {
        let one = tempfile::tempdir().unwrap();
        let two = tempfile::tempdir().unwrap();
        let roots = vec![one.path().to_owned(), two.path().to_owned()];
        let cup = |c: &str| Collection { origin: None, name: "Cup".into(), hashes: vec![c.repeat(32)] };
        let bytes = compose(20250101_i32.to_le_bytes(), &[cup("a"), cup("b")]);
        for root in &roots { std::fs::write(root.join("collection.db"), &bytes).unwrap(); }
        let selected = read_roots(roots.clone()).remove(3);
        assert!(remove(&roots[0], "Cup").is_err());
        assert!(remove_from_roots(roots.clone(), &cup("a")).is_err());
        assert!(remove_from_roots(vec![roots[0].clone()], &selected).is_err());
        assert_eq!(remove_from_roots(roots.clone(), &selected), Ok(true));
        assert_eq!(std::fs::read(roots[0].join("collection.db")).unwrap(), bytes);
        let second = roots[1].join("collection.db");
        assert_eq!(parse(&std::fs::read(&second).unwrap()).unwrap(), vec![cup("a")]);
        let changed = compose(20250101_i32.to_le_bytes(), &[cup("a"), cup("c")]);
        std::fs::write(&second, &changed).unwrap();
        assert!(remove_from_roots(roots, &selected).is_err());
        assert_eq!(std::fs::read(second).unwrap(), changed);
    }

    #[test]
    fn removal_finds_the_collection_in_a_second_game_installation() {
        let base = std::env::temp_dir().join(format!("dossier-collection-second-{}", std::process::id()));
        let roots = vec![base.join("empty"), base.join("bottle")];
        for root in &roots { std::fs::create_dir_all(root).unwrap(); }
        let version = 20250101_i32.to_le_bytes();
        std::fs::write(roots[0].join("collection.db"), compose(version, &[])).unwrap();
        std::fs::write(roots[1].join("collection.db"), compose(version, &[Collection { origin: None, name: "Tournament".into(), hashes: vec!["a".repeat(32)] }])).unwrap();
        let selected = read_roots(roots.clone()).remove(0);
        assert_eq!(remove_from_roots(roots.clone(), &selected), Ok(true));
        assert!(read_roots(roots).is_empty());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_running_game_is_told_from_the_process_list() {
        assert!(game_runs("10625 C:\\users\\crossover\\AppData\\Local\\osu!\\osu!.exe \n"));
        assert!(game_runs("osu!.exe                     10625 Console                    1    512,000 K"));
        assert!(!game_runs("  501 /usr/bin/something\n10700 Z:\\tmp\\witness.exe --client osu!.exe\n"));
        assert!(!game_runs("INFO: No tasks are running which match the specified criteria."));
        assert!(!game_runs(" 501 /bin/sh -c wine osu!.exe"));
        assert!(!game_runs(" 502 /Applications/CrossOver.app/Contents/MacOS/wine --start osu!.exe"));
        assert!(!game_runs(" 503 /tmp/osu!.exe-backup"));
        assert!(game_runs(" 504 /Games/osu!/osu!.exe"));
    }

    #[test]
    fn force_write_updates_collection_db_and_preserves_backup() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let version = 20_250_101_i32.to_le_bytes();
        let existing = vec![Collection { origin: None, name: "Existing".into(), hashes: vec!["a".repeat(32)] }];
        let original = compose(version, &existing);
        std::fs::write(root.join("collection.db"), &original).unwrap();
        let sources = vec![Source {
            kind: Kind::Stable,
            root: root.to_path_buf(),
            songs: None,
            skins: None,
            replays: None,
            maps: None,
            skin_count: 0,
            replay_count: 0,
            scores: 0,
            on: true,
        }];
        let added = add_to_game_force(&sources, "ForceTest", &["b".repeat(32)]).unwrap();
        assert_eq!(added, 1);
        assert_eq!(std::fs::read(root.join("collection.db.dossier-backup")).unwrap(), original);
        let read_back = parse(&std::fs::read(root.join("collection.db")).unwrap()).unwrap();
        assert_eq!(read_back.len(), 2);
        assert_eq!(read_back[1].name, "ForceTest");
        let removed = remove_from_game_force(&sources, &read_back[1]).unwrap();
        assert!(removed);
        let after = parse(&std::fs::read(root.join("collection.db")).unwrap()).unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].name, "Existing");
    }

}
