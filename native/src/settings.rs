pub fn skin_picture(folder: &Path, side: u32) -> Option<Vec<u8>> {
    let sprites = skin_sprites(folder);
    let mut made = image::RgbaImage::new(side, side);
    let reach = (side as f32 * 0.84) as u32;
    let colour = first_combo(folder);
    match sprite_of(&sprites, Element::HitCircle) {
        Some(circle) => {
            let circle = match colour {
                Some(colour) => image::DynamicImage::ImageRgba8(tinted(circle.to_rgba8(), colour)),
                None => circle,
            };
            laid(&mut made, &circle, reach);
        }
        None => laid(&mut made, &image::DynamicImage::ImageRgba8(drawn_circle(side * 2, Some(colour.unwrap_or([255, 192, 0])), 0.22)), reach),
    }
    if let Some(over) = sprite_of(&sprites, Element::HitCircleOverlay) {
        laid(&mut made, &over, reach);
    }
    if let Some(number) = sprite_of(&sprites, Element::Digit(1)) {
        laid(&mut made, &number, (side as f32 * 0.3) as u32);
    }
    Some(made.into_raw())
}

use std::path::{Path, PathBuf};

use crate::lang::Lang;
use crate::sources::Source;

pub const DEFAULT_SERVER: &str = "https://onenineeightfour.ignorelist.com";

#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub sources: Vec<Source>,
    pub device: String,
    pub server: String,
    pub token: String,
    pub linked_as: String,
    #[serde(default)]
    pub billing_email: String,
    #[serde(default)]
    pub auto_fetch_maps: bool,
    #[serde(default = "yes")]
    pub live_scene: bool,
    #[serde(default = "yes")]
    pub pause_unfocused: bool,
    #[serde(default = "yes")]
    pub auto_flip: bool,
    #[serde(default = "yes")]
    pub close_to_tray: bool,
    #[serde(default)]
    pub pool_guide: crate::pools::Guide,
    #[serde(default)]
    pub people_everyone: bool,
    #[serde(default = "default_height")]
    pub render_height: u32,
    #[serde(default = "default_fps")]
    pub render_fps: u32,
    #[serde(default = "default_crf")]
    pub render_crf: u32,
    #[serde(default)]
    pub renders_dir: Option<PathBuf>,
    #[serde(default)]
    pub settings_tab: String,
    pub start_page: u8,
    pub preview_updates: bool,
    #[serde(default = "yes")]
    pub skin_replays: bool,
    #[serde(default = "yes")]
    pub skin_watch: bool,
    #[serde(default = "yes")]
    pub skin_export: bool,
    #[serde(default = "yes")]
    pub skin_cursor: bool,
    #[serde(default = "yes")]
    pub export_audio: bool,

    #[serde(default)]
    pub tiles_app: Vec<String>,
    #[serde(default)]
    pub tiles_bot: Vec<String>,
    pub map_backdrop: bool,
    #[serde(default = "yes")]
    pub winter_theme: bool,
    #[serde(default)]
    pub duel_running: Option<String>,
    #[serde(default)]
    pub desk_folded: Vec<String>,
    #[serde(default)]
    pub side_order: Vec<String>,
    #[serde(default)]
    pub inbox_heard: i64,
    #[serde(default)]
    pub chat_id: Option<i64>,
    #[serde(default)]
    pub chat_title: String,
    #[serde(default = "default_channels")]
    pub news_channels: Vec<String>,
    #[serde(default)]
    pub tell: Tell,
    #[serde(default)]
    pub skin: Option<PathBuf>,
    #[serde(default)]
    pub worker_on: bool,
    #[serde(default)]
    pub donate_replays: bool,
    #[serde(default)]
    pub witness_on: bool,
    #[serde(default, alias = "witness")]
    pub witness_keep: bool,
    #[serde(default)]
    pub witness_overlay: bool,
    #[serde(default)]
    pub witness_keep_failed: bool,
    #[serde(default)]
    pub render_gpu: bool,
    #[serde(default = "yes")]
    pub video_leaderboard: bool,
    #[serde(default)]
    pub video_board_chat: bool,
    #[serde(default)]
    pub video_pp: bool,
    #[serde(default)]
    pub video_strains: bool,
    #[serde(default = "default_overlay_scale")]
    pub overlay_scale: u16,
    #[serde(default = "yes")]
    pub overlay_notices: bool,
    #[serde(default = "yes")]
    pub overlay_card: bool,
    #[serde(default = "yes")]
    pub overlay_card_accuracy: bool,
    #[serde(default = "yes")]
    pub overlay_card_pp: bool,
    #[serde(default = "yes")]
    pub overlay_card_date: bool,
    #[serde(default = "yes")]
    pub overlay_pp: bool,
    #[serde(default = "yes")]
    pub overlay_rate: bool,
    #[serde(default = "yes")]
    pub overlay_hits: bool,
    #[serde(default = "yes")]
    pub overlay_maxpp: bool,
    #[serde(default = "yes")]
    pub overlay_maxcombo: bool,
    #[serde(default = "yes")]
    pub overlay_profile: bool,
    #[serde(default = "yes")]
    pub overlay_duel: bool,
    #[serde(default)]
    pub history_share: bool,
    #[serde(default)]
    pub history_sent: i64,
    #[serde(default)]
    pub worker_done: u32,
    #[serde(default)]
    pub worker_back: u32,
    #[serde(default = "default_worker_cache_mb")]
    pub worker_cache_mb: u32,
    #[serde(default)]
    pub quiet_updates: bool,
    #[serde(default = "whole_cpu")]
    pub cpu_share: u32,
    #[serde(default)]
    pub ui_scale: u32,
    #[serde(default)]
    pub exported_only: bool,
    #[serde(default)]
    pub last_build: String,
    #[serde(default)]
    pub own_skins: Vec<PathBuf>,
    #[serde(default)]
    pub skin_order: Vec<PathBuf>,
    #[serde(default)]
    pub removed_skins: Vec<PathBuf>,
    #[serde(default = "full")]
    pub music_level: f32,
    #[serde(default = "full")]
    pub hitsound_level: f32,
    #[serde(default = "full")]
    pub spectator_music_level: f32,
    #[serde(default = "full")]
    pub spectator_hitsound_level: f32,
    #[serde(default = "full")]
    pub player_level: f32,
    pub preview_level: f32,
    #[serde(default)]
    pub player_muted: bool,
    #[serde(default = "full")]
    pub player_rate: f32,
    #[serde(default)]
    pub player_loop: bool,
    #[serde(default = "yes")]
    pub hud: bool,
    #[serde(default)]
    pub cursor_grows: bool,
    #[serde(default = "default_dim")]
    pub background_dim: f32,
    #[serde(default = "full")]
    pub background_blur: f32,
    #[serde(default = "yes")]
    pub map_sounds: bool,
    #[serde(default = "yes")]
    pub skin_sounds: bool,
    #[serde(default)]
    pub snaking: bool,
    #[serde(default)]
    pub hit_lighting: bool,
    #[serde(default = "yes")]
    pub cursor_trail: bool,
    #[serde(default = "yes")]
    pub key_overlay: bool,
    #[serde(default = "yes")]
    pub error_meter: bool,
    #[serde(default = "yes")]
    pub unstable_rate: bool,
    #[serde(default = "yes")]
    pub show_300: bool,
    #[serde(default)]
    pub storyboard: bool,
    #[serde(default)]
    pub map_video: bool,
    #[serde(default = "whole_cpu")]
    pub cursor_size: u32,
    #[serde(default = "whole_cpu")]
    pub meter_size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Tell {
    pub rendered: bool,
    pub errors: bool,
    pub maps: bool,
    pub worker: bool,
}

