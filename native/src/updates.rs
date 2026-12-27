use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde::Deserialize;
use sha2::{Digest, Sha256};

mod verification;

pub const PAGE: &str = "https://github.com/NaumRedlo/Dossier/releases";
const LIST: &str = "https://api.github.com/repos/NaumRedlo/Dossier/releases?per_page=20";
const SUMS: &str = "SHA256SUMS";
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
pub const IDLE: Duration = Duration::from_secs(30 * 60);
const BIGGEST: u64 = 300 * 1024 * 1024;
const TELL_EVERY: Duration = Duration::from_millis(120);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub pre: bool,
    pub page: String,
    pub archive: String,
    pub url: String,
    pub size: u64,
    pub sums: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Staged {
    pub version: String,
    pub payload: PathBuf,
    pub dir: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Bundle(PathBuf),
    Binary(PathBuf),
    Source,
    Moved,
    Quarantined,
}

pub const FROM_SOURCE: &str = "from source";
pub const MOVED: &str = "moved";
pub const QUARANTINED: &str = "quarantined";
pub const DAMAGED: &str = "damaged";
pub const EMPTY: &str = "empty";

#[derive(Debug, Clone)]
pub enum Step {
    Downloading { done: u64, total: Option<u64> },
    Unpacking,
    Ready(Staged),
    Failed(String),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub enum State {
    #[default]
    Unknown,
    Checking,
    Latest { at: i64 },
    PreviewAvailable { version: String },
    Found(Release),
    Getting { release: Release, done: u64, total: Option<u64> },
    Ready { release: Release, staged: Staged },
    Failed { release: Option<Release>, why: String },
    Source,
}

impl State {
    pub fn release(&self) -> Option<&Release> {
        match self {
            State::Found(release) | State::Getting { release, .. } | State::Ready { release, .. } | State::Failed { release: Some(release), .. } => Some(release),
            _ => None,
        }
    }

    pub fn waiting(&self) -> bool {
        self.release().is_some()
    }
}

#[derive(Deserialize)]
struct Wire {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

pub fn version(said: &str) -> Option<(u64, u64, u64)> {
    let mut parts = said.trim().trim_start_matches('v').split('.');
    let out = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    parts.next().is_none().then_some(out)
}

pub fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Some("macos-arm64"),
        ("macos", "x86_64") => Some("macos-x64"),
        ("windows", "x86_64") => Some("windows-x64"),
        ("linux", "x86_64") => Some("linux-x64"),
        _ => None,
    }
}

pub fn newest(json: &str, current: &str, platform: &str) -> Result<Option<Release>, String> {
    newest_in(json, current, platform, true)
}

fn newest_in(json: &str, current: &str, platform: &str, preview: bool) -> Result<Option<Release>, String> {
    Ok(channels(json, current, platform)?.select(preview))
}

// Resolve the channel when the response arrives, since the user can change it mid-check.
#[derive(Debug, Clone, Default)]
pub struct Channels {
    stable: Option<Release>,
    latest: Option<Release>,
}

impl Channels {
    pub fn from_release(release: Release) -> Self {
        Self { stable: (!release.pre).then(|| release.clone()), latest: Some(release) }
    }

    fn select(self, preview: bool) -> Option<Release> {
        if preview { self.latest } else { self.stable }
    }

    pub fn status(self, preview: bool, at: i64) -> State {
        if !preview && self.stable.is_none() {
            if let Some(release) = self.latest {
                return State::PreviewAvailable { version: release.version };
            }
        }
        self.select(preview).map_or(State::Latest { at }, State::Found)
    }
}

fn channels(json: &str, current: &str, platform: &str) -> Result<Channels, String> {
    let list: Vec<Wire> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let now = version(current).unwrap_or((0, 0, 0));
    let candidates = list
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let at = version(&release.tag_name)?;
            let shown = format!("{}.{}.{}", at.0, at.1, at.2);
            let wanted = format!("dossier-{shown}-{platform}.zip");
            let archive = release.assets.iter().find(|asset| asset.name == wanted)?;
            let sums = release.assets.iter().find(|asset| asset.name == SUMS)?;
            verification::asset(&archive.browser_download_url).ok()?;
            verification::asset(&sums.browser_download_url).ok()?;
            Some((
                at,
                Release {
                    version: shown,
                    pre: release.prerelease,
                    page: if verification::asset(&release.html_url).is_ok() { release.html_url.clone() } else { PAGE.into() },
                    archive: wanted,
                    url: archive.browser_download_url.clone(),
                    size: archive.size,
                    sums: sums.browser_download_url.clone(),
                },
            ))
        })
        .filter(|(at, _)| *at > now);
    let mut result = Channels::default();
    let (mut stable, mut latest) = (now, now);
    for (at, release) in candidates {
        if !release.pre && at > stable {
            stable = at;
            result.stable = Some(release.clone());
        }
        if at > latest {
            latest = at;
            result.latest = Some(release);
        }
    }
    Ok(result)
}

