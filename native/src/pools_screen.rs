mod detail;
mod editor;
mod hero_wall;
mod publish_modal;
mod shelf;
mod style;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;

use iced::widget::image;
use iced::Element;

use crate::bot;
use crate::lang::Words;
use crate::library::Map;
use crate::pool_collections::Collection;
use crate::pool_links;
use crate::pool_share;
use crate::pools::{self, Frame, Measure, Measures, Mod, Pool, Slot};
use crate::ui;

pub use style::MAX_CUSTOM_CATEGORIES;
pub(crate) use style::{slot_badge_label, slot_color};

#[derive(Debug, Clone)]
pub struct DownloadAnim {
    pub target: f32,
    pub shown: f32,
    pub started: Instant,
    pub last_tick: Instant,
    pub finished: Option<Instant>,
}

impl DownloadAnim {
    pub fn start(now: Instant) -> Self {
        Self {
            target: 0.10,
            shown: 0.02,
            started: now,
            last_tick: now,
            finished: None,
        }
    }

    pub fn fade_alpha(&self, now: Instant) -> f32 {
        let Some(done_at) = self.finished else {
            return 1.0;
        };
        let elapsed = now.saturating_duration_since(done_at).as_secs_f32();
        if elapsed < 0.20 {
            1.0
        } else if elapsed < 0.55 {
            let t = ((elapsed - 0.20) / 0.35).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        } else {
            0.0
        }
    }

    pub fn pulse(&self, now: Instant) -> f32 {
        0.5 + 0.5 * (now.saturating_duration_since(self.started).as_secs_f32() * 3.2).sin()
    }
}

