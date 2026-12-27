use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

static INSTALLED: Once = Once::new();
static WRITE_LOCK: Mutex<()> = Mutex::new(());

pub fn log_path() -> PathBuf {
    crate::sources::own_root().join("dossier.log")
}

pub fn install() {
    INSTALLED.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let entry = format_panic(info);
            append_to(&log_path(), MAX_LOG_BYTES, &entry);
            previous(info);
        }));
    });
}

pub fn note(line: &str) {
    let stamp = crate::clock::format_rfc3339(crate::clock::now()).unwrap_or_else(|| "unknown-time".into());
    append_to(&log_path(), MAX_LOG_BYTES, &format!("[{stamp}] {line}\n"));
}

fn format_panic(info: &std::panic::PanicHookInfo<'_>) -> String {
    let stamp = crate::clock::format_rfc3339(crate::clock::now()).unwrap_or_else(|| "unknown-time".into());
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("unnamed");
    let message = if let Some(s) = info.payload().downcast_ref::<&str>() {
        *s
    } else if let Some(s) = info.payload().downcast_ref::<String>() {
        s.as_str()
    } else {
        "non-string panic payload"
    };
    let location = info
        .location()
        .map_or_else(|| "unknown location".to_owned(), |loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()));
    let trace = std::backtrace::Backtrace::force_capture();
    format!(
        "[{stamp}] PANIC v{} ({}/{}) thread='{thread_name}' at {location}: {message}\n{trace}\n",
        crate::bot::BUILD,
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

fn prev_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".prev");
    PathBuf::from(os)
}

fn append_to(path: &Path, max_bytes: u64, text: &str) {
    append(path, max_bytes, text.as_bytes(), false);
}

/// Drain child stderr in bounded chunks, including a stream without newlines.
/// Keep one previous file. A single write cannot run past the limit.
pub(crate) fn append_stream(path: &Path, bytes: &[u8]) {
    for chunk in bytes.chunks(MAX_LOG_BYTES as usize) {
        append(path, MAX_LOG_BYTES, chunk, true);
    }
}

fn append(path: &Path, max_bytes: u64, bytes: &[u8], strict: bool) {
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(dir) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(meta) = path.symlink_metadata() {
        if !meta.is_file() { return; }
        #[cfg(unix)]
        if !make_private(path, &meta) { return; }
        if meta.len() >= max_bytes || (strict && meta.len().saturating_add(bytes.len() as u64) > max_bytes) {
            let backup = prev_path(path);
            let _ = std::fs::remove_file(&backup);
            if std::fs::rename(path, &backup).is_err() { return; }
        }
    }
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    if let Ok(mut file) = options.create(true).append(true).open(path) {
        let _ = file.write_all(bytes);
    }
}

#[cfg(unix)]
fn make_private(path: &Path, meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o777 == 0o600 ||
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn child_logs_are_private_and_bound_unbroken_output() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("overlay.log");
        append_stream(&log, &vec![65; 2 * MAX_LOG_BYTES as usize + 11]);
        assert_eq!(dir.path().read_dir().unwrap().count(), 2);
        for path in [&log, &prev_path(&log)] {
            let meta = path.metadata().unwrap();
            assert!(meta.len() <= MAX_LOG_BYTES);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                assert_eq!(meta.permissions().mode() & 0o777, 0o600);
            }
        }
    }

    #[test]
    fn appends_and_rotates_when_limit_is_reached() {
        let dir = std::env::temp_dir().join(format!("dossier-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let log = dir.join("dossier.log");
        let prev = prev_path(&log);
        assert_eq!(prev, dir.join("dossier.log.prev"));

        append_to(&log, 32, "first-entry-1234567890\n");
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "first-entry-1234567890\n");
        assert!(!prev.exists());

        append_to(&log, 32, "second-entry-1234567890\n");
        assert!(std::fs::read_to_string(&log).unwrap().contains("second-entry"));
        assert!(!prev.exists());

        append_to(&log, 32, "third-entry\n");
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "third-entry\n");
        assert!(std::fs::read_to_string(&prev).unwrap().contains("first-entry"));

        append_to(&log, 32, "fourth-entry-over-limit-1234567890\n");
        append_to(&log, 32, "fifth-entry\n");
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "fifth-entry\n");
        assert!(std::fs::read_to_string(&prev).unwrap().contains("fourth-entry"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unwritable_path_does_not_panic() {
        let dir = std::env::temp_dir().join(format!("dossier-crash-blocked-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("not-a-dir");
        std::fs::write(&file, b"x").unwrap();
        append_to(&file.join("dossier.log"), 32, "should not panic\n");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