fn client(patience: Duration) -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(patience)
        .redirect(crate::net::redirects(verification::allowed))
        .user_agent(format!("Dossier/{}", crate::bot::BUILD))
        .build()
        .map_err(|e| e.to_string())
}

pub fn check() -> Result<Option<Release>, String> {
    check_channel(true)
}

pub fn check_channel(preview: bool) -> Result<Option<Release>, String> {
    Ok(check_channels()?.select(preview))
}

pub fn check_channels() -> Result<Channels, String> {
    let platform = platform().ok_or("no build for this system")?;
    let response = client(Duration::from_secs(30))?
        .get(LIST)
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    let text = crate::net::text(response, 4 * 1024 * 1024)?;
    channels(&text, crate::bot::BUILD, platform)
}

pub fn place() -> Place {
    let Ok(exe) = std::env::current_exe() else {
        return Place::Moved;
    };
    match exe.canonicalize() {
        Ok(real) => place_of(&real),
        Err(_) => Place::Moved,
    }
}

fn refusal(place: &Place) -> Option<&'static str> {
    match place {
        Place::Source => Some(FROM_SOURCE),
        Place::Moved => Some(MOVED),
        Place::Quarantined => Some(QUARANTINED),
        Place::Bundle(_) | Place::Binary(_) => None,
    }
}

pub fn place_of(exe: &Path) -> Place {
    let names: Vec<String> = exe.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
    if names.iter().any(|name| name == "AppTranslocation") {
        return Place::Quarantined;
    }
    if let Some(at) = names.iter().position(|name| name == "target") {
        if names[at + 1..].iter().any(|name| name == "release" || name == "debug") {
            return Place::Source;
        }
    }
    let named = |dir: &Path, name: &str| dir.file_name().is_some_and(|n| n == name);
    let bundle = exe
        .parent()
        .filter(|dir| named(dir, "MacOS"))
        .and_then(Path::parent)
        .filter(|dir| named(dir, "Contents"))
        .and_then(Path::parent)
        .filter(|app| app.extension().is_some_and(|e| e == "app"));
    match bundle {
        Some(app) => Place::Bundle(app.to_path_buf()),
        None => Place::Binary(exe.to_path_buf()),
    }
}

fn shelf() -> PathBuf {
    crate::sources::own_root().join("updates")
}

fn binary_name() -> &'static str {
    if cfg!(windows) { "dossier.exe" } else { "dossier" }
}

fn payload_in(unpacked: &Path, place: &Place) -> Option<PathBuf> {
    let mut stack = vec![(unpacked.to_path_buf(), 0)];
    while let Some((dir, depth)) = stack.pop() {
        if !dir.symlink_metadata().ok()?.is_dir() { return None; }
        for entry in std::fs::read_dir(&dir).ok()?.flatten() {
            let path = entry.path();
            let kind = entry.file_type().ok()?;
            if !kind.is_file() && !kind.is_dir() { return None; }
            let is_dir = kind.is_dir();
            match place {
                Place::Bundle(_) if is_dir && path.extension().is_some_and(|e| e == "app") => return Some(path),
                Place::Binary(_) | Place::Source if !is_dir && entry.file_name() == binary_name() => return Some(path),
                _ => {}
            }
            if is_dir && depth < 2 {
                stack.push((path, depth + 1));
            }
        }
    }
    None
}

fn runnable(payload: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let binary = if payload.is_dir() { payload.join("Contents").join("MacOS").join("dossier") } else { payload.to_path_buf() };
        let _ = std::fs::set_permissions(binary, std::fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = payload;
}

fn expected_sum(client: &reqwest::blocking::Client, release: &Release, pending: &Path) -> Result<String, String> {
    let get = |url: reqwest::Url, max| {
        let reply = client.get(url).send().and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
        crate::net::body(reply, max)
    };
    let mut url = verification::asset(&release.sums)?;
    let manifest = get(url.clone(), verification::MANIFEST_LIMIT)?;
    if let Some(key) = verification::configured()? {
        if !url.path().ends_with("/SHA256SUMS") { return Err(DAMAGED.into()); }
        url.set_path(&format!("{}.sig", url.path()));
        let signature = get(url, 64)?;
        verification::verify(&key, &manifest, &signature)?;
        crate::private_file::write(&pending.join(SUMS), &manifest).map_err(|e| e.to_string())?;
        crate::private_file::write(&pending.join(verification::SIGNATURE), &signature).map_err(|e| e.to_string())?;
    }
    let text = std::str::from_utf8(&manifest).map_err(|_| DAMAGED)?;
    sum_for(text, &release.archive).ok_or_else(|| "the archive is not in its checksums".to_owned())
}

pub fn sum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let sum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        (file == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()) && parts.next().is_none()).then(|| sum.to_ascii_lowercase())
    })
}

