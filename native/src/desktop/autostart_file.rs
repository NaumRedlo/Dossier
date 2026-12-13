use std::io::{self, Write};
use std::path::Path;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::path::PathBuf;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn autostart() -> Option<bool> {
    let path = login_file().ok()?;
    login_file_enabled(&path, cfg!(target_os = "linux")).ok()
}

fn login_file_enabled(path: &Path, desktop_entry: bool) -> io::Result<bool> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(!desktop_entry
            || !text.lines().any(|line| {
                line.split_once('=')
                    .is_some_and(|(key, value)| key.trim() == "Hidden" && value.trim() == "true")
            })),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = login_file()?;
    let contents = if enabled {
        let exe = super::autostart_executable()?;
        #[cfg(target_os = "linux")]
        let contents = linux_entry(&exe)?;
        #[cfg(target_os = "macos")]
        let contents = macos_agent(&exe)?;
        Some(contents)
    } else {
        None
    };
    write_login_file(&path, contents.as_deref())
        .map_err(|error| format!("{}: {error}", path.display()))
}

fn write_login_file(path: &Path, contents: Option<&str>) -> io::Result<()> {
    match contents {
        Some(contents) => {
            let parent = path.parent().ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidInput, "No login file directory")
            })?;
            std::fs::create_dir_all(parent)?;
            let mut file = tempfile::NamedTempFile::new_in(parent)?;
            file.write_all(contents.as_bytes())?;
            file.persist(path)?;
            Ok(())
        }
        None => match std::fs::remove_file(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        },
    }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| "No absolute home directory".to_owned())
}

#[cfg(target_os = "linux")]
fn login_file() -> Result<PathBuf, String> {
    let config = match std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
    {
        Some(path) => path,
        None => home()?.join(".config"),
    };
    Ok(config.join("autostart/com.naumredlo.dossier.desktop"))
}

#[cfg(target_os = "macos")]
fn login_file() -> Result<PathBuf, String> {
    Ok(home()?.join("Library/LaunchAgents/com.naumredlo.dossier.plist"))
}

#[cfg(any(target_os = "linux", test))]
fn linux_entry(exe: &Path) -> Result<String, String> {
    let path = exe
        .to_str()
        .filter(|path| !path.contains('='))
        .ok_or_else(|| "The executable path cannot be represented in a desktop entry".to_owned())?;
    let command = super::desktop_exec(path);
    Ok(format!(
        "[Desktop Entry]\nType=Application\nName=Dossier\nExec={command}\nTerminal=false\n"
    ))
}

#[cfg(any(target_os = "macos", test))]
fn macos_agent(exe: &Path) -> Result<String, String> {
    let path = exe
        .to_str()
        .filter(|path| {
            path.chars().all(|c| {
                (!c.is_control() || matches!(c, '\t' | '\r' | '\n'))
                    && !matches!(c, '\u{fffe}' | '\u{ffff}')
            })
        })
        .ok_or_else(|| "The executable path cannot be represented in a launch agent".to_owned())?;
    let arguments = if let Some((bundle, _)) =
        path.rsplit_once("/Contents/MacOS/")
            .filter(|(bundle, name)| {
                bundle.ends_with(".app") && !name.is_empty() && !name.contains('/')
            }) {
        format!(
            "<string>/usr/bin/open</string><string>-a</string><string>{}</string>",
            xml_text(bundle)
        )
    } else {
        format!("<string>{}</string>", xml_text(path))
    };
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>com.naumredlo.dossier</string>
<key>ProgramArguments</key><array>{arguments}</array>
<key>LimitLoadToSessionType</key><string>Aqua</string>
<key>RunAtLoad</key><true/>
</dict></plist>
"#
    ))
}

#[cfg(any(target_os = "macos", test))]
fn xml_text(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_login_entry_quotes_spaces_and_keeps_percent_signs_literal() {
        let text = linux_entry(Path::new("/home/user/My 100% build/dossier")).unwrap();
        assert!(text.contains("\nExec=\"/home/user/My 100%% build/dossier\"\n"));
        assert!(linux_entry(Path::new("/home/user/a=b/dossier")).is_err());
    }

    #[test]
    fn macos_login_agent_opens_the_bundle_and_escapes_the_path() {
        let text = macos_agent(Path::new(
            "/Applications/Dossier & Test.app/Contents/MacOS/dossier",
        ))
        .unwrap();
        assert!(text.contains("<string>/usr/bin/open</string><string>-a</string><string>/Applications/Dossier &amp; Test.app</string>"));
        assert!(text.contains("<key>LimitLoadToSessionType</key><string>Aqua</string>"));
        assert!(macos_agent(Path::new("/opt/dossier"))
            .unwrap()
            .contains("<array><string>/opt/dossier</string></array>"));
    }

    #[test]
    fn a_login_file_can_be_enabled_and_disabled_repeatedly() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("autostart/dossier.desktop");
        assert!(!login_file_enabled(&path, true).unwrap());
        write_login_file(&path, Some("[Desktop Entry]\nHidden = true\n")).unwrap();
        assert!(!login_file_enabled(&path, true).unwrap());
        write_login_file(&path, Some("[Desktop Entry]\nType=Application\n")).unwrap();
        assert!(login_file_enabled(&path, true).unwrap());
        write_login_file(&path, None).unwrap();
        write_login_file(&path, None).unwrap();
        assert!(!login_file_enabled(&path, true).unwrap());
    }
}