impl Default for Tell {
    fn default() -> Tell {
        Tell { rendered: true, errors: false, maps: false, worker: true }
    }
}

fn default_overlay_scale() -> u16 {
    100
}

fn yes() -> bool {
    true
}

fn default_height() -> u32 {
    1080
}

fn default_fps() -> u32 {
    60
}

fn default_crf() -> u32 {
    20
}

fn full() -> f32 {
    1.0
}

fn whole_cpu() -> u32 {
    100
}

fn default_worker_cache_mb() -> u32 {
    512
}

impl Settings {
    pub fn effect(&self, effect: Effect) -> bool {
        match effect {
            Effect::Snaking => self.snaking,
            Effect::HitLighting => self.hit_lighting,
            Effect::CursorTrail => self.cursor_trail,
            Effect::KeyOverlay => self.key_overlay,
            Effect::ErrorMeter => self.error_meter,
            Effect::UnstableRate => self.unstable_rate,
            Effect::Show300 => self.show_300,
            Effect::Storyboard => self.storyboard,
            Effect::MapVideo => self.map_video,
            Effect::Leaderboard => self.video_leaderboard,
            Effect::PpCounter => self.video_pp,
            Effect::StrainGraph => self.video_strains,
        }
    }

    pub fn set_effect(&mut self, effect: Effect, on: bool) {
        let field = match effect {
            Effect::Snaking => &mut self.snaking,
            Effect::HitLighting => &mut self.hit_lighting,
            Effect::CursorTrail => &mut self.cursor_trail,
            Effect::KeyOverlay => &mut self.key_overlay,
            Effect::ErrorMeter => &mut self.error_meter,
            Effect::UnstableRate => &mut self.unstable_rate,
            Effect::Show300 => &mut self.show_300,
            Effect::Storyboard => &mut self.storyboard,
            Effect::MapVideo => &mut self.map_video,
            Effect::Leaderboard => &mut self.video_leaderboard,
            Effect::PpCounter => &mut self.video_pp,
            Effect::StrainGraph => &mut self.video_strains,
        };
        *field = on;
    }
}

fn default_dim() -> f32 {
    0.82
}

pub const HEIGHTS: [u32; 5] = [480, 720, 1080, 1440, 2160];
pub const RATES: [u32; 4] = [24, 30, 60, 120];
pub const CRFS: [u32; 5] = [26, 23, 20, 17, 14];
pub const CPU_SHARES: [u32; 4] = [25, 50, 75, 100];
pub const WORKER_CACHE_LIMITS: [u32; 5] = [256, 512, 1024, 2048, 4096];
pub const CURSOR_SIZES: [u32; 6] = [50, 75, 100, 125, 150, 200];
pub const METER_SIZES: [u32; 5] = [50, 75, 100, 150, 200];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Snaking,
    HitLighting,
    CursorTrail,
    KeyOverlay,
    ErrorMeter,
    UnstableRate,
    Show300,
    Storyboard,
    MapVideo,
    Leaderboard,
    PpCounter,
    StrainGraph,
}

impl Effect {
    pub const ALL: [Effect; 12] = [
        Effect::Snaking,
        Effect::HitLighting,
        Effect::CursorTrail,
        Effect::KeyOverlay,
        Effect::ErrorMeter,
        Effect::UnstableRate,
        Effect::Show300,
        Effect::Storyboard,
        Effect::MapVideo,
        Effect::Leaderboard,
        Effect::PpCounter,
        Effect::StrainGraph,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            Effect::Snaking => "snaking",
            Effect::HitLighting => "hit-lighting",
            Effect::CursorTrail => "cursor-trail",
            Effect::KeyOverlay => "key-overlay",
            Effect::ErrorMeter => "error-meter",
            Effect::UnstableRate => "unstable-rate",
            Effect::Show300 => "show-300",
            Effect::Storyboard => "storyboard",
            Effect::MapVideo => "map-video",
            Effect::Leaderboard => "video-leaderboard",
            Effect::PpCounter => "video-pp",
            Effect::StrainGraph => "video-strains",
        }
    }
}
pub const SCALE_LEAST: u32 = 80;
pub const SCALE_MOST: u32 = 150;

pub fn scale_at(fraction: f32) -> u32 {
    (SCALE_LEAST as f32 + fraction.clamp(0.0, 1.0) * (SCALE_MOST - SCALE_LEAST) as f32).round() as u32
}

pub fn scale_fraction(percent: u32) -> f32 {
    (percent.clamp(SCALE_LEAST, SCALE_MOST) - SCALE_LEAST) as f32 / (SCALE_MOST - SCALE_LEAST) as f32
}

pub fn skins_root() -> PathBuf {
    crate::sources::own_root().join("Skins")
}

pub fn skins_in(sources: &[Source], own: &[PathBuf]) -> Vec<PathBuf> {
    skins_in_except(sources, own, &[])
}

pub fn skin_allowed(path: &Path, removed: &[PathBuf], root: &Path) -> bool {
    !removed.iter().any(|gone| gone == path)
        && (!is_skin_file(path) || !removed.contains(&root.join(skin_name(path))))
}