fn download(client: &reqwest::blocking::Client, release: &Release, into: &Path, report: &mut dyn FnMut(Step) -> bool) -> Result<String, String> {
    let mut response = client.get(verification::asset(&release.url)?).send().and_then(|r| r.error_for_status()).map_err(|e| e.without_url().to_string())?;
    let total = response.content_length().or((release.size > 0).then_some(release.size));
    if total.is_some_and(|t| t > BIGGEST) {
        return Err("too big".to_owned());
    }
    let mut file = std::fs::File::create_new(into).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut done = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    let mut told = Instant::now() - TELL_EVERY;
    loop {
        let n = response.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > BIGGEST {
            return Err("too big".to_owned());
        }
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buffer[..n]);
        if told.elapsed() >= TELL_EVERY {
            told = Instant::now();
            if !report(Step::Downloading { done, total }) {
                return Err("stopped".to_owned());
            }
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    if !report(Step::Downloading { done, total: Some(done) }) {
        return Err("stopped".to_owned());
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn unpack(archive: &Path, into: &Path) -> Result<(), String> {
    crate::unzip::unpack(archive, into, crate::unzip::UPDATE).map(|_| ())
}

pub fn fetch(release: &Release, place: &Place, report: &mut dyn FnMut(Step) -> bool) {
    match stage(&shelf(), release, place, report) {
        Ok(staged) => report(Step::Ready(staged)),
        Err(why) => report(Step::Failed(why)),
    };
}

fn stage(shelf: &Path, release: &Release, place: &Place, report: &mut dyn FnMut(Step) -> bool) -> Result<Staged, String> {
    if let Some(why) = refusal(place) {
        return Err(why.to_owned());
    }
    if version(&release.version).is_none() {
        return Err("invalid release version".into());
    }
    verification::asset(&release.url)?;
    verification::asset(&release.sums)?;
    let platform = platform().ok_or("no build for this system")?;
    if release.archive != format!("dossier-{}-{platform}.zip", release.version) { return Err(DAMAGED.into()); }
    let version_dir = shelf.join(&release.version);
    let dir = version_dir.join(channel(release.pre));
    let cached = || ready_in(&dir, &release.version, place).filter(|staged| {
        matches!(verification::configured(), Ok(None)) || verification::checked(staged, place).is_ok()
    });
    if let Some(staged) = cached() {
        return Ok(staged);
    }
    std::fs::create_dir_all(&version_dir).map_err(|e| format!("{}: {e}", version_dir.display()))?;
    // Two checks can overlap while switching channels. Only expose a fully
    // unpacked and verified release, and never write to another job's files.
    let pending = tempfile::tempdir_in(&version_dir).map_err(|e| e.to_string())?;
    let unpacked = pending.path().join("unpacked");
    let client = client(Duration::from_secs(1800))?;
    let expected = expected_sum(&client, release, pending.path())?;
    let archive = pending.path().join(&release.archive);
    let got = download(&client, release, &archive, report)?;
    if got != expected {
        return Err(DAMAGED.to_owned());
    }
    if !report(Step::Unpacking) {
        return Err("stopped".to_owned());
    }
    unpack(&archive, &unpacked)?;
    if verification::configured()?.is_none() { std::fs::remove_file(&archive).map_err(|e| e.to_string())?; }
    let payload = payload_in(&unpacked, place).ok_or(EMPTY)?;
    runnable(&payload);
    verification::seal(pending.path(), &payload)?;
    crate::private_file::write(&pending.path().join("ready"), release.version.as_bytes()).map_err(|e| e.to_string())?;
    static PUBLISH: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _publish = PUBLISH.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(staged) = cached() {
        return Ok(staged);
    }
    // A previous broken payload must not block a verified retry.
    if dir.exists() { remove(&dir).map_err(|e| e.to_string())?; }
    std::fs::rename(pending.path(), &dir).map_err(|e| e.to_string())?;
    ready_in(&dir, &release.version, place).ok_or_else(|| EMPTY.to_owned())
}

fn remove(path: &Path) -> std::io::Result<()> {
    if path.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    if from.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(from, to).map(|_| ())
    }
}

fn shift(from: &Path, to: &Path) -> Result<(), String> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_all(from, to).map_err(|e| format!("{}: {e}", to.display()))
}

fn aside_for(target: &Path) -> PathBuf {
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let first = target.with_file_name(format!("{name}.old"));
    if !first.exists() || remove(&first).is_ok() {
        first
    } else {
        target.with_file_name(format!("{name}.{}.old", std::process::id()))
    }
}

fn replace_and_start(
    staged: &Staged,
    place: &Place,
    start: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<PathBuf, String> {
    let target = match place {
        Place::Bundle(app) => app.clone(),
        Place::Binary(exe) => exe.clone(),
        other => return Err(refusal(other).unwrap_or(FROM_SOURCE).to_owned()),
    };
    let aside = aside_for(&target);
    std::fs::rename(&target, &aside).map_err(|e| format!("{}: {e}", target.display()))?;
    let installed = shift(&staged.payload, &target).and_then(|()| {
        runnable(&target);
        start(&target)
    });
    if let Err(why) = installed {
        // Do not repeatedly auto-install a binary which just failed to start.
        let _ = std::fs::remove_file(staged.dir.join("ready"));
        if target.exists() { let _ = remove(&target); }
        std::fs::rename(&aside, &target)
            .map_err(|error| format!("{why}. Could not restore {} from {}: {error}", target.display(), aside.display()))?;
        return Err(why);
    }
    let _ = remove(&aside);
    let _ = std::fs::remove_dir_all(&staged.dir);
    Ok(target)
}

pub fn apply_and_launch(staged: &Staged, place: &Place, quiet: bool) -> Result<(), String> {
    if let Some(reason) = refusal(place) { return Err(reason.into()); }
    let expected = verification::checked(staged, place).inspect_err(|_| {
        let _ = std::fs::remove_file(staged.dir.join("ready"));
    })?;
    replace_and_start(staged, place, |what| {
        if verification::digest(what)? != expected { return Err(DAMAGED.into()); }
        launch(what, quiet)
    }).map(|_| ())
}

fn launch(what: &Path, quiet: bool) -> Result<(), String> {
    if what.extension().is_some_and(|e| e == "app") {
        let mut open = std::process::Command::new("open");
        open.arg("-n");
        if quiet {
            open.arg("-g");
        }
        let status = open.arg(what).status().map_err(|e| e.to_string())?;
        if !status.success() { return Err(format!("open: {status}")); }
        Ok(())
    } else {
        std::process::Command::new(what).spawn().map(|_| ()).map_err(|e| e.to_string())
    }
}

pub fn leftover(name: &str, of: &str) -> bool {
    let Some(rest) = name.strip_prefix(of).and_then(|rest| rest.strip_suffix(".old")) else {
        return false;
    };
    rest.is_empty() || rest.strip_prefix('.').is_some_and(|pid| !pid.is_empty() && pid.chars().all(|c| c.is_ascii_digit()))
}

pub fn tidy(place: &Place) {
    if let Place::Bundle(target) | Place::Binary(target) = place {
        if let (Some(dir), Some(name)) = (target.parent(), target.file_name()) {
            let name = name.to_string_lossy();
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if leftover(&entry.file_name().to_string_lossy(), &name) {
                    let _ = remove(&entry.path());
                }
            }
        }
    }
    let now = version(crate::bot::BUILD).unwrap_or((0, 0, 0));
    for entry in std::fs::read_dir(shelf()).into_iter().flatten().flatten() {
        if version(&entry.file_name().to_string_lossy()).is_none_or(|at| at <= now) {
            let _ = remove(&entry.path());
        }
    }
}

fn channel(preview: bool) -> &'static str {
    if preview { "preview" } else { "stable" }
}

