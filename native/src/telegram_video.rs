//! Only Telegram receives a size-limited copy. The video library and direct
//! Dossier sharing keep the original file and its original quality.
use std::path::{Path, PathBuf};

use dossier_produce::video::Bitrates;
use tempfile::TempDir;

pub(crate) const MAX_BYTES: u64 = 128_000_000;

pub(crate) fn limit(server: u64) -> u64 {
    if server == 0 {
        MAX_BYTES
    } else {
        server.min(MAX_BYTES)
    }
}

pub(crate) fn check_size(bytes: u64, server: u64) -> Result<(), String> {
    let most = limit(server);
    match bytes {
        0 => Err("the video is empty".into()),
        n if n > most => Err(format!(
            "the video exceeds the upload limit ({n} > {most} bytes)"
        )),
        _ => Ok(()),
    }
}

pub(crate) struct Prepared {
    pub path: PathBuf,
    pub bytes: u64,
    // Keep the new file through retries and remove it on every exit path.
    temporary: Option<TempDir>,
}

impl Prepared {
    /// A remote ID can replace an upload to another Dossier user only
    /// when Telegram received the original, not a smaller derivative.
    pub fn original_id(&self, id: Option<u64>) -> Option<u64> {
        id.filter(|_| self.temporary.is_none())
    }
}

fn size(path: &Path) -> Result<u64, String> {
    std::fs::metadata(path)
        .map(|m| m.len())
        .map_err(|e| e.to_string())
}

pub(crate) fn prepare(
    source: &Path,
    binary: Option<&Path>,
    server: u64,
) -> Result<Prepared, String> {
    let most = limit(server);
    let bytes = size(source)?;
    if bytes <= most {
        check_size(bytes, server)?;
        return Ok(Prepared {
            path: source.to_owned(),
            bytes,
            temporary: None,
        });
    }

    let ffmpeg = binary.ok_or("FFmpeg is required to compress this video for Telegram")?;
    let original = crate::videos::probe(ffmpeg, source)
        .filter(|m| m.length_ms > 0)
        .ok_or("could not read the original video duration")?;
    let seconds = original.length_ms as f64 / 1000.0;
    let folder = tempfile::Builder::new()
        .prefix("dossier-telegram-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let path = folder.path().join("video.mp4");
    let mut budget = most;
    for attempt in 0..3 {
        let rates = Bitrates::for_size(budget, seconds, true)?;
        transcode(
            ffmpeg,
            source,
            &path,
            rates,
            attempt == 0 && rates.audio == 192_000,
        )?;
        let bytes = size(&path)?;
        if bytes > most && attempt < 2 {
            // An unexpectedly large audio stream or hardware encode can
            // exceed the estimate. Retry from the original, never truncate.
            budget = (budget as f64 * (most as f64 / bytes as f64) * 0.96) as u64;
            continue;
        }
        check_size(bytes, most)?;
        let final_video = crate::videos::probe(ffmpeg, &path)
            .filter(|m| m.length_ms > 0)
            .ok_or("could not verify the compressed video")?;
        let tolerance = (2_000.0 / original.fps.max(1.0)).ceil().max(250.0) as u64;
        if original.length_ms.abs_diff(final_video.length_ms) > tolerance {
            return Err("compression changed the video duration".into());
        }
        return Ok(Prepared {
            path,
            bytes,
            temporary: Some(folder),
        });
    }
    Err("could not compress the video to the upload limit".into())
}

fn transcode(
    binary: &Path,
    from: &Path,
    into: &Path,
    rates: Bitrates,
    copy_audio: bool,
) -> Result<(), String> {
    let mut command = crate::checks::quiet(binary);
    command
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(from)
        .args([
            "-map",
            "0:V:0",
            "-map",
            "0:a:0?",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-pix_fmt",
            "yuv420p",
            "-b:v",
            &rates.video.to_string(),
        ])
        .args(rates.limits());
    if let Some(n) = crate::render::threads().1 {
        command.args(["-threads:v", &n.to_string()]);
    }
    if copy_audio {
        command.args(["-c:a", "copy"]);
    } else {
        command.args(["-c:a", "aac", "-b:a", &rates.audio.to_string()]);
    }
    let output = command
        .args(["-movflags", "+faststart"])
        .arg(into)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "Telegram video: {}",
            why.lines().last().unwrap_or("FFmpeg failed")
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_local_and_server_limits_are_hard_inclusive_byte_counts() {
        assert_eq!(limit(0), 128_000_000);
        assert_eq!(limit(128 << 20), 128_000_000);
        assert!(check_size(0, 0).is_err());
        assert!(check_size(MAX_BYTES, 0).is_ok());
        assert!(check_size(MAX_BYTES + 1, u64::MAX).is_err());
        assert!(check_size(70_000_000, 70_000_000).is_ok());
        assert!(check_size(70_000_001, 70_000_000).is_err());
    }

    #[test]
    fn a_small_video_needs_no_encoder_and_an_oversized_one_cannot_slip_through() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("clip.mp4");
        std::fs::write(&file, []).unwrap();
        assert!(prepare(&file, None, 100).is_err());
        std::fs::write(&file, [1; 100]).unwrap();
        let video = prepare(&file, None, 100).unwrap();
        assert_eq!(video.path, file);
        assert_eq!(video.original_id(Some(77)), Some(77));
        drop(video);
        assert!(prepare(&file, None, 99).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), [1; 100]);
    }

    #[test]
    fn oversized_video_gets_a_complete_temporary_copy_below_the_smaller_limit() {
        let Some(ffmpeg) = crate::checks::ffmpeg_on_path() else {
            return;
        };
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("render.mp4");
        let output = crate::checks::quiet(&ffmpeg)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=s=640x360:r=60:d=3",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=3",
                "-c:v",
                "libx264",
                "-preset",
                "ultrafast",
                "-crf",
                "5",
                "-c:a",
                "aac",
            ])
            .arg(&source)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let original = std::fs::read(&source).unwrap();
        let most = 300_000;
        assert!(original.len() as u64 > most);
        let video = prepare(&source, Some(&ffmpeg), most).unwrap();
        let copy = video.path.clone();
        assert_ne!(copy, source);
        assert_eq!(video.original_id(Some(77)), None);
        assert!((1..=most).contains(&video.bytes));
        assert_eq!(video.bytes, size(&copy).unwrap());
        let probe = crate::videos::probe(&ffmpeg, &copy).unwrap();
        assert!(probe.length_ms.abs_diff(3_000) < 100);
        assert!((probe.fps - 60.0).abs() < 0.01);
        let decoded = crate::checks::quiet(&ffmpeg)
            .args(["-v", "error", "-xerror", "-i"])
            .arg(&copy)
            .args(["-map", "0:v:0", "-map", "0:a:0", "-f", "null", "-"])
            .output()
            .unwrap();
        assert!(
            decoded.status.success(),
            "{}",
            String::from_utf8_lossy(&decoded.stderr)
        );
        drop(video);
        assert!(!copy.exists());
        assert_eq!(std::fs::read(&source).unwrap(), original);
    }
}