pub fn skins_in_except(sources: &[Source], own: &[PathBuf], removed: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = sources.iter().filter(|source| source.on).filter_map(|source| source.skins.clone()).collect();
    roots.extend(crate::sources::skin_roots());
    roots.push(skins_root());
    for source in sources {
        if let Some(exports) = source.root.join("exports").is_dir().then(|| source.root.join("exports")) {
            roots.push(exports);
        }
    }
    roots.sort();
    roots.dedup();
    let mut found: Vec<PathBuf> = own.iter().filter(|path| path.is_dir() || is_skin_file(path)).cloned().collect();
    for root in roots {
        let Ok(read) = std::fs::read_dir(&root) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && !found.contains(&path) {
                found.push(path);
            } else if kind.is_file() && is_skin_file(&path) && !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found.retain(|path| !is_skin_file(path) || !already_unpacked(path));
    found.retain(|path| skin_allowed(path, removed, &skins_root()));
    found.sort_by_key(|path| skin_name(path).to_lowercase());
    found.truncate(80);
    found
}

pub fn order_skins(found: &mut [PathBuf], order: &[PathBuf]) {
    found.sort_by_key(|path| order.iter().position(|kept| kept == path).unwrap_or(usize::MAX));
}

pub fn move_skin(skins: &mut Vec<PathBuf>, what: &Path, before: Option<&Path>) -> bool {
    if before == Some(what) || before.is_some_and(|path| !skins.iter().any(|skin| skin == path)) { return false; }
    let Some(at) = skins.iter().position(|path| path == what) else { return false; };
    let old = skins.clone();
    let moved = skins.remove(at);
    let at = before.and_then(|path| skins.iter().position(|skin| skin == path)).unwrap_or(skins.len());
    skins.insert(at, moved);
    *skins != old
}

pub fn skin_keys(skins: &[PathBuf]) -> Vec<PathBuf> {
    let mut keys = skins.to_vec();
    keys.sort();
    keys.dedup();
    keys
}

const SKIN_MARKS: [&str; 14] = [
    "hitcircle.png",
    "hitcircleoverlay.png",
    "approachcircle.png",
    "cursor.png",
    "cursortrail.png",
    "hit300.png",
    "hit0.png",
    "sliderb0.png",
    "sliderfollowcircle.png",
    "followpoint.png",
    "spinner-circle.png",
    "menu-back.png",
    "scorebar-bg.png",
    "default-0.png",
];

const SKIPPED: [&str; 16] = [
    "Library",
    "Applications",
    "System",
    "Windows",
    "Program Files",
    "Program Files (x86)",
    "ProgramData",
    "$Recycle.Bin",
    "node_modules",
    "target",
    "build",
    "vendor",
    "Songs",
    "Replays",
    "Screenshots",
    "Data",
];

pub fn is_skin_file(path: &Path) -> bool {
    path.extension().is_some_and(|kind| kind.eq_ignore_ascii_case("osk"))
}

pub fn looks_like_skin(folder: &Path) -> bool {
    let Ok(read) = std::fs::read_dir(folder) else {
        return false;
    };
    let mut marks = 0;
    let mut said = false;
    for entry in read.flatten().take(600) {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name == "skin.ini" {
            said = true;
        } else if name.ends_with(".osu") || name.ends_with(".osz") {
            return false;
        } else if SKIN_MARKS.contains(&name.replace("@2x", "").as_str()) {
            marks += 1;
        }
    }
    said || marks >= 3
}

pub fn already_unpacked(file: &Path) -> bool {
    let name = skin_name(file);
    if name.is_empty() { return false; }
    let near = file.parent().map(|folder| folder.join(&name));
    [near, Some(skins_root().join(&name))]
        .into_iter()
        .flatten()
        .any(|folder| folder.is_dir() && looks_like_skin(&folder))
}

pub fn skin_name(path: &Path) -> String {
    let stem = match is_skin_file(path) {
        true => path.file_stem(),
        false => path.file_name(),
    };
    let Some(name) = stem.and_then(|n| n.to_str()) else { return String::new() };
    let mut parts = Path::new(name).components();
    if name.trim_matches(['.', ' ']).is_empty() || name.eq_ignore_ascii_case(".osk")
        || name.contains(['/', '\\', ':', '\0']) || name.ends_with(['.', ' '])
        || !matches!(parts.next(), Some(std::path::Component::Normal(_))) || parts.next().is_some()
    {
        return String::new();
    }
    name.to_owned()
}

pub fn unpack_skin(file: &Path) -> Result<PathBuf, String> {
    unpack_skin_into(file, &skins_root())
}

pub fn unpack_skin_into(file: &Path, root: &Path) -> Result<PathBuf, String> {
    let name = skin_name(file);
    let into = root.join(&name);
    if name.is_empty() || into.parent() != Some(root) || !is_skin_file(file) {
        return Err(crate::unzip::BAD_PATH.to_owned());
    }
    if let Ok(meta) = into.symlink_metadata() {
        if meta.is_symlink() || !meta.is_dir() {
            return Err(crate::unzip::LINK.to_owned());
        }
        if looks_like_skin(&into) {
            return Ok(into);
        }
        return Err(crate::unzip::BAD_PATH.to_owned());
    }
    std::fs::create_dir_all(root).map_err(|why| why.to_string())?;
    let staging = tempfile::Builder::new().prefix(".import-").tempdir_in(root).map_err(|why| why.to_string())?;
    if crate::unzip::unpack(file, staging.path(), crate::unzip::SKIN)? == 0 {
        return Err(crate::unzip::BAD_PATH.to_owned());
    }
    lift_lonely_folder(staging.path());
    std::fs::rename(staging.path(), &into).map_err(|why| format!("{}: {why}", into.display()))?;
    Ok(into)
}

fn lift_lonely_folder(root: &Path) {
    let Ok(read) = std::fs::read_dir(root) else {
        return;
    };
    let inside: Vec<PathBuf> = read.flatten().map(|entry| entry.path()).collect();
    let [only] = inside.as_slice() else {
        return;
    };
    if !only.is_dir() {
        return;
    }
    let Ok(read) = std::fs::read_dir(only) else {
        return;
    };
    for entry in read.flatten() {
        let _ = std::fs::rename(entry.path(), root.join(entry.file_name()));
    }
    let _ = std::fs::remove_dir(only);
}

pub fn adopt_skin_files(root: &Path) -> Vec<PathBuf> {
    adopt_skin_files_except(root, &[])
}

pub fn adopt_skin_files_except(root: &Path, removed: &[PathBuf]) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut made = Vec::new();
    for entry in read.flatten() {
        let path = entry.path();
        if is_skin_file(&path) && skin_allowed(&path, removed, root) {
            if let Ok(folder) = unpack_skin_into(&path, root) {
                made.push(folder);
            }
        }
    }
    made
}

pub fn hunt_skins(sources: &[Source], own: &[PathBuf]) -> Vec<PathBuf> {
    hunt_skins_except(sources, own, &[])
}

pub fn hunt_skins_except(sources: &[Source], own: &[PathBuf], removed: &[PathBuf]) -> Vec<PathBuf> {
    let root = skins_root();
    let _ = adopt_skin_files_except(&root, removed);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(8);
    let mut walked = 0usize;
    let roots = hunt_roots(sources, own);
    let mut queue: std::collections::VecDeque<(PathBuf, u32)> = roots.iter().cloned().map(|at| (at, 0)).collect();
    while let Some((folder, deep)) = queue.pop_front() {
        if walked > 20_000 || std::time::Instant::now() > deadline {
            break;
        }
        walked += 1;
        let Ok(read) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_file() {
                if is_skin_file(&path) && !already_unpacked(&path) && skin_allowed(&path, removed, &root) {
                    let _ = unpack_skin_into(&path, &root);
                }
                continue;
            }
            if !kind.is_dir() || deep >= 4 {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || SKIPPED.iter().any(|skip| skip.eq_ignore_ascii_case(&name)) {
                continue;
            }
            queue.push_back((path, deep + 1));
        }
    }
    skins_in_except(sources, own, removed)
}

fn hunt_roots(sources: &[Source], own: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = vec![skins_root()];
    for source in sources.iter().filter(|source| source.on) {
        roots.extend(source.skins.iter().cloned());
        if source.kind == crate::sources::Kind::Lazer { roots.push(source.root.join("exports")); }
    }
    roots.extend(own.iter().filter(|path| path.is_dir()).cloned());
    roots.sort();
    roots.dedup();
    roots
}

pub fn skin_face(folder: &Path) -> Option<PathBuf> {
    for name in ["hitcircle@2x.png", "hitcircle.png", "cursor@2x.png", "cursor.png", "menu-background.jpg", "menu-background.png"] {
        let file = folder.join(name);
        if file.is_file() {
            return Some(file);
        }
    }
    None
}

use dossier_render::elements::{Element, Verdict};
use dossier_render::imported::Sprites;

const PATTERN_PARTS: [Element; 15] = [
    Element::HitCircle,
    Element::HitCircleOverlay,
    Element::SliderHead,
    Element::SliderHeadOverlay,
    Element::SliderTail,
    Element::SliderTailOverlay,
    Element::ApproachCircle,
    Element::Cursor,
    Element::CursorMiddle,
    Element::CursorTrail,
    Element::Digit(1),
    Element::Digit(2),
    Element::Digit(3),
    Element::Digit(4),
    Element::Verdict(Verdict::Three),
];

