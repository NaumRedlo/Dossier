//! Release trust is configured at build time. Keep signatures detached so
//! existing clients can still consume SHA256SUMS and the same release zips.
use std::io::Read;
use std::path::Path;

use ring::signature::{UnparsedPublicKey, ED25519};
use sha2::{Digest, Sha256};

use super::{Place, Staged, BIGGEST, DAMAGED, SUMS};
use crate::net;

pub(super) const SIGNATURE: &str = "SHA256SUMS.sig";
pub(super) const MANIFEST_LIMIT: u64 = 256 * 1024;
const DIGEST: &str = "payload.sha256";
const INVALID: &str = "invalid release signature";

pub(super) fn allowed(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && match url.host_str() {
            Some("github.com") => url.path().starts_with("/NaumRedlo/Dossier/releases/"),
            Some(
                "release-assets.githubusercontent.com"
                | "objects.githubusercontent.com"
                | "github-releases.githubusercontent.com",
            ) => true,
            _ => false,
        }
}

pub(super) fn asset(raw: &str) -> Result<reqwest::Url, String> {
    net::clean_url(raw)
        .filter(allowed)
        .ok_or_else(|| "invalid download URL".into())
}

fn key(hex: &str) -> Result<[u8; 32], String> {
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(INVALID.into());
    }
    let mut out = [0; 32];
    for (i, dst) in out.iter_mut().enumerate() {
        *dst = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| INVALID)?;
    }
    Ok(out)
}

pub(super) fn configured() -> Result<Option<[u8; 32]>, String> {
    option_env!("DOSSIER_UPDATE_PUBLIC_KEY_HEX")
        .map(key)
        .transpose()
}

pub(super) fn verify(
    public_key: &[u8; 32],
    manifest: &[u8],
    signature: &[u8],
) -> Result<(), String> {
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(manifest, signature)
        .map_err(|_| INVALID.into())
}

fn regular(path: &Path) -> Result<std::fs::File, String> {
    if !path.symlink_metadata().is_ok_and(|meta| meta.is_file()) {
        return Err(DAMAGED.into());
    }
    std::fs::File::open(path).map_err(|e| e.to_string())
}

pub(super) fn read(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    net::limited(regular(path)?, max)
}

