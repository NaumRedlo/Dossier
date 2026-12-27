//! Bounded extraction shared by the desktop importer and the render worker.
use std::io::{Read, Seek};
use std::path::{Component, Path};

pub const TOO_MANY_FILES: &str = "the archive has too many files";
pub const TOO_LARGE: &str = "the archive unpacks too large";
pub const BAD_PATH: &str = "the archive has a path outside its folder";
pub const LINK: &str = "the archive has a symbolic link";

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub files: usize,
    pub bytes: u64,
    pub packed: u64,
    pub executable: bool,
}

pub const MAP_SET: Limits = Limits {
    files: 5000,
    bytes: 2 * 1024 * 1024 * 1024,
    packed: 512 * 1024 * 1024,
    executable: false,
};
pub const UPDATE: Limits = Limits {
    files: 20000,
    bytes: 1024 * 1024 * 1024,
    packed: 1024 * 1024 * 1024,
    executable: true,
};

const KIND: u32 = 0o170000;
const SYMLINK: u32 = 0o120000;

pub const SKIN: Limits = Limits {
    files: 4096,
    bytes: 512 * 1024 * 1024,
    packed: 256 * 1024 * 1024,
    executable: false,
};

pub fn unpack(file: impl Read + Seek, into: &Path, limits: Limits) -> Result<usize, String> {
    extract(file, into, limits, false)
}

// The old in-memory skin API ignored out-of-tree names. All on-disk imports
// reject the entire archive and never publish a partially unpacked skin.
pub(crate) fn compatible_skin(bytes: &[u8], into: &Path) -> Result<(), String> {
    extract(std::io::Cursor::new(bytes), into, SKIN, true).map(|_| ())
}

fn directory(path: &Path) -> Result<(), String> {
    match std::fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
            if !meta.is_dir() || meta.is_symlink() {
                return Err(LINK.to_owned());
            }
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err(LINK.to_owned());
                }
            }
            Ok(())
        }
        Err(e) => Err(e.to_string()),
    }
}

fn extract(
    mut file: impl Read + Seek,
    into: &Path,
    limits: Limits,
    legacy: bool,
) -> Result<usize, String> {
    if file
        .seek(std::io::SeekFrom::End(0))
        .map_err(|e| e.to_string())?
        > limits.packed
    {
        return Err(TOO_LARGE.to_owned());
    }
    file.rewind().map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    if zip.len() > limits.files {
        return Err(TOO_MANY_FILES.to_owned());
    }
    if let Some(parent) = into.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    directory(into)?;
    let mut remaining = limits.bytes;
    let mut written = 0;
    for at in 0..zip.len() {
        let mut entry = zip.by_index(at).map_err(|e| e.to_string())?;
        if entry.is_symlink() || entry.unix_mode().is_some_and(|mode| mode & KIND == SYMLINK) {
            return Err(LINK.to_owned());
        }
        let name = entry.name().map_err(|_| BAD_PATH)?.replace('\\', "/");
        let relative = Path::new(&name);
        if name.contains([':', '\0'])
            || name.is_empty()
            || entry.enclosed_name().is_none()
            || !relative
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
            || relative.components().count() > 64
        {
            if legacy {
                continue;
            }
            return Err(BAD_PATH.to_owned());
        }
        let target = into.join(relative);
        let mut dir = into.to_owned();
        for part in relative.parent().into_iter().flat_map(Path::components) {
            if let Component::Normal(name) = part {
                dir.push(name);
                directory(&dir)?;
            }
        }
        if entry.is_dir() {
            directory(&target)?;
            continue;
        }
        if entry.size() > remaining {
            return Err(TOO_LARGE.to_owned());
        }
        let runnable = limits.executable && entry.unix_mode().is_some_and(|mode| mode & 0o111 != 0);
        let mut out = std::fs::File::create_new(&target).map_err(|e| e.to_string())?;
        copy_bounded(&mut entry, &mut out, &mut remaining)?;
        drop(out);
        settle_mode(&target, runnable)?;
        written += 1;
    }
    Ok(written)
}

fn copy_bounded(
    source: impl Read,
    out: &mut impl std::io::Write,
    remaining: &mut u64,
) -> Result<(), String> {
    let written = std::io::copy(&mut source.take(remaining.saturating_add(1)), out)
        .map_err(|e| e.to_string())?;
    *remaining = remaining.checked_sub(written).ok_or(TOO_LARGE)?;
    Ok(())
}

#[cfg(unix)]
fn settle_mode(path: &Path, runnable: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if runnable { 0o755 } else { 0o644 };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn settle_mode(_: &Path, _: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Write};

    #[test]
    fn expansion_is_bounded_even_when_an_entry_yields_more_than_its_header() {
        let mut budget = 5;
        let mut out = Vec::new();
        copy_bounded(&b"abc"[..], &mut out, &mut budget).unwrap();
        assert_eq!(budget, 2);
        let mut input = &b"123456789"[..];
        assert_eq!(
            copy_bounded(&mut input, &mut out, &mut budget).unwrap_err(),
            TOO_LARGE
        );
        assert_eq!(
            input, b"456789",
            "only one byte beyond the limit was inspected"
        );
        assert_eq!(out.len(), 6);
    }

    #[test]
    fn the_legacy_skin_entrypoint_rejects_links_even_when_other_files_are_valid() {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let plain = zip::write::SimpleFileOptions::default();
        zip.start_file("skin.ini", plain).unwrap();
        zip.write_all(b"[General]").unwrap();
        zip.add_symlink("cursor.png", "../outside", plain).unwrap();
        let data = zip.finish().unwrap().into_inner();
        let temp = tempfile::tempdir().unwrap();
        assert_eq!(crate::skin::unpack(&data, temp.path()).unwrap_err(), LINK);
        assert!(temp.path().join("cursor.png").symlink_metadata().is_err());
    }
}