pub fn skin_sprites(folder: &Path) -> Sprites {
    Sprites::read(folder, &PATTERN_PARTS)
}

fn sprite_of(sprites: &Sprites, element: Element) -> Option<image::DynamicImage> {
    let sprite = sprites.get(element)?;
    let pixmap = &sprite.pixmap;
    let mut made = image::RgbaImage::new(pixmap.width(), pixmap.height());
    for (under, over) in made.pixels_mut().zip(pixmap.pixels()) {
        let straight = over.demultiply();
        *under = image::Rgba([straight.red(), straight.green(), straight.blue(), straight.alpha()]);
    }
    Some(image::DynamicImage::ImageRgba8(made))
}

fn skin_ini(folder: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    const MAX: u64 = 512 * 1024;
    let path = folder.join("skin.ini");
    if !path.symlink_metadata()?.is_file() {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)?.take(MAX + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(bytes)
}

pub fn combo_colours(folder: &Path) -> Vec<[u8; 3]> {
    let Ok(bytes) = skin_ini(folder) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for line in String::from_utf8_lossy(&bytes).lines() {
        let line = line.trim();
        for which in 1..=8 {
            let Some(rest) = line.strip_prefix(&format!("Combo{which}")) else {
                continue;
            };
            let Some(values) = rest.trim_start().strip_prefix(':') else {
                continue;
            };
            let parts: Vec<u8> = values.split(',').filter_map(|part| part.trim().parse().ok()).collect();
            if let [r, g, b, ..] = parts.as_slice() {
                found.push([*r, *g, *b]);
            }
        }
    }
    found
}

pub fn first_combo(folder: &Path) -> Option<[u8; 3]> {
    let bytes = skin_ini(folder).ok()?;
    for line in String::from_utf8_lossy(&bytes).lines() {
        let Some(rest) = line.trim().strip_prefix("Combo1") else {
            continue;
        };
        let Some(values) = rest.trim_start().strip_prefix(':') else {
            continue;
        };
        let parts: Vec<u8> = values.split(',').filter_map(|part| part.trim().parse().ok()).collect();
        if let [r, g, b, ..] = parts.as_slice() {
            return Some([*r, *g, *b]);
        }
    }
    None
}

fn tinted(mut picture: image::RgbaImage, colour: [u8; 3]) -> image::RgbaImage {
    for pixel in picture.pixels_mut() {
        for (channel, shade) in pixel.0.iter_mut().take(3).zip(colour) {
            *channel = ((*channel as u16 * shade as u16) / 255) as u8;
        }
    }
    picture
}

fn laid(under: &mut image::RgbaImage, part: &image::DynamicImage, reach: u32) {
    let (middle_x, middle_y) = (under.width() as f32 / 2.0, under.height() as f32 / 2.0);
    laid_at(under, part, reach, middle_x, middle_y, 1.0);
}

fn laid_at(under: &mut image::RgbaImage, part: &image::DynamicImage, reach: u32, at_x: f32, at_y: f32, alpha: f32) {
    let (wide, high) = (part.width().max(1), part.height().max(1));
    let scale = reach as f32 / wide.max(high) as f32;
    let (w, h) = (((wide as f32 * scale) as u32).max(1), ((high as f32 * scale) as u32).max(1));
    let mut scaled = image::imageops::resize(part, w, h, image::imageops::FilterType::Lanczos3);
    if alpha < 1.0 {
        for pixel in scaled.pixels_mut() {
            pixel.0[3] = (pixel.0[3] as f32 * alpha) as u8;
        }
    }
    let x = (at_x - w as f32 / 2.0).round() as i64;
    let y = (at_y - h as f32 / 2.0).round() as i64;
    image::imageops::overlay(under, &scaled, x, y);
}

fn drawn_circle(side: u32, body: Option<[u8; 3]>, thin: f32) -> image::RgbaImage {
    let mut made = image::RgbaImage::new(side, side);
    let middle = side as f32 / 2.0;
    let outer = side as f32 / 2.0 - 1.0;
    let border = outer * thin;
    for (x, y, pixel) in made.enumerate_pixels_mut() {
        let away = ((x as f32 + 0.5 - middle).powi(2) + (y as f32 + 0.5 - middle).powi(2)).sqrt();
        let inside = (outer - away + 0.5).clamp(0.0, 1.0);
        if inside <= 0.0 {
            continue;
        }
        let ring = (away - (outer - border) + 0.5).clamp(0.0, 1.0);
        match body {
            Some(body) => {
                let shade: Vec<u8> = body.iter().map(|part| (*part as f32 + (255.0 - *part as f32) * ring) as u8).collect();
                *pixel = image::Rgba([shade[0], shade[1], shade[2], (inside * 255.0) as u8]);
            }
            None => *pixel = image::Rgba([255, 255, 255, (inside * ring * 255.0) as u8]),
        }
    }
    made
}

const FIELD: (f32, f32, f32, f32) = (0.0, 36.0, 512.0, 356.0);
const NOTE_RADIUS: f32 = 42.0;
const CURSOR_SCALE: f32 = 0.72;

fn slider_road(under: &mut image::RgbaImage, road: &[(f32, f32)], radius: f32, border: [u8; 3], scale: impl Fn(f32, f32) -> (f32, f32)) {
    let points: Vec<(f32, f32)> = road.iter().map(|(x, y)| scale(*x, *y)).collect();
    if points.len() < 2 {
        return;
    }
    let reach = radius;
    let rim = reach * 0.14;
    let (wide, high) = (under.width() as i32, under.height() as i32);
    let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in &points {
        left = left.min(x - reach);
        right = right.max(x + reach);
        top = top.min(y - reach);
        bottom = bottom.max(y + reach);
    }
    for y in (top.floor().max(0.0) as i32)..=(bottom.ceil().min(high as f32 - 1.0) as i32) {
        for x in (left.floor().max(0.0) as i32)..=(right.ceil().min(wide as f32 - 1.0) as i32) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut away = f32::MAX;
            for pair in points.windows(2) {
                let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
                let (dx, dy) = (bx - ax, by - ay);
                let len = (dx * dx + dy * dy).max(0.0001);
                let t = (((px - ax) * dx + (py - ay) * dy) / len).clamp(0.0, 1.0);
                let (cx, cy) = (ax + dx * t, ay + dy * t);
                away = away.min(((px - cx).powi(2) + (py - cy).powi(2)).sqrt());
            }
            if away > reach {
                continue;
            }
            let edge = (reach - away + 0.5).clamp(0.0, 1.0);
            let inner = reach - rim;
            let shade = if away > inner {
                image::Rgba([border[0], border[1], border[2], (edge * 235.0) as u8])
            } else {
                let deep = (away / inner).clamp(0.0, 1.0);
                let body = 26.0 + 26.0 * (1.0 - deep);
                image::Rgba([body as u8, body as u8, (body + 6.0) as u8, 226])
            };
            let under_pixel = under.get_pixel_mut(x as u32, y as u32);
            let over = shade.0[3] as f32 / 255.0;
            for at in 0..3 {
                under_pixel.0[at] = (shade.0[at] as f32 * over + under_pixel.0[at] as f32 * (1.0 - over)) as u8;
            }
            under_pixel.0[3] = (255.0 * over + under_pixel.0[3] as f32 * (1.0 - over)).min(255.0) as u8;
        }
    }
}