fn file_sum(source: impl Read, remaining: &mut u64) -> Result<[u8; 32], String> {
    let mut hasher = Sha256::new();
    let mut file = source.take(*remaining + 1);
    let read = std::io::copy(&mut file, &mut hasher).map_err(|e| e.to_string())?;
    *remaining = remaining.checked_sub(read).ok_or(DAMAGED)?;
    Ok(hasher.finalize().into())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

// The standalone payload uses the binary's SHA-256. For an app, also cover
// every resource and the plist that chooses the executable on launch.
pub(super) fn digest(payload: &Path) -> Result<String, String> {
    let mut remaining = crate::unzip::UPDATE.bytes;
    let metadata = payload.symlink_metadata().map_err(|e| e.to_string())?;
    if metadata.is_file() {
        return Ok(hex(&file_sum(regular(payload)?, &mut remaining)?));
    }
    if !metadata.is_dir() {
        return Err(DAMAGED.into());
    }
    let mut tree = Sha256::new();
    let mut pending = vec![payload.to_owned()];
    let mut left = crate::unzip::UPDATE.files * 64;
    let mut binary = false;
    while let Some(dir) = pending.pop() {
        let mut paths = Vec::new();
        for entry in dir.read_dir().map_err(|e| e.to_string())? {
            left = left.checked_sub(1).ok_or(DAMAGED)?;
            paths.push(entry.map_err(|e| e.to_string())?.path());
        }
        paths.sort();
        for path in paths {
            let item = path.symlink_metadata().map_err(|e| e.to_string())?;
            let relative = path.strip_prefix(payload).map_err(|_| DAMAGED)?;
            let name = relative.to_str().ok_or(DAMAGED)?;
            tree.update((name.len() as u64).to_le_bytes());
            tree.update(name.as_bytes());
            if item.is_dir() {
                tree.update([0]);
                pending.push(path);
            } else {
                tree.update([1]);
                tree.update(file_sum(regular(&path)?, &mut remaining)?);
                binary |= relative == Path::new("Contents/MacOS/dossier");
            }
        }
    }
    if !binary {
        return Err(DAMAGED.into());
    }
    Ok(hex(&tree.finalize()))
}

pub(super) fn seal(dir: &Path, payload: &Path) -> Result<(), String> {
    crate::private_file::write(&dir.join(DIGEST), digest(payload)?.as_bytes())
        .map_err(|e| e.to_string())
}

pub(super) fn intact(staged: &Staged) -> Result<String, String> {
    let found = digest(&staged.payload)?;
    if read(&staged.dir.join(DIGEST), 64)? != found.as_bytes() {
        return Err(DAMAGED.into());
    }
    Ok(found)
}

pub(super) fn checked(staged: &Staged, place: &Place) -> Result<String, String> {
    check_release(staged, place, configured()?)
}

fn check_release(staged: &Staged, place: &Place, key: Option<[u8; 32]>) -> Result<String, String> {
    let found = intact(staged)?;
    if let Some(pk) = key {
        // A writable shelf is not a trust anchor. Reconstruct the expected
        // payload from the signed archive even if the local digest was edited.
        let sums = read(&staged.dir.join(SUMS), MANIFEST_LIMIT)?;
        verify(&pk, &sums, &read(&staged.dir.join(SIGNATURE), 64)?)?;
        let name = format!(
            "dossier-{}-{}.zip",
            staged.version,
            super::platform().ok_or(DAMAGED)?
        );
        let expected = super::sum_for(std::str::from_utf8(&sums).map_err(|_| DAMAGED)?, &name)
            .ok_or(DAMAGED)?;
        // Keep the handle open across verification and extraction. A path
        // replacement cannot make us unpack a different archive.
        let mut archive = regular(&staged.dir.join(name))?;
        let mut remaining = BIGGEST;
        if hex(&file_sum(&mut archive, &mut remaining)?) != expected {
            return Err(DAMAGED.into());
        }
        let temp = tempfile::tempdir_in(&staged.dir).map_err(|e| e.to_string())?;
        dossier_produce::archive::unpack(archive, temp.path(), crate::unzip::UPDATE)?;
        let from_release = super::payload_in(temp.path(), place).ok_or(DAMAGED)?;
        if digest(&from_release)? != found {
            return Err(DAMAGED.into());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_origins_are_checked_including_redirect_targets() {
        assert!(
            asset("https://github.com/NaumRedlo/Dossier/releases/download/v1.0.0/SHA256SUMS")
                .is_ok()
        );
        assert!(asset("https://release-assets.githubusercontent.com/blob?token=value").is_ok());
        for bad in [
            "http://github.com/NaumRedlo/Dossier/releases/download/x/file",
            "https://github.com.evil/download",
            "https://github.com/other/project/releases/file",
            "https://a@objects.githubusercontent.com/url",
            "https://github.com@127.0.0.1/",
            "https://objects.githubusercontent.com:8443/files",
        ] {
            assert!(asset(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rfc8032_verification_checks_the_exact_manifest_bytes() {
        // Public verification data only, RFC 8032 section 7.1, test 1.
        let pk = key("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").unwrap();
        let sig = crate::witness::bytes_of(concat!(
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155",
            "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
        ))
        .unwrap();
        verify(&pk, b"", &sig).unwrap();
        assert!(verify(&pk, b"x", &sig).is_err());
        assert!(verify(&pk, b"", &sig[..63]).is_err());
        assert!(key("").is_err());
        assert!(key(&"g".repeat(64)).is_err());
    }

    #[test]
    fn a_local_digest_and_marker_are_insufficient_with_a_pinned_key() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        let payload = dir.join("binary");
        let place = Place::Binary(dir.join("installed"));
        std::fs::write(&payload, b"local").unwrap();
        std::fs::write(dir.join("ready"), b"1.0.0").unwrap();
        seal(dir, &payload).unwrap();
        let staged = Staged {
            version: "1.0.0".into(),
            dir: dir.into(),
            payload,
        };
        let pk = key("d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a").unwrap();
        assert!(check_release(&staged, &place, None).is_ok());
        assert!(check_release(&staged, &place, Some(pk)).is_err());
        std::fs::write(dir.join(SUMS), b"local manifest").unwrap();
        std::fs::write(dir.join(SIGNATURE), b"not a signature").unwrap();
        assert_eq!(
            check_release(&staged, &place, Some(pk)).unwrap_err(),
            INVALID
        );
    }

    #[test]
    fn changes_to_a_bundled_executable_or_launch_metadata_are_detected() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path();
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        let binary = app.join("Contents/MacOS/dossier");
        std::fs::write(&binary, b"old").unwrap();
        let old = digest(app).unwrap();
        std::fs::write(&binary, b"new").unwrap();
        assert_ne!(digest(app).unwrap(), old);
        std::fs::write(binary, b"old").unwrap();
        std::fs::write(app.join("Contents/Info.plist"), b"new").unwrap();
        assert_ne!(digest(app).unwrap(), old);
    }
}
