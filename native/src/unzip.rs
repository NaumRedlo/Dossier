use std::path::Path;
pub use dossier_produce::archive::{BAD_PATH, Limits, LINK, MAP_SET, SKIN, TOO_LARGE, TOO_MANY_FILES, UPDATE};

pub fn key(why: &str) -> Option<&'static str> {
    match why {
        TOO_MANY_FILES => Some("archive-too-many-files"),
        TOO_LARGE => Some("archive-too-large"),
        BAD_PATH => Some("archive-bad-path"),
        LINK => Some("archive-link"),
        _ => None,
    }
}

pub fn unpack(archive: &Path, into: &Path, limits: Limits) -> Result<usize, String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err(BAD_PATH.to_owned());
    }
    dossier_produce::archive::unpack(file, into, limits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn place(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("dossier-unzip-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn archive(root: &Path, entries: &[(&str, &[u8], u32)]) -> PathBuf {
        let path = root.join("a.zip");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, body, mode) in entries {
            let options = zip::write::SimpleFileOptions::default().unix_permissions(*mode);
            zip.start_file(*name, options).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn files_unpack_with_only_the_run_bit_kept_from_their_modes() {
        let root = place("modes");
        let made = archive(&root, &[("app/run", b"binary", 0o4755), ("app/notes.txt", b"text", 0o666)]);
        assert_eq!(unpack(&made, &root.join("out"), UPDATE).unwrap(), 2);
        assert_eq!(std::fs::read(root.join("out/app/run")).unwrap(), b"binary");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(root.join("out/app/run")).unwrap().permissions().mode() & 0o7777, 0o755);
            assert_eq!(std::fs::metadata(root.join("out/app/notes.txt")).unwrap().permissions().mode() & 0o7777, 0o644);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_symbolic_link_refuses_the_whole_archive() {
        let root = place("link");
        let path = root.join("a.zip");
        {
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.add_symlink("escape", "/etc", zip::write::SimpleFileOptions::default()).unwrap();
            zip.finish().unwrap();
        }
        assert_eq!(unpack(&path, &root.join("out"), MAP_SET).unwrap_err(), LINK);
        assert!(!root.join("out/escape").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_path_out_of_the_folder_is_refused() {
        let root = place("path");
        let made = archive(&root, &[("../outside.txt", b"x", 0o644)]);
        assert_eq!(unpack(&made, &root.join("out"), MAP_SET).unwrap_err(), BAD_PATH);
        assert!(!root.join("outside.txt").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn every_refusal_has_words() {
        for why in [TOO_MANY_FILES, TOO_LARGE, BAD_PATH, LINK] {
            assert!(key(why).is_some(), "{why}");
        }
        assert!(key("the mirror timed out").is_none());
    }

    #[test]
    fn too_many_files_or_too_many_bytes_are_refused() {
        let root = place("limits");
        let made = archive(&root, &[("a", &[0u8; 600], 0o644), ("b", &[0u8; 600], 0o644)]);
        assert_eq!(unpack(&made, &root.join("one"), Limits { files: 1, bytes: 1 << 20, ..MAP_SET }).unwrap_err(), TOO_MANY_FILES);
        assert_eq!(unpack(&made, &root.join("small"), Limits { files: 10, bytes: 1000, ..MAP_SET }).unwrap_err(), TOO_LARGE);
        assert_eq!(unpack(&made, &root.join("fits"), Limits { files: 2, bytes: 1200, ..MAP_SET }).unwrap(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn importing_data_never_grants_executable_permissions_or_follows_links() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let root = tempfile::tempdir().unwrap();
        let made = archive(root.path(), &[("data/run", b"bytes", 0o755)]);
        for (dir, policy) in [("map", MAP_SET), ("skin", SKIN)] {
            let into = root.path().join(dir);
            unpack(&made, &into, policy).unwrap();
            assert_eq!(into.join("data/run").metadata().unwrap().permissions().mode() & 0o777, 0o644);
        }
        let into = root.path().join("links");
        std::fs::create_dir(&into).unwrap();
        symlink(root.path(), into.join("data")).unwrap();
        assert_eq!(unpack(&made, &into, SKIN).unwrap_err(), LINK);
        assert!(!root.path().join("run").exists());
    }

    #[test]
    fn skin_limits_cover_compressed_size_and_expansion() {
        let root = tempfile::tempdir().unwrap();
        let made = archive(root.path(), &[("cursor.png", &[0; 4096], 0o644)]);
        for limits in [Limits { bytes: 256, ..SKIN }, Limits { packed: 32, ..SKIN }] {
            assert_eq!(unpack(&made, &root.path().join("out"), limits).unwrap_err(), TOO_LARGE);
        }
    }
}