fn slider_rim(folder: Option<&Path>) -> [u8; 3] {
    let Some(folder) = folder else {
        return [255, 255, 255];
    };
    let Ok(bytes) = skin_ini(folder) else {
        return [255, 255, 255];
    };
    for line in String::from_utf8_lossy(&bytes).lines() {
        let Some(rest) = line.trim().strip_prefix("SliderBorder") else {
            continue;
        };
        let Some(values) = rest.trim_start().strip_prefix(':') else {
            continue;
        };
        let parts: Vec<u8> = values.split(',').filter_map(|part| part.trim().parse().ok()).collect();
        if let [r, g, b, ..] = parts.as_slice() {
            return [*r, *g, *b];
        }
    }
    [255, 255, 255]
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Note,
    Head,
    Tail,
}

pub fn skin_pattern(folder: Option<&Path>, wide: u32, high: u32) -> Vec<u8> {
    let mut made = image::RgbaImage::new(wide, high);
    let sprites = folder.map(skin_sprites);
    let speaks = |element: Element| sprites.as_ref().is_some_and(|have| !have.draw_ourselves(element));
    let part = |element: Element| sprites.as_ref().and_then(|have| sprite_of(have, element));
    let natural = |element: Element| {
        sprites
            .as_ref()
            .and_then(|have| have.get(element))
            .map(|sprite| sprite.pixmap.width().max(sprite.pixmap.height()) as f32 / sprite.scale.max(1.0))
    };
    let above_number = sprites.as_ref().is_none_or(|have| have.ini().overlay_above_number);
    let colours = folder.map(combo_colours).unwrap_or_default();
    let fallback: Vec<[u8; 3]> = dossier_beatmap::DEFAULT_COMBO_COLOURS.iter().map(|c| [c.r, c.g, c.b]).collect();
    let mine = |at: usize| -> Option<[u8; 3]> {
        match (folder.is_some(), colours.is_empty()) {
            (true, true) => None,
            (true, false) => Some(colours[at % colours.len()]),
            (false, _) => Some(fallback[at % fallback.len()]),
        }
    };
    let (fx, fy, fr, fb) = FIELD;
    let scale = (wide as f32 / (fr - fx)).min(high as f32 / (fb - fy));
    let (left, top) = (
        (wide as f32 - (fr - fx) * scale) / 2.0 - fx * scale,
        (high as f32 - (fb - fy) * scale) / 2.0 - fy * scale,
    );
    let place = |x: f32, y: f32| (left + x * scale, top + y * scale);
    let radius = NOTE_RADIUS * scale;
    let reach = |element: Element| (natural(element).unwrap_or(128.0) * radius / 64.0).round().max(1.0) as u32;
    let rim = slider_rim(folder);
    slider_road(&mut made, &[(132.0, 300.0), (420.0, 300.0)], radius, rim, place);
    slider_road(&mut made, &[(190.0, 206.0), (276.0, 206.0)], radius, rim, place);
    let face_of = |face: Face| -> Option<(Element, Element)> {
        let own = match face {
            Face::Note => None,
            Face::Head => Some((Element::SliderHead, Element::SliderHeadOverlay)),
            Face::Tail => Some((Element::SliderTail, Element::SliderTailOverlay)),
        };
        if let Some(pair) = own.filter(|pair| speaks(pair.0)) {
            return Some(pair);
        }
        speaks(Element::HitCircle).then_some((Element::HitCircle, Element::HitCircleOverlay))
    };
    let notes = [
        (150.0, 112.0, Some(1u8), 0usize, None, Face::Note),
        (246.0, 112.0, Some(2), 0, None, Face::Note),
        (342.0, 112.0, Some(3), 0, None, Face::Note),
        (438.0, 112.0, Some(4), 0, Some(1.55), Face::Note),
        (132.0, 300.0, Some(1), 1, None, Face::Head),
        (420.0, 300.0, None, 1, None, Face::Tail),
        (190.0, 206.0, Some(2), 1, None, Face::Head),
        (276.0, 206.0, None, 1, None, Face::Tail),
    ];
    for (x, y, number, combo, approach, face) in notes {
        let (cx, cy) = place(x, y);
        let body = mine(combo);
        let tinted_part = |element: Element| {
            part(element).map(|drawing| match body {
                Some(colour) => image::DynamicImage::ImageRgba8(tinted(drawing.to_rgba8(), colour)),
                None => drawing,
            })
        };
        match face_of(face) {
            Some((disc, overlay)) => {
                if let Some(drawing) = tinted_part(disc) {
                    laid_at(&mut made, &drawing, reach(disc), cx, cy, 1.0);
                }
                let over = part(overlay);
                if !above_number {
                    if let Some(over) = &over {
                        laid_at(&mut made, over, reach(overlay), cx, cy, 1.0);
                    }
                }
                if let Some(number) = number {
                    if let (Some(drawing), Some(size)) = (part(Element::Digit(number)), natural(Element::Digit(number))) {
                        laid_at(&mut made, &drawing, (size * radius / 64.0 * 0.8).max(4.0) as u32, cx, cy, 1.0);
                    }
                }
                if above_number {
                    if let Some(over) = &over {
                        laid_at(&mut made, over, reach(overlay), cx, cy, 1.0);
                    }
                }
            }
            None if face == Face::Tail => {}
            None => {
                let own = image::DynamicImage::ImageRgba8(drawn_circle((radius * 4.0) as u32, Some(body.unwrap_or([255, 192, 0])), 0.22));
                laid_at(&mut made, &own, (radius * 2.0) as u32, cx, cy, 1.0);
            }
        }
        if let Some(growth) = approach {
            match speaks(Element::ApproachCircle) {
                true => {
                    if let Some(drawing) = tinted_part(Element::ApproachCircle) {
                        laid_at(&mut made, &drawing, (reach(Element::ApproachCircle) as f32 * growth).round() as u32, cx, cy, 0.85);
                    }
                }
                false => {
                    let ring = image::DynamicImage::ImageRgba8(drawn_circle((radius * 4.0) as u32, None, 0.045));
                    laid_at(&mut made, &ring, (radius * 2.0 * growth) as u32, cx, cy, 0.85);
                }
            }
        }
    }
    let (hand_x, hand_y) = place(70.0, 176.0);
    let on_screen = |element: Element| natural(element).map(|size| (size * scale * CURSOR_SCALE).max(3.0) as u32);
    if let (Some(trail), Some(size)) = (part(Element::CursorTrail), on_screen(Element::CursorTrail)) {
        for (step, away) in [(1.0, 0.42), (2.0, 0.28), (3.0, 0.18), (4.0, 0.1)] {
            let (tx, ty) = place(70.0 + 4.0 * step, 176.0 + 32.0 * step);
            laid_at(&mut made, &trail, size, tx, ty, away);
        }
    }
    match speaks(Element::Cursor) {
        true => {
            if let (Some(drawing), Some(size)) = (part(Element::Cursor), on_screen(Element::Cursor)) {
                laid_at(&mut made, &drawing, size, hand_x, hand_y, 1.0);
            }
            if let (Some(middle), Some(size)) = (part(Element::CursorMiddle), on_screen(Element::CursorMiddle)) {
                laid_at(&mut made, &middle, size, hand_x, hand_y, 1.0);
            }
        }
        false => {
            let dot = image::DynamicImage::ImageRgba8(drawn_circle((radius * 2.0) as u32, Some([255, 255, 255]), 0.42));
            laid_at(&mut made, &dot, (radius * 0.62) as u32, hand_x, hand_y, 1.0);
        }
    }
    made.into_raw()
}

