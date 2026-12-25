//! Exercise the public commands in an isolated folder, including the exit status.
use md5::{Digest, Md5};
use std::fs;
use std::path::Path;
use std::process::Command;

fn sample() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let map = b"osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nTitle:Sample\nArtist:Test\nVersion:Normal\n\n[Difficulty]\nCircleSize:4\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,1,1,100,1,0\n\n[HitObjects]\n128,128,1000,1,0\n256,128,5000,1,0\n";
    let songs = dir.path().join("Songs").join("Sample");
    fs::create_dir_all(&songs).unwrap();
    fs::write(songs.join("map.osu"), map).unwrap();
    let mut play = include_bytes!("fixtures/witness.osr").to_vec();
    // Replace only the length-prefixed beatmap hash, leaving both replay IDs equal.
    assert_eq!(&play[5..7], &[11, 32]);
    play[7..39].copy_from_slice(format!("{:x}", Md5::digest(map)).as_bytes());
    for name in ["first.osr", "second.osr"] {
        fs::write(dir.path().join(name), &play).unwrap();
    }
    dir
}

fn frame(root: &Path, replay: &str, out: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_dossier"))
        .current_dir(root)
        .env("HOME", root)
        .env("USERPROFILE", root)
        .args(["--frame", replay, "1500", out])
        .output()
        .unwrap()
}

#[test]
fn explicit_frames_load_either_duplicate_and_leave_the_library_index_alone() {
    let dir = sample();
    let root = dir.path();
    let cache = root.join(".dossier").join("maps.json");
    fs::create_dir_all(cache.parent().unwrap()).unwrap();
    fs::write(&cache, b"{ }").unwrap();
    for (name, out) in [("first.osr", "first.png"), ("second.osr", "second.png")] {
        let saved = frame(root, name, out);
        assert!(saved.status.success(), "{}", String::from_utf8_lossy(&saved.stderr));
        assert!(fs::read(root.join(out)).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
    }
    assert_eq!(fs::read(cache).unwrap(), b"{ }");
}

#[test]
fn a_frame_that_cannot_be_written_returns_an_error() {
    let dir = sample();
    let result = frame(dir.path(), "first.osr", "Songs");
    assert!(!result.status.success());
    assert!(dir.path().join("Songs").is_dir());
}
