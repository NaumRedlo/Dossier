//! Publish small, owner-only state files without exposing a partial write.
use std::io::{self, Write};
use std::path::Path;

pub(crate) fn write(path: &Path, contents: &[u8]) -> io::Result<()> {
    publish(path, contents, true)
}

/// Rebuildable data still needs an atomic rename, but no per-picture disk flush.
pub(crate) fn cache(path: &Path, contents: &[u8]) -> io::Result<()> {
    publish(path, contents, false)
}

fn publish(path: &Path, contents: &[u8], durable: bool) -> io::Result<()> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut pending = tempfile::NamedTempFile::new_in(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        pending
            .as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    pending.write_all(contents)?;
    if durable {
        pending.as_file().sync_all()?;
    }
    pending.persist(path).map_err(|why| why.error)?;
    Ok(())
}
