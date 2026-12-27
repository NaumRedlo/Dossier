//! Integration tests link the normal library. Unit tests build it with
//! cfg(test), which deliberately permits the local HTTP test servers.
use dossier_native::{bot, duels, net, sources, witness};
use std::{env, path::PathBuf, process::Command};

#[test]
fn local_http_and_ws_are_development_only() {
    for host in ["localhost", "127.0.0.1", "[::1]"] {
        let address = format!("http://{host}:8080");
        let allowed = cfg!(debug_assertions);
        assert_eq!(net::server(&address).is_ok(), allowed, "{host}");
        assert_eq!(!bot::osu_link(&address, "CODE").is_empty(), allowed);
        let live = duels::socket_address(&address);
        if allowed {
            assert_eq!(live, format!("ws://{host}:8080/render/duels/live"));
        } else {
            assert!(live.is_empty(), "{host}");
        }
    }
    assert!(net::server("http://localhost.example.org").is_err());
    assert_eq!(
        duels::socket_address("https://example.org"),
        "wss://example.org/render/duels/live"
    );
}

#[test]
fn witness_override_paths_are_development_only() {
    // Isolate both environment variables and possible bundled file writes
    // without modifying the process-wide environment of parallel tests.
    const CHILD: &str = "DOSSIER_TEST_WITNESS_HOME";
    if let Some(dir) = env::var_os(CHILD) {
        let root = PathBuf::from(dir);
        assert_eq!(sources::home(), root);
        let supplied = root.join("override.exe");
        assert!(supplied.is_file());
        for resolved in [witness::program(), witness::overlay_program()] {
            if cfg!(debug_assertions) {
                assert_eq!(resolved.as_ref(), Some(&supplied));
            } else if let Some(path) = resolved {
                assert_eq!(
                    path.parent(),
                    Some(sources::own_root().join("bin").as_path())
                );
                assert_ne!(path, supplied);
            }
        }
        println!("override paths checked");
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let supplied = dir.path().join("override.exe");
    std::fs::write(&supplied, b"test marker").unwrap();
    let result = Command::new(env::current_exe().unwrap())
        .args([
            "--nocapture",
            "--exact",
            "witness_override_paths_are_development_only",
        ])
        .env(CHILD, dir.path())
        .env("HOME", dir.path())
        .env("USERPROFILE", dir.path())
        .env_remove("DOSSIER_SETUP_HOME")
        .env("DOSSIER_WITNESS", &supplied)
        .env("DOSSIER_WITNESS_OVERLAY", &supplied)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stdout).contains("override paths checked"));
}