pub fn skins_under(folder: &Path) -> Vec<PathBuf> {
    let mut found = adopt_skin_files(folder);
    if let Ok(read) = std::fs::read_dir(folder) {
        for entry in read.flatten() {
            let path = entry.path();
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) && looks_like_skin(&path) && !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found.sort_by_key(|path| skin_name(path).to_lowercase());
    found
}

pub fn own_skin_picture(side: u32) -> Vec<u8> {
    let mut made = image::RgbaImage::new(side, side);
    let own = image::DynamicImage::ImageRgba8(drawn_circle(side * 2, Some([255, 192, 0]), 0.22));
    laid(&mut made, &own, (side as f32 * 0.84) as u32);
    made.into_raw()
}

impl Settings {
    pub fn overlay_look(&self) -> dossier_hud::Look {
        dossier_hud::Look {
            scale: self.overlay_scale,
            notices: self.overlay_notices,
            card: self.overlay_card,
            card_accuracy: self.overlay_card_accuracy,
            card_pp: self.overlay_card_pp,
            card_date: self.overlay_card_date,
            pp: self.overlay_pp,
            rate: self.overlay_rate,
            hits: self.overlay_hits,
            maxpp: self.overlay_maxpp,
            maxcombo: self.overlay_maxcombo,
            profile: self.overlay_profile,
            duel: self.overlay_duel,
        }
    }

    pub fn forget_skin(&mut self, folder: &Path) -> bool {
        if !self.removed_skins.iter().any(|path| path == folder) { self.removed_skins.push(folder.to_path_buf()); }
        self.own_skins.retain(|path| path != folder);
        self.skin_order.retain(|path| path != folder);
        let changed = self.skin.as_deref() == Some(folder);
        if changed { self.skin = None; }
        changed
    }

    pub fn restore_skin(&mut self, folder: &Path) {
        self.removed_skins.retain(|path| path != folder);
    }

    pub fn render_size(&self) -> (u32, u32) {
        let height = if HEIGHTS.contains(&self.render_height) { self.render_height } else { 1080 };
        ((height * 16 / 9 + 1) & !1, height)
    }

    pub fn renders_dir(&self) -> PathBuf {
        self.renders_dir.clone().unwrap_or_else(|| crate::sources::own_root().join("Renders"))
    }
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            lang: Lang::from_system(),
            sources: Vec::new(),
            device: device_name(),
            server: DEFAULT_SERVER.to_owned(),
            token: String::new(),
            linked_as: String::new(),
            billing_email: String::new(),
            auto_fetch_maps: false,
            live_scene: true,
            pause_unfocused: true,
            auto_flip: true,
            close_to_tray: true,
            pool_guide: crate::pools::Guide::default(),
            people_everyone: false,
            render_height: 1080,
            render_fps: 60,
            render_crf: 20,
            renders_dir: None,
            settings_tab: String::new(),
            start_page: 0,
            preview_updates: true,
            skin_replays: true,
            skin_watch: true,
            skin_export: true,
            skin_cursor: true,
            export_audio: true,

            tiles_app: Vec::new(),
            tiles_bot: Vec::new(),
            map_backdrop: true,
            winter_theme: true,
            duel_running: None,
            desk_folded: Vec::new(),
            side_order: Vec::new(),
            inbox_heard: 0,
            chat_id: None,
            chat_title: String::new(),
            news_channels: default_channels(),
            tell: Tell::default(),
            skin: None,
            worker_on: false,
            donate_replays: false,
            witness_on: false,
            witness_keep: false,
            witness_overlay: false,
            witness_keep_failed: false,
            render_gpu: false,
            video_leaderboard: true,
            video_board_chat: false,
            video_pp: false,
            video_strains: false,
            overlay_scale: default_overlay_scale(),
            overlay_notices: true,
            overlay_card: true,
            overlay_card_accuracy: true,
            overlay_card_pp: true,
            overlay_card_date: true,
            overlay_pp: true,
            overlay_rate: true,
            overlay_hits: true,
            overlay_maxpp: true,
            overlay_maxcombo: true,
            overlay_profile: true,
            overlay_duel: true,
            history_share: false,
            history_sent: 0,
            worker_done: 0,
            worker_back: 0,
            worker_cache_mb: default_worker_cache_mb(),
            quiet_updates: false,
            cpu_share: 100,
            ui_scale: 0,
            exported_only: false,
            last_build: String::new(),
            own_skins: Vec::new(),
            skin_order: Vec::new(),
            removed_skins: Vec::new(),
            music_level: 1.0,
            hitsound_level: 1.0,
            spectator_music_level: 1.0,
            spectator_hitsound_level: 1.0,
            player_level: 1.0,
            preview_level: 0.6,
            player_muted: false,
            player_rate: 1.0,
            player_loop: false,
            hud: true,
            cursor_grows: false,
            background_dim: 0.82,
            background_blur: 1.0,
            map_sounds: true,
            skin_sounds: true,
            snaking: false,
            hit_lighting: false,
            cursor_trail: true,
            key_overlay: true,
            error_meter: true,
            unstable_rate: true,
            show_300: true,
            storyboard: false,
            map_video: false,
            cursor_size: 100,
            meter_size: 100,
        }
    }
}

fn default_channels() -> Vec<String> {
    vec!["osunewsru".to_owned()]
}

pub fn channels_for(lang: crate::lang::Lang, held: Vec<String>) -> Vec<String> {
    if lang == crate::lang::Lang::En && held == default_channels() {
        Vec::new()
    } else {
        held
    }
}

pub fn path() -> PathBuf {
    crate::sources::home().join(".dossier").join("dossier.json")
}

impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings").field("lang", &self.lang).field("source_count", &self.sources.len())
            .field("token", &"[redacted]").finish_non_exhaustive()
    }
}

pub(crate) fn forget_unread() {
    forget_unread_at(&path());
}

fn forget_unread_at(file: &Path) {
    let _ = std::fs::remove_file(file.with_extension("json.unread"));
}

pub fn first_run() -> bool {
    !path().is_file()
}

impl Settings {
    pub fn load() -> Settings {
        Settings::load_from(&path())
    }

    fn load_from(file: &Path) -> Settings {
        let Ok(text) = std::fs::read_to_string(file) else {
            return Settings::default();
        };
        let mut settings: Settings = serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = crate::private_file::write(&file.with_extension("json.unread"), text.as_bytes());
            Settings::default()
        });
        if crate::net::server(&settings.server).is_err() {
            settings.server = DEFAULT_SERVER.into();
            settings.token.clear();
            settings.linked_as.clear();
            settings.billing_email.clear();
        }
        settings
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&path())
    }

    fn save_to(&self, file: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        crate::private_file::write(file, &bytes).map_err(|e| e.to_string())
    }
}