/// Kept because `main_screen` routes global hotkeys through `Message::PoolHot`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hot {
    Add,
    Note,
    Replace,
    Double,
    Copy,
    Remove,
    Text,
    Cancel,
    Confirm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Mine,
    Catalogue,
    Collections,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollectionTab {
    Mine,
    Published,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    Shelf,
    PoolDetail(String),
    PoolEditor(String),
    CollectionDetail(String),
    CollectionEditor(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPanel {
    Add,
    Slot(usize),
    Backdrop,
    Share,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceTab {
    Library,
    Kamerton,
    Link,
    Collections,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirm {
    GameAdd {
        id: String,
        is_collection: bool,
        is_update: bool,
    },
    GameRemove {
        id: String,
    },
    DeletePool {
        id: String,
        also_osu: bool,
        also_server: bool,
    },
    DeleteCollection {
        id: String,
        also_osu: bool,
        also_server: bool,
    },
    WithdrawServer {
        id: String,
        kind: String,
        key: String,
        is_collection: bool,
    },
}

#[derive(Debug, Clone)]
pub enum Message {
    Tab(Tab),
    CollectionTab(CollectionTab),
    Search(String),
    OpenPool(String),
    OpenPoolEditor(String),
    OpenCollection(String),
    OpenCollectionEditor(String),
    OpenGameCollection(usize),
    NewPool,
    NewCollection,
    PoolFromCollection(String),
    BackToShelf,
    BackToDetail,
    ToggleMenu(String),
    CloseMenu,
    ToggleDetailShare(bool),
    SavePublication(String),
    ForkPool(String),
    CopyCode(String),
    CopyList(String),
    ExportPng(String),
    ExportFile(String),
    Publish(String),
    OpenPublishModal(String),
    ClosePublishModal,
    PublishVisibility(bool),
    PublishScheduleMode(bool),
    PublishDate(String),
    PublishTime(String),
    PublishSchedulePreset(u8),
    PublishCategory(String),
    PublishToggleTag(String),
    PublishTagInput(String),
    PublishTagAdd,
    PublishSubmit,
    WithdrawPool(String),
    CatalogueCategory(String),
    LookupCode(String),
    CodeFound(String, Result<bot::Publication, String>),
    Rename(String),
    SetPanel(EditorPanel),
    SelectSlot(usize),
    SourceTab(SourceTab),
    AddSearch(String),
    ShuffleLibrary,
    FetchKamerton,
    SetKamertonSlot(String),
    KamertonLoaded(u64, Result<bot::KamertonReply, String>),
    AddKamertonPick(usize),
    SetAddMod(Mod, String),
    AddFromLibrary(String),
    AddFromCollection(usize),
    LinkInput(String),
    LinkSubmit,
    LinkResolved(u64, Result<pool_links::Found, pool_links::Why>),
    AddDifficulty(usize),
    SlotMod(usize, Mod, String),
    SlotNote(usize, String),
    MoveSlot(usize, isize),
    DragMove(usize, Option<usize>),
    RemoveSlot(usize),
    ToggleCustomDrawer,
    NewCatCode(String),
    PickPresetColor([u8; 3]),
    ToggleRainbowPicker,
    PickColorField(f32, f32),
    PickHue(f32),
    HexDraft(String),
    AddCustomCategory,
    RemoveCustomCategory(String),
    SetBackdropAuto,
    SetBackdropMap(String),
    PickBackdropFile,
    BackdropPicked(String, Option<PathBuf>),
    BackdropLoaded(String, Option<image::Handle>),
    Undo,
    Redo,
    DownloadMap(String),
    DownloadAll(String),
    FetchStep(String, crate::maps::Step),
    RequestWriteGame(String),
    RequestRemoveGame(String),
    AskDeletePool(String),
    AskDeleteCollection(String),
    AskWithdrawServer {
        id: String,
        kind: String,
        key: String,
        is_collection: bool,
    },
    ConfirmToggleAlsoOsu(bool),
    ConfirmToggleAlsoServer(bool),
    ConfirmAccept,
    ConfirmCancel,
    CollectResult(String, Result<usize, String>),
    UncollectResult(String, Result<bool, String>),
    SongsLoaded(Arc<HashMap<String, Map>>),
    MappersLoaded(HashMap<String, crate::pool_card::Mapper>),
    CollectionsLoaded(Vec<Collection>),
    CatalogueLoaded(bool, Result<Vec<bot::Publication>, String>),
    RefreshCatalogue(bool),
    Published(String, Result<bot::Publication, String>),
    Withdrawn(String, Result<(), String>),
    Measured(String, Mod, Result<Measure, String>),
    Saved(Result<Option<PathBuf>, String>),
}

pub enum Effect {
    LoadSongs,
    LoadMappers(Vec<(String, Option<PathBuf>, Option<u64>)>),
    LoadCollections,
    LoadCatalogue {
        collections: bool,
    },
    SavePool(Pool),
    DeletePoolFile(String),
    Publish(Pool),
    PublishWith(Pool, bot::PublishOptions),
    Withdraw {
        id: String,
        kind: String,
        key: String,
    },
    LookupCode(String),
    Collect {
        id: String,
        name: String,
        hashes: Vec<String>,
        force: bool,
    },
    Uncollect {
        id: String,
        collection: Collection,
        force: bool,
    },
    ResolveLink(u64, pool_links::Target),
    AskKamerton(u64, bot::KamertonRequest),
    FetchMap(String, Arc<AtomicBool>),
    Measure(String, Map, Mod),
    Copy(String, &'static str),
    SavePng(Pool),
    SaveFile(String, Vec<u8>),
    PickBackdrop(String),
    LoadBackdrop(String, PathBuf),
    Say(&'static str),
}

#[derive(Debug, Clone)]
pub struct State {
    pub dir: PathBuf,
    pub loaded: bool,
    pub list: Vec<Pool>,
    pub game_collections: Vec<Collection>,
    pub publications: Vec<bot::Publication>,
    pub pub_previews: HashMap<String, Pool>,
    pub catalogue_loading_pools: bool,
    pub catalogue_loading_cols: bool,
    pub catalogue_error_pools: Option<String>,
    pub catalogue_error_cols: Option<String>,
    pub songs: Option<Arc<HashMap<String, Map>>>,
    pub mappers: HashMap<String, crate::pool_card::Mapper>,
    pub measures: Measures,
    pub backdrops: HashMap<String, image::Handle>,
    pub tab: Tab,
    pub collection_tab: CollectionTab,
    pub search: String,
    pub screen: Screen,
    pub editor_panel: EditorPanel,
    pub source_tab: SourceTab,
    pub add_mod: Mod,
    pub add_category: String,
    pub add_search: String,
    pub link_input: String,
    pub link_found: Option<pool_links::Found>,
    pub link_busy: bool,
    pub link_error: Option<String>,
    pub menu_open: Option<String>,
    pub detail_share_open: bool,
    pub custom_drawer_open: bool,
    pub rainbow_open: bool,
    pub new_cat_code: String,
    pub new_cat_rgb: [u8; 3],
    pub custom_hue: f32,
    pub custom_sat: f32,
    pub custom_val: f32,
    pub hex_draft: String,
    pub confirm: Option<PendingConfirm>,
    pub downloads: HashMap<String, DownloadAnim>,
    pub undo: Vec<Vec<Slot>>,
    pub redo: Vec<Vec<Slot>>,
    pub dirty_ids: HashSet<String>,
    pub synced_ids: HashSet<String>,
    pub publishing: bool,
    pub publish_modal: Option<publish_modal::Draft>,
    pub catalogue_category: String,
    pub code_lookup_busy: bool,
    pub code_lookup_error: Option<String>,
    pub hero_elapsed: f32,
    hero_last_tick: Option<Instant>,
    pub library_hits: Vec<String>,
    pub library_seed: u64,
    pub kamerton_picks: Vec<bot::KamertonPick>,
    pub kamerton_slot: String,
    pub kamerton_chosen_slot: Option<String>,
    pub kamerton_target_sr: Option<f64>,
    pub kamerton_busy: bool,
    pub kamerton_error: Option<String>,
    kamerton_serial: u64,
    kamerton_seed: u64,
    pub status_text: Option<String>,
    link_serial: u64,
    fetch_queue: Vec<String>,
    fetch_stops: HashMap<String, Arc<AtomicBool>>,
}

impl State {
    pub fn new(dir: PathBuf) -> Self {
        let rgb = style::SWATCHES[0];
        let (h, s, v) = style::rgb_to_hsv(rgb);
        Self {
            dir,
            loaded: false,
            list: Vec::new(),
            game_collections: Vec::new(),
            publications: Vec::new(),
            pub_previews: HashMap::new(),
            catalogue_loading_pools: false,
            catalogue_loading_cols: false,
            catalogue_error_pools: None,
            catalogue_error_cols: None,
            songs: None,
            mappers: HashMap::new(),
            measures: Measures::default(),
            backdrops: HashMap::new(),
            tab: Tab::Mine,
            collection_tab: CollectionTab::Mine,
            search: String::new(),
            screen: Screen::Shelf,
            editor_panel: EditorPanel::Add,
            source_tab: SourceTab::Library,
            add_mod: Mod::Nm,
            add_category: String::new(),
            add_search: String::new(),
            link_input: String::new(),
            link_found: None,
            link_busy: false,
            link_error: None,
            menu_open: None,
            detail_share_open: false,
            custom_drawer_open: false,
            rainbow_open: false,
            new_cat_code: String::new(),
            new_cat_rgb: rgb,
            custom_hue: h,
            custom_sat: s,
            custom_val: v,
            hex_draft: style::rgb_to_hex(rgb),
            confirm: None,
            downloads: HashMap::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            dirty_ids: HashSet::new(),
            synced_ids: HashSet::new(),
            publishing: false,
            publish_modal: None,
            catalogue_category: String::new(),
            code_lookup_busy: false,
            code_lookup_error: None,
            hero_elapsed: 0.0,
            hero_last_tick: None,
            library_hits: Vec::new(),
            library_seed: initial_seed(),
            kamerton_picks: Vec::new(),
            kamerton_slot: String::new(),
            kamerton_chosen_slot: None,
            kamerton_target_sr: None,
            kamerton_busy: false,
            kamerton_error: None,
            kamerton_serial: 0,
            kamerton_seed: initial_seed().wrapping_mul(0x9E37_79B9_7F4A_7C15),
            status_text: None,
            link_serial: 0,
            fetch_queue: Vec::new(),
            fetch_stops: HashMap::new(),
        }
    }

    pub fn open(&mut self) -> Vec<Effect> {
        let mut effects = Vec::new();
        if !self.loaded {
            self.list = pools::load_all(&self.dir);
            self.loaded = true;
        }
        for pool in &self.list {
            if let Some(eff) = self.backdrop_effect(&pool.id) {
                effects.push(eff);
            }
        }
        if self.songs.is_none() {
            effects.push(Effect::LoadSongs);
        }
        effects.push(Effect::LoadCollections);
        self.catalogue_loading_pools = true;
        self.catalogue_loading_cols = true;
        self.catalogue_error_pools = None;
        self.catalogue_error_cols = None;
        effects.push(Effect::LoadCatalogue { collections: false });
        effects.push(Effect::LoadCatalogue { collections: true });
        effects
    }

    fn rebuild_pub_previews(&mut self) {
        self.pub_previews.clear();
        for pub_item in self.publications.iter().filter(|p| p.kind == "pool") {
            if let Some(mut preview) = Self::pool_from_publication(pub_item, 0) {
                for slot in &mut preview.slots {
                    if slot.measure.is_none() {
                        if let Some(h) = slot.hash.as_deref() {
                            if let Some(Ok(m)) = self.measures.get(h, slot.mods) {
                                slot.measure = Some(*m);
                            }
                        }
                    }
                }
                self.pub_previews.insert(pub_item.id.clone(), preview);
            }
        }
    }

    fn measure_unmeasured_pools(&self) -> Vec<Effect> {
        let Some(songs) = self.songs.as_deref() else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        let mut seen: HashSet<(String, Mod)> = HashSet::new();
        for pool in self.list.iter().chain(self.pub_previews.values()) {
            if pool.collection || style::avg_stars(pool).is_some() {
                continue;
            }
            for slot in &pool.slots {
                if slot.measure.is_some() {
                    continue;
                }
                let Some(h) = slot.hash.as_deref() else {
                    continue;
                };
                if self.measures.get(h, slot.mods).is_some() {
                    continue;
                }
                if let Some(map) = songs.get(h) {
                    if seen.insert((h.to_owned(), slot.mods)) {
                        effects.push(Effect::Measure(h.to_owned(), map.clone(), slot.mods));
                        if effects.len() >= 60 {
                            return effects;
                        }
                    }
                }
            }
        }
        effects
    }

    pub fn is_downloading(&self, hash: &str) -> bool {
        self.downloads.get(hash).is_some_and(|d| d.finished.is_none())
    }

    fn enqueue_download(&mut self, hash: String, effects: &mut Vec<Effect>) {
        const MAX_CONCURRENT_DOWNLOADS: usize = 3;
        if self.fetch_stops.contains_key(&hash) || self.fetch_queue.iter().any(|h| h == &hash) {
            return;
        }
        self.downloads.insert(hash.clone(), DownloadAnim::start(Instant::now()));
        if self.fetch_stops.len() < MAX_CONCURRENT_DOWNLOADS {
            let stop = Arc::new(AtomicBool::new(false));
            self.fetch_stops.insert(hash.clone(), stop.clone());
            effects.push(Effect::FetchMap(hash, stop));
        } else {
            self.fetch_queue.push(hash);
        }
    }

    fn drain_download_queue(&mut self, effects: &mut Vec<Effect>) {
        const MAX_CONCURRENT_DOWNLOADS: usize = 3;
        while self.fetch_stops.len() < MAX_CONCURRENT_DOWNLOADS && !self.fetch_queue.is_empty() {
            let next = self.fetch_queue.remove(0);
            if self.songs.as_deref().is_some_and(|m| m.contains_key(&next)) {
                self.downloads.remove(&next);
                continue;
            }
            if self.fetch_stops.contains_key(&next) {
                continue;
            }
            let stop = Arc::new(AtomicBool::new(false));
            self.fetch_stops.insert(next.clone(), stop.clone());
            effects.push(Effect::FetchMap(next, stop));
        }
    }

    pub fn animating(&self) -> bool {
        !self.downloads.is_empty()
    }

    pub fn hero_animating(&self) -> bool {
        match &self.screen {
            Screen::PoolDetail(id) | Screen::CollectionDetail(id) => self.pool(id).is_some_and(|p| {
                p.backdrop.is_none() && p.slots.iter().any(|s| s.hash.is_some())
            }),
            _ => false,
        }
    }

    pub fn tick_hero(&mut self, now: Instant, active: bool) {
        if active && self.hero_animating() {
            if let Some(prev) = self.hero_last_tick {
                let dt = now.saturating_duration_since(prev).as_secs_f32().clamp(0.0, 0.08);
                self.hero_elapsed += dt;
            }
            self.hero_last_tick = Some(now);
        } else {
            self.hero_last_tick = None;
        }
    }

    pub fn tick(&mut self, now: Instant) {
        for anim in self.downloads.values_mut() {
            let dt = now.saturating_duration_since(anim.last_tick).as_secs_f32().clamp(0.0, 0.08);
            anim.last_tick = now;
            if anim.finished.is_some() {
                anim.shown += (1.0 - anim.shown) * (1.0 - (-dt * 16.0).exp());
            } else {
                let elapsed = now.saturating_duration_since(anim.started).as_secs_f32();
                let beat = elapsed * 1.15;
                let stepped = (0.10 + 0.06 * beat.floor() + 0.06 * beat.fract().powf(0.45)).min(0.82);
                let nudge_wave = 0.03 * ((elapsed * 2.2).fract().powf(0.4));
                let goal = if anim.target < 0.85 {
                    (anim.target + nudge_wave).max(stepped).min(0.86)
                } else {
                    anim.target
                };
                anim.shown += (goal - anim.shown) * (1.0 - (-dt * 7.0).exp());
            }
        }
        self.downloads.retain(|_, anim| {
            anim.finished.is_none_or(|at| now.saturating_duration_since(at).as_secs_f32() < 0.58)
        });
    }

    fn mappers_effect(&self, id: &str) -> Option<Effect> {
        let pool = self.pool(id)?;
        let mut seen = HashSet::new();
        let mut wanted = Vec::new();
        for slot in &pool.slots {
            if let Some(hash) = slot.hash.as_ref() {
                if !self.mappers.contains_key(hash) && seen.insert(hash.clone()) {
                    let local = self.songs.as_ref().and_then(|s| s.get(hash));
                    let path = local.map(|m| m.file.clone());
                    let set = slot.set.or_else(|| local.and_then(|m| m.set_id));
                    wanted.push((hash.clone(), path, set));
                }
            }
        }
        (!wanted.is_empty()).then_some(Effect::LoadMappers(wanted))
    }

    pub fn refresh_detail_mappers(&self) -> Option<Effect> {
        match &self.screen {
            Screen::PoolDetail(id) => self.mappers_effect(id),
            _ => None,
        }
    }

    pub fn pool(&self, id: &str) -> Option<&Pool> {
        self.list.iter().find(|p| p.id == id)
    }

    pub fn pool_mut(&mut self, id: &str) -> Option<&mut Pool> {
        self.list.iter_mut().find(|p| p.id == id)
    }

    pub fn active_id(&self) -> Option<&str> {
        match &self.screen {
            Screen::Shelf => None,
            Screen::PoolDetail(id)
            | Screen::PoolEditor(id)
            | Screen::CollectionDetail(id)
            | Screen::CollectionEditor(id) => Some(id.as_str()),
        }
    }

    pub fn active_cover_hashes(&self) -> HashSet<String> {
        let mut pinned = HashSet::new();
        if let Some(active) = self.active_id().and_then(|id| self.pool(id)) {
            for slot in &active.slots {
                if let Some(hash) = slot.hash.as_deref() {
                    pinned.insert(hash.to_owned());
                }
            }
        }
        if matches!(self.screen, Screen::PoolEditor(_) | Screen::CollectionEditor(_)) {
            for hash in &self.library_hits {
                pinned.insert(hash.clone());
            }
            for pick in &self.kamerton_picks {
                if !pick.md5.is_empty() {
                    pinned.insert(pick.md5.clone());
                }
            }
        }
        pinned
    }

    pub fn covers(&self) -> Vec<(String, Option<PathBuf>, Option<u64>, bool)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let songs = self.songs.as_deref();
        let push_hash = |hash: &str,
                         set: Option<u64>,
                         hi: bool,
                         seen: &mut HashSet<String>,
                         out: &mut Vec<(String, Option<PathBuf>, Option<u64>, bool)>| {
            if seen.insert(hash.to_owned()) {
                let path = songs
                    .and_then(|s| s.get(hash))
                    .and_then(|m| m.background.clone());
                out.push((hash.to_owned(), path, set, hi));
            }
        };
        if let Some(active) = self.active_id().and_then(|id| self.pool(id)) {
            for slot in &active.slots {
                if let Some(hash) = slot.hash.as_deref() {
                    push_hash(hash, slot.set, true, &mut seen, &mut out);
                }
            }
            if matches!(self.screen, Screen::PoolEditor(_) | Screen::CollectionEditor(_)) {
                for hash in &self.library_hits {
                    let set = songs.and_then(|s| s.get(hash)).and_then(|m| m.set_id);
                    push_hash(hash, set, false, &mut seen, &mut out);
                }
                for pick in &self.kamerton_picks {
                    if !pick.md5.is_empty() {
                        push_hash(&pick.md5, pick.set, false, &mut seen, &mut out);
                    }
                }
            }
            return out;
        }
        match self.tab {
            Tab::Mine => {
                for pool in self.list.iter().filter(|p| !p.collection) {
                    for slot in pool.slots.iter().filter(|s| s.hash.is_some()).take(8) {
                        if let Some(hash) = slot.hash.as_deref() {
                            push_hash(hash, slot.set, false, &mut seen, &mut out);
                        }
                    }
                }
            }
            Tab::Catalogue => {
                for pub_item in self.publications.iter().filter(|p| p.kind == "pool") {
                    if let Some(slots) = pub_item.content.get("slots").and_then(|v| v.as_array()) {
                        for slot in slots.iter().take(8) {
                            if let Some(hash) = slot.get("hash").and_then(|v| v.as_str()) {
                                let set = slot.get("set").and_then(|v| v.as_u64());
                                push_hash(hash, set, false, &mut seen, &mut out);
                            }
                        }
                    }
                }
            }
            Tab::Collections => match self.collection_tab {
                CollectionTab::Mine => {
                    for pool in self.list.iter().filter(|p| p.collection) {
                        for slot in pool.slots.iter().filter(|s| s.hash.is_some()).take(4) {
                            if let Some(hash) = slot.hash.as_deref() {
                                push_hash(hash, slot.set, false, &mut seen, &mut out);
                            }
                        }
                    }
                    for gc in &self.game_collections {
                        if let Some(hash) = gc.hashes.first() {
                            push_hash(hash, None, false, &mut seen, &mut out);
                        }
                    }
                }
                CollectionTab::Published => {
                    for pub_item in self.publications.iter().filter(|p| p.kind == "collection") {
                        if let Some(hash) = pub_item
                            .content
                            .get("hashes")
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.first())
                            .and_then(|v| v.as_str())
                        {
                            push_hash(hash, None, false, &mut seen, &mut out);
                        }
                    }
                }
            },
        }
        out
    }

    pub fn handle_escape(&mut self) -> bool {
        if self.publish_modal.take().is_some() {
            return true;
        }
        if self.confirm.take().is_some() {
            return true;
        }
        if self.menu_open.take().is_some() {
            return true;
        }
        if self.rainbow_open {
            self.rainbow_open = false;
            return true;
        }
        if self.custom_drawer_open {
            self.custom_drawer_open = false;
            return true;
        }
        if self.detail_share_open {
            self.detail_share_open = false;
            return true;
        }
        if matches!(self.screen, Screen::PoolEditor(_) | Screen::CollectionEditor(_))
            && self.editor_panel != EditorPanel::Add
        {
            self.editor_panel = EditorPanel::Add;
            return true;
        }
        match self.screen.clone() {
            Screen::PoolEditor(id) => {
                self.screen = Screen::PoolDetail(id);
                true
            }
            Screen::CollectionEditor(id) => {
                self.screen = Screen::CollectionDetail(id);
                true
            }
            Screen::PoolDetail(_) | Screen::CollectionDetail(_) => {
                self.screen = Screen::Shelf;
                true
            }
            Screen::Shelf => false,
        }
    }

    fn refresh_library_hits(&mut self) {
        let Some(songs) = &self.songs else {
            self.library_hits.clear();
            return;
        };
        let is_collection = matches!(self.screen, Screen::CollectionEditor(_));
        let q = self.add_search.trim().to_lowercase();
        if q.is_empty() {
            let mut active_hashes: HashSet<String> = HashSet::new();
            let mut active_sets: HashSet<u64> = HashSet::new();
            let mut active_folders: HashSet<PathBuf> = HashSet::new();
            if let Some(pool) = self.active_id().and_then(|id| self.pool(id)) {
                for slot in &pool.slots {
                    if let Some(h) = slot.hash.as_deref() {
                        active_hashes.insert(h.to_owned());
                        if let Some(set_id) = slot.set {
                            active_sets.insert(set_id);
                        }
                        if let Some(m) = songs.get(h) {
                            if let Some(set_id) = m.set_id {
                                active_sets.insert(set_id);
                            }
                            active_folders.insert(m.folder());
                        }
                    }
                }
            }
            // Pick one random difficulty per unique beatmapset/folder so random hits stay diverse.
            #[derive(PartialEq, Eq, Hash)]
            enum SetKey {
                Id(u64),
                Folder(PathBuf),
            }
            let seed = self.library_seed;
            let mut per_set: HashMap<SetKey, (u64, &str)> = HashMap::new();
            for (h, m) in songs.iter() {
                if !is_collection && m.mode != 0 {
                    continue;
                }
                if active_hashes.contains(h) {
                    continue;
                }
                if let Some(set_id) = m.set_id {
                    if active_sets.contains(&set_id) {
                        continue;
                    }
                }
                let folder = m.folder();
                if active_folders.contains(&folder) {
                    continue;
                }
                let key = match m.set_id {
                    Some(id) => SetKey::Id(id),
                    None => SetKey::Folder(folder),
                };
                let score = mix_hash(h, seed);
                match per_set.get_mut(&key) {
                    Some(best) if score < best.0 => *best = (score, h.as_str()),
                    None => {
                        per_set.insert(key, (score, h.as_str()));
                    }
                    _ => {}
                }
            }
            let mut picked: Vec<(u64, &str)> = per_set.into_values().collect();
            picked.sort_unstable_by_key(|&(rank, _)| rank);
            self.library_hits = picked.into_iter().take(28).map(|(_, h)| h.to_owned()).collect();
            return;
        }

        let mut matched: Vec<(&str, &str, &str)> = songs
            .iter()
            .filter(|(_, m)| {
                (is_collection || m.mode == 0)
                    && (m.title.to_lowercase().contains(&q)
                        || m.artist.to_lowercase().contains(&q)
                        || m.version.to_lowercase().contains(&q))
            })
            .map(|(h, m)| (h.as_str(), m.title.as_str(), m.version.as_str()))
            .collect();
        matched.sort_by(|a, b| a.1.cmp(b.1).then_with(|| a.2.cmp(b.2)));
        self.library_hits = matched.into_iter().take(32).map(|(h, _, _)| h.to_owned()).collect();
    }

    pub fn build_kamerton_request(&self) -> Option<bot::KamertonRequest> {
        let id = self.active_id()?;
        let pool = self.pool(id)?;
        if pool.collection {
            return None;
        }
        let mod_code = self.add_mod.code().to_owned();
        let same_mod_count = pool
            .slots
            .iter()
            .filter(|s| s.category.is_empty() && s.mods == self.add_mod)
            .count();
        let slot_index = if self.add_mod == Mod::Tb {
            None
        } else {
            Some(same_mod_count + 1)
        };

        let non_tb_stars: Vec<f64> = pool
            .slots
            .iter()
            .filter(|s| s.mods != Mod::Tb)
            .filter_map(|s| s.measure.map(|m| m.stars))
            .filter(|sr| sr.is_finite() && *sr >= 0.5)
            .collect();
        let star_pool = if !non_tb_stars.is_empty() {
            non_tb_stars
        } else {
            pool.slots
                .iter()
                .filter_map(|s| s.measure.map(|m| m.stars))
                .filter(|sr| sr.is_finite() && *sr >= 0.5)
                .collect()
        };
        let target_stars = if star_pool.is_empty() {
            None
        } else {
            let avg = star_pool.iter().sum::<f64>() / star_pool.len() as f64;
            Some((avg * 100.0).round() / 100.0)
        };

        let existing_slots: Vec<String> = (0..pool.slots.len())
            .map(|idx| style::slot_badge_label(pool, idx))
            .collect();
        let mut exclude_hashes = Vec::new();
        let mut exclude_sets = Vec::new();
        let mut mappers = Vec::new();
        let songs = self.songs.as_deref();
        for slot in &pool.slots {
            if let Some(h) = slot.hash.as_deref() {
                exclude_hashes.push(h.to_owned());
                if let Some(set_id) = slot.set.or_else(|| songs.and_then(|s| s.get(h)).and_then(|m| m.set_id)) {
                    if !exclude_sets.contains(&set_id) {
                        exclude_sets.push(set_id);
                    }
                }
                if let Some(mapper) = self.mappers.get(h) {
                    if !mapper.name.is_empty() {
                        mappers.push(mapper.name.clone());
                    }
                }
            }
        }

        Some(bot::KamertonRequest {
            mod_code,
            slot: self.kamerton_chosen_slot.clone(),
            slot_index,
            target_stars,
            existing_slots,
            exclude_hashes,
            exclude_sets,
            mappers,
            seed: self.kamerton_seed,
            limit: 12,
        })
    }

    fn request_kamerton(&mut self) -> Vec<Effect> {
        self.kamerton_seed = advance_seed(self.kamerton_seed);
        let Some(req) = self.build_kamerton_request() else {
            return Vec::new();
        };
        self.kamerton_serial = self.kamerton_serial.wrapping_add(1);
        self.kamerton_busy = true;
        self.kamerton_error = None;
        vec![Effect::AskKamerton(self.kamerton_serial, req)]
    }

    fn hydrate_and_measure(&mut self, id: &str) -> Vec<Effect> {
        let Some(songs) = self.songs.clone() else {
            return Vec::new();
        };
        let mut effects = Vec::new();
        let mut seen = HashSet::new();
        let mut measured_hits = Vec::new();
        if let Some(pool) = self.pool_mut(id) {
            for (idx, slot) in pool.slots.iter_mut().enumerate() {
                let Some(hash) = slot.hash.clone() else {
                    continue;
                };
                if let Some(map) = songs.get(&hash) {
                    if slot.title.is_empty() {
                        slot.title = map.title.clone();
                        slot.artist = map.artist.clone();
                        slot.version = map.version.clone();
                        slot.set = map.set_id;
                    }
                    if slot.measure.is_none() {
                        measured_hits.push((idx, hash, slot.mods, map));
                    }
                }
            }
        }
        for (idx, hash, mods, map) in measured_hits {
            if let Some(m) = self.measures.get(&hash, mods).and_then(|r| r.as_ref().ok().copied()) {
                if let Some(pool) = self.pool_mut(id) {
                    if let Some(slot) = pool.slots.get_mut(idx) {
                        slot.measure = Some(m);
                    }
                }
            } else if seen.insert((hash.clone(), mods)) {
                effects.push(Effect::Measure(hash, map.clone(), mods));
            }
        }
        effects
    }

    fn backdrop_effect(&self, id: &str) -> Option<Effect> {
        if self.backdrops.contains_key(id) {
            return None;
        }
        let backdrop = self.pool(id)?.backdrop.as_ref()?;
        match &backdrop.from {
            pools::BackdropFrom::File(path) => {
                Some(Effect::LoadBackdrop(id.to_owned(), path.clone()))
            }
            pools::BackdropFrom::Map(hash) => {
                let path = self.songs.as_ref()?.get(hash)?.background.clone()?;
                Some(Effect::LoadBackdrop(id.to_owned(), path))
            }
        }
    }

    pub fn is_in_game(&self, pool: &Pool) -> bool {
        self.synced_ids.contains(&pool.id)
            || pool.saved.as_ref().is_some_and(|s| s.collected)
            || self.game_collections.iter().any(|c| c.name == pool.name)
    }

    pub fn server_withdraw_target(&self, pool: &Pool) -> Option<(String, String)> {
        let kind = if pool.collection { "collection" } else { "pool" }.to_owned();
        if let Some(pub_id) = pool.id.strip_prefix("pub-") {
            let found = self.publications.iter().find(|p| p.id == pub_id && p.mine)?;
            let key = if found.local_id.is_empty() {
                found.id.clone()
            } else {
                found.local_id.clone()
            };
            return Some((kind, key));
        }
        if let Some(found) = self.publications.iter().find(|p| {
            p.mine
                && p.kind == kind
                && (p.local_id == pool.id
                    || pool.saved.as_ref().is_some_and(|s| s.id == p.id))
        }) {
            let key = if found.local_id.is_empty() {
                found.id.clone()
            } else {
                found.local_id.clone()
            };
            return Some((kind, key));
        }
        if pool.published_revision > 0 {
            return Some((kind, pool.id.clone()));
        }
        None
    }

    fn push_undo(&mut self, id: &str) {
        if let Some(pool) = self.pool(id) {
            self.undo.push(pool.slots.clone());
            if self.undo.len() > 24 {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
    }

    fn clear_editor_history(&mut self) {
        self.undo.clear();
        self.redo.clear();
        self.editor_panel = EditorPanel::Add;
        self.source_tab = SourceTab::Library;
        self.library_seed = advance_seed(self.library_seed);
        self.kamerton_picks.clear();
        self.kamerton_slot.clear();
        self.kamerton_chosen_slot = None;
        self.kamerton_target_sr = None;
        self.kamerton_busy = false;
        self.kamerton_error = None;
        self.custom_drawer_open = false;
        self.rainbow_open = false;
        self.menu_open = None;
        self.detail_share_open = false;
    }

    fn pool_from_publication(pub_item: &bot::Publication, now: i64) -> Option<Pool> {
        if pub_item.kind == "collection" {
            let name = pub_item
                .content
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or(&pub_item.name);
            let mut pool = Pool::new(Frame::Free, name, now);
            pool.collection = true;
            pool.saved = Some(pools::Saved {
                id: pub_item.id.clone(),
                code: pub_item.code.clone(),
                revision: pub_item.revision,
                publisher: String::new(),
                collected: false,
                visibility: if pub_item.visibility.is_empty() { "public".to_owned() } else { pub_item.visibility.clone() },
                publish_at: pub_item.publish_at.clone(),
                category: pub_item.category.clone(),
                tags: pub_item.tags.clone(),
                avg_stars: pub_item.avg_stars,
            });
            if let Some(hashes) = pub_item.content.get("hashes").and_then(|v| v.as_array()) {
                for h in hashes.iter().filter_map(|v| v.as_str()) {
                    if h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()) {
                        let mut slot = Slot::empty(Mod::Nm);
                        slot.hash = Some(h.to_ascii_lowercase());
                        pool.slots.push(slot);
                    }
                }
            }
            return Some(pool);
        }
        let bytes = serde_json::to_vec(&pub_item.content).ok()?;
        let mut pool = pool_share::from_file(&bytes, now).ok()?;
        pool.saved = Some(pools::Saved {
            id: pub_item.id.clone(),
            code: pub_item.code.clone(),
            revision: pub_item.revision,
            publisher: String::new(),
            collected: false,
            visibility: if pub_item.visibility.is_empty() { "public".to_owned() } else { pub_item.visibility.clone() },
            publish_at: pub_item.publish_at.clone(),
            category: pub_item.category.clone(),
            tags: pub_item.tags.clone(),
            avg_stars: pub_item.avg_stars,
        });
        Some(pool)
    }

    fn ensure_publication_opened(&mut self, pub_id: &str, now: i64) -> Option<String> {
        if let Some(existing) = self
            .list
            .iter()
            .find(|p| p.id == pub_id || p.saved.as_ref().is_some_and(|s| s.id == pub_id))
        {
            return Some(existing.id.clone());
        }
        let pub_item = self.publications.iter().find(|p| p.id == pub_id)?.clone();
        let mut pool = Self::pool_from_publication(&pub_item, now)?;
        if !self.list.iter().any(|p| p.id == pool.id) {
            pool.id = format!("pub-{}", pub_item.id);
            let id = pool.id.clone();
            self.list.push(pool);
            return Some(id);
        }
        Some(pool.id)
    }

    fn add_slot_hash(&mut self, id: &str, hash: String, title: String, artist: String, version: String, set: Option<u64>, mods: Mod, category: String, colour: Option<[u8; 3]>, now: i64) -> Vec<Effect> {
        self.push_undo(id);
        let mut effects = Vec::new();
        let measure_map = self.songs.as_ref().and_then(|s| s.get(&hash)).cloned();
        let measure = self.measures.get(&hash, mods).and_then(|r| r.as_ref().ok().copied());
        if let Some(pool) = self.pool_mut(id) {
            let mut slot = Slot::empty(mods);
            slot.hash = Some(hash.clone());
            slot.category = category;
            slot.colour = colour;
            slot.title = title;
            slot.artist = artist;
            slot.version = version;
            slot.set = set;
            slot.measure = measure;
            pool.slots.push(slot);
            pool.changed_at = now;
            if !pool.id.starts_with("pub-") {
                effects.push(Effect::SavePool(pool.clone()));
            }
            self.dirty_ids.insert(id.to_owned());
        }
        if let Some(map) = measure_map {
            if self.measures.get(&hash, mods).is_none() {
                effects.push(Effect::Measure(hash, map, mods));
            }
        }
        effects
    }

    fn write_game_effect(&self, id: &str, force: bool) -> Option<Effect> {
        let pool = self.pool(id)?;
        let hashes: Vec<String> = pool
            .slots
            .iter()
            .filter_map(|s| s.hash.clone())
            .filter(|h| h.len() == 32 && h.bytes().all(|b| b.is_ascii_hexdigit()))
            .collect();
        if hashes.is_empty() {
            return None;
        }
        Some(Effect::Collect {
            id: pool.id.clone(),
            name: pool.name.clone(),
            hashes,
            force,
        })
    }

    pub fn update(&mut self, msg: Message, now: i64) -> Vec<Effect> {
        match msg {
            Message::Tab(tab) => {
                self.tab = tab;
                self.menu_open = None;
                Vec::new()
            }
            Message::CollectionTab(tab) => {
                self.collection_tab = tab;
                self.menu_open = None;
                Vec::new()
            }
            Message::Search(text) => {
                self.search = text;
                self.code_lookup_error = None;
                Vec::new()
            }
            Message::CatalogueCategory(cat) => {
                self.catalogue_category = if self.catalogue_category == cat {
                    String::new()
                } else {
                    cat
                };
                Vec::new()
            }
            Message::LookupCode(code) => {
                let Some(clean) = style::looks_like_pool_code(&code) else {
                    return Vec::new();
                };
                if let Some(found) = self
                    .publications
                    .iter()
                    .find(|p| p.code.eq_ignore_ascii_case(&clean))
                    .cloned()
                {
                    let is_col = found.kind == "collection";
                    let msg = if is_col {
                        Message::OpenCollection(found.id)
                    } else {
                        Message::OpenPool(found.id)
                    };
                    return self.update(msg, now);
                }
                if self.code_lookup_busy {
                    return Vec::new();
                }
                self.code_lookup_busy = true;
                self.code_lookup_error = None;
                vec![Effect::LookupCode(clean)]
            }
            Message::CodeFound(_code, result) => {
                self.code_lookup_busy = false;
                match result {
                    Ok(publication) => {
                        self.code_lookup_error = None;
                        let is_col = publication.kind == "collection";
                        let pub_id = publication.id.clone();
                        self.publications.retain(|p| p.id != pub_id);
                        self.publications.push(publication);
                        if !is_col {
                            self.rebuild_pub_previews();
                        }
                        let msg = if is_col {
                            Message::OpenCollection(pub_id)
                        } else {
                            Message::OpenPool(pub_id)
                        };
                        self.update(msg, now)
                    }
                    Err(why) => {
                        self.code_lookup_error = Some(why);
                        Vec::new()
                    }
                }
            }
            Message::OpenPool(id) => {
                if let Some(real_id) = self.ensure_publication_opened(&id, now) {
                    self.clear_editor_history();
                    self.screen = Screen::PoolDetail(real_id.clone());
                    let mut effects = self.hydrate_and_measure(&real_id);
                    if let Some(eff) = self.backdrop_effect(&real_id) {
                        effects.push(eff);
                    }
                    if let Some(eff) = self.mappers_effect(&real_id) {
                        effects.push(eff);
                    }
                    return effects;
                }
                Vec::new()
            }
            Message::OpenPoolEditor(id) => {
                self.clear_editor_history();
                self.screen = Screen::PoolEditor(id.clone());
                self.refresh_library_hits();
                let mut effects = self.hydrate_and_measure(&id);
                if let Some(eff) = self.backdrop_effect(&id) {
                    effects.push(eff);
                }
                effects
            }
            Message::OpenCollection(id) => {
                if let Some(real_id) = self.ensure_publication_opened(&id, now) {
                    self.clear_editor_history();
                    self.screen = Screen::CollectionDetail(real_id.clone());
                    let mut effects = self.hydrate_and_measure(&real_id);
                    if let Some(eff) = self.backdrop_effect(&real_id) {
                        effects.push(eff);
                    }
                    return effects;
                }
                Vec::new()
            }
            Message::OpenCollectionEditor(id) => {
                self.clear_editor_history();
                self.screen = Screen::CollectionEditor(id.clone());
                self.refresh_library_hits();
                let mut effects = self.hydrate_and_measure(&id);
                if let Some(eff) = self.backdrop_effect(&id) {
                    effects.push(eff);
                }
                effects
            }
            Message::OpenGameCollection(index) => {
                let Some(col) = self.game_collections.get(index).cloned() else {
                    return Vec::new();
                };
                if let Some(existing) = self
                    .list
                    .iter()
                    .find(|p| p.collection && !p.id.starts_with("pub-") && p.name == col.name)
                {
                    let id = existing.id.clone();
                    self.synced_ids.insert(id.clone());
                    self.clear_editor_history();
                    self.screen = Screen::CollectionDetail(id.clone());
                    let mut effects = self.hydrate_and_measure(&id);
                    if let Some(eff) = self.backdrop_effect(&id) {
                        effects.push(eff);
                    }
                    return effects;
                }
                let mut pool = Pool::new(Frame::Free, &col.name, now);
                pool.collection = true;
                for hash in &col.hashes {
                    let mut slot = Slot::empty(Mod::Nm);
                    if let Some(map) = self.songs.as_ref().and_then(|s| s.get(hash)) {
                        slot.fill(hash, map);
                    } else {
                        slot.hash = Some(hash.clone());
                    }
                    pool.slots.push(slot);
                }
                let id = pool.id.clone();
                self.synced_ids.insert(id.clone());
                self.list.insert(0, pool.clone());
                self.clear_editor_history();
                self.screen = Screen::CollectionDetail(id.clone());
                let mut effects = vec![Effect::SavePool(pool)];
                effects.extend(self.hydrate_and_measure(&id));
                effects
            }
            Message::NewPool => {
                let mut pool = Pool::new(Frame::Free, "Новый пул", now);
                pool.collection = false;
                let id = pool.id.clone();
                self.list.insert(0, pool.clone());
                self.tab = Tab::Mine;
                self.clear_editor_history();
                self.screen = Screen::PoolEditor(id);
                self.refresh_library_hits();
                vec![Effect::SavePool(pool)]
            }
            Message::NewCollection => {
                let mut pool = Pool::new(Frame::Free, "Новая коллекция", now);
                pool.collection = true;
                let id = pool.id.clone();
                self.list.insert(0, pool.clone());
                self.tab = Tab::Collections;
                self.collection_tab = CollectionTab::Mine;
                self.clear_editor_history();
                self.screen = Screen::CollectionEditor(id);
                self.refresh_library_hits();
                vec![Effect::SavePool(pool)]
            }
            Message::PoolFromCollection(id) => {
                let Some(src) = self.pool(&id).cloned() else {
                    return Vec::new();
                };
                let mut pool = Pool::new(Frame::Free, &src.name, now);
                pool.collection = false;
                pool.slots = src
                    .slots
                    .into_iter()
                    .map(|mut s| {
                        s.mods = Mod::Nm;
                        s.category.clear();
                        s.colour = None;
                        s
                    })
                    .collect();
                let new_id = pool.id.clone();
                self.list.insert(0, pool.clone());
                self.clear_editor_history();
                self.screen = Screen::PoolEditor(new_id);
                vec![Effect::SavePool(pool)]
            }
            Message::BackToShelf => {
                self.menu_open = None;
                self.detail_share_open = false;
                self.screen = Screen::Shelf;
                Vec::new()
            }
            Message::BackToDetail => {
                self.menu_open = None;
                self.custom_drawer_open = false;
                self.rainbow_open = false;
                self.screen = match self.screen.clone() {
                    Screen::PoolEditor(id) => Screen::PoolDetail(id),
                    Screen::CollectionEditor(id) => Screen::CollectionDetail(id),
                    other => other,
                };
                self.refresh_detail_mappers().into_iter().collect()
            }
            Message::ToggleMenu(key) => {
                self.detail_share_open = false;
                self.menu_open = if self.menu_open.as_deref() == Some(key.as_str()) {
                    None
                } else {
                    Some(key)
                };
                Vec::new()
            }
            Message::CloseMenu => {
                self.menu_open = None;
                self.detail_share_open = false;
                Vec::new()
            }
            Message::ToggleDetailShare(open) => {
                self.detail_share_open = open;
                Vec::new()
            }
            Message::SavePublication(pub_id) => {
                let Some(pub_item) = self.publications.iter().find(|p| p.id == pub_id).cloned() else {
                    return Vec::new();
                };
                let already_saved = self
                    .list
                    .iter()
                    .any(|p| !p.id.starts_with("pub-") && p.saved.as_ref().is_some_and(|s| s.id == pub_id));
                if already_saved {
                    return Vec::new();
                }
                if let Some(pool) = Self::pool_from_publication(&pub_item, now) {
                    let temp_id = format!("pub-{pub_id}");
                    self.list.retain(|p| p.id != temp_id);
                    let real_id = pool.id.clone();
                    match &self.screen {
                        Screen::PoolDetail(cur) if cur == &temp_id => {
                            self.screen = Screen::PoolDetail(real_id.clone());
                        }
                        Screen::CollectionDetail(cur) if cur == &temp_id => {
                            self.screen = Screen::CollectionDetail(real_id.clone());
                        }
                        _ => {}
                    }
                    self.list.insert(0, pool.clone());
                    let mut effects = vec![Effect::SavePool(pool), Effect::Say("pools-saved-btn")];
                    effects.extend(self.hydrate_and_measure(&real_id));
                    if let Some(eff) = self.refresh_detail_mappers() {
                        effects.push(eff);
                    }
                    return effects;
                }
                Vec::new()
            }
            Message::ForkPool(id) => {
                let Some(src) = self.pool(&id).cloned() else {
                    return Vec::new();
                };
                let mut copy = Pool::new(src.frame, &format!("{} (копия)", src.name), now);
                copy.collection = src.collection;
                copy.slots = src.slots;
                copy.categories = src.categories;
                copy.category_order = src.category_order;
                copy.authors = src.authors;
                copy.backdrop = src.backdrop;
                let new_id = copy.id.clone();
                self.list.insert(0, copy.clone());
                self.clear_editor_history();
                self.screen = if copy.collection {
                    Screen::CollectionEditor(new_id)
                } else {
                    Screen::PoolEditor(new_id)
                };
                vec![Effect::SavePool(copy)]
            }
            Message::CopyCode(code) => {
                self.menu_open = None;
                self.detail_share_open = false;
                vec![Effect::Copy(code, "pools-toast-code-copied")]
            }
            Message::CopyList(id) => {
                self.menu_open = None;
                self.detail_share_open = false;
                let Some(pool) = self.pool(&id) else {
                    return Vec::new();
                };
                vec![Effect::Copy(style::pool_list_text(pool), "pools-toast-copied")]
            }
            Message::ExportPng(id) => {
                self.menu_open = None;
                self.detail_share_open = false;
                let Some(pool) = self.pool(&id).cloned() else {
                    return Vec::new();
                };
                vec![Effect::SavePng(pool)]
            }
            Message::ExportFile(id) => {
                self.menu_open = None;
                self.detail_share_open = false;
                let Some(pool) = self.pool(&id) else {
                    return Vec::new();
                };
                let name = format!("{}.pool", pool.name.replace('/', "_"));
                vec![Effect::SaveFile(name, pool_share::to_file(pool))]
            }
            Message::Publish(id) => {
                if self.publishing {
                    return Vec::new();
                }
                let Some(pool) = self.pool(&id).cloned() else {
                    return Vec::new();
                };
                if pool.slots.is_empty() {
                    return vec![Effect::Say("pools-toast-empty-publish")];
                }
                self.publishing = true;
                vec![Effect::Publish(pool)]
            }
            Message::OpenPublishModal(id) => {
                self.menu_open = None;
                self.detail_share_open = false;
                let Some(pool) = self.pool(&id) else {
                    return Vec::new();
                };
                if pool.slots.is_empty() {
                    return vec![Effect::Say("pools-toast-empty-publish")];
                }
                self.publish_modal = Some(publish_modal::Draft::from_pool(pool));
                Vec::new()
            }
            Message::ClosePublishModal => {
                self.publish_modal = None;
                Vec::new()
            }
            Message::PublishVisibility(private) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.private = private;
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishScheduleMode(scheduled) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.scheduled = scheduled;
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishDate(val) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.date_input = val.chars().take(16).collect();
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishTime(val) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.time_input = val.chars().take(8).collect();
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishSchedulePreset(preset) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.apply_preset(preset);
                }
                Vec::new()
            }
            Message::PublishCategory(cat) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.category = if draft.category == cat { String::new() } else { cat };
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishToggleTag(tag) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.toggle_tag(&tag);
                }
                Vec::new()
            }
            Message::PublishTagInput(val) => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.tag_input = val.chars().take(24).collect();
                    draft.error = None;
                }
                Vec::new()
            }
            Message::PublishTagAdd => {
                if let Some(draft) = &mut self.publish_modal {
                    draft.add_custom_tag();
                }
                Vec::new()
            }
            Message::PublishSubmit => {
                if self.publishing {
                    return Vec::new();
                }
                let Some(mut draft) = self.publish_modal.clone() else {
                    return Vec::new();
                };
                if !draft.tag_input.trim().is_empty() {
                    draft.add_custom_tag();
                }
                let publish_at = if draft.scheduled {
                    match publish_modal::parse_schedule_utc(&draft.date_input, &draft.time_input) {
                        Ok(iso) => Some(iso),
                        Err(err_key) => {
                            draft.error = Some(err_key);
                            self.publish_modal = Some(draft);
                            return Vec::new();
                        }
                    }
                } else {
                    None
                };
                let Some(pool) = self.pool(&draft.pool_id).cloned() else {
                    self.publish_modal = None;
                    return Vec::new();
                };
                if pool.slots.is_empty() {
                    self.publish_modal = None;
                    return vec![Effect::Say("pools-toast-empty-publish")];
                }
                let options = bot::PublishOptions {
                    visibility: if draft.private { "private".to_owned() } else { "public".to_owned() },
                    publish_at,
                    category: draft.category.clone(),
                    tags: draft.tags.clone(),
                };
                self.publish_modal = Some(draft);
                self.publishing = true;
                vec![Effect::PublishWith(pool, options)]
            }
            Message::WithdrawPool(id) => {
                if self.publishing {
                    return Vec::new();
                }
                let Some(pool) = self.pool(&id).cloned() else {
                    return Vec::new();
                };
                self.publish_modal = None;
                self.menu_open = None;
                let (kind, key) = self.server_withdraw_target(&pool).unwrap_or_else(|| {
                    (
                        if pool.collection { "collection" } else { "pool" }.to_owned(),
                        pool.id.clone(),
                    )
                });
                self.confirm = Some(PendingConfirm::WithdrawServer {
                    id: pool.id,
                    kind,
                    key,
                    is_collection: pool.collection,
                });
                Vec::new()
            }
            Message::Rename(name) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let saved = self.pool_mut(&id).map(|pool| {
                    pool.name = name;
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    self.dirty_ids.insert(id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::SetPanel(panel) => {
                self.menu_open = None;
                self.custom_drawer_open = false;
                self.rainbow_open = false;
                self.editor_panel = panel;
                Vec::new()
            }
            Message::SelectSlot(index) => {
                self.custom_drawer_open = false;
                self.rainbow_open = false;
                self.editor_panel = if self.editor_panel == EditorPanel::Slot(index) {
                    EditorPanel::Add
                } else {
                    EditorPanel::Slot(index)
                };
                Vec::new()
            }
            Message::SourceTab(tab) => {
                self.source_tab = tab;
                self.link_error = None;
                if tab == SourceTab::Kamerton && self.kamerton_picks.is_empty() && !self.kamerton_busy {
                    return self.request_kamerton();
                }
                Vec::new()
            }
            Message::AddSearch(text) => {
                self.add_search = text;
                self.refresh_library_hits();
                Vec::new()
            }
            Message::ShuffleLibrary => {
                self.library_seed = advance_seed(self.library_seed);
                self.refresh_library_hits();
                Vec::new()
            }
            Message::FetchKamerton => self.request_kamerton(),
            Message::SetKamertonSlot(slot) => {
                self.kamerton_chosen_slot = Some(slot);
                self.request_kamerton()
            }
            Message::KamertonLoaded(serial, result) => {
                if serial != self.kamerton_serial {
                    return Vec::new();
                }
                self.kamerton_busy = false;
                match result {
                    Ok(reply) => {
                        self.kamerton_slot = reply.slot;
                        self.kamerton_target_sr = reply.target_stars;
                        self.kamerton_picks = reply.items;
                        self.kamerton_error = None;
                    }
                    Err(why) => {
                        self.kamerton_error = Some(why);
                    }
                }
                Vec::new()
            }
            Message::AddKamertonPick(index) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                if index >= self.kamerton_picks.len() {
                    return Vec::new();
                }
                let pick = self.kamerton_picks.remove(index);
                if pick.md5.is_empty() {
                    return Vec::new();
                }
                if self
                    .pool(&id)
                    .is_some_and(|p| p.slots.iter().any(|s| s.hash.as_deref() == Some(pick.md5.as_str())))
                {
                    return vec![Effect::Say("pools-toast-already-in")];
                }
                let colour = if !self.add_category.is_empty() {
                    self.pool(&id).and_then(|p| p.categories.get(&self.add_category).copied())
                } else {
                    None
                };
                let (mods, cat) = (self.add_mod, self.add_category.clone());
                let mut effects = self.add_slot_hash(
                    &id,
                    pick.md5.clone(),
                    pick.title,
                    pick.artist,
                    pick.version,
                    pick.set,
                    mods,
                    cat,
                    colour,
                    now,
                );
                if self.songs.as_ref().is_none_or(|s| !s.contains_key(&pick.md5)) {
                    self.enqueue_download(pick.md5, &mut effects);
                }
                effects
            }
            Message::SetAddMod(mods, category) => {
                let mod_changed = self.add_mod != mods;
                self.add_mod = mods;
                self.add_category = category;
                if mod_changed {
                    self.kamerton_chosen_slot = None;
                    if self.source_tab == SourceTab::Kamerton {
                        return self.request_kamerton();
                    }
                }
                Vec::new()
            }
            Message::AddFromLibrary(hash) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let Some(map) = self.songs.as_ref().and_then(|s| s.get(&hash)).cloned() else {
                    return Vec::new();
                };
                let is_col = self.pool(&id).is_some_and(|p| p.collection);
                if is_col
                    && self
                        .pool(&id)
                        .is_some_and(|p| p.slots.iter().any(|s| s.hash.as_deref() == Some(hash.as_str())))
                {
                    return vec![Effect::Say("pools-toast-already-in")];
                }
                let (mods, cat, colour) = if is_col {
                    (Mod::Nm, String::new(), None)
                } else {
                    let colour = if !self.add_category.is_empty() {
                        self.pool(&id).and_then(|p| p.categories.get(&self.add_category).copied())
                    } else {
                        None
                    };
                    (self.add_mod, self.add_category.clone(), colour)
                };
                if self.add_search.trim().is_empty() {
                    let added_set = map.set_id;
                    let added_folder = map.folder();
                    let songs = self.songs.as_deref();
                    self.library_hits.retain(|h| {
                        if h == &hash {
                            return false;
                        }
                        if let Some(m) = songs.and_then(|s| s.get(h)) {
                            if added_set.is_some() && m.set_id == added_set {
                                return false;
                            }
                            if m.folder() == added_folder {
                                return false;
                            }
                        }
                        true
                    });
                }
                self.add_slot_hash(&id, hash, map.title, map.artist, map.version, map.set_id, mods, cat, colour, now)
            }
            Message::AddFromCollection(index) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let Some(col) = self.game_collections.get(index).cloned() else {
                    return Vec::new();
                };
                let is_col = self.pool(&id).is_some_and(|p| p.collection);
                let (mods, cat, colour) = if is_col {
                    (Mod::Nm, String::new(), None)
                } else {
                    let colour = if !self.add_category.is_empty() {
                        self.pool(&id).and_then(|p| p.categories.get(&self.add_category).copied())
                    } else {
                        None
                    };
                    (self.add_mod, self.add_category.clone(), colour)
                };
                let mut existing: HashSet<String> = self
                    .pool(&id)
                    .map(|p| p.slots.iter().filter_map(|s| s.hash.clone()).collect())
                    .unwrap_or_default();
                let to_add: Vec<String> = col
                    .hashes
                    .into_iter()
                    .filter(|h| existing.insert(h.clone()))
                    .take(200)
                    .collect();
                if to_add.is_empty() {
                    return vec![Effect::Say("pools-toast-already-in")];
                }
                self.push_undo(&id);
                let songs = self.songs.clone();
                let mut prepared = Vec::with_capacity(to_add.len());
                let mut effects = Vec::new();
                let mut seen_measure = HashSet::new();
                for hash in to_add {
                    let map = songs.as_ref().and_then(|s| s.get(&hash)).cloned();
                    let measure = self.measures.get(&hash, mods).and_then(|r| r.as_ref().ok().copied());
                    if measure.is_none() {
                        if let Some(m) = map.clone() {
                            if seen_measure.insert(hash.clone()) {
                                effects.push(Effect::Measure(hash.clone(), m, mods));
                            }
                        }
                    }
                    prepared.push((hash, map, measure));
                }
                let saved = self.pool_mut(&id).map(|pool| {
                    for (hash, map, measure) in prepared {
                        let mut slot = Slot::empty(mods);
                        if let Some(m) = map {
                            slot.fill(&hash, &m);
                        } else {
                            slot.hash = Some(hash);
                        }
                        slot.mods = mods;
                        slot.category = cat.clone();
                        slot.colour = colour;
                        slot.measure = measure;
                        pool.slots.push(slot);
                    }
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    self.dirty_ids.insert(id);
                    if !pool.id.starts_with("pub-") {
                        effects.push(Effect::SavePool(pool));
                    }
                }
                effects
            }
            Message::LinkInput(text) => {
                self.link_input = text;
                self.link_error = None;
                Vec::new()
            }
            Message::LinkSubmit => {
                match pool_links::parse(&self.link_input) {
                    Ok(target) => {
                        self.link_serial = self.link_serial.wrapping_add(1);
                        self.link_busy = true;
                        self.link_found = None;
                        self.link_error = None;
                        vec![Effect::ResolveLink(self.link_serial, target)]
                    }
                    Err(_) => {
                        self.link_error = Some("pools-link-bad".to_owned());
                        Vec::new()
                    }
                }
            }
            Message::LinkResolved(serial, result) => {
                if serial != self.link_serial {
                    return Vec::new();
                }
                self.link_busy = false;
                match result {
                    Ok(found) => {
                        self.link_found = Some(found);
                        self.link_error = None;
                    }
                    Err(_) => {
                        self.link_error = Some("pools-link-not-found".to_owned());
                    }
                }
                Vec::new()
            }
            Message::AddDifficulty(index) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let Some(found) = self.link_found.clone() else {
                    return Vec::new();
                };
                let Some(diff) = found.difficulties.get(index).cloned() else {
                    return Vec::new();
                };
                let is_col = self.pool(&id).is_some_and(|p| p.collection);
                if is_col
                    && self
                        .pool(&id)
                        .is_some_and(|p| p.slots.iter().any(|s| s.hash.as_deref() == Some(diff.hash.as_str())))
                {
                    return vec![Effect::Say("pools-toast-already-in")];
                }
                let (mods, cat, colour) = if is_col {
                    (Mod::Nm, String::new(), None)
                } else {
                    let colour = if !self.add_category.is_empty() {
                        self.pool(&id).and_then(|p| p.categories.get(&self.add_category).copied())
                    } else {
                        None
                    };
                    (self.add_mod, self.add_category.clone(), colour)
                };
                let mut effects = self.add_slot_hash(
                    &id,
                    diff.hash.clone(),
                    found.title,
                    found.artist,
                    diff.version,
                    Some(found.set),
                    mods,
                    cat,
                    colour,
                    now,
                );
                if self.songs.as_ref().is_none_or(|s| !s.contains_key(&diff.hash)) {
                    let stop = Arc::new(AtomicBool::new(false));
                    self.downloads.insert(diff.hash.clone(), DownloadAnim::start(Instant::now()));
                    effects.push(Effect::FetchMap(diff.hash, stop));
                }
                effects
            }
            Message::SlotMod(index, mods, category) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                self.push_undo(&id);
                let mut effects = Vec::new();
                let updated = self.pool_mut(&id).and_then(|pool| {
                    let cat_rgb = if !category.is_empty() {
                        pool.categories.get(&category).copied()
                    } else {
                        None
                    };
                    let slot = pool.slots.get_mut(index)?;
                    slot.mods = mods;
                    slot.category = category;
                    slot.colour = cat_rgb;
                    slot.measure = None;
                    let hash = slot.hash.clone();
                    pool.changed_at = now;
                    Some((pool.clone(), hash))
                });
                if let Some((pool, hash)) = updated {
                    self.dirty_ids.insert(id);
                    if let Some(hash) = hash {
                        if let Some(map) = self.songs.as_ref().and_then(|s| s.get(&hash)).cloned() {
                            effects.push(Effect::Measure(hash, map, mods));
                        }
                    }
                    effects.push(Effect::SavePool(pool));
                }
                effects
            }
            Message::SlotNote(index, note) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let saved = self.pool_mut(&id).and_then(|pool| {
                    let slot = pool.slots.get_mut(index)?;
                    slot.note = note;
                    pool.changed_at = now;
                    Some(pool.clone())
                });
                if let Some(pool) = saved {
                    self.dirty_ids.insert(id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::MoveSlot(index, delta) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let target = index as isize + delta;
                if target < 0 {
                    return Vec::new();
                }
                let target = target as usize;
                let len = self.pool(&id).map_or(0, |p| p.slots.len());
                if target >= len {
                    return Vec::new();
                }
                self.push_undo(&id);
                let saved = self.pool_mut(&id).map(|pool| {
                    let moved = pool.slots.remove(index);
                    pool.slots.insert(target, moved);
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    self.editor_panel = EditorPanel::Slot(target);
                    self.dirty_ids.insert(id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::DragMove(from, before) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let len = self.pool(&id).map_or(0, |p| p.slots.len());
                if from >= len {
                    return Vec::new();
                }
                let target = match before {
                    Some(b) if b > from => (b - 1).min(len - 1),
                    Some(b) => b.min(len - 1),
                    None => len - 1,
                };
                if target == from {
                    return Vec::new();
                }
                self.push_undo(&id);
                let mut effects = Vec::new();
                let saved = self.pool_mut(&id).map(|pool| {
                    let (target_mod, target_cat, target_colour) = (
                        pool.slots[target].mods,
                        pool.slots[target].category.clone(),
                        pool.slots[target].colour,
                    );
                    let mut moved = pool.slots.remove(from);
                    let mut remeasure = None;
                    // In a pool editor, dragging a map onto another adopts the target's slot mod/category.
                    if !pool.collection {
                        let mod_changed = moved.mods != target_mod;
                        moved.mods = target_mod;
                        moved.category = target_cat;
                        moved.colour = target_colour;
                        if mod_changed {
                            moved.measure = None;
                            remeasure = moved.hash.clone().map(|h| (h, target_mod));
                        }
                    }
                    pool.slots.insert(target, moved);
                    pool.changed_at = now;
                    (pool.clone(), remeasure)
                });
                if let Some((pool, remeasure)) = saved {
                    self.editor_panel = EditorPanel::Slot(target);
                    self.dirty_ids.insert(id.clone());
                    if let Some((hash, mods)) = remeasure {
                        if let Some(m) = self.measures.get(&hash, mods).and_then(|r| r.as_ref().ok().copied()) {
                            if let Some(p) = self.pool_mut(&id) {
                                if let Some(slot) = p.slots.get_mut(target) {
                                    slot.measure = Some(m);
                                }
                            }
                        } else if let Some(map) = self.songs.as_ref().and_then(|s| s.get(&hash)).cloned() {
                            effects.push(Effect::Measure(hash, map, mods));
                        }
                    }
                    effects.push(Effect::SavePool(pool));
                }
                effects
            }
            Message::RemoveSlot(index) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                self.push_undo(&id);
                let saved = self.pool_mut(&id).and_then(|pool| {
                    if index < pool.slots.len() {
                        pool.slots.remove(index);
                        pool.changed_at = now;
                        Some(pool.clone())
                    } else {
                        None
                    }
                });
                if let Some(pool) = saved {
                    self.editor_panel = EditorPanel::Add;
                    self.dirty_ids.insert(id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::ToggleCustomDrawer => {
                self.custom_drawer_open = !self.custom_drawer_open;
                if !self.custom_drawer_open {
                    self.rainbow_open = false;
                }
                Vec::new()
            }
            Message::NewCatCode(raw) => {
                self.new_cat_code = style::sanitize_category(&raw);
                Vec::new()
            }
            Message::PickPresetColor(rgb) => {
                self.new_cat_rgb = rgb;
                let (h, s, v) = style::rgb_to_hsv(rgb);
                self.custom_hue = h;
                self.custom_sat = s;
                self.custom_val = v;
                self.hex_draft = style::rgb_to_hex(rgb);
                Vec::new()
            }
            Message::ToggleRainbowPicker => {
                self.rainbow_open = !self.rainbow_open;
                Vec::new()
            }
            Message::PickColorField(sat, val) => {
                self.custom_sat = sat.clamp(0.0, 1.0);
                self.custom_val = val.clamp(0.0, 1.0);
                self.new_cat_rgb = style::hsv_to_rgb(self.custom_hue, self.custom_sat, self.custom_val);
                self.hex_draft = style::rgb_to_hex(self.new_cat_rgb);
                Vec::new()
            }
            Message::PickHue(hue) => {
                self.custom_hue = hue.clamp(0.0, 359.0);
                self.new_cat_rgb = style::hsv_to_rgb(self.custom_hue, self.custom_sat, self.custom_val);
                self.hex_draft = style::rgb_to_hex(self.new_cat_rgb);
                Vec::new()
            }
            Message::HexDraft(raw) => {
                let cleaned: String = raw
                    .chars()
                    .filter(|c| *c == '#' || c.is_ascii_hexdigit())
                    .map(|c| c.to_ascii_uppercase())
                    .take(7)
                    .collect();
                self.hex_draft = cleaned;
                if let Some(rgb) = style::parse_hex(&self.hex_draft) {
                    self.new_cat_rgb = rgb;
                    let (h, s, v) = style::rgb_to_hsv(rgb);
                    self.custom_hue = h;
                    self.custom_sat = s;
                    self.custom_val = v;
                }
                Vec::new()
            }
            Message::AddCustomCategory => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let code = style::sanitize_category(&self.new_cat_code);
                if code.is_empty() {
                    return Vec::new();
                }
                if style::is_base_code(&code) {
                    return vec![Effect::Say("pools-toast-custom-exists")];
                }
                let rgb = self.new_cat_rgb;
                let mut effects = Vec::new();
                let target_slot = match self.editor_panel {
                    EditorPanel::Slot(idx) => Some(idx),
                    _ => None,
                };
                if target_slot.is_some() {
                    self.push_undo(&id);
                }
                let outcome = self.pool_mut(&id).map(|pool| {
                    if pool.categories.contains_key(&code) {
                        return Err("pools-toast-custom-exists");
                    }
                    if style::custom_category_codes(pool).len() >= MAX_CUSTOM_CATEGORIES {
                        return Err("pools-toast-custom-limit");
                    }
                    pool.categories.insert(code.clone(), rgb);
                    if !pool.category_order.contains(&code) {
                        pool.category_order.push(code.clone());
                    }
                    let assigned_slot = if let Some(idx) = target_slot {
                        if let Some(slot) = pool.slots.get_mut(idx) {
                            slot.category = code.clone();
                            slot.colour = Some(rgb);
                            true
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    pool.changed_at = now;
                    Ok((pool.clone(), assigned_slot))
                });
                match outcome {
                    Some(Err(key)) => return vec![Effect::Say(key)],
                    Some(Ok((pool, assigned_slot))) => {
                        if !assigned_slot {
                            self.add_category = code;
                        }
                        self.new_cat_code.clear();
                        self.custom_drawer_open = false;
                        self.rainbow_open = false;
                        self.dirty_ids.insert(id);
                        effects.push(Effect::SavePool(pool));
                    }
                    None => {}
                }
                effects
            }
            Message::RemoveCustomCategory(code) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                if style::is_base_code(&code) {
                    return Vec::new();
                }
                let used = self
                    .pool(&id)
                    .is_some_and(|p| p.slots.iter().any(|s| s.category == code));
                if used {
                    self.push_undo(&id);
                }
                let saved = self.pool_mut(&id).map(|pool| {
                    pool.categories.remove(&code);
                    pool.category_order.retain(|c| c != &code);
                    for slot in &mut pool.slots {
                        if slot.category == code {
                            slot.category.clear();
                            slot.colour = None;
                        }
                    }
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    if self.add_category == code {
                        self.add_category.clear();
                    }
                    self.dirty_ids.insert(id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::SetBackdropAuto => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let saved = self.pool_mut(&id).map(|pool| {
                    pool.backdrop = None;
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    self.backdrops.remove(&id);
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::SetBackdropMap(hash) => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let mut effects = Vec::new();
                let path = self
                    .songs
                    .as_ref()
                    .and_then(|s| s.get(&hash))
                    .and_then(|m| m.background.clone());
                if let Some(pool) = self.pool_mut(&id) {
                    pool.backdrop = Some(pools::Backdrop::of(pools::BackdropFrom::Map(hash.clone())));
                    pool.changed_at = now;
                    effects.push(Effect::SavePool(pool.clone()));
                }
                self.backdrops.remove(&id);
                if let Some(path) = path {
                    effects.push(Effect::LoadBackdrop(id, path));
                }
                effects
            }
            Message::PickBackdropFile => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                vec![Effect::PickBackdrop(id)]
            }
            Message::BackdropPicked(id, Some(path)) => {
                let saved = self.pool_mut(&id).map(|pool| {
                    pool.backdrop = Some(pools::Backdrop::of(pools::BackdropFrom::File(path.clone())));
                    pool.changed_at = now;
                    pool.clone()
                });
                if let Some(pool) = saved {
                    self.backdrops.remove(&id);
                    return vec![Effect::SavePool(pool), Effect::LoadBackdrop(id, path)];
                }
                Vec::new()
            }
            Message::BackdropPicked(_, None) => Vec::new(),
            Message::BackdropLoaded(key, handle) => {
                let pool_id = key.split(':').next().unwrap_or(&key).to_owned();
                if let Some(h) = handle {
                    self.backdrops.insert(pool_id, h);
                }
                Vec::new()
            }
            Message::Undo => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let Some(prev) = self.undo.pop() else {
                    return Vec::new();
                };
                let saved = self.pool_mut(&id).map(|pool| {
                    let old_slots = std::mem::replace(&mut pool.slots, prev);
                    pool.changed_at = now;
                    (pool.clone(), old_slots)
                });
                if let Some((pool, old_slots)) = saved {
                    self.redo.push(old_slots);
                    self.editor_panel = EditorPanel::Add;
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::Redo => {
                let Some(id) = self.active_id().map(str::to_owned) else {
                    return Vec::new();
                };
                let Some(next) = self.redo.pop() else {
                    return Vec::new();
                };
                let saved = self.pool_mut(&id).map(|pool| {
                    let old_slots = std::mem::replace(&mut pool.slots, next);
                    pool.changed_at = now;
                    (pool.clone(), old_slots)
                });
                if let Some((pool, old_slots)) = saved {
                    self.undo.push(old_slots);
                    self.editor_panel = EditorPanel::Add;
                    return vec![Effect::SavePool(pool)];
                }
                Vec::new()
            }
            Message::DownloadMap(hash) => {
                let mut effects = Vec::new();
                self.enqueue_download(hash, &mut effects);
                effects
            }
            Message::DownloadAll(id) => {
                let Some(pool) = self.pool(&id) else {
                    return Vec::new();
                };
                let hashes: Vec<String> = pool.slots.iter().filter_map(|s| s.hash.clone()).collect();
                let mut effects = Vec::new();
                for hash in hashes {
                    if self.songs.as_deref().is_some_and(|m| m.contains_key(&hash)) {
                        continue;
                    }
                    self.enqueue_download(hash, &mut effects);
                }
                effects
            }
            Message::FetchStep(hash, step) => {
                match step {
                    crate::maps::Step::Looking => {
                        let anim = self.downloads.entry(hash).or_insert_with(|| DownloadAnim::start(Instant::now()));
                        anim.target = anim.target.max(0.16);
                        Vec::new()
                    }
                    crate::maps::Step::Found(_) => {
                        let anim = self.downloads.entry(hash).or_insert_with(|| DownloadAnim::start(Instant::now()));
                        anim.target = anim.target.max(0.24);
                        Vec::new()
                    }
                    crate::maps::Step::Downloading { done, total, .. } => {
                        let anim = self.downloads.entry(hash).or_insert_with(|| DownloadAnim::start(Instant::now()));
                        let p = match total {
                            Some(tot) if tot > 0 => 0.24 + 0.64 * (done as f32 / tot as f32).clamp(0.0, 1.0),
                            _ => 0.24 + 0.58 * (1.0 - (-(done as f32) / 6_000_000.0).exp()),
                        };
                        anim.target = anim.target.max(p);
                        Vec::new()
                    }
                    crate::maps::Step::Unpacking => {
                        let anim = self.downloads.entry(hash).or_insert_with(|| DownloadAnim::start(Instant::now()));
                        anim.target = anim.target.max(0.91);
                        Vec::new()
                    }
                    crate::maps::Step::Checking => {
                        let anim = self.downloads.entry(hash).or_insert_with(|| DownloadAnim::start(Instant::now()));
                        anim.target = anim.target.max(0.96);
                        Vec::new()
                    }
                    crate::maps::Step::Done(map) => {
                        let now_inst = Instant::now();
                        let anim = self.downloads.entry(hash.clone()).or_insert_with(|| DownloadAnim::start(now_inst));
                        anim.target = 1.0;
                        anim.finished = Some(now_inst);
                        if let Some(songs) = self.songs.as_mut() {
                            Arc::make_mut(songs).insert(hash.clone(), map.clone());
                        }
                        self.refresh_library_hits();
                        let mut effects = Vec::new();
                        let mut seen_measure = HashSet::new();
                        for pool in &mut self.list {
                            let mut changed = false;
                            for slot in pool.slots.iter_mut().filter(|s| s.hash.as_deref() == Some(hash.as_str())) {
                                if slot.title.is_empty() {
                                    slot.title = map.title.clone();
                                    slot.artist = map.artist.clone();
                                    slot.version = map.version.clone();
                                    slot.set = map.set_id;
                                    changed = true;
                                }
                                if seen_measure.insert(slot.mods) {
                                    effects.push(Effect::Measure(hash.clone(), map.clone(), slot.mods));
                                }
                            }
                            if changed && !pool.id.starts_with("pub-") {
                                pool.changed_at = now;
                                effects.push(Effect::SavePool(pool.clone()));
                            }
                        }
                        if !self.mappers.contains_key(&hash) {
                            effects.push(Effect::LoadMappers(vec![(hash.clone(), Some(map.file.clone()), map.set_id)]));
                        }
                        self.fetch_stops.remove(&hash);
                        self.drain_download_queue(&mut effects);
                        effects
                    }
                    crate::maps::Step::Nowhere | crate::maps::Step::Failed(_) => {
                        self.downloads.remove(&hash);
                        self.fetch_stops.remove(&hash);
                        let mut effects = vec![Effect::Say("pools-toast-download-failed")];
                        self.drain_download_queue(&mut effects);
                        effects
                    }
                    crate::maps::Step::Stopped => {
                        self.downloads.remove(&hash);
                        self.fetch_stops.remove(&hash);
                        let mut effects = Vec::new();
                        self.drain_download_queue(&mut effects);
                        effects
                    }
                }
            }
            Message::RequestWriteGame(id) => {
                self.menu_open = None;
                self.write_game_effect(&id, false).into_iter().collect()
            }
            Message::RequestRemoveGame(id) => {
                self.menu_open = None;
                let Some(name) = self.pool(&id).map(|p| p.name.clone()) else {
                    return Vec::new();
                };
                let Some(col) = self
                    .game_collections
                    .iter()
                    .find(|c| c.name == name)
                    .cloned()
                else {
                    return Vec::new();
                };
                vec![Effect::Uncollect {
                    id,
                    collection: col,
                    force: false,
                }]
            }
            Message::AskDeletePool(id) => {
                self.menu_open = None;
                self.confirm = Some(PendingConfirm::DeletePool {
                    id,
                    also_osu: false,
                    also_server: false,
                });
                Vec::new()
            }
            Message::AskDeleteCollection(id) => {
                self.menu_open = None;
                self.confirm = Some(PendingConfirm::DeleteCollection {
                    id,
                    also_osu: false,
                    also_server: false,
                });
                Vec::new()
            }
            Message::AskWithdrawServer {
                id,
                kind,
                key,
                is_collection,
            } => {
                self.menu_open = None;
                self.publish_modal = None;
                self.confirm = Some(PendingConfirm::WithdrawServer {
                    id,
                    kind,
                    key,
                    is_collection,
                });
                Vec::new()
            }
            Message::ConfirmToggleAlsoOsu(on) => {
                match &mut self.confirm {
                    Some(PendingConfirm::DeletePool { also_osu, .. })
                    | Some(PendingConfirm::DeleteCollection { also_osu, .. }) => {
                        *also_osu = on;
                    }
                    _ => {}
                }
                Vec::new()
            }
            Message::ConfirmToggleAlsoServer(on) => {
                match &mut self.confirm {
                    Some(PendingConfirm::DeletePool { also_server, .. })
                    | Some(PendingConfirm::DeleteCollection { also_server, .. }) => {
                        *also_server = on;
                    }
                    _ => {}
                }
                Vec::new()
            }
            Message::ConfirmCancel => {
                self.confirm = None;
                Vec::new()
            }
            Message::ConfirmAccept => {
                let Some(pending) = self.confirm.take() else {
                    return Vec::new();
                };
                match pending {
                    PendingConfirm::GameAdd { id, .. } => {
                        self.write_game_effect(&id, true).into_iter().collect()
                    }
                    PendingConfirm::GameRemove { id } => {
                        let Some(name) = self.pool(&id).map(|p| p.name.clone()) else {
                            return Vec::new();
                        };
                        let Some(col) = self
                            .game_collections
                            .iter()
                            .find(|c| c.name == name)
                            .cloned()
                        else {
                            return Vec::new();
                        };
                        vec![Effect::Uncollect {
                            id,
                            collection: col,
                            force: true,
                        }]
                    }
                    PendingConfirm::WithdrawServer { id, kind, key, .. } => {
                        vec![Effect::Withdraw { id, kind, key }]
                    }
                    PendingConfirm::DeletePool {
                        id,
                        also_osu,
                        also_server,
                    }
                    | PendingConfirm::DeleteCollection {
                        id,
                        also_osu,
                        also_server,
                    } => {
                        let mut effects = Vec::new();
                        if also_server {
                            if let Some(pool) = self.pool(&id) {
                                if let Some((kind, key)) = self.server_withdraw_target(pool) {
                                    effects.push(Effect::Withdraw {
                                        id: id.clone(),
                                        kind,
                                        key,
                                    });
                                }
                            }
                        }
                        if also_osu {
                            if let Some(name) = self.pool(&id).map(|p| p.name.clone()) {
                                if let Some(col) = self
                                    .game_collections
                                    .iter()
                                    .find(|c| c.name == name)
                                    .cloned()
                                {
                                    effects.push(Effect::Uncollect {
                                        id: id.clone(),
                                        collection: col,
                                        force: false,
                                    });
                                }
                            }
                        }
                        self.list.retain(|p| p.id != id);
                        self.backdrops.remove(&id);
                        self.dirty_ids.remove(&id);
                        self.synced_ids.remove(&id);
                        self.screen = Screen::Shelf;
                        effects.push(Effect::DeletePoolFile(id));
                        effects.push(Effect::Say("pools-toast-deleted"));
                        effects
                    }
                }
            }
            Message::CollectResult(id, result) => match result {
                Ok(_) => {
                    self.synced_ids.insert(id.clone());
                    self.dirty_ids.remove(&id);
                    if let Some(pool) = self.pool_mut(&id) {
                        if let Some(saved) = &mut pool.saved {
                            saved.collected = true;
                        }
                    }
                    vec![Effect::LoadCollections, Effect::Say("pools-toast-osu-written")]
                }
                Err(code) if code == "running" => {
                    let is_collection = self.pool(&id).is_some_and(|p| p.collection);
                    let is_update = self
                        .pool(&id)
                        .is_some_and(|p| self.is_in_game(p));
                    self.confirm = Some(PendingConfirm::GameAdd {
                        id,
                        is_collection,
                        is_update,
                    });
                    Vec::new()
                }
                Err(code) if code == "none" => vec![Effect::Say("pools-toast-osu-missing")],
                Err(_) => vec![Effect::Say("pools-toast-osu-failed")],
            },
            Message::UncollectResult(id, result) => match result {
                Ok(_) => {
                    self.synced_ids.remove(&id);
                    if let Some(pool) = self.pool_mut(&id) {
                        if let Some(saved) = &mut pool.saved {
                            saved.collected = false;
                        }
                    }
                    vec![Effect::LoadCollections, Effect::Say("pools-toast-osu-removed")]
                }
                Err(code) if code == "running" => {
                    self.confirm = Some(PendingConfirm::GameRemove { id });
                    Vec::new()
                }
                Err(_) => vec![Effect::Say("pools-toast-osu-failed")],
            },
            Message::SongsLoaded(songs) => {
                self.songs = Some(songs.clone());
                self.refresh_library_hits();
                for pool in &mut self.list {
                    for slot in &mut pool.slots {
                        if slot.title.is_empty() {
                            if let Some(hash) = slot.hash.as_deref() {
                                if let Some(map) = songs.get(hash) {
                                    slot.title = map.title.clone();
                                    slot.artist = map.artist.clone();
                                    slot.version = map.version.clone();
                                    slot.set = map.set_id;
                                }
                            }
                        }
                    }
                }
                let mut effects = Vec::new();
                if let Some(id) = self.active_id().map(str::to_owned) {
                    effects.extend(self.hydrate_and_measure(&id));
                    if let Some(eff) = self.backdrop_effect(&id) {
                        effects.push(eff);
                    }
                    if matches!(self.screen, Screen::PoolDetail(_)) {
                        if let Some(eff) = self.mappers_effect(&id) {
                            effects.push(eff);
                        }
                    }
                }
                for pool in &self.list {
                    if let Some(eff) = self.backdrop_effect(&pool.id) {
                        effects.push(eff);
                    }
                }
                effects.extend(self.measure_unmeasured_pools());
                effects
            }
            Message::MappersLoaded(found) => {
                self.mappers.extend(found);
                Vec::new()
            }
            Message::CollectionsLoaded(collections) => {
                self.game_collections = collections;
                Vec::new()
            }
            Message::CatalogueLoaded(is_collections, result) => {
                if is_collections {
                    self.catalogue_loading_cols = false;
                } else {
                    self.catalogue_loading_pools = false;
                }
                match result {
                    Ok(items) => {
                        let kind = if is_collections { "collection" } else { "pool" };
                        if is_collections {
                            self.catalogue_error_cols = None;
                        } else {
                            self.catalogue_error_pools = None;
                        }
                        self.publications.retain(|p| p.kind != kind);
                        self.publications.extend(items);
                        // Keep local metadata synced for our own publications
                        for pub_item in self.publications.iter().filter(|p| p.mine && p.kind == kind) {
                            if let Some(local) = self.list.iter_mut().find(|p| {
                                !p.id.starts_with("pub-")
                                    && (p.id == pub_item.local_id
                                        || p.saved.as_ref().is_some_and(|s| s.id == pub_item.id))
                            }) {
                                local.published_revision = pub_item.revision;
                                let saved = local.saved.get_or_insert_with(|| pools::Saved {
                                    id: pub_item.id.clone(),
                                    code: pub_item.code.clone(),
                                    revision: pub_item.revision,
                                    publisher: String::new(),
                                    collected: false,
                                    visibility: "public".to_owned(),
                                    publish_at: None,
                                    category: String::new(),
                                    tags: Vec::new(),
                                    avg_stars: pub_item.avg_stars,
                                });
                                saved.id = pub_item.id.clone();
                                saved.code = pub_item.code.clone();
                                saved.revision = pub_item.revision;
                                saved.visibility = if pub_item.visibility.is_empty() {
                                    "public".to_owned()
                                } else {
                                    pub_item.visibility.clone()
                                };
                                saved.publish_at = pub_item.publish_at.clone();
                                saved.category = pub_item.category.clone();
                                saved.tags = pub_item.tags.clone();
                                if pub_item.avg_stars.is_some() {
                                    saved.avg_stars = pub_item.avg_stars;
                                }
                            }
                        }
                        if !is_collections {
                            self.rebuild_pub_previews();
                            return self.measure_unmeasured_pools();
                        }
                    }
                    Err(why) => {
                        if is_collections {
                            self.catalogue_error_cols = Some(why);
                        } else {
                            self.catalogue_error_pools = Some(why);
                        }
                    }
                }
                Vec::new()
            }
            Message::RefreshCatalogue(collections) => {
                if collections {
                    self.catalogue_loading_cols = true;
                    self.catalogue_error_cols = None;
                } else {
                    self.catalogue_loading_pools = true;
                    self.catalogue_error_pools = None;
                }
                vec![Effect::LoadCatalogue { collections }]
            }
            Message::Published(id, result) => {
                self.publishing = false;
                match result {
                    Ok(publication) => {
                        self.publish_modal = None;
                        let is_sched = publication.scheduled;
                        if let Some(pool) = self.pool_mut(&id) {
                            pool.published_revision = publication.revision;
                            let saved = pool.saved.get_or_insert_with(|| pools::Saved {
                                id: publication.id.clone(),
                                code: publication.code.clone(),
                                revision: publication.revision,
                                publisher: String::new(),
                                collected: false,
                                visibility: "public".to_owned(),
                                publish_at: None,
                                category: String::new(),
                                tags: Vec::new(),
                                avg_stars: publication.avg_stars,
                            });
                            saved.id = publication.id.clone();
                            saved.code = publication.code.clone();
                            saved.revision = publication.revision;
                            saved.visibility = if publication.visibility.is_empty() {
                                "public".to_owned()
                            } else {
                                publication.visibility.clone()
                            };
                            saved.publish_at = publication.publish_at.clone();
                            saved.category = publication.category.clone();
                            saved.tags = publication.tags.clone();
                            if publication.avg_stars.is_some() {
                                saved.avg_stars = publication.avg_stars;
                            }
                            let saved_pool = pool.clone();
                            self.publications.retain(|p| p.id != publication.id);
                            self.publications.push(publication);
                            self.rebuild_pub_previews();
                            let toast = if is_sched {
                                "pools-toast-scheduled"
                            } else {
                                "pools-toast-published"
                            };
                            return vec![Effect::SavePool(saved_pool), Effect::Say(toast)];
                        }
                        Vec::new()
                    }
                    Err(_) => vec![Effect::Say("pools-toast-publish-failed")],
                }
            }
            Message::Withdrawn(id, result) => {
                if result.is_ok() {
                    let pub_id = id.strip_prefix("pub-").unwrap_or(&id).to_owned();
                    let saved_pub_id = self
                        .pool(&id)
                        .and_then(|p| p.saved.as_ref().map(|s| s.id.clone()));
                    self.publications.retain(|p| {
                        p.local_id != id
                            && p.id != id
                            && p.id != pub_id
                            && p.local_id != pub_id
                            && saved_pub_id.as_deref() != Some(p.id.as_str())
                    });
                    self.rebuild_pub_previews();
                    let mut effects = Vec::new();
                    if id.starts_with("pub-") {
                        self.list.retain(|p| p.id != id);
                        if self.active_id() == Some(id.as_str()) {
                            self.screen = Screen::Shelf;
                        }
                    }
                    let local_target = self
                        .list
                        .iter()
                        .position(|p| {
                            !p.id.starts_with("pub-")
                                && (p.id == id
                                    || p.saved.as_ref().is_some_and(|s| s.id == pub_id))
                        });
                    if let Some(pos) = local_target {
                        let pool = &mut self.list[pos];
                        pool.published_revision = 0;
                        pool.saved = None;
                        effects.push(Effect::SavePool(pool.clone()));
                    }
                    effects.push(Effect::Say("pools-toast-withdrawn"));
                    return effects;
                }
                vec![Effect::Say("pools-toast-withdraw-failed")]
            }
            Message::Measured(hash, mods, result) => {
                self.measures.put(&hash, mods, result.clone());
                if let Ok(measured) = result {
                    for pool in self.list.iter_mut().chain(self.pub_previews.values_mut()) {
                        for slot in &mut pool.slots {
                            if slot.hash.as_deref() == Some(hash.as_str()) && slot.mods == mods {
                                slot.measure = Some(measured);
                            }
                        }
                    }
                }
                Vec::new()
            }
            Message::Saved(result) => match result {
                Ok(Some(_)) => vec![Effect::Say("pools-toast-saved")],
                Err(_) => vec![Effect::Say("pools-toast-save-failed")],
                Ok(None) => Vec::new(),
            },
        }
    }
}

#[derive(Clone, Copy)]
pub struct Authors<'a> {
    pub people: &'a [crate::community::Person],
    pub pool: &'a [crate::community::Person],
    pub pictures: crate::community_screen::Shelf<'a>,
}

impl<'a> Authors<'a> {
    pub fn face<M: 'a>(&self, name: &str, side: f32, k: f32) -> Element<'a, M> {
        let lower = name.to_lowercase();
        let found = self
            .people
            .iter()
            .chain(self.pool.iter())
            .find(|p| p.name.to_lowercase() == lower);
        if let Some(person) = found {
            if !person.avatar.is_empty() {
                if let Some(handle) = self.pictures.get(&person.avatar) {
                    return image(crate::crops::circle(handle))
                        .content_fit(iced::ContentFit::Cover)
                        .width(side)
                        .height(side)
                        .opacity(k)
                        .into();
                }
            }
            if person.osu_id.is_some() {
                return crate::duels_screen::player_face(name, person.osu_id, side);
            }
        }
        crate::duels_screen::person(name, side)
    }

    pub fn row<M: 'a>(
        &self,
        names: &[String],
        side: f32,
        text_size: f32,
        semi: bool,
        color: iced::Color,
        k: f32,
    ) -> Element<'a, M> {
        let font = if semi {
            crate::theme::SANS_SEMI
        } else {
            crate::theme::SANS
        };
        let mut r = iced::widget::row![].spacing(10.0).align_y(iced::Alignment::Center);
        for name in names {
            r = r.push(
                iced::widget::row![
                    self.face(name, side, k),
                    iced::widget::text(name.clone())
                        .font(font)
                        .size(text_size)
                        .wrapping(iced::widget::text::Wrapping::None)
                        .color(color),
                ]
                .spacing(5.0)
                .align_y(iced::Alignment::Center),
            );
        }
        r.into()
    }
}

fn pool_scale(width: f32) -> f32 {
    (width / 1200.0).clamp(1.08, 1.22)
}

pub fn view<'a>(
    state: &'a State,
    words: &'a Words,
    thumbs: &'a HashMap<String, image::Handle>,
    authors: Authors<'a>,
    width: f32,
    _section_t: f32,
) -> Element<'a, Message> {
    let scale = pool_scale(width);
    let logical_width = width / scale;
    let body = match &state.screen {
        Screen::Shelf => shelf::view(state, words, thumbs, authors, logical_width),
        Screen::PoolDetail(id) => detail::view(state, words, thumbs, authors, logical_width, id, false),
        Screen::CollectionDetail(id) => detail::view(state, words, thumbs, authors, logical_width, id, true),
        Screen::PoolEditor(id) => editor::view(state, words, thumbs, authors, logical_width, id, false),
        Screen::CollectionEditor(id) => editor::view(state, words, thumbs, authors, logical_width, id, true),
    };
    let scaled_body: Element<'a, Message> = ui::scaled(body, scale).into();

    if let Some(pending) = &state.confirm {
        let overlay = confirm_view(state, words, pending);
        iced::widget::stack![scaled_body, overlay]
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .into()
    } else if let Some(draft) = &state.publish_modal {
        let overlay = publish_modal::overlay(draft, state.publishing, words);
        iced::widget::stack![scaled_body, overlay]
            .width(iced::Length::Fill)
            .height(iced::Length::Fill)
            .into()
    } else {
        scaled_body
    }
}

fn confirm_view<'a>(
    state: &'a State,
    words: &'a Words,
    pending: &'a PendingConfirm,
) -> Element<'a, Message> {
    use crate::confirm::{self, Tone};
    let spec = match pending {
        PendingConfirm::GameAdd { is_update, .. } => confirm::Spec {
            tone: Tone::Warn,
            title: words.t(if *is_update {
                "pools-confirm-update-title"
            } else {
                "pools-confirm-add-title"
            }),
            body: words.t("pools-confirm-running-body"),
            confirm_label: words.t(if *is_update {
                "pools-confirm-update"
            } else {
                "pools-confirm-add"
            }),
            cancel_label: words.t("pools-confirm-cancel"),
            checkboxes: Vec::new(),
            on_confirm: Message::ConfirmAccept,
            on_cancel: Message::ConfirmCancel,
        },
        PendingConfirm::GameRemove { .. } => confirm::Spec {
            tone: Tone::Warn,
            title: words.t("pools-confirm-remove-title"),
            body: words.t("pools-confirm-running-body"),
            confirm_label: words.t("pools-confirm-delete"),
            cancel_label: words.t("pools-confirm-cancel"),
            checkboxes: Vec::new(),
            on_confirm: Message::ConfirmAccept,
            on_cancel: Message::ConfirmCancel,
        },
        PendingConfirm::WithdrawServer { is_collection, .. } => confirm::Spec {
            tone: Tone::Danger,
            title: words.t(if *is_collection {
                "pools-confirm-withdraw-col"
            } else {
                "pools-confirm-withdraw-pool"
            }),
            body: words.t(if *is_collection {
                "pools-confirm-withdraw-col-body"
            } else {
                "pools-confirm-withdraw-pool-body"
            }),
            confirm_label: words.t("pools-delete-server"),
            cancel_label: words.t("pools-confirm-cancel"),
            checkboxes: Vec::new(),
            on_confirm: Message::ConfirmAccept,
            on_cancel: Message::ConfirmCancel,
        },
        PendingConfirm::DeletePool {
            id,
            also_osu,
            also_server,
        } => {
            let in_game = state.pool(id).is_some_and(|p| state.is_in_game(p));
            let on_server = state
                .pool(id)
                .is_some_and(|p| state.server_withdraw_target(p).is_some());
            let mut checkboxes: Vec<(String, bool, Box<dyn Fn(bool) -> Message + 'a>)> = Vec::new();
            if on_server {
                checkboxes.push((
                    words.t("pools-confirm-also-server"),
                    *also_server,
                    Box::new(Message::ConfirmToggleAlsoServer),
                ));
            }
            if in_game {
                checkboxes.push((
                    words.t("pools-confirm-also-osu"),
                    *also_osu,
                    Box::new(Message::ConfirmToggleAlsoOsu),
                ));
            }
            confirm::Spec {
                tone: Tone::Danger,
                title: words.t("pools-confirm-delete-pool"),
                body: words.t("pools-confirm-delete-pool-body"),
                confirm_label: words.t("pools-confirm-delete"),
                cancel_label: words.t("pools-confirm-cancel"),
                checkboxes,
                on_confirm: Message::ConfirmAccept,
                on_cancel: Message::ConfirmCancel,
            }
        }
        PendingConfirm::DeleteCollection {
            id,
            also_osu,
            also_server,
        } => {
            let in_game = state.pool(id).is_some_and(|p| state.is_in_game(p));
            let on_server = state
                .pool(id)
                .is_some_and(|p| state.server_withdraw_target(p).is_some());
            let mut checkboxes: Vec<(String, bool, Box<dyn Fn(bool) -> Message + 'a>)> = Vec::new();
            if on_server {
                checkboxes.push((
                    words.t("pools-confirm-also-server"),
                    *also_server,
                    Box::new(Message::ConfirmToggleAlsoServer),
                ));
            }
            if in_game {
                checkboxes.push((
                    words.t("pools-confirm-also-osu"),
                    *also_osu,
                    Box::new(Message::ConfirmToggleAlsoOsu),
                ));
            }
            confirm::Spec {
                tone: Tone::Danger,
                title: words.t("pools-confirm-delete-col"),
                body: words.t("pools-confirm-delete-col-body"),
                confirm_label: words.t("pools-confirm-delete"),
                cancel_label: words.t("pools-confirm-cancel"),
                checkboxes,
                on_confirm: Message::ConfirmAccept,
                on_cancel: Message::ConfirmCancel,
            }
        }
    };
    confirm::overlay(spec)
}

fn initial_seed() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0x517C_C1B7_2722_0A95, |d| d.as_nanos() as u64);
    advance_seed(nanos ^ 0x9E37_79B9_7F4A_7C15)
}

fn advance_seed(seed: u64) -> u64 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn mix_hash(hash: &str, seed: u64) -> u64 {
    let mut h = seed ^ 0xCBF2_9CE4_8422_2325;
    for b in hash.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x1000_0000_01B3);
    }
    advance_seed(h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;

    #[test]
    fn custom_categories_sanitize_cap_at_six_and_remove_inline() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-cat-test"));
        state.update(Message::NewPool, 1);
        let id = state.active_id().unwrap().to_owned();

        // Sanitization keeps at most 2 ASCII alphanumerics uppercase.
        state.update(Message::NewCatCode("s-v!9".into()), 1);
        assert_eq!(state.new_cat_code, "SV");

        for code in ["AA", "BB", "CC", "DD", "EE", "FF"] {
            state.update(Message::NewCatCode(code.into()), 1);
            let _ = state.update(Message::AddCustomCategory, 2);
        }
        assert_eq!(style::custom_category_codes(state.pool(&id).unwrap()).len(), 6);

        // 7th custom slot is refused.
        state.update(Message::NewCatCode("GG".into()), 3);
        let effects = state.update(Message::AddCustomCategory, 3);
        assert!(effects.iter().any(|e| matches!(e, Effect::Say("pools-toast-custom-limit"))));
        assert_eq!(style::custom_category_codes(state.pool(&id).unwrap()).len(), 6);

        // Inline removal works without opening any modal.
        let _ = state.update(Message::RemoveCustomCategory("BB".into()), 4);
        assert!(!state.pool(&id).unwrap().categories.contains_key("BB"));
        assert_eq!(style::custom_category_codes(state.pool(&id).unwrap()).len(), 5);
    }

    #[test]
    fn dragging_a_pool_map_onto_another_adopts_target_slot_and_supports_undo() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-drag-test"));
        let mut pool = Pool::new(Frame::Free, "Test", 1);
        let mut s0 = Slot::empty(Mod::Nm);
        s0.hash = Some("a".repeat(32));
        s0.title = "First".into();
        let mut s1 = Slot::empty(Mod::Dt);
        s1.hash = Some("b".repeat(32));
        s1.title = "Second".into();
        pool.slots = vec![s0, s1];
        let id = pool.id.clone();
        state.list.push(pool);
        state.screen = Screen::PoolEditor(id.clone());

        let _ = state.update(Message::DragMove(0, Some(2)), 2);
        let after = state.pool(&id).unwrap();
        assert_eq!(after.slots[1].title, "First");
        assert_eq!(after.slots[1].mods, Mod::Dt);

        let _ = state.update(Message::Undo, 3);
        let undone = state.pool(&id).unwrap();
        assert_eq!(undone.slots[0].title, "First");
        assert_eq!(undone.slots[0].mods, Mod::Nm);
    }

    #[test]
    fn running_game_error_opens_confirmation_and_accept_forces_write() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-confirm-test"));
        let mut pool = Pool::new(Frame::Free, "Warmup", 1);
        pool.collection = true;
        let mut slot = Slot::empty(Mod::Nm);
        slot.hash = Some("c".repeat(32));
        pool.slots.push(slot);
        let id = pool.id.clone();
        state.list.push(pool);

        let _ = state.update(Message::CollectResult(id.clone(), Err("running".into())), 2);
        assert!(matches!(state.confirm, Some(PendingConfirm::GameAdd { is_update: false, .. })));

        let effects = state.update(Message::ConfirmAccept, 3);
        assert!(state.confirm.is_none());
        assert!(effects.iter().any(|e| matches!(e, Effect::Collect { force: true, .. })));
    }

    #[test]
    fn new_copy_exists_in_all_languages_without_em_dash_or_middle_dot() {
        let keys = [
            "pools-unavailable-title",
            "pools-tab-mine",
            "pools-tab-catalogue",
            "pools-tab-collections",
            "pools-col-mine",
            "pools-col-published",
            "pools-download-all",
            "pools-add-osu",
            "pools-update-osu",
            "pools-confirm-add-title",
            "pools-confirm-update-title",
            "pools-confirm-remove-title",
            "pools-confirm-running-body",
            "pools-confirm-delete-pool",
            "pools-confirm-delete-col",
            "pools-custom-placeholder",
            "pools-empty-catalogue",
            "pools-empty-catalogue-sub",
            "pools-empty-mine-sub",
            "pools-empty-cols-sub",
            "pools-empty-cols-pub",
            "pools-empty-cols-pub-sub",
            "pools-empty-search-sub",
            "pools-downloading",
            "pools-publishing",
            "pools-toast-saved",
            "pools-toast-save-failed",
            "pools-toast-publish-failed",
            "pools-toast-empty-publish",
            "pools-toast-osu-failed",
            "pools-toast-download-failed",
            "pools-toast-already-in",
            "pools-library-loading",
            "pools-library-empty",
            "pools-cols-empty-game",
            "pools-source-kamerton",
            "pools-kamerton-more",
            "pools-kamerton-loading",
            "pools-kamerton-empty",
            "pools-kamerton-offline",
            "pools-kamerton-failed",
            "pools-delete-server",
            "pools-confirm-withdraw-pool",
            "pools-confirm-withdraw-col",
            "pools-confirm-withdraw-pool-body",
            "pools-confirm-withdraw-col-body",
            "pools-confirm-also-server",
            "pools-toast-withdraw-failed",
            "pools-kamerton-src-mirror",
            "pools-kamerton-src-osu",
        ];
        for lang in Lang::ALL {
            let words = Words::new(lang);
            for key in keys {
                let value = words.t(key);
                assert!(!value.trim().is_empty(), "{key} is empty in {lang:?}");
                assert_ne!(value, key, "{key} is missing in {lang:?}");
                assert!(!value.contains('—'), "{key} contains em-dash in {lang:?}: {value}");
                assert!(!value.contains('·'), "{key} contains middle-dot in {lang:?}: {value}");
            }
        }
    }

    #[test]
    fn previewing_a_publication_does_not_block_saving_and_replaces_temp_entry() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-pub-save-test"));
        let mut sample = Pool::new(Frame::Free, "Remote", 1);
        let mut slot = Slot::empty(Mod::Nm);
        slot.hash = Some("d".repeat(32));
        sample.slots.push(slot);
        let content: serde_json::Value =
            serde_json::from_slice(&pool_share::to_file(&sample)).unwrap();
        state.publications.push(bot::Publication {
            id: "srv1".into(),
            code: "ABCD1234".into(),
            kind: "pool".into(),
            name: "Remote".into(),
            local_id: "loc1".into(),
            revision: 1,
            mine: false,
            content,
            visibility: "public".into(),
            publish_at: None,
            scheduled: false,
            category: String::new(),
            tags: Vec::new(),
            avg_stars: None,
        });

        let _ = state.update(Message::OpenPool("srv1".into()), 2);
        assert!(matches!(&state.screen, Screen::PoolDetail(id) if id == "pub-srv1"));
        assert!(state.list.iter().any(|p| p.id == "pub-srv1"));

        let effects = state.update(Message::SavePublication("srv1".into()), 3);
        assert!(effects.iter().any(|e| matches!(e, Effect::SavePool(_))));
        assert!(!state.list.iter().any(|p| p.id == "pub-srv1"));
        assert!(matches!(&state.screen, Screen::PoolDetail(id) if id != "pub-srv1"));
    }

    #[test]
    fn handle_escape_unwinds_modal_menu_editor_detail_to_shelf() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-esc-test"));
        state.update(Message::NewPool, 1);
        let id = state.active_id().unwrap().to_owned();
        state.confirm = Some(PendingConfirm::DeletePool {
            id: id.clone(),
            also_osu: false,
            also_server: false,
        });
        assert!(state.handle_escape());
        assert!(state.confirm.is_none());

        state.menu_open = Some("editor-menu".into());
        assert!(state.handle_escape());
        assert!(state.menu_open.is_none());

        state.rainbow_open = true;
        state.custom_drawer_open = true;
        assert!(state.handle_escape());
        assert!(!state.rainbow_open);
        assert!(state.handle_escape());
        assert!(!state.custom_drawer_open);

        state.editor_panel = EditorPanel::Share;
        assert!(state.handle_escape());
        assert_eq!(state.editor_panel, EditorPanel::Add);

        assert!(state.handle_escape());
        assert_eq!(state.screen, Screen::PoolDetail(id));

        assert!(state.handle_escape());
        assert_eq!(state.screen, Screen::Shelf);
        assert!(!state.handle_escape());
    }

    #[test]
    fn smart_random_library_filters_non_std_dedups_sets_and_excludes_active_pool() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-rand-test"));
        let mut pool = Pool::new(Frame::Free, "Cup", 1);
        let mut existing = Slot::empty(Mod::Nm);
        existing.hash = Some("1".repeat(32));
        existing.set = Some(100);
        pool.slots.push(existing);
        let id = pool.id.clone();
        state.list.push(pool);
        state.screen = Screen::PoolEditor(id);

        let mk = |set: u64, mode: u8, ver: &str| Map {
            set_id: Some(set),
            mode,
            file: PathBuf::from(format!("/songs/{set}/{ver}.osu")),
            artist: "Art".into(),
            title: format!("Song {set}"),
            version: ver.into(),
            background: None,
        };
        let mut songs = HashMap::new();
        songs.insert("1".repeat(32), mk(100, 0, "InPool"));
        songs.insert("2".repeat(32), mk(100, 0, "SameSetAsPool"));
        songs.insert("3".repeat(32), mk(200, 1, "TaikoDiff"));
        songs.insert("4".repeat(32), mk(300, 0, "DiffA"));
        songs.insert("5".repeat(32), mk(300, 0, "DiffB"));
        songs.insert("6".repeat(32), mk(400, 0, "OnlyDiff"));
        state.songs = Some(Arc::new(songs));
        state.refresh_library_hits();

        assert_eq!(state.library_hits.len(), 2, "must exclude active set, Taiko, and dedup set 300");
        assert!(!state.library_hits.contains(&"1".repeat(32)));
        assert!(!state.library_hits.contains(&"2".repeat(32)));
        assert!(!state.library_hits.contains(&"3".repeat(32)));
        assert!(state.library_hits.contains(&"6".repeat(32)));
        let set_300_count = state
            .library_hits
            .iter()
            .filter(|h| *h == &"4".repeat(32) || *h == &"5".repeat(32))
            .count();
        assert_eq!(set_300_count, 1);
    }

    #[test]
    fn kamerton_request_reflects_pool_slots_and_average_stars() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-kamerton-test"));
        let mut pool = Pool::new(Frame::Free, "Cup", 1);
        let m = |stars: f64| Measure {
            stars,
            bpm: 180.0,
            length_ms: 140_000,
            ar: 9.3,
            od: 8.5,
            cs: 4.0,
            hp: 5.0,
            max_combo: 800,
            aim: 2.5,
            speed: 2.5,
            reading: 1.0,
            stamina: 1.0,
        };
        let mut s1 = Slot::empty(Mod::Nm);
        s1.hash = Some("a".repeat(32));
        s1.set = Some(501);
        s1.measure = Some(m(6.0));
        let mut s2 = Slot::empty(Mod::Nm);
        s2.hash = Some("b".repeat(32));
        s2.set = Some(502);
        s2.measure = Some(m(6.2));
        let mut tb = Slot::empty(Mod::Tb);
        tb.hash = Some("c".repeat(32));
        tb.set = Some(503);
        tb.measure = Some(m(6.6));
        pool.slots = vec![s1, s2, tb];
        let id = pool.id.clone();
        state.list.push(pool);
        state.screen = Screen::PoolEditor(id);
        state.add_mod = Mod::Nm;

        let req = state.build_kamerton_request().expect("kamerton request");
        assert_eq!(req.mod_code, "NM");
        assert_eq!(req.slot_index, Some(3));
        assert_eq!(req.target_stars, Some(6.1));
        assert_eq!(req.existing_slots, vec!["NM1", "NM2", "TB"]);
        assert_eq!(req.exclude_sets, vec![501, 502, 503]);
    }

    #[test]
    fn withdraw_from_server_confirms_and_cleans_local_and_remote_entries() {
        let mut state = State::new(std::env::temp_dir().join("dossier-pools-withdraw-test"));
        let mut pool = Pool::new(Frame::Free, "Cup", 1);
        let mut s = Slot::empty(Mod::Nm);
        s.hash = Some("e".repeat(32));
        pool.slots.push(s);
        pool.published_revision = 2;
        pool.saved = Some(pools::Saved {
            id: "srv99".into(),
            code: "ZXCV5678".into(),
            revision: 2,
            ..Default::default()
        });
        let local_id = pool.id.clone();
        let content: serde_json::Value =
            serde_json::from_slice(&pool_share::to_file(&pool)).unwrap();
        state.list.push(pool);
        state.publications.push(bot::Publication {
            id: "srv99".into(),
            code: "ZXCV5678".into(),
            kind: "pool".into(),
            name: "Cup".into(),
            local_id: local_id.clone(),
            revision: 2,
            mine: true,
            content,
            visibility: "public".into(),
            publish_at: None,
            scheduled: false,
            category: String::new(),
            tags: Vec::new(),
            avg_stars: Some(6.1),
        });
        state.rebuild_pub_previews();

        // Target resolves to ("pool", local_id)
        let target = state.server_withdraw_target(state.pool(&local_id).unwrap());
        assert_eq!(target, Some(("pool".to_owned(), local_id.clone())));

        // Asking to withdraw opens confirmation; accepting emits Effect::Withdraw
        let _ = state.update(
            Message::AskWithdrawServer {
                id: local_id.clone(),
                kind: "pool".into(),
                key: local_id.clone(),
                is_collection: false,
            },
            2,
        );
        assert!(matches!(state.confirm, Some(PendingConfirm::WithdrawServer { .. })));
        let effects = state.update(Message::ConfirmAccept, 3);
        assert!(effects.iter().any(|e| matches!(
            e,
            Effect::Withdraw { id, kind, key } if id == &local_id && kind == "pool" && key == &local_id
        )));

        // Withdrawn Ok clears publication, preview, and local saved/published state
        let after = state.update(Message::Withdrawn(local_id.clone(), Ok(())), 4);
        assert!(state.publications.is_empty());
        assert!(state.pub_previews.is_empty());
        let p = state.pool(&local_id).unwrap();
        assert_eq!(p.published_revision, 0);
        assert!(p.saved.is_none());
        assert!(after.iter().any(|e| matches!(e, Effect::SavePool(_))));
        assert!(after.iter().any(|e| matches!(e, Effect::Say("pools-toast-withdrawn"))));
    }
}