fn ready_in(dir: &Path, version: &str, place: &Place) -> Option<Staged> {
    if !dir.symlink_metadata().ok()?.is_dir() || verification::read(&dir.join("ready"), 128).ok()? != version.as_bytes() {
        return None;
    }
    let payload = payload_in(&dir.join("unpacked"), place)?;
    let staged = Staged { version: version.into(), payload, dir: dir.to_owned() };
    // Discovery only. apply_and_launch always verifies the signed release
    // immediately before moving the chosen payload.
    verification::intact(&staged).ok()?;
    Some(staged)
}

fn staged_newer(shelf: &Path, place: &Place, preview: bool) -> Option<Staged> {
    let now = version(crate::bot::BUILD)?;
    std::fs::read_dir(shelf)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            if !entry.file_type().ok()?.is_dir() { return None; }
            let name = entry.file_name().to_string_lossy().into_owned();
            let at = version(&name).filter(|at| *at > now)?;
            // Old shelves have no channel metadata. A fresh check will
            // re-stage those versions using the current preference.
            let ready = |pre| ready_in(&entry.path().join(channel(pre)), &name, place);
            let staged = ready(false).or_else(|| if preview { ready(true) } else { None })?;
            Some((at, staged))
        })
        .max_by_key(|(at, _)| *at)
        .map(|(_, staged)| staged)
}