pub fn device_name() -> String {
    let said = crate::checks::quiet("hostname")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let bare = said.split('.').next().unwrap_or("").trim();
    if bare.is_empty() {
        "Dossier".to_owned()
    } else {
        bare.replace('-', " ")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn spectator_levels_are_independent_and_persist() {
        let settings = Settings {
            music_level: 0.2,
            hitsound_level: 0.3,
            spectator_music_level: 0.6,
            spectator_hitsound_level: 0.7,
            ..Settings::default()
        };
        let saved = serde_json::to_string(&settings).unwrap();
        let loaded: Settings = serde_json::from_str(&saved).unwrap();
        assert_eq!((loaded.music_level, loaded.hitsound_level), (0.2, 0.3));
        assert_eq!((loaded.spectator_music_level, loaded.spectator_hitsound_level), (0.6, 0.7));
    }

    #[test]
    fn a_file_missing_any_one_setting_keeps_all_the_others() {
        let mut full = serde_json::to_value(Settings { token: "kept".to_owned(), ..Settings::default() }).unwrap();
        let keys: Vec<String> = full.as_object().unwrap().keys().filter(|key| *key != "token").cloned().collect();
        for key in keys {
            let held = full.as_object_mut().unwrap().remove(&key).unwrap();
            let read: Settings = serde_json::from_value(full.clone()).unwrap_or_else(|why| panic!("without {key}: {why}"));
            assert_eq!(read.token, "kept", "without {key}");
            full.as_object_mut().unwrap().insert(key, held);
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_is_kept_beside_the_defaults() {
        let dir = std::env::temp_dir().join(format!("dossier-settings-unread-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("dossier.json");
        std::fs::write(&file, "{ not json").unwrap();
        assert_eq!(Settings::load_from(&file), Settings::default());
        assert_eq!(std::fs::read_to_string(file.with_extension("json.unread")).unwrap(), "{ not json");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn logout_discards_the_recovery_copy_without_deleting_settings() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dossier.json");
        let backup = file.with_extension("json.unread");
        std::fs::write(&file, "{ broken").unwrap();
        let clean = Settings::load_from(&file);
        assert!(backup.is_file());
        clean.save_to(&file).unwrap();
        forget_unread_at(&file);
        assert!(!backup.exists());
        assert!(file.is_file());
        assert_eq!(Settings::load_from(&file), clean);
    }

    #[test]
    fn insecure_stored_addresses_cannot_forward_an_account() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dossier.json");
        let s = Settings { server: "http://example.org".into(), token: "secret123".into(),
            billing_email: "secret@example.org".into(), ..Settings::default() };
        assert!(!format!("{s:?}").contains("secret"));
        s.save_to(&file).unwrap();
        let read = Settings::load_from(&file);
        assert!(read.token.is_empty() && read.billing_email.is_empty());
        assert_eq!(read.server, DEFAULT_SERVER);
    }

    #[cfg(unix)]
    #[test]
    fn a_recovery_copy_is_private_even_when_replacing_a_public_file() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("dossier.json");
        let backup = file.with_extension("json.unread");
        std::fs::write(&file, "{ bad").unwrap();
        std::fs::write(&backup, "").unwrap();
        std::fs::set_permissions(&backup, std::fs::Permissions::from_mode(0o644)).unwrap();
        let _ = Settings::load_from(&file);
        assert_eq!(backup.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn automatic_skin_search_stays_inside_connected_sources() {
        let mut source = crate::sources::Source { kind: crate::sources::Kind::Stable, root: PathBuf::from("/chosen/osu"), skins: Some(PathBuf::from("/chosen/osu/Skins")), songs: None, replays: None, maps: None, skin_count: 0, replay_count: 0, scores: 0, on: true };
        assert_eq!(hunt_roots(&[source.clone()], &[]).len(), 2);
        assert!(hunt_roots(&[source.clone()], &[]).contains(source.skins.as_ref().unwrap()));
        source.on = false;
        assert_eq!(hunt_roots(&[source], &[]), vec![skins_root()]);
        assert_eq!(hunt_roots(&[], &[]), vec![skins_root()], "no home, photos, desktop or removable drives are scanned implicitly");
    }

    #[test]
    fn a_person_who_reads_english_does_not_start_with_the_russian_channel() {
        use crate::lang::Lang;
        assert!(super::channels_for(Lang::En, super::default_channels()).is_empty());
        assert_eq!(super::channels_for(Lang::Ru, super::default_channels()), super::default_channels());
        assert_eq!(super::channels_for(Lang::En, vec!["osugame".to_owned()]), ["osugame"], "a channel the person chose is kept");
    }


    #[test]
    fn regression_settings_replace_complete_files_and_clean_failed_staging() {
        let dir = std::env::temp_dir().join(format!("dossier-settings-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let mut settings = super::Settings::default();
        settings.token = "first".into();
        settings.save_to(&path).unwrap();
        settings.token = "second".into();
        settings.save_to(&path).unwrap();
        let loaded: super::Settings = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded.token, "second");
        let blocked = dir.join("blocked.json");
        std::fs::create_dir(&blocked).unwrap();
        std::fs::write(blocked.join("keep"), "original").unwrap();
        assert!(settings.save_to(&blocked).is_err());
        assert_eq!(std::fs::read_to_string(blocked.join("keep")).unwrap(), "original");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn skin_order_survives_serialization_and_rescans() {
        use super::*;
        let mut settings = Settings::default();
        let mut skins: Vec<PathBuf> = ["A", "B", "C"].into_iter().map(PathBuf::from).collect();
        let keys = skin_keys(&skins);
        assert!(move_skin(&mut skins, Path::new("C"), Some(Path::new("A"))));
        settings.skin_order = skins.clone();
        let json = serde_json::to_string(&settings).unwrap();
        let loaded: Settings = serde_json::from_str(&json).unwrap();
        let mut scan: Vec<PathBuf> = ["A", "B", "C", "D"].into_iter().map(PathBuf::from).collect();
        order_skins(&mut scan, &loaded.skin_order);
        assert_eq!(scan, ["C", "A", "B", "D"].map(PathBuf::from));
        assert_eq!(skin_keys(&skins), keys, "drag keys stay attached to paths after reordering");
        assert!(move_skin(&mut skins, Path::new("C"), None));
        assert_eq!(skins, ["A", "B", "C"].map(PathBuf::from));
        assert!(!move_skin(&mut skins, Path::new("A"), Some(Path::new("A"))));
        assert!(!move_skin(&mut skins, Path::new("missing"), None));
        assert!(!move_skin(&mut skins, Path::new("A"), Some(Path::new("missing"))));
        let mut old: serde_json::Value = serde_json::from_str(&json).unwrap();
        old.as_object_mut().unwrap().remove("skin_order");
        assert!(serde_json::from_value::<Settings>(old).unwrap().skin_order.is_empty());
    }

    #[test]
    fn forgetting_a_skin_keeps_other_skins_and_falls_back_only_when_selected() {
        use super::*;
        let mut settings = Settings::default();
        settings.skin = Some(PathBuf::from("A"));
        settings.own_skins = ["A", "B"].map(PathBuf::from).to_vec();
        settings.skin_order = settings.own_skins.clone();
        assert!(!settings.forget_skin(Path::new("B")));
        assert_eq!(settings.skin, Some(PathBuf::from("A")));
        assert_eq!(settings.own_skins, [PathBuf::from("A")]);
        assert_eq!(settings.skin_order, [PathBuf::from("A")]);
        assert!(settings.forget_skin(Path::new("A")));
        assert!(settings.skin.is_none());
        assert!(settings.own_skins.is_empty());
        assert!(settings.skin_order.is_empty());
    }

    fn packed(files: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut made = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut made));
            let plain = zip::write::SimpleFileOptions::default();
            for (name, bytes) in files {
                zip.start_file(*name, plain).unwrap();
                zip.write_all(bytes).unwrap();
            }
            zip.finish().unwrap();
        }
        made
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dossier-skins-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn osk_folder_is_always_a_single_child() {
        let root = tempfile::tempdir().unwrap();
        for path in ["", ".", "..", ".osk", "..osk", "...osk", "....osk", " . .osk", "x:alt.osk"] {
            assert_eq!(skin_name(Path::new(path)), "", "{path}");
            assert!(unpack_skin_into(Path::new(path), root.path()).is_err());
        }
        #[cfg(unix)]
        assert!(skin_name(Path::new("x\\escape.osk")).is_empty());
        assert_eq!(root.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn invalid_osk_entries_leave_no_partial_install() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("Sample.osk");
        for bad in ["../other.png", "inner/../../escaped.png", "..\\other", "/outside"] {
            std::fs::write(&file, packed(&[("skin.ini", b"ok"), (bad, b"no")])).unwrap();
            assert!(unpack_skin_into(&file, root.path()).is_err());
            assert_eq!(root.path().read_dir().unwrap().count(), 1);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_skin_link_cannot_alias_another_install() {
        let root = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("skin.ini"), b"keep").unwrap();
        std::os::unix::fs::symlink(other.path(), root.path().join("alias")).unwrap();
        assert!(unpack_skin_into(&root.path().join("alias.osk"), root.path()).is_err());
    }

    #[test]
    fn excessive_skin_ini_is_not_parsed() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("skin.ini");
        std::fs::write(&file, b"Combo1: 1,2,3\nSliderBorder: 1,2,3\n").unwrap();
        std::fs::File::options().write(true).open(file).unwrap().set_len(512 * 1024 + 1).unwrap();
        assert_eq!(first_combo(root.path()), None);
        assert!(combo_colours(root.path()).is_empty());
        assert_eq!(slider_rim(Some(root.path())), [255; 3]);
    }

    #[test]
    fn an_osk_is_unpacked_under_its_own_name() {
        let root = scratch("plain");
        let file = root.join("Seoul v9.osk");
        std::fs::write(&file, packed(&[("skin.ini", b"[General]"), ("hitcircle.png", b"x")])).unwrap();
        let made = unpack_skin_into(&file, &root).unwrap();
        assert_eq!(made, root.join("Seoul v9"));
        assert!(looks_like_skin(&made));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_osk_wrapped_in_one_folder_is_lifted_out_of_it() {
        let root = scratch("wrapped");
        let file = root.join("Aristia.osk");
        std::fs::write(&file, packed(&[("Aristia/skin.ini", b"[General]"), ("Aristia/cursor.png", b"x")])).unwrap();
        let made = unpack_skin_into(&file, &root).unwrap();
        assert!(made.join("skin.ini").is_file(), "the skin's own files sit at the top");
        assert!(!made.join("Aristia").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_skin_file_left_in_the_folder_is_taken_in_once() {
        let root = scratch("adopt");
        std::fs::write(root.join("Rafis.osk"), packed(&[("skin.ini", b"[General]")])).unwrap();
        assert_eq!(adopt_skin_files(&root), vec![root.join("Rafis")]);
        std::fs::write(root.join("Rafis").join("marker"), b"mine").unwrap();
        assert_eq!(adopt_skin_files(&root), vec![root.join("Rafis")]);
        assert!(root.join("Rafis").join("marker").is_file(), "an unpacked skin is left as it is");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn deleted_skins_are_not_automatically_unpacked_again() {
        let root = scratch("removed");
        let archive = root.join("Rafis.osk");
        let folder = root.join("Rafis");
        std::fs::write(&archive, packed(&[("skin.ini", b"[General]")])).unwrap();
        let mut settings = Settings::default();
        settings.forget_skin(&folder);
        let persisted: Settings = serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert!(adopt_skin_files_except(&root, &persisted.removed_skins).is_empty());
        assert!(!folder.exists());
        assert!(!skin_allowed(&archive, &persisted.removed_skins, &root));
        assert!(!skin_allowed(&folder, &persisted.removed_skins, &root));
        settings.restore_skin(&folder);
        assert!(skin_allowed(&archive, &settings.removed_skins, &root));
        assert_eq!(adopt_skin_files_except(&root, &settings.removed_skins), vec![folder]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn everything_in_the_archive_lands_on_disk() {
        let root = scratch("whole");
        let file = root.join("Whole.osk");
        std::fs::write(
            &file,
            packed(&[
                ("skin.ini", b"[General]\nName: whole\n"),
                ("hitcircle.png", b"a"),
                ("hitcircleoverlay@2x.png", b"b"),
                ("sounds/normal-hitnormal.wav", b"c"),
                ("numbers/default-1.png", b"d"),
            ]),
        )
        .unwrap();
        let made = unpack_skin_into(&file, &root).unwrap();
        for at in ["skin.ini", "hitcircle.png", "hitcircleoverlay@2x.png", "sounds/normal-hitnormal.wav", "numbers/default-1.png"] {
            assert!(made.join(at).is_file(), "{at} came out of the archive");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_is_a_skin_when_it_holds_one_of_the_marks() {
        let root = scratch("marks");
        assert!(!looks_like_skin(&root));
        std::fs::write(root.join("hitcircle@2x.png"), b"x").unwrap();
        assert!(!looks_like_skin(&root), "one stray mark is not a skin");
        std::fs::write(root.join("cursor.png"), b"x").unwrap();
        std::fs::write(root.join("hit300.png"), b"x").unwrap();
        assert!(looks_like_skin(&root), "three of the marks are");
        std::fs::write(root.join("a map.osu"), b"x").unwrap();
        assert!(!looks_like_skin(&root), "a folder with a map in it is a mapset");
        assert!(is_skin_file(Path::new("a/b/Seoul.OSK")));
        assert_eq!(skin_name(Path::new("a/b/Seoul.osk")), "Seoul");
        assert_eq!(skin_name(Path::new("a/b/Seoul")), "Seoul");
        let _ = std::fs::remove_dir_all(&root);
    }
    use super::*;

    #[test]
    fn preview_updates_default_on_but_preserve_an_explicit_stable_channel() {
        assert!(Settings::default().preview_updates);
        assert!(serde_json::from_str::<Settings>("{}").unwrap().preview_updates);
        let saved = serde_json::from_str::<Settings>(r#"{"preview_updates":false}"#).unwrap();
        assert!(!saved.preview_updates);
    }

    #[test]
    fn settings_survive_a_round_trip_through_json() {
        let mut said = Settings::default();
        said.lang = Lang::Ru;
        said.device = "MacBook Pro".to_owned();
        said.token = "abc".to_owned();
        said.worker_done = 42;
        said.worker_back = 3;
        said.winter_theme = false;
        let text = serde_json::to_string(&said).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(said, back);
        let mut legacy: serde_json::Value = serde_json::from_str(&text).unwrap();
        legacy.as_object_mut().unwrap().remove("worker_done");
        legacy.as_object_mut().unwrap().remove("worker_back");
        legacy.as_object_mut().unwrap().remove("winter_theme");
        let old: Settings = serde_json::from_value(legacy).unwrap();
        assert_eq!((old.worker_done, old.worker_back, old.winter_theme), (0, 0, true));
    }

    #[test]
    fn a_device_always_has_a_name() {
        assert!(!device_name().is_empty());
    }
}
