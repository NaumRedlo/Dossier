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
    let _guard = WRITE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(dir);
        }
    }
    if std::fs::metadata(path).is_ok_and(|meta| meta.len() >= max_bytes) {
        let backup = prev_path(path);
        let _ = std::fs::remove_file(&backup);
        let _ = std::fs::rename(path, &backup);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