pub fn on_launch(settings: &crate::settings::Settings) -> bool {
    let place = place();
    if refusal(&place).is_some() {
        return false;
    }
    tidy(&place);
    if !settings.quiet_updates {
        return false;
    }
    let Some(staged) = staged_newer(&shelf(), &place, settings.preview_updates) else {
        return false;
    };
    apply_and_launch(&staged, &place, false).is_ok()
}

fn epoch() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

static TOUCHED: AtomicU64 = AtomicU64::new(0);

pub fn touched() {
    TOUCHED.store(epoch().elapsed().as_millis() as u64, Ordering::Relaxed);
}

pub fn idle() -> Duration {
    Duration::from_millis((epoch().elapsed().as_millis() as u64).saturating_sub(TOUCHED.load(Ordering::Relaxed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: &str = r#"[
        {"tag_name": "v0.91.0", "draft": true, "prerelease": false, "html_url": "d", "assets": [
            {"name": "dossier-0.91.0-windows-x64.zip", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/d.zip", "size": 9},
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/ds", "size": 1}]},
        {"tag_name": "v0.90.1", "prerelease": true, "html_url": "p", "assets": [
            {"name": "dossier-0.90.1-windows-x64.zip", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/p.zip", "size": 7},
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/ps", "size": 1}]},
        {"tag_name": "v0.90.2", "prerelease": true, "html_url": "n", "assets": [
            {"name": "dossier-0.90.2-windows-x64.zip", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/n.zip", "size": 7}]},
        {"tag_name": "v0.90.0", "prerelease": false, "html_url": "s", "assets": [
            {"name": "dossier-0.90.0-windows-x64.zip", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/s.zip", "size": 5},
            {"name": "SHA256SUMS", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/ss", "size": 1}]},
        {"tag_name": "v0.89.4", "prerelease": true, "html_url": "o", "assets": [
            {"name": "dossier-0.89.4-windows-x64.zip", "browser_download_url": "https://github.com/NaumRedlo/Dossier/releases/download/test/o.zip", "size": 5}]}
    ]"#;

    #[test]
    fn preview_only_updates_require_an_explicit_channel_change() {
        let releases = channels(LISTED, "0.90.0", "windows-x64").unwrap();
        let stable = releases.clone().status(false, 42);
        assert!(matches!(&stable, State::PreviewAvailable { version } if version == "0.90.1"));
        assert!(!stable.waiting());
        assert!(matches!(releases.status(true, 42), State::Found(release) if release.pre));
        assert!(matches!(channels(LISTED, "0.90.1", "windows-x64").unwrap().status(false, 42), State::Latest { at: 42 }));
    }

    #[test]
    fn stable_channel_skips_preview_builds() {
        let stable = newest_in(LISTED, "0.89.5", "windows-x64", false).unwrap().unwrap();
        assert_eq!(stable.version, "0.90.0");
        assert!(!stable.pre);
        assert!(newest_in(LISTED, "0.90.0", "windows-x64", false).unwrap().is_none());
    }

    #[test]
    fn the_newest_release_with_this_system_and_its_checksums_is_offered_pre_releases_included() {
        let found = newest(LISTED, "0.89.5", "windows-x64").unwrap().expect("an update");
        assert_eq!(found.version, "0.90.1");
        assert!(found.pre);
        assert_eq!(found.url, "https://github.com/NaumRedlo/Dossier/releases/download/test/p.zip");
        assert_eq!(found.sums, "https://github.com/NaumRedlo/Dossier/releases/download/test/ps");
        assert_eq!(found.archive, "dossier-0.90.1-windows-x64.zip");
    }

    #[test]
    fn nothing_is_offered_to_the_newest_or_to_a_system_without_a_build() {
        assert_eq!(newest(LISTED, "0.90.1", "windows-x64").unwrap(), None);
        assert_eq!(newest(LISTED, "0.89.5", "linux-x64").unwrap(), None);
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(version("v0.100.0") > version("0.99.9"));
        assert_eq!(version("0.89"), None);
        assert_eq!(version("0.89.4-rc"), None);
    }

    #[test]
    fn a_checksum_is_found_by_its_file() {
        let sums = "ABCDEF0123456789abcdef0123456789abcdef0123456789abcdef0123456789  dossier-0.90.0-linux-x64.zip\n0000000000000000000000000000000000000000000000000000000000000000 *dossier-0.90.0-windows-x64.zip\n";
        assert_eq!(sum_for(sums, "dossier-0.90.0-linux-x64.zip").as_deref(), Some("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"));
        assert_eq!(sum_for(sums, "dossier-0.90.0-windows-x64.zip").map(|s| s.len()), Some(64));
        assert_eq!(sum_for(sums, "dossier-0.90.0-macos-arm64.zip"), None);
    }

    #[test]
    fn where_the_application_lives_decides_what_is_replaced() {
        assert_eq!(place_of(Path::new("/Applications/Dossier.app/Contents/MacOS/dossier")), Place::Bundle(PathBuf::from("/Applications/Dossier.app")));
        assert_eq!(place_of(Path::new("/home/n/apps/dossier/dossier")), Place::Binary(PathBuf::from("/home/n/apps/dossier/dossier")));
        assert_eq!(place_of(Path::new("/home/n/Dossier/native/target/release/dossier")), Place::Source);
        assert_eq!(place_of(Path::new("/home/n/Dossier/native/target/x86_64-apple-darwin/debug/dossier")), Place::Source);
        assert_eq!(place_of(Path::new("/private/var/folders/x/T/AppTranslocation/0A1B/d/Dossier.app/Contents/MacOS/dossier")), Place::Quarantined);
    }

    #[test]
    fn only_what_an_update_put_aside_is_cleared() {
        assert!(leftover("dossier.exe.old", "dossier.exe"));
        assert!(leftover("dossier.exe.4411.old", "dossier.exe"));
        assert!(leftover("Dossier.app.old", "Dossier.app"));
        assert!(!leftover("dossier-notes.old", "dossier"));
        assert!(!leftover("dossier.backup.old", "dossier"));
        assert!(!leftover("dossier.exe", "dossier.exe"));
    }

    #[test]
    fn a_restart_only_offers_verified_updates_from_enabled_channels() {
        let temp = tempfile::tempdir().unwrap();
        let shelf = temp.path();
        let place = Place::Binary(shelf.join("test"));
        let stage = |dir: &Path, version: &str| {
            std::fs::create_dir_all(dir.join("unpacked")).unwrap();
            std::fs::write(dir.join("ready"), version).unwrap();
            std::fs::write(dir.join("unpacked").join(binary_name()), b"payload").unwrap();
            verification::seal(dir, &dir.join("unpacked").join(binary_name())).unwrap();
        };
        stage(&shelf.join("9.0.2"), "9.0.2"); // older app, unknown channel
        stage(&shelf.join("9.0.1/preview"), "9.0.1");
        stage(&shelf.join("9.0.3/stable"), "9.0.0"); // mismatched marker
        assert!(staged_newer(shelf, &place, false).is_none());
        assert_eq!(staged_newer(shelf, &place, true).unwrap().version, "9.0.1");
        stage(&shelf.join("9.0.0/stable"), "9.0.0");
        assert_eq!(staged_newer(shelf, &place, false).unwrap().version, "9.0.0");
        stage(&shelf.join("9.0.1/stable"), "9.0.1");
        assert!(staged_newer(shelf, &place, true).unwrap().dir.ends_with("stable"));
    }

    #[test]
    fn both_update_assets_are_checked_before_selection() {
        for name in ["p.zip", "ps"] {
            let replaced = LISTED.replace(&format!("https://github.com/NaumRedlo/Dossier/releases/download/test/{name}"),
                                          "https://not-github.example/file");
            assert!(newest(&replaced, "0.90.0", "windows-x64").unwrap().is_none());
        }
        assert!(sum_for(&format!("{}  file", "z".repeat(64)), "file").is_none());
    }

    #[test]
    fn a_ready_marker_never_authorizes_a_changed_executable() {
        let temp = tempfile::tempdir().unwrap();
        let installed = temp.path().join("current");
        std::fs::write(&installed, b"current").unwrap();
        let place = Place::Binary(installed.clone());
        let dir = temp.path().join("9.0.0/stable");
        let unpacked = dir.join("unpacked");
        std::fs::create_dir_all(&unpacked).unwrap();
        let binary = unpacked.join(binary_name());
        std::fs::write(dir.join("ready"), "9.0.0").unwrap();
        std::fs::write(&binary, b"original").unwrap();
        assert!(staged_newer(temp.path(), &place, true).is_none());
        verification::seal(&dir, &binary).unwrap();
        let staged = staged_newer(temp.path(), &place, true).unwrap();
        std::fs::write(binary, b"tampered").unwrap();
        assert!(staged_newer(temp.path(), &place, true).is_none());
        assert_eq!(apply_and_launch(&staged, &place, false), Err(DAMAGED.to_owned()));
        assert_eq!(std::fs::read(installed).unwrap(), b"current");
        assert!(!dir.join("ready").exists());
    }

    #[test]
    fn an_unlaunchable_update_restores_the_installed_file_and_does_not_loop() {
        let root = tempfile::tempdir().unwrap();
        let exe = root.path().join("app.exe");
        let dir = root.path().join("update");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(&exe, b"previous").unwrap();
        std::fs::write(dir.join("ready"), b"9.9.9").unwrap();
        let staged = Staged { version: "9.9.9".to_owned(), payload: dir.join("new"), dir };
        std::fs::write(&staged.payload, b"new").unwrap();
        let result = replace_and_start(&staged, &Place::Binary(exe.clone()), |target| {
            assert_eq!(std::fs::read(target).unwrap(), b"new");
            Err("launch failed".to_owned())
        });
        assert_eq!(result, Err("launch failed".to_owned()));
        assert_eq!(std::fs::read(&exe).unwrap(), b"previous");
        assert!(!staged.dir.join("ready").exists());
        assert!(!root.path().join("app.exe.old").exists());
    }

    #[test]
    fn an_update_swaps_the_binary_and_keeps_nothing_aside() {
        let root = std::env::temp_dir().join(format!("dossier-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("app")).unwrap();
        std::fs::create_dir_all(root.join("new")).unwrap();
        let exe = root.join("app").join("dossier-test");
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(root.join("new").join("dossier-test"), b"new").unwrap();
        let staged = Staged { version: "9.9.9".to_owned(), payload: root.join("new").join("dossier-test"), dir: root.join("new") };
        let place = Place::Binary(exe.clone());
        let installed = replace_and_start(&staged, &place, |new| {
            assert_eq!(std::fs::read(new).unwrap(), b"new");
            assert_eq!(std::fs::read(root.join("app/dossier-test.old")).unwrap(), b"old");
            Ok(())
        }).unwrap();
        assert_eq!(installed, exe);
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert!(!root.join("app").join("dossier-test.old").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_zip_of_a_bundle_unpacks_to_the_bundle() {
        let root = std::env::temp_dir().join(format!("dossier-bundle-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let archive = root.join("a.zip");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&archive).unwrap());
            let options = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
            zip.add_directory("dossier-9.9.9-macos-arm64/Dossier.app/Contents/MacOS/", options).unwrap();
            zip.start_file("dossier-9.9.9-macos-arm64/Dossier.app/Contents/MacOS/dossier", options).unwrap();
            zip.write_all(b"binary").unwrap();
            zip.start_file("dossier-9.9.9-macos-arm64/licenses/LICENSE.txt", options).unwrap();
            zip.write_all(b"text").unwrap();
            zip.finish().unwrap();
        }
        unpack(&archive, &root.join("unpacked")).unwrap();
        let bundle = payload_in(&root.join("unpacked"), &Place::Bundle(PathBuf::from("/Applications/Dossier.app"))).expect("the bundle");
        assert!(bundle.ends_with("Dossier.app"));
        assert_eq!(std::fs::read(bundle.join("Contents/MacOS/dossier")).unwrap(), b"binary");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "rehearses an update on the release archive named by DOSSIER_UPDATE_ARCHIVE"]
    fn a_release_archive_replaces_an_installed_copy_and_stays_runnable() {
        let archive = PathBuf::from(std::env::var("DOSSIER_UPDATE_ARCHIVE").expect("DOSSIER_UPDATE_ARCHIVE names a release archive"));
        let root = std::env::temp_dir().join(format!("dossier-rehearsal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let installed = if cfg!(target_os = "macos") { root.join("Applications").join("Dossier.app") } else { root.join("bin").join(if cfg!(windows) { "dossier.exe" } else { "dossier" }) };
        let place = if cfg!(target_os = "macos") {
            std::fs::create_dir_all(installed.join("Contents/MacOS")).unwrap();
            std::fs::write(installed.join("Contents/MacOS/dossier"), b"the old version").unwrap();
            Place::Bundle(installed.clone())
        } else {
            std::fs::create_dir_all(installed.parent().unwrap()).unwrap();
            std::fs::write(&installed, b"the old version").unwrap();
            Place::Binary(installed.clone())
        };
        let shelf = root.join("shelf");
        unpack(&archive, &shelf.join("unpacked")).expect("the archive unpacks within its limits");
        let payload = payload_in(&shelf.join("unpacked"), &place).expect("the archive holds what this place runs");
        runnable(&payload);
        let target = replace_and_start(&Staged { version: "rehearsal".into(), payload, dir: shelf.clone() }, &place, |_| Ok(())).expect("the update applies");
        assert_eq!(target, installed);
        assert!(!shelf.exists(), "the shelf is cleared");
        let binary = if cfg!(target_os = "macos") { installed.join("Contents/MacOS/dossier") } else { installed.clone() };
        assert_ne!(std::fs::read(&binary).unwrap(), b"the old version");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_ne!(std::fs::metadata(&binary).unwrap().permissions().mode() & 0o111, 0, "the new binary runs");
        }
        #[cfg(target_os = "macos")]
        {
            let checked = std::process::Command::new("codesign").args(["--verify", "--strict"]).arg(&installed).status().unwrap();
            assert!(checked.success(), "the bundle keeps its signature");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    #[ignore = "downloads the newest release from GitHub"]
    fn the_newest_release_downloads_matches_its_checksum_and_unpacks() {
        let text = client(Duration::from_secs(30))
            .unwrap()
            .get(LIST)
            .header("Accept", "application/vnd.github+json")
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text())
            .unwrap();
        let release = newest(&text, "0.0.1", platform().unwrap()).unwrap().expect("a release with this system and checksums");
        let shelf = std::env::temp_dir().join(format!("dossier-shelf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&shelf);
        let place = if cfg!(target_os = "macos") { Place::Bundle(PathBuf::from("/Applications/Dossier.app")) } else { Place::Binary(PathBuf::from(binary_name())) };
        let mut steps = Vec::new();
        let staged = stage(&shelf, &release, &place, &mut |step| {
            steps.push(format!("{step:?}"));
            true
        })
        .unwrap();
        println!("{} → {}", release.version, staged.payload.display());
        assert!(staged.payload.exists());
        assert!(steps.iter().any(|s| s.starts_with("Downloading")));
        let again = stage(&shelf, &release, &place, &mut |_| true).unwrap();
        assert_eq!(again, staged, "a staged update is taken from the shelf, not downloaded again");
        if cfg!(target_os = "macos") {
            let apps = shelf.join("Applications");
            let old = apps.join("Dossier.app");
            std::fs::create_dir_all(old.join("Contents").join("MacOS")).unwrap();
            std::fs::write(old.join("Contents").join("MacOS").join("dossier"), b"old").unwrap();
            let put = replace_and_start(&staged, &Place::Bundle(old.clone()), |_| Ok(())).unwrap();
            assert_eq!(put, old);
            let plist = std::fs::read_to_string(old.join("Contents").join("Info.plist")).unwrap();
            assert!(plist.contains(&format!("<string>{}</string>", release.version)), "the bundle is the new version");
            let binary = std::fs::read(old.join("Contents").join("MacOS").join("dossier")).unwrap();
            assert_eq!(&binary[..4], &[0xcf, 0xfa, 0xed, 0xfe], "the new executable is in place");
            assert!(old.join("Contents").join("Resources").join("AppIcon.icns").is_file());
            assert!(!apps.join("Dossier.app.old").exists(), "nothing is left aside");
            assert!(!staged.dir.exists(), "the staged copy is gone");
        }
        let _ = std::fs::remove_dir_all(&shelf);
    }

    #[test]
    fn an_update_that_cannot_happen_here_says_why_before_downloading_anything() {
        let release = Release { version: "9.9.9".into(), pre: false, page: String::new(), archive: String::new(), url: "http://127.0.0.1:9/".into(), size: 0, sums: String::new() };
        let shelf = std::env::temp_dir().join(format!("dossier-refused-{}", std::process::id()));
        for (place, why) in [(Place::Source, FROM_SOURCE), (Place::Moved, MOVED), (Place::Quarantined, QUARANTINED)] {
            assert_eq!(stage(&shelf, &release, &place, &mut |_| true), Err(why.to_owned()));
            let staged = Staged { version: "9.9.9".into(), payload: shelf.clone(), dir: shelf.clone() };
            assert_eq!(replace_and_start(&staged, &place, |_| unreachable!()), Err(why.to_owned()));
        }
        assert!(!shelf.exists());
    }

    #[test]
    fn idleness_starts_over_at_a_touch() {
        touched();
        assert!(idle() < Duration::from_secs(1));
    }
}
