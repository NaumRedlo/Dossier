use dossier_native::{dossier_cache::CommunityFiles, settings::Settings, sources};

/// A server-side pin can leave the local settings without a group ID.
/// Only inspect the active account's cache, even with an explicit group.
pub fn community_files() -> CommunityFiles {
    let settings = Settings::load();
    let mut args = std::env::args();
    let group = if args.any(|arg| arg == "--group") {
        Some(
            args.next()
                .and_then(|id| id.parse::<i64>().ok())
                .filter(|id| *id < 0)
                .expect("--group requires a negative group ID"),
        )
    } else {
        settings.chat_id.filter(|id| *id < 0)
    };
    CommunityFiles::new(&sources::own_root(), &settings, group)
}
