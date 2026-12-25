use std::collections::{HashMap, HashSet};

use crate::button::{self, button};
use iced::widget::{column, container, image, mouse_area, row, scrollable, stack, text, text_input, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk::{self, Cell, Desk, Held, Task};
use crate::duels_screen::{bold, player_face, strong, words, ROW};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::workspace;
use crate::theme::{self, ACCENT, FAINT, INK, MUTED};
use crate::ui;

mod occupancy;
mod training;

const TRAINING_WAIT: std::time::Duration = std::time::Duration::from_secs(240);
const HEROES_MOST: usize = 8;
const HERO_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

const GOOD: Color = theme::GRADE_A;
const UNSURE: Color = theme::GRADE_S;
const BAD: Color = iced::color!(0xf38a8a);
const TRUSTED_LEAST: u64 = 10;
const TRUSTED_PRECISION: f64 = 0.90;
const PICKED: Color = Color { a: 0.55, ..ACCENT };
fn selected_fill() -> Color {
    theme::mix_color(Color::from_rgba(0.21, 0.058, 0.072, 0.94), Color { a: 0.94, ..theme::WINTER_ACCENT_TINT }, theme::winter_t())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Queue,
    Label,
    Batches,
    Catalog,
    Model,
    Duels,
    Journal,
    People,
}

impl Tab {
    const ALL: [Tab; 8] = [Tab::Queue, Tab::Label, Tab::Batches, Tab::Catalog, Tab::Model, Tab::Duels, Tab::Journal, Tab::People];

    fn key(self) -> &'static str {
        match self {
            Tab::Queue => "desk-tab-queue",
            Tab::Label => "desk-tab-label",
            Tab::Batches => "desk-tab-batches",
            Tab::Catalog => "desk-tab-catalog",
            Tab::Model => "desk-tab-model",
            Tab::Duels => "desk-tab-duels",
            Tab::Journal => "desk-tab-journal",
            Tab::People => "desk-tab-people",
        }
    }

    fn open(self, roles: &[String]) -> bool {
        match self {
            Tab::Queue | Tab::Label | Tab::Catalog => desk::allows(roles, desk::REVIEWER),
            Tab::Batches => desk::allows(roles, desk::REVIEWER),
            Tab::Model => desk::allows(roles, desk::REVIEWER) || desk::allows(roles, desk::PUBLISHER),
            Tab::Duels => desk::allows(roles, desk::OPERATOR),
            Tab::Journal | Tab::People => !roles.is_empty(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    #[default]
    All,
    Uncertain,
    Feedback,
    Unassigned,
}

impl Filter {
    const ALL: [Filter; 4] = [Filter::All, Filter::Uncertain, Filter::Feedback, Filter::Unassigned];

    fn holds(self, task: &Task) -> bool {
        match self {
            Filter::All => true,
            Filter::Uncertain => task.reason.starts_with("uncertain") || task.reason == "doubted",
            Filter::Feedback => task.reason.starts_with("feedback"),
            Filter::Unassigned => task.kind == "unassigned",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Filter::All => "desk-filter-all",
            Filter::Uncertain => "desk-filter-uncertain",
            Filter::Feedback => "desk-filter-feedback",
            Filter::Unassigned => "desk-filter-unassigned",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    All,
    Maps,
    Labels,
    Model,
    Duels,
    People,
}

impl Kind {
    const ALL: [Kind; 6] = [Kind::All, Kind::Maps, Kind::Labels, Kind::Model, Kind::Duels, Kind::People];

    fn of(action: &str) -> Kind {
        match action {
            "discover" | "discover_result" | "auto_discover" => Kind::Maps,
            "corpus_label" | "add_tournament" | "batch_rename" | "batch_delete" | "batch_exclude" | "batch_include" => Kind::Labels,
            "publish_model" | "rollback_model" | "train_model" | "delete_model" => Kind::Model,
            "cancel" | "manual_finalize" => Kind::Duels,
            "grant" | "revoke" => Kind::People,
            other if other.starts_with("map_") => Kind::Maps,
            _ => Kind::All,
        }
    }

    fn holds(self, action: &str) -> bool {
        self == Kind::All || Kind::of(action) == self
    }

    fn key(self) -> &'static str {
        match self {
            Kind::All => "desk-kind-all",
            Kind::Maps => "desk-kind-maps",
            Kind::Labels => "desk-kind-labels",
            Kind::Model => "desk-kind-model",
            Kind::Duels => "desk-kind-duels",
            Kind::People => "desk-kind-people",
        }
    }
}

pub const SHEET_ROWS: usize = 14;
const SHEET_COLUMNS: usize = 2;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pool {
    pub rows: Vec<[String; SHEET_COLUMNS]>,
}

impl Pool {
    pub fn with_text(text: &str) -> Pool {
        let mut pool = Pool::default();
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.split_first() {
                Some((first, rest)) if desk::is_slot(first) => pool.rows.push([first.to_uppercase(), rest.join(" ")]),
                _ => pool.rows.push([String::new(), parts.join(" ")]),
            }
        }
        pool
    }

    pub fn text(&self) -> String {
        self.rows.iter()
            .map(|[slot, map]| format!("{} {}", slot.trim(), map.trim()).trim().to_owned())
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn filled(&self) -> usize {
        self.rows.iter().filter(|row| row.iter().any(|cell| !cell.trim().is_empty())).count()
    }

    pub fn shown(&self) -> usize {
        let last = self.rows.iter().rposition(|row| row.iter().any(|cell| !cell.trim().is_empty()));
        last.map_or(0, |at| at + 2).max(SHEET_ROWS)
    }

    pub fn cell(&self, row: usize, column: usize) -> &str {
        self.rows.get(row).map_or("", |cells| cells[column].as_str())
    }

    pub fn put(&mut self, row: usize, column: usize, value: String) {
        if column >= SHEET_COLUMNS {
            return;
        }
        if self.rows.len() <= row {
            self.rows.resize_with(row + 1, Default::default);
        }
        self.rows[row][column] = value;
    }

    pub fn paste(&mut self, row: usize, column: usize, raw: &str) -> bool {
        let raw = raw.replace("\r\n", "\n").replace('\r', "\n");
        let lines: Vec<&str> = raw.trim_end_matches('\n').split('\n').collect();
        if lines.len() < 2 && !raw.contains('\t') {
            return false;
        }
        for (down, line) in lines.iter().enumerate() {
            for (right, value) in line.split('\t').enumerate() {
                self.put(row + down, column + right, value.trim().to_owned());
            }
        }
        true
    }

    pub fn append(&mut self, maps: &[String]) {
        let mut at = self.rows.iter().rposition(|row| row.iter().any(|cell| !cell.trim().is_empty())).map_or(0, |last| last + 1);
        for map in maps {
            self.put(at, 1, map.clone());
            at += 1;
        }
    }
}

pub fn sheet_cell(row: usize, column: usize) -> String {
    format!("desk-sheet-{row}-{column}")
}

#[derive(Debug, Clone, PartialEq)]
pub enum Post {
    Review { beatmap: i64, decision: &'static str, slot: Option<String>, secondary: Option<Option<String>>, grade: Option<(String, Vec<String>)>, reason: String },
    Label { cell: Cell, beatmap: Option<i64>, label: String, reason: String },
    Tournament { name: String, year: i32, pool: String, reason: String },
    Publish { version: String, reason: String },
    Rollback { reason: String },
    Finalize { duel: String, match_id: i64, game_id: i64, reason: String },
    Cancel { duel: String, reason: String },
    Grant { who: String, role: String, reason: String },
    Revoke { player: i64, role: String, reason: String },
    Discover { slot: String, band: usize, reason: String },
    Delete { version: String, reason: String },
    RenameBatch { name: String, year: i32, new_name: String, new_year: i32, reason: String },
    DeleteBatch { name: String, year: i32, beatmap: Option<i64>, reason: String },
    ExcludeBatch { name: String, year: i32, beatmap: Option<i64>, excluded: bool, reason: String },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Load,
    Refresh(u64),
    RefreshMap(u64, i64),
    Cover(i64),
    Hear(Option<i64>),
    Cell(String, usize),
    Post(Post),
    About(i64),
    Details(i64, String),
    Archive,
    Open(String),
    Inspect(i64),
    AddMap { beatmap: i64, slot: Option<String>, reason: String },
    Older(i64),
    Train(String),
    TrainingJob(String),
    Watch(crate::duels::Running),
    ReadPaste(usize, usize),
    Focus(String),
    Folded(Vec<String>),
    LoadWiki(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelHot {
    Hear,
    Slot(usize),
    Other,
    Next,
}

pub const ABOUT_RETRY: std::time::Duration = std::time::Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq)]
pub struct Training {
    pub job: Option<String>,
    pub versions: usize,
    pub since: std::time::Instant,
    pub asking: bool,
    pub status: Option<desk::Job>,
    pub disconnected: bool,
    pub received: std::time::Instant,
}

impl Training {
    pub(crate) fn new(versions: usize) -> Self {
        Self { job: None, versions, since: std::time::Instant::now(), asking: false, status: None, disconnected: false, received: std::time::Instant::now() }
    }

    fn landed(&self, versions: usize) -> bool {
        self.job.is_none() && versions > self.versions
    }

    fn overdue(&self) -> bool {
        self.job.is_none() && self.since.elapsed() > TRAINING_WAIT
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Result<Desk, String>),
    Refreshed(u64, Result<Desk, String>),
    RefreshedMap(u64, i64, Result<Task, String>),
    Inspect(i64),
    Inspected(i64, Result<Task, String>),
    PresenceTick,
    BusyFrame,
    StarsAt(f32, bool),
    StarsDone,
    Presence(Result<desk::PresenceUpdate, String>),
    Tab(Tab),
    Filter(Filter),
    Pick(i64),
    Reason(String),
    Decide(&'static str, Option<String>),
    NotThis(bool),
    Revoke(i64, String),
    Posted(Result<(), String>),
    TrainStarted(Result<Option<String>, String>),
    TrainRefused(String),
    TrainingFocus,
    TrainingState(String, Result<desk::Job, String>),
    Cover(i64, Option<image::Handle>),
    Hero(i64, Option<image::Handle>),
    Hear(i64),
    Heard,
    Year(i32),
    Cell(usize),
    Label(String),
    SaveCell,
    Band(String, usize),
    SlotGuide(bool),
    Held(String, usize, Result<Vec<Held>, String>),
    Version(String),
    Publish,
    Rollback,
    Train,
    Delete,
    Restore(i64),
    RestoreAbort,
    Again,
    Stuck(String),
    WatchDuel(String),
    MatchId(String),
    GameId(String),
    Finalize,
    CancelDuel,
    Tournament(usize),
    MapLabel(String),
    Revisit(Cell, i64),
    ResumeLabels,
    Skip,
    LabelListTab(bool),
    LabelHot(LabelHot),
    Adding(bool),
    WikiUrl(String),
    WikiLoad,
    WikiLoaded(Result<desk::WikiPool, String>),
    Name(String),
    YearText(String),
    SheetCell(usize, usize, String),
    SheetPaste(usize, usize, String),
    SheetPasted(usize, usize, String),
    SheetNext(usize, usize),
    Fold(String),
    FoldReserve,
    UnfoldAll,
    StarsReset,
    AddTournament,
    Player(String),
    Role(&'static str),
    Grant,
    About(i64, Option<desk::About>),
    Details(i64, String, Option<desk::details::Details>),
    Picking(bool),
    Archive,
    Archived(Vec<desk::Packed>),
    ArchivePick(i64),
    ArchiveTake,
    ArchiveDrop,
    Batch(String, i32),
    OpenBatchInLabel(String, i32, Option<i64>),
    BatchName(String),
    BatchYear(String),
    RenameBatch,
    DeleteBatch(Option<i64>),
    ExcludeBatch(Option<i64>, bool),
    Secondary(Option<String>),
    Tier(String),
    Mark(String),
    Discover,
    Open(i64),
    OpenInGame(i64),
    AddingMap(bool),
    MapLink(String),
    LookMap,
    MapSlot(Option<String>),
    AddMap,
    MapAdded(i64, Result<desk::Added, String>),
    JournalKind(Kind),
    JournalPerson(Option<i64>),
    JournalMore,
    JournalOlder(Result<Vec<desk::Entry>, String>),
    OpenMatch(i64),
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub desk: Desk,
    pub tab: Tab,
    pub loading: bool,
    pub refresh_serial: u64,
    pub refreshing: Option<(u64, String)>,
    pub revision: Option<String>,
    pub refresh_failed: bool,
    pub posting: bool,
    pub failed: Option<String>,
    pub filter: Filter,
    pub stars: Option<(f64, f64)>,
    pub stars_high: bool,
    pub pending_review: Option<i64>,
    pub busy_frame: u32,
    pub picked: Option<i64>,
    pub reason: String,
    pub covers: HashMap<i64, image::Handle>,
    pub(crate) cover_came: crate::chronicle::Pictures,
    pub asked: HashSet<i64>,
    pub heroes: HashMap<i64, image::Handle>,
    pub(crate) hero_order: std::collections::VecDeque<i64>,
    pub(crate) hero_asked: HashSet<i64>,
    pub(crate) hero_missed: std::cell::RefCell<HashSet<i64>>,
    pub(crate) hero_failed: HashMap<i64, std::time::Instant>,
    pub hearing: Option<i64>,
    pub silent: Option<i64>,
    pub year: Option<i32>,
    pub cell: Option<usize>,
    pub label: Option<String>,
    pub band: Option<(String, usize)>,
    pub slot_guide: bool,
    pub held: Vec<Held>,
    pub version: Option<String>,
    pub stuck: Option<String>,
    pub folded: std::collections::BTreeSet<String>,
    pub match_id: String,
    pub game_id: String,
    pub tournament: Option<usize>,
    pub skipped: HashSet<i64>,
    pub revisiting: Option<(Cell, i64)>,
    pub pending_label: Option<(Cell, i64, String)>,
    pub label_saved_tab: bool,
    pub adding: bool,
    pub wiki_url: String,
    pub wiki_loading: bool,
    pub wiki_error: Option<String>,
    pub pending_batch: Option<(String, i32)>,
    pub notice: Option<String>,
    pub name: String,
    pub year_text: String,
    pub pool: Pool,
    pub player: String,
    pub role: Option<&'static str>,
    pub abouts: HashMap<i64, desk::About>,
    pub details: HashMap<(i64, String), desk::details::Details>,
    pub details_asked: HashMap<(i64, String), std::time::Instant>,
    pub looked: HashSet<i64>,
    pub about_pending: HashSet<i64>,
    pub picking: bool,
    pub training: Option<Training>,
    pub training_selected: bool,
    pub training_seen: Option<String>,
    pub training_done: Option<String>,
    pub training_lost: bool,
    pub training_failed: Option<String>,
    pub nothing_new: bool,
    pub moving: bool,
    pub confirming: bool,
    pub restoring: Option<i64>,
    pub revoking: Option<(i64, String)>,
    pub inspected: Option<Task>,
    pub inspecting: Option<i64>,
    pub presence: Vec<desk::Presence>,
    pub presence_failed: bool,
    pub presence_busy: bool,
    pub presence_sent: Option<(String, Option<i64>)>,
    pub adding_map: bool,
    pub map_link: String,
    pub map_asked: bool,
    pub map_slot: Option<String>,
    pub map_failed: Option<String>,
    pub missing: HashSet<i64>,
    pub added: Option<i64>,
    pub journal_kind: Kind,
    pub journal_person: Option<i64>,
    pub journal_more: bool,
    pub journal_end: bool,
    pub finalize_sure: bool,
    pub missed_at: HashMap<i64, std::time::Instant>,
    pub archive: Vec<desk::Packed>,
    pub archive_picked: HashSet<i64>,
    pub batch: Option<(String, i32)>,
    pub batch_name: String,
    pub batch_year: String,
    pub batch_sure: Option<Option<i64>>,
    pub secondary: Option<(i64, Option<String>)>,
    pub tier: Option<(i64, String)>,
    pub marks: Option<(i64, Vec<String>)>,
    pub supporter: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tournament {
    pub corpus: String,
    pub year: i32,
    pub stage: Option<String>,
}

use desk::RESERVE;

impl State {
    pub(crate) fn server_offline(&self) -> bool {
        self.refresh_failed || self.presence_failed
    }

    pub fn reserve(&self) -> Vec<String> {
        let mut found: Vec<String> = self.desk.cells.iter().filter(|cell| cell.slot != "PENDING").map(|cell| cell.slot.clone())
            .chain(RESERVE.iter().map(|slot| (*slot).to_owned()))
            .filter(|slot| slot != "TB" && !desk::SLOTS.contains(&slot.as_str()) && !desk::RETIRED.contains(&slot.as_str()))
            .collect();
        found.sort_by_key(|slot| (owc_order(slot), slot.clone()));
        found.dedup();
        found
    }

    pub fn open(&mut self, roles: &[String]) -> Vec<Effect> {
        if !self.tab.open(roles) {
            self.tab = Tab::ALL.into_iter().find(|tab| tab.open(roles)).unwrap_or_default();
        }
        if self.loading || roles.is_empty() {
            return Vec::new();
        }
        self.refreshing = None;
        self.loading = true;
        vec![Effect::Load]
    }

    fn matching_tasks(&self, filter: Filter) -> Vec<&Task> {
        self.inspected.iter().chain(self.desk.tasks.iter().filter(|task| self.inspected.as_ref().is_none_or(|held| held.map.beatmap_id != task.map.beatmap_id)))
            .filter(|task| filter.holds(task) && self.stars.is_none_or(|(low, high)| task.map.stars.is_some_and(|stars| f64::from(stars) >= low && (high >= crate::carousel::STARS_TOP || f64::from(stars) <= high)))).collect()
    }

    fn tasks(&self) -> Vec<&Task> {
        let mut sets = HashSet::new();
        self.matching_tasks(self.filter).into_iter().filter(|task| {
            sets.insert(task.map.beatmapset_id.map(|id| (true, id)).unwrap_or((false, task.map.beatmap_id)))
        }).collect()
    }

    pub(crate) fn catalog_slots(&self) -> Vec<String> {
        let mut slots: Vec<_> = desk::SLOTS.iter().chain(RESERVE.iter()).map(|slot| (*slot).to_owned())
            .chain(self.desk.coverage.iter().flat_map(|coverage| coverage.slots.iter().cloned()))
            .filter(|slot| !desk::RETIRED.contains(&slot.as_str()))
            .collect();
        slots.sort_by_key(|slot| (owc_order(slot), slot.clone()));
        slots.dedup();
        slots
    }

    pub fn presence_context(&self) -> (String, Option<i64>) {
        let map = match self.tab {
            Tab::Queue => self.inspecting.or_else(|| self.task().map(|task| task.map.beatmap_id)),
            Tab::Label => self.next_map().map(|(_, map)| map.beatmap_id),
            _ => None,
        };
        let tab = if self.tab == Tab::Batches { Tab::Label } else { self.tab };
        let mut section = tab.key().trim_start_matches("desk-tab-").to_owned();
        if tab == Tab::Catalog {
            if let Some((slot, band)) = &self.band { section = format!("catalog:{slot}:{band}"); }
        }
        (section, map)
    }

    fn task(&self) -> Option<&Task> {
        if self.inspecting.is_some() { return None; }
        let shown = self.matching_tasks(self.filter);
        self.picked.and_then(|id| shown.iter().copied().find(|task| task.map.beatmap_id == id)).or_else(|| shown.first().copied())
    }

    pub fn tournaments(&self) -> Vec<Tournament> {
        let mut found: Vec<Tournament> = Vec::new();
        for cell in self.desk.cells.iter().rev().filter(|cell| cell.corpus == "own-v1") {
            let stage = Some(cell.stage.clone());
            let key = Tournament { corpus: cell.corpus.clone(), year: cell.year, stage };
            if !found.contains(&key) {
                found.push(key);
            }
        }
        found.sort_by_key(|tournament| (tournament.stage.is_none(), -tournament.year));
        found
    }

    fn held_by(&self, tournament: &Tournament) -> Vec<(&Cell, &desk::CorpusMap)> {
        self.desk
            .cells
            .iter()
            .filter(|cell| cell.corpus == tournament.corpus && cell.year == tournament.year && tournament.stage.as_ref().is_none_or(|stage| *stage == cell.stage))
            .flat_map(|cell| cell.maps.iter().map(move |map| (cell, map)))
            .collect()
    }

    pub fn label_hot_ready(&self) -> bool {
        self.tab == Tab::Label && !self.adding && !self.picking && !self.posting
    }

    fn next_map(&self) -> Option<(&Cell, &desk::CorpusMap)> {
        if let Some((target, beatmap)) = &self.revisiting {
            return self.desk.cells.iter()
                .filter(|cell| cell.corpus == target.corpus && cell.year == target.year && cell.stage == target.stage && cell.slot == target.slot)
                .find_map(|cell| cell.maps.iter().find(|map| map.beatmap_id == *beatmap).map(|map| (cell, map)));
        }
        let tournament = self.tournaments().get(self.tournament.unwrap_or(0))?.clone();
        self.held_by(&tournament).into_iter().find(|(_, map)| !map.verified && !self.skipped.contains(&map.beatmap_id))
    }

    pub fn hero(&self, set: Option<i64>) -> Option<&image::Handle> {
        let set = set?;
        let sharp = self.heroes.get(&set);
        if sharp.is_none() && !self.hero_asked.contains(&set) {
            self.hero_missed.borrow_mut().insert(set);
        }
        sharp.or_else(|| self.covers.get(&set))
    }

    pub fn heroes_missed(&mut self) -> Vec<i64> {
        let missed: Vec<i64> = self.hero_missed.borrow_mut().drain().collect();
        self.hero_failed.retain(|_, at| at.elapsed() < HERO_RETRY);
        missed.into_iter().filter(|set| !self.heroes.contains_key(set) && !self.hero_failed.contains_key(set) && self.hero_asked.insert(*set)).collect()
    }

    fn covered(&mut self, sets: impl IntoIterator<Item = Option<i64>>) -> Vec<Effect> {
        let mut effects = Vec::new();
        for set in sets.into_iter().flatten() {
            if self.asked.insert(set) {
                effects.push(Effect::Cover(set));
            }
        }
        effects
    }

    fn take_desk(&mut self, mut desk: Desk) {
        if let Some(least) = desk.journal.iter().map(|entry| entry.id).min() {
            desk.journal.extend(self.desk.journal.iter().filter(|entry| entry.id < least).cloned());
        }
        self.desk = desk;
    }

    fn prefill_match(&mut self) {
        if self.match_id.is_empty() {
            if let Some(found) = self.stuck_shown().and_then(|duel| duel.room.as_ref()).and_then(|room| room.match_id) {
                self.match_id = found.to_string();
            }
        }
    }

    fn journal_shown(&self) -> Vec<&desk::Entry> {
        self.desk.journal.iter().filter(|entry| self.journal_kind.holds(&entry.action) && self.journal_person.is_none_or(|player| entry.actor == player)).collect()
    }

    fn post(&mut self, post: Post) -> Vec<Effect> {
        if self.posting {
            return Vec::new();
        }
        self.refreshing = None;
        self.posting = true;
        self.failed = None;
        vec![Effect::Post(post)]
    }

    pub fn update(&mut self, message: Message, w: &Words) -> Vec<Effect> {
        let mut effects = self.step(message, w);
        effects.extend(self.wanted());
        effects
    }

    fn ask(&mut self, beatmap: i64) -> bool {
        if self.missed_at.get(&beatmap).is_some_and(|at| at.elapsed() < ABOUT_RETRY) {
            return false;
        }
        if self.about_pending.len() >= 4 || !self.looked.insert(beatmap) { return false; }
        self.about_pending.insert(beatmap);
        true
    }

    fn wanted(&mut self) -> Vec<Effect> {
        if self.tab == Tab::Queue || (self.tab == Tab::Catalog && !self.adding_map) {
            let mut effects = Vec::new();
            if let Some(map) = self.task().filter(|_| self.tab == Tab::Queue).map(|task| task.map.clone()) {
                let key = (map.beatmap_id, map.revision.clone().unwrap_or_default());
                if map.stars.is_none() && !self.details.contains_key(&key)
                    && self.details_asked.get(&key).is_none_or(|at| at.elapsed() >= ABOUT_RETRY) {
                    self.details_asked.insert(key.clone(), std::time::Instant::now());
                    effects.push(Effect::Details(key.0, key.1));
                }
            }
            let ids: Vec<_> = if self.tab == Tab::Queue {
                self.tasks().into_iter().filter(|task| task.map.title.as_deref().is_none_or(|s| s.trim().is_empty() || s == task.map.beatmap_id.to_string())).map(|task| task.map.beatmap_id).collect()
            } else {
                self.held.iter().filter(|map| map.title.as_deref().is_none_or(|s| s.trim().is_empty() || s == map.beatmap_id.to_string())).map(|map| map.beatmap_id).collect()
            };
            for id in ids {
                if self.ask(id) { effects.push(Effect::About(id)); }
            }
            return effects;
        }
        if self.tab == Tab::Journal {
            let ids: Vec<i64> = self.journal_shown().into_iter().filter_map(journal_map_id).collect();
            return ids.into_iter().filter(|beatmap| self.ask(*beatmap)).map(Effect::About).collect();
        }
        if self.tab == Tab::Catalog && self.adding_map {
            let asked = self.map_asked || self.map_link.contains('/');
            return desk::read_map(&self.map_link).filter(|beatmap| asked && self.ask(*beatmap)).map(Effect::About).into_iter().collect();
        }
        if self.tab == Tab::Batches {
            let ids: Vec<i64> = self.batch_maps().into_iter()
                .filter(|(_, map)| map.title.as_deref().is_none_or(str::is_empty) || map.beatmapset_id.is_none())
                .map(|(_, map)| map.beatmap_id).take(40).collect();
            return ids.into_iter().filter(|beatmap| self.ask(*beatmap)).map(Effect::About).collect();
        }
        if self.tab != Tab::Label {
            return Vec::new();
        }
        let ids: Vec<i64> = if self.adding {
            read_pool(&self.pool.text()).into_iter().map(|(_, beatmap)| beatmap).take(40).collect()
        } else {
            let complete = |map: &desk::CorpusMap| {
                map.title.as_deref().is_some_and(|s| !s.trim().is_empty()) && map.beatmapset_id.is_some() && map.stars.is_some()
            };
            let mut ids: Vec<i64> = self.next_map()
                .filter(|(_, map)| !complete(map))
                .map(|(_, map)| map.beatmap_id)
                .into_iter()
                .collect();
            if let Some(tournament) = self.tournaments().get(self.tournament.unwrap_or(0)).cloned() {
                for (_, map) in self.held_by(&tournament) {
                    if map.title.as_deref().is_none_or(str::is_empty) && !ids.contains(&map.beatmap_id) {
                        ids.push(map.beatmap_id);
                        if ids.len() >= 12 {
                            break;
                        }
                    }
                }
            }
            ids
        };
        ids.into_iter().filter(|beatmap| self.ask(*beatmap)).map(Effect::About).collect()
    }

    pub fn batch_shown(&self) -> Option<&desk::Batch> {
        let held = self.batch.as_ref();
        self.desk.batches.iter().find(|batch| held.is_some_and(|(name, year)| batch.name == *name && batch.year == *year)).or_else(|| self.desk.batches.first())
    }

    pub fn tier_for(&self, task: &Task) -> String {
        match &self.tier {
            Some((beatmap, tier)) if *beatmap == task.map.beatmap_id => tier.clone(),
            _ => task.tier.clone().filter(|tier| desk::TIERS.contains(&tier.as_str())).unwrap_or_else(|| desk::FITS.to_owned()),
        }
    }

    pub fn marks_for(&self, task: &Task) -> Vec<String> {
        match &self.marks {
            Some((beatmap, marks)) if *beatmap == task.map.beatmap_id => marks.clone(),
            _ => task.reasons.iter().filter(|mark| desk::MARKS.contains(&mark.as_str())).take(desk::MOST_MARKS).cloned().collect(),
        }
    }

    pub fn secondary_for(&self, task: &Task) -> Option<String> {
        match &self.secondary {
            Some((beatmap, pick)) if *beatmap == task.map.beatmap_id => pick.clone(),
            _ => task.secondary.clone(),
        }
    }

    fn hold_batch(&mut self) {
        if self.batch.is_none() {
            if let Some((name, year)) = self.batch_shown().map(|batch| (batch.name.clone(), batch.year)) {
                self.batch_name = name.clone();
                self.batch_year = year.to_string();
                self.batch = Some((name, year));
            }
        }
    }

    fn batch_maps(&self) -> Vec<(&Cell, &desk::CorpusMap)> {
        let Some(batch) = self.batch_shown() else { return Vec::new() };
        self.desk.cells.iter().filter(|cell| cell.corpus == "own-v1" && cell.year == batch.year && cell.stage == batch.name)
            .flat_map(|cell| cell.maps.iter().map(move |map| (cell, map))).collect()
    }

    pub fn about(&self, beatmap: i64) -> Option<&desk::About> {
        self.abouts.get(&beatmap)
    }

    fn shown_map(&self, source: &desk::Map) -> desk::Map {
        let mut map = source.clone();
        if let Some(about) = self.about(map.beatmap_id) {
            for (to, from) in [(&mut map.title, &about.title), (&mut map.artist, &about.artist),
                (&mut map.version, &about.version), (&mut map.mapper, &about.mapper)] {
                if to.as_deref().is_none_or(|s| s.trim().is_empty() || s == map.beatmap_id.to_string()) && !from.trim().is_empty() {
                    *to = Some(from.clone());
                }
            }
            map.beatmapset_id = map.beatmapset_id.or(about.set);
            map.plain_stars = map.plain_stars.or(about.stars);
            if map.ranked_status.as_deref().is_none_or(str::is_empty) && !about.status.is_empty() { map.ranked_status = Some(about.status.clone()); }
        }
        if let Some(details) = self.details.get(&(map.beatmap_id, map.revision.clone().unwrap_or_default())) {
            let mods = map.mods.iter().filter(|code| code.as_str() != "NF").cloned().collect::<String>();
            map.stars = map.stars.or_else(|| details.stars.get(if mods.is_empty() { "NM" } else { &mods }).copied());
        }
        map
    }

    fn step(&mut self, message: Message, w: &Words) -> Vec<Effect> {
        match message {
            Message::Details(beatmap, revision, found) => {
                if let Some(found) = found {
                    found.fill(self.abouts.entry(beatmap).or_default());
                    let set = found.about.set;
                    self.details.insert((beatmap, revision), found);
                    return self.covered([set]);
                }
                Vec::new()
            }
            Message::Inspect(beatmap) => {
                if self.posting { return Vec::new(); }
                self.inspecting = Some(beatmap);
                self.inspected = None;
                self.picked = Some(beatmap);
                self.tab = Tab::Queue;
                self.filter = Filter::All;
                self.stars = None;
                self.failed = None;
                vec![Effect::Inspect(beatmap)]
            }
            Message::Inspected(beatmap, result) => {
                if self.inspecting != Some(beatmap) { return Vec::new(); }
                self.inspecting = None;
                match result {
                    Ok(task) => {
                        let set = task.map.beatmapset_id;
                        self.inspected = Some(task);
                        self.covered([set])
                    }
                    Err(why) => { self.failed = Some(why); Vec::new() }
                }
            }
            Message::PresenceTick => {
                if self.training.as_ref().is_some_and(Training::overdue) {
                    self.training = None;
                    self.training_lost = true;
                }
                match self.training.as_mut().filter(|training| !training.asking) {
                    Some(Training { job: Some(job), asking, .. }) => {
                        *asking = true;
                        vec![Effect::TrainingJob(job.clone())]
                    }
                    _ => Vec::new(),
                }
            },
            Message::BusyFrame => { self.busy_frame = self.busy_frame.wrapping_add(1); Vec::new() }
            Message::StarsAt(fraction, first) => {
                if !fraction.is_finite() { return Vec::new(); }
                let value = (f64::from(fraction.clamp(0.0, 1.0)) * crate::carousel::STARS_TOP * 10.0).round() / 10.0;
                let (mut low, mut high) = self.stars.unwrap_or((0.0, crate::carousel::STARS_TOP));
                if first { self.stars_high = (value - high).abs() < (value - low).abs(); }
                if self.stars_high { high = value.max(low); } else { low = value.min(high); }
                self.stars = (low > 0.0 || high < crate::carousel::STARS_TOP).then_some((low, high));
                self.picked = None;
                Vec::new()
            }
            Message::StarsDone => Vec::new(),
            Message::Presence(result) => {
                self.presence_busy = false;
                self.presence_failed = result.is_err();
                match result {
                    Ok(update) => {
                        self.presence = update.people;
                        let mut effects = Vec::new();
                        if !(self.posting && self.training.as_ref().is_some_and(|training| training.job.is_none())) {
                            if let Some(found) = update.training {
                                effects.extend(self.observe_training(found));
                            } else if update.training_known && self.training.as_ref().is_some_and(|training| training.job.is_none() && training.disconnected) {
                                self.training = None;
                                self.training_failed = Some(w.t("desk-training-not-started"));
                            }
                        }
                        if let Some(revision) = update.revision.filter(|revision| self.revision.as_ref() != Some(revision)) {
                            if !self.loading && !self.posting && self.refreshing.is_none() {
                                self.refresh_serial = self.refresh_serial.wrapping_add(1);
                                self.refreshing = Some((self.refresh_serial, revision));
                                effects.push(Effect::Refresh(self.refresh_serial));
                            }
                        }
                        return effects;
                    }
                    Err(_) => {
                        self.presence.clear();
                        if let Some(training) = &mut self.training { training.disconnected = true; }
                    },
                }
                Vec::new()
            }
            Message::Refreshed(serial, result) => {
                if self.refreshing.as_ref().is_none_or(|(expected, _)| *expected != serial) {
                    return Vec::new();
                }
                let (_, revision) = self.refreshing.take().unwrap();
                self.refresh_failed = result.is_err();
                let Ok(desk) = result else { return Vec::new(); };
                self.presence_failed = false;
                self.revision = Some(revision);
                let label_map = self.next_map().map(|(_, map)| map.beatmap_id);
                let selected = self.task().map(|task| task.map.beatmap_id);
                let batch = self.tournaments().get(self.tournament.unwrap_or(0)).cloned();
                self.take_desk(desk);
                if let Some(batch) = batch {
                    self.tournament = self.tournaments().iter().position(|held| *held == batch);
                }
                if self.tab == Tab::Label && label_map != self.next_map().map(|(_, map)| map.beatmap_id) { self.reason.clear(); }
                if let Some(id) = selected {
                    if self.matching_tasks(self.filter).iter().any(|task| task.map.beatmap_id == id) {
                        self.picked = Some(id);
                    } else {
                        self.picked = None;
                        self.reason.clear();
                        self.moving = false;
                    }
                }
                if self.training.as_ref().is_some_and(|training| training.landed(self.desk.versions.len())) { self.training = None; }
                let mut sets = self.desk.tasks.iter().map(|task| task.map.beatmapset_id).collect::<Vec<_>>();
                if self.tab == Tab::Batches {
                    sets.extend(self.batch_maps().into_iter().map(|(_, map)| map.beatmapset_id));
                } else if self.tab == Tab::Label {
                    sets.extend(self.next_map().map(|(_, map)| map.beatmapset_id));
                }
                let mut effects = self.covered(sets);
                if let Some((slot, band)) = &self.band { effects.push(Effect::Cell(slot.clone(), *band)); }
                if let Some(task) = &self.inspected { effects.push(Effect::RefreshMap(serial, task.map.beatmap_id)); }
                effects
            }
            Message::RefreshedMap(serial, beatmap, result) => {
                if self.refresh_serial != serial || self.posting || self.loading || self.inspected.as_ref().is_none_or(|task| task.map.beatmap_id != beatmap) { return Vec::new(); }
                match result {
                    Ok(task) => {
                        let set = task.map.beatmapset_id;
                        self.inspected = Some(task);
                        self.covered([set])
                    }
                    Err(_) => { self.refresh_failed = true; self.revision = None; Vec::new() }
                }
            }
            Message::About(beatmap, found) => {
                self.about_pending.remove(&beatmap);
                let Some(found) = found else {
                    self.missing.insert(beatmap);
                    self.looked.remove(&beatmap);
                    self.missed_at.insert(beatmap, std::time::Instant::now());
                    return Vec::new();
                };
                self.missing.remove(&beatmap);
                if found.title.trim().is_empty() || found.title.trim() == beatmap.to_string() {
                    self.looked.remove(&beatmap);
                    self.missed_at.insert(beatmap, std::time::Instant::now());
                } else {
                    self.looked.insert(beatmap);
                    self.missed_at.remove(&beatmap);
                }
                let set = found.set;
                self.abouts.insert(beatmap, found);
                self.covered([set])
            }
            Message::Picking(on) => {
                self.picking = on;
                Vec::new()
            }
            Message::AddingMap(on) => {
                if self.posting { return Vec::new(); }
                self.adding_map = on;
                self.map_failed = None;
                if on {
                    self.slot_guide = false;
                    self.map_slot = self.band.as_ref().map(|(slot, _)| slot.clone());
                    self.notice = None;
                }
                Vec::new()
            }
            Message::MapLink(said) => {
                self.map_link = said;
                self.map_asked = false;
                self.map_failed = None;
                Vec::new()
            }
            Message::LookMap => {
                self.map_asked = true;
                if let Some(beatmap) = desk::read_map(&self.map_link) {
                    if self.missing.remove(&beatmap) { self.looked.remove(&beatmap); }
                    self.missed_at.remove(&beatmap);
                }
                Vec::new()
            }
            Message::MapSlot(slot) => {
                self.map_slot = slot;
                Vec::new()
            }
            Message::AddMap => {
                let Some(beatmap) = desk::read_map(&self.map_link) else { return Vec::new() };
                if self.posting || self.about(beatmap).is_some_and(|found| !found.standard) { return Vec::new(); }
                self.refreshing = None;
                self.posting = true;
                self.failed = None;
                self.map_failed = None;
                self.notice = None;
                vec![Effect::AddMap { beatmap, slot: self.map_slot.clone(), reason: self.reason.trim().to_owned() }]
            }
            Message::MapAdded(beatmap, result) => {
                self.posting = false;
                let added = match result {
                    Ok(added) => added,
                    Err(why) => {
                        self.map_failed = Some(add_failure(w, &why));
                        return Vec::new();
                    }
                };
                self.map_link.clear();
                self.map_asked = false;
                self.reason.clear();
                self.adding_map = false;
                self.added = Some(beatmap);
                self.loading = true;
                let mut effects = vec![Effect::Load];
                match (self.map_slot.take(), added.task) {
                    (Some(slot), task) => {
                        self.notice = None;
                        if let Some(band) = task.and_then(|task| task.map.stars).map(desk::band_of) {
                            self.band = Some((slot, band));
                            self.held.clear();
                        }
                        if let Some((slot, band)) = &self.band { effects.push(Effect::Cell(slot.clone(), *band)); }
                    }
                    (None, Some(task)) => {
                        self.notice = Some(w.t("desk-map-added-pick"));
                        self.tab = Tab::Queue;
                        self.filter = Filter::All;
                        self.stars = None;
                        self.picked = Some(beatmap);
                        self.moving = false;
                        let set = task.map.beatmapset_id;
                        self.inspected = Some(task);
                        effects.extend(self.covered([set]));
                    }
                    (None, None) => self.notice = Some(w.t("desk-map-added-pick")),
                }
                effects
            }
            Message::Archive => vec![Effect::Archive],
            Message::Open(beatmap) => vec![Effect::Open(map_page(beatmap))],
            Message::OpenInGame(beatmap) => vec![Effect::Open(game_page(beatmap))],
            Message::Discover => {
                let Some((slot, band)) = self.band.clone() else { return Vec::new() };
                let reason = w.with("desk-discover-reason", &[("slot", slot.clone()), ("band", band_name(w, band))]);
                self.post(Post::Discover { slot, band, reason })
            }
            Message::Archived(found) => {
                self.archive_picked = found.iter().find(|packed| packed.standard).map(|packed| packed.beatmap).into_iter().collect();
                self.notice = found.is_empty().then(|| w.t("desk-archive-empty"));
                self.archive = found;
                Vec::new()
            }
            Message::ArchivePick(beatmap) => {
                if !self.archive_picked.remove(&beatmap) {
                    self.archive_picked.insert(beatmap);
                }
                Vec::new()
            }
            Message::ArchiveDrop => {
                self.archive.clear();
                self.archive_picked.clear();
                Vec::new()
            }
            Message::ArchiveTake => {
                let lines: Vec<String> = self.archive.iter().filter(|packed| self.archive_picked.contains(&packed.beatmap))
                    .map(|packed| format!("https://osu.ppy.sh/b/{}", packed.beatmap)).collect();
                if !lines.is_empty() {
                    self.pool.append(&lines);
                }
                self.archive.clear();
                self.archive_picked.clear();
                Vec::new()
            }
            Message::Batch(name, year) => {
                self.batch_name = name.clone();
                self.batch_year = year.to_string();
                self.batch = Some((name, year));
                self.batch_sure = None;
                let sets: Vec<Option<i64>> = self.batch_maps().into_iter().map(|(_, map)| map.beatmapset_id).collect();
                self.covered(sets)
            }
            Message::Secondary(pick) => {
                let Some(beatmap) = self.task().map(|task| task.map.beatmap_id) else { return Vec::new() };
                self.secondary = Some((beatmap, pick));
                Vec::new()
            }
            Message::Tier(tier) => {
                let Some(beatmap) = self.task().map(|task| task.map.beatmap_id) else { return Vec::new() };
                if desk::TIERS.contains(&tier.as_str()) { self.tier = Some((beatmap, tier)); }
                Vec::new()
            }
            Message::Mark(mark) => {
                let Some(task) = self.task() else { return Vec::new() };
                if !desk::MARKS.contains(&mark.as_str()) { return Vec::new(); }
                let beatmap = task.map.beatmap_id;
                let mut marks = self.marks_for(task);
                if let Some(at) = marks.iter().position(|held| *held == mark) {
                    marks.remove(at);
                } else if marks.len() < desk::MOST_MARKS {
                    marks.push(mark);
                }
                self.marks = Some((beatmap, marks));
                Vec::new()
            }
            Message::OpenBatchInLabel(name, year, beatmap) => {
                if self.posting { return Vec::new(); }
                let tournaments = self.tournaments();
                if let Some(index) = tournaments.iter().position(|t| t.corpus == "own-v1" && t.year == year && t.stage.as_deref() == Some(name.as_str())) {
                    self.tournament = Some(index);
                }
                self.tab = Tab::Label;
                self.adding = false;
                self.picking = false;
                self.failed = None;
                self.revisiting = beatmap.and_then(|id| {
                    self.desk.cells.iter()
                        .filter(|cell| cell.corpus == "own-v1" && cell.year == year && cell.stage == name)
                        .find(|cell| cell.maps.iter().any(|map| map.beatmap_id == id))
                        .map(|cell| (cell.clone(), id))
                });
                let sets: Vec<Option<i64>> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                self.covered(sets)
            }
            Message::BatchName(said) => {
                self.hold_batch();
                self.batch_name = said;
                Vec::new()
            }
            Message::BatchYear(said) => {
                self.hold_batch();
                self.batch_year = said.chars().filter(char::is_ascii_digit).take(4).collect();
                Vec::new()
            }
            Message::RenameBatch => {
                let Some(batch) = self.batch_shown().cloned() else { return Vec::new() };
                let new_name = self.batch_name.trim().to_owned();
                let Ok(new_year) = self.batch_year.parse::<i32>() else { return Vec::new() };
                if new_name.is_empty() || (new_name == batch.name && new_year == batch.year) { return Vec::new(); }
                self.batch = Some((new_name.chars().take(32).collect(), new_year));
                let reason = self.reason.trim().to_owned();
                self.post(Post::RenameBatch { name: batch.name, year: batch.year, new_name, new_year, reason })
            }
            Message::DeleteBatch(beatmap) => {
                let Some(batch) = self.batch_shown().cloned() else { return Vec::new() };
                if self.batch_sure != Some(beatmap) {
                    self.batch_sure = Some(beatmap);
                    return Vec::new();
                }
                self.batch_sure = None;
                if beatmap.is_none() {
                    self.batch = None;
                }
                let reason = self.reason.trim().to_owned();
                self.post(Post::DeleteBatch { name: batch.name, year: batch.year, beatmap, reason })
            }
            Message::ExcludeBatch(beatmap, excluded) => {
                let Some(batch) = self.batch_shown().cloned() else { return Vec::new() };
                self.batch_sure = None;
                let reason = self.reason.trim().to_owned();
                self.post(Post::ExcludeBatch { name: batch.name, year: batch.year, beatmap, excluded, reason })
            }
            Message::Loaded(found) => {
                if self.pending_batch.is_some() {
                    self.posting = false;
                    if found.is_err() {
                        // The post succeeded. A failed refresh must not offer
                        // to submit the same tournament a second time.
                        self.pending_batch = None;
                        self.adding = false;
                        self.notice = Some(w.t("desk-batch-added"));
                    }
                }
                if let Some(beatmap) = self.pending_review.take() {
                    self.posting = false;
                    if let Ok(desk) = &found {
                        self.inspected = None;
                        self.picked = desk.tasks.iter().any(|task| task.map.beatmap_id == beatmap).then_some(beatmap);
                    }
                }
                self.refreshing = None;
                self.loading = false;
                match found {
                    Ok(desk) => {
                        if self.training.as_ref().is_some_and(|training| training.landed(desk.versions.len())) {
                            self.training = None;
                        }
                        self.refresh_failed = false;
                        self.presence_failed = false;
                        self.take_desk(desk);
                        self.prefill_match();
                        if let Some((name, year)) = self.pending_batch.take() {
                            self.tournament = self.tournaments().iter().position(|batch| batch.corpus == "own-v1" && batch.year == year && batch.stage.as_deref() == Some(&name));
                            self.revisiting = None;
                            self.adding = false;
                            self.picking = false;
                            self.wiki_url.clear();
                            self.wiki_error = None;
                            self.notice = Some(w.t("desk-batch-added"));
                        }
                        let mut sets: Vec<Option<i64>> = self.desk.tasks.iter().map(|task| task.map.beatmapset_id).collect();
                        if self.tab == Tab::Batches {
                            sets.extend(self.batch_maps().into_iter().map(|(_, map)| map.beatmapset_id));
                        } else if self.tab == Tab::Label {
                            sets.extend(self.next_map().map(|(_, map)| map.beatmapset_id));
                        }
                        self.covered(sets)
                    }
                    Err(why) => {
                        self.failed = Some(why);
                        Vec::new()
                    }
                }
            }
            Message::Tab(tab) => {
                if tab == Tab::Label && self.tab == Tab::Label {
                    self.adding = false;
                }
                if tab == Tab::Batches && self.batch.is_none() {
                    if let Some(first) = self.desk.batches.first() {
                        self.batch_name = first.name.clone();
                        self.batch_year = first.year.to_string();
                    }
                }
                self.tab = tab;
                if tab == Tab::Duels {
                    self.prefill_match();
                }
                self.picking = false;
                self.slot_guide = false;
                self.failed = None;
                let sets: Vec<Option<i64>> = match tab {
                    Tab::Label => self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect(),
                    Tab::Batches => self.batch_maps().into_iter().map(|(_, map)| map.beatmapset_id).collect(),
                    _ => Vec::new(),
                };
                self.covered(sets)
            }
            Message::Filter(filter) => {
                self.filter = filter;
                self.picked = None;
                self.slot_guide = false;
                Vec::new()
            }
            Message::NotThis(moving) => {
                self.moving = moving;
                self.slot_guide = false;
                Vec::new()
            }
            Message::Pick(beatmap) => {
                self.inspecting = None;
                self.picked = Some(beatmap);
                self.moving = false;
                self.slot_guide = false;
                self.reason.clear();
                let set = self.task().and_then(|task| task.map.beatmapset_id);
                self.covered([set])
            }
            Message::Reason(said) => {
                self.reason = said;
                Vec::new()
            }
            Message::Decide(decision, slot) => {
                if self.posting || self.loading { return Vec::new(); }
                let Some(task) = self.task() else { return Vec::new() };
                let secondary = matches!(decision, "APPROVE" | "MOVE").then(|| self.secondary_for(task)).map(|pick| pick.filter(|pick| Some(pick) != slot.as_ref().or(task.slot.as_ref())));
                let grade = matches!(decision, "APPROVE" | "MOVE").then(|| (self.tier_for(task), self.marks_for(task)));
                let beatmap = task.map.beatmap_id;
                let post = Post::Review { beatmap, decision, slot, secondary, grade, reason: self.reason.trim().to_owned() };
                self.slot_guide = false;
                self.pending_review = Some(beatmap);
                self.post(post)
            }
            Message::Posted(said) => {
                self.posting = false;
                self.restoring = None;
                if said.is_err() {
                    self.pending_review = None;
                    self.training = None;
                    self.pending_label = None;
                    self.pending_batch = None;
                }
                match said {
                    Ok(()) => {
                        if self.pending_review.is_none() { self.inspected = None; }
                        if let Some((target, beatmap, label)) = self.pending_label.take() {
                            for cell in &mut self.desk.cells {
                                if cell.corpus == target.corpus && cell.year == target.year && cell.stage == target.stage && cell.slot == target.slot {
                                    if let Some(map) = cell.maps.iter_mut().find(|map| map.beatmap_id == beatmap) {
                                        map.label = label.clone();
                                        map.verified = true;
                                    }
                                }
                            }
                            self.skipped.insert(beatmap);
                            self.revisiting = None;
                        }
                        self.reason.clear();
                        self.moving = false;
                        self.confirming = false;
                        self.finalize_sure = false;
                        if self.pending_review.is_none() { self.picked = None; }
                        self.label = None;
                        self.match_id.clear();
                        self.game_id.clear();
                        self.loading = true;
                        self.posting = self.pending_review.is_some() || self.pending_batch.is_some();
                        let mut effects = vec![Effect::Load];
                        if let Some((slot, band)) = &self.band { effects.push(Effect::Cell(slot.clone(), *band)); }
                        effects
                    }
                    Err(why) if why == "NOTHING_NEW" => {
                        self.nothing_new = true;
                        Vec::new()
                    }
                    Err(why) => {
                        self.failed = Some(if why == "MODEL_UNAVAILABLE" { w.t("desk-discovery-no-model") } else if why == "BATCH_UNSUPPORTED" { w.t("desk-batch-unsupported") } else { why });
                        Vec::new()
                    }
                }
            }
            Message::Cover(set, handle) => {
                if let Some(handle) = handle {
                    if !self.covers.contains_key(&set) && !self.heroes.contains_key(&set) {
                        self.cover_came.came(&set.to_string(), std::time::Instant::now());
                    }
                    self.covers.insert(set, handle);
                }
                Vec::new()
            }
            Message::Hero(set, handle) => {
                self.hero_asked.remove(&set);
                if handle.is_none() {
                    self.hero_failed.insert(set, std::time::Instant::now());
                }
                if let Some(handle) = handle {
                    self.hero_failed.remove(&set);
                    if !self.heroes.contains_key(&set) && !self.covers.contains_key(&set) {
                        self.cover_came.came(&set.to_string(), std::time::Instant::now());
                    }
                    if self.heroes.insert(set, handle).is_none() {
                        self.hero_order.push_back(set);
                    }
                    while self.hero_order.len() > HEROES_MOST {
                        if let Some(oldest) = self.hero_order.pop_front() {
                            self.heroes.remove(&oldest);
                        }
                    }
                }
                Vec::new()
            }
            Message::Heard => {
                self.hearing = None;
                Vec::new()
            }
            Message::Hear(beatmap) => {
                self.silent = None;
                self.hearing = if self.hearing == Some(beatmap) { None } else { Some(beatmap) };
                vec![Effect::Hear(self.hearing)]
            }
            Message::Year(year) => {
                self.year = Some(year);
                self.cell = None;
                self.label = None;
                Vec::new()
            }
            Message::Cell(at) => {
                self.cell = Some(at);
                self.label = None;
                let sets: Vec<Option<i64>> = self.desk.cells.get(at).map(|cell| cell.maps.iter().map(|map| map.beatmapset_id).collect()).unwrap_or_default();
                self.covered(sets)
            }
            Message::Label(label) => {
                self.label = Some(label);
                Vec::new()
            }
            Message::SaveCell => {
                let Some(cell) = self.cell.and_then(|at| self.desk.cells.get(at)).cloned() else { return Vec::new() };
                let label = self.label.clone().unwrap_or_else(|| cell.shown());
                let reason = self.reason.trim().to_owned();
                self.post(Post::Label { cell, beatmap: None, label, reason })
            }
            Message::Band(slot, band) => {
                self.band = Some((slot.clone(), band));
                self.held.clear();
                vec![Effect::Cell(slot, band)]
            }
            Message::SlotGuide(open) => {
                self.slot_guide = open;
                Vec::new()
            }
            Message::Held(slot, band, found) => {
                if self.band.as_ref() != Some(&(slot, band)) { return Vec::new(); }
                match found {
                    Ok(held) => {
                        self.held = held;
                        let sets: Vec<Option<i64>> = self.held.iter().map(|map| map.beatmapset_id).collect();
                        return self.covered(sets);
                    }
                    Err(why) => self.failed = Some(why),
                }
                Vec::new()
            }
            Message::TrainingFocus => { self.training_selected = true; Vec::new() }
            Message::Version(version) => {
                self.training_selected = false;
                self.confirming = false;
                self.version = Some(version);
                Vec::new()
            }
            Message::Publish => {
                let Some(version) = self.version.clone().or_else(|| self.desk.versions.first().map(|found| found.version.clone())) else { return Vec::new() };
                let reason = self.reason.trim().to_owned();
                self.post(Post::Publish { version, reason })
            }
            Message::Train => {
                if self.posting || self.training.is_some() { return Vec::new(); }
                self.training = Some(Training::new(self.desk.versions.len()));
                self.training_selected = true;
                self.training_done = None;
                self.training_lost = false;
                self.training_failed = None;
                self.nothing_new = false;
                self.refreshing = None;
                self.posting = true;
                self.failed = None;
                vec![Effect::Train(self.reason.trim().to_owned())]
            }
            Message::TrainRefused(why) => {
                self.posting = false;
                self.training = None;
                self.training_selected = false;
                self.training_failed = Some(why);
                Vec::new()
            }
            Message::TrainStarted(said) => {
                self.posting = false;
                match said {
                    Ok(job) => {
                        if let Some(training) = self.training.as_mut() { training.job = job; }
                        self.reason.clear();
                        self.loading = true;
                        vec![Effect::Load]
                    }
                    Err(why) => {
                        if why == "NOTHING_NEW" {
                            self.training = None;
                            self.nothing_new = true;
                        } else if let Some(training) = &mut self.training {
                            training.disconnected = true;
                        }
                        Vec::new()
                    }
                }
            }
            Message::TrainingState(job, said) => {
                let Some(training) = self.training.as_mut().filter(|training| training.job.as_ref() == Some(&job)) else { return Vec::new() };
                training.asking = false;
                match said {
                    Ok(found) => self.observe_training(found),
                    Err(why) if why == "UNKNOWN_JOB" => {
                        self.training = None;
                        self.training_lost = true;
                        Vec::new()
                    }
                    Err(_) => { training.disconnected = true; Vec::new() }
                }
            }
            Message::Delete => {
                let Some(version) = self.version.clone().or_else(|| self.desk.versions.first().map(|found| found.version.clone())) else { return Vec::new() };
                if !self.confirming {
                    self.confirming = true;
                    return Vec::new();
                }
                let reason = self.reason.trim().to_owned();
                self.version = None;
                self.post(Post::Delete { version, reason })
            }
            Message::Restore(beatmap) => {
                if self.posting || self.loading { return Vec::new(); }
                if self.restoring != Some(beatmap) {
                    self.restoring = Some(beatmap);
                    return Vec::new();
                }
                self.restoring = None;
                let reason = self.reason.trim().to_owned();
                self.post(Post::Review { beatmap, decision: "RESTORE", slot: None, secondary: None, grade: None, reason })
            }
            Message::RestoreAbort => {
                self.restoring = None;
                Vec::new()
            }
            Message::Again => {
                if self.posting { return Vec::new(); }
                self.refreshing = None;
                if self.training.as_ref().is_some_and(Training::overdue) {
                    self.training = None;
                    self.training_lost = true;
                    return Vec::new();
                }
                if self.loading {
                    return Vec::new();
                }
                self.loading = true;
                vec![Effect::Load]
            }
            Message::Rollback => {
                let reason = self.reason.trim().to_owned();
                self.post(Post::Rollback { reason })
            }
            Message::Stuck(duel) => {
                self.confirming = false;
                self.finalize_sure = false;
                self.stuck = Some(duel);
                self.match_id.clear();
                self.game_id.clear();
                self.prefill_match();
                Vec::new()
            }
            Message::WatchDuel(duel) => self.desk.stuck.iter().find(|found| found.id == duel).map(|found| vec![Effect::Watch(found.running())]).unwrap_or_default(),
            Message::MatchId(said) => {
                self.match_id = crate::desk::match_of(&said).map(|found| found.to_string()).unwrap_or_else(|| said.chars().filter(char::is_ascii_digit).collect());
                self.finalize_sure = false;
                Vec::new()
            }
            Message::GameId(said) => {
                self.game_id = said.chars().filter(char::is_ascii_digit).collect();
                self.finalize_sure = false;
                Vec::new()
            }
            Message::Finalize => {
                let Some(duel) = self.stuck_shown().map(|found| found.id.clone()) else { return Vec::new() };
                let (Ok(match_id), Ok(game_id)) = (self.match_id.parse::<i64>(), self.game_id.parse::<i64>()) else { return Vec::new() };
                if !self.finalize_sure {
                    self.finalize_sure = true;
                    return Vec::new();
                }
                self.finalize_sure = false;
                let reason = self.reason.trim().to_owned();
                self.post(Post::Finalize { duel, match_id, game_id, reason })
            }
            Message::OpenMatch(match_id) => vec![Effect::Open(format!("https://osu.ppy.sh/community/matches/{match_id}"))],
            Message::JournalKind(kind) => {
                self.journal_kind = kind;
                Vec::new()
            }
            Message::JournalPerson(player) => {
                self.journal_person = player;
                Vec::new()
            }
            Message::JournalMore => {
                let Some(least) = self.desk.journal.iter().map(|entry| entry.id).min() else { return Vec::new() };
                if self.journal_more || self.journal_end { return Vec::new(); }
                self.journal_more = true;
                vec![Effect::Older(least)]
            }
            Message::JournalOlder(found) => {
                self.journal_more = false;
                match found {
                    Ok(older) => {
                        let least = self.desk.journal.iter().map(|entry| entry.id).min().unwrap_or(i64::MAX);
                        let fresh: Vec<_> = older.into_iter().filter(|entry| entry.id < least).collect();
                        self.journal_end = fresh.is_empty();
                        self.desk.journal.extend(fresh);
                    }
                    Err(why) => self.failed = Some(why),
                }
                Vec::new()
            }
            Message::CancelDuel => {
                let Some(duel) = self.stuck_shown().map(|found| found.id.clone()) else { return Vec::new() };
                if !self.confirming {
                    self.confirming = true;
                    return Vec::new();
                }
                let reason = self.reason.trim().to_owned();
                self.post(Post::Cancel { duel, reason })
            }
            Message::Tournament(at) => {
                if self.posting { return Vec::new(); }
                self.tournament = Some(at);
                self.revisiting = None;
                self.adding = false;
                self.picking = false;
                let sets: Vec<Option<i64>> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                self.covered(sets)
            }
            Message::MapLabel(label) => {
                if self.posting { return Vec::new(); }
                let Some((cell, map)) = self.next_map().map(|(cell, map)| (cell.clone(), map.clone())) else { return Vec::new() };
                self.pending_label = Some((cell.clone(), map.beatmap_id, label.clone()));
                let mut effects = self.post(Post::Label { cell, beatmap: Some(map.beatmap_id), label, reason: w.t("desk-label-reason") });
                let sets: Vec<Option<i64>> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                effects.extend(self.covered(sets));
                effects
            }
            Message::Revisit(cell, beatmap) => {
                if self.posting { return Vec::new(); }
                self.revisiting = Some((cell, beatmap));
                self.failed = None;
                let sets: Vec<_> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                self.covered(sets)
            }
            Message::ResumeLabels => {
                if self.posting { return Vec::new(); }
                self.revisiting = None;
                self.pending_label = None;
                let sets: Vec<_> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                self.covered(sets)
            }
            Message::Skip => {
                if self.posting { return Vec::new(); }
                self.pending_label = None;
                if let Some(beatmap) = self.next_map().map(|(_, map)| map.beatmap_id) {
                    self.skipped.insert(beatmap);
                }
                let sets: Vec<Option<i64>> = self.next_map().map(|(_, map)| map.beatmapset_id).into_iter().collect();
                self.covered(sets)
            }
            Message::LabelListTab(saved) => {
                self.label_saved_tab = saved;
                Vec::new()
            }
            Message::LabelHot(hot) => {
                if !self.label_hot_ready() { return Vec::new(); }
                match hot {
                    LabelHot::Hear => self.next_map().map(|(_, map)| map.beatmap_id).map(|id| self.step(Message::Hear(id), w)).unwrap_or_default(),
                    LabelHot::Slot(index) => desk::SLOTS.get(index).map(|slot| self.step(Message::MapLabel((*slot).to_owned()), w)).unwrap_or_default(),
                    LabelHot::Other => self.step(Message::MapLabel(desk::OTHER.to_owned()), w),
                    LabelHot::Next => {
                        if self.revisiting.is_some() {
                            self.step(Message::ResumeLabels, w)
                        } else {
                            self.step(Message::Skip, w)
                        }
                    }
                }
            }
            Message::Adding(on) => {
                self.adding = on;
                if on { self.tab = Tab::Label; }
                self.picking = false;
                self.wiki_error = None;
                Vec::new()
            }
            Message::WikiUrl(url) => {
                self.wiki_url = url;
                self.wiki_error = None;
                Vec::new()
            }
            Message::WikiLoad => {
                if self.wiki_loading || self.posting || self.wiki_url.trim().is_empty() {
                    return Vec::new();
                }
                self.wiki_loading = true;
                self.wiki_error = None;
                vec![Effect::LoadWiki(self.wiki_url.trim().to_owned())]
            }
            Message::WikiLoaded(result) => {
                self.wiki_loading = false;
                match result {
                    Ok(pool) => {
                        if self.name.trim().is_empty() && !pool.name.trim().is_empty() {
                            self.name = pool.name;
                        }
                        if self.year_text.trim().is_empty() && pool.year > 0 {
                            self.year_text = pool.year.to_string();
                        }
                        let text = pool.maps.iter()
                            .map(|item| if item.slot.is_empty() { item.beatmap_id.to_string() } else { format!("{} {}", item.slot, item.beatmap_id) })
                            .collect::<Vec<_>>()
                            .join("\n");
                        self.pool = Pool::with_text(&text);
                        self.wiki_error = None;
                    }
                    Err(why) => {
                        self.wiki_error = Some(match why.as_str() {
                            "NOT_FOUND" => w.t("desk-wiki-not-found"),
                            "EMPTY_POOL" => w.t("desk-wiki-empty"),
                            "400" => w.t("desk-wiki-bad-url"),
                            other if other.contains("osu-wiki") => w.t("desk-wiki-bad-url"),
                            other => w.with("desk-failed", &[("why", other.to_owned())]),
                        });
                    }
                }
                Vec::new()
            }
            Message::Name(said) => {
                self.name = said;
                Vec::new()
            }
            Message::YearText(said) => {
                self.year_text = said.chars().filter(char::is_ascii_digit).take(4).collect();
                Vec::new()
            }
            Message::SheetCell(row, column, value) => {
                self.pool.put(row, column, value);
                Vec::new()
            }
            Message::SheetPaste(row, column, value) => {
                self.pool.put(row, column, value);
                vec![Effect::ReadPaste(row, column)]
            }
            Message::SheetPasted(row, column, raw) => {
                if self.pool.paste(row, column, &raw) {
                    let lines = raw.trim_end_matches(['\n', '\r']).lines().count().max(1);
                    return vec![Effect::Focus(sheet_cell(row + lines - 1, column))];
                }
                Vec::new()
            }
            Message::SheetNext(row, column) => vec![Effect::Focus(sheet_cell(row + 1, column))],
            Message::Fold(slot) => {
                if !self.folded.remove(&slot) {
                    self.folded.insert(slot);
                }
                vec![Effect::Folded(self.folded.iter().cloned().collect())]
            }
            Message::FoldReserve => {
                let reserve: Vec<String> = self.catalog_slots().into_iter().filter(|slot| !desk::SLOTS.contains(&slot.as_str())).collect();
                let all_folded = !reserve.is_empty() && reserve.iter().all(|slot| self.folded.contains(slot));
                if all_folded {
                    for slot in &reserve {
                        self.folded.remove(slot);
                    }
                } else {
                    for slot in reserve {
                        self.folded.insert(slot);
                    }
                }
                vec![Effect::Folded(self.folded.iter().cloned().collect())]
            }
            Message::UnfoldAll => {
                self.folded.clear();
                vec![Effect::Folded(Vec::new())]
            }
            Message::StarsReset => {
                self.stars = None;
                Vec::new()
            }
            Message::AddTournament => {
                let year = if self.year_text.is_empty() { 0 } else if let Ok(year) = self.year_text.parse::<i32>() { year } else { return Vec::new() };
                let pool = self.pool.text();
                if self.name.trim().is_empty() || pool.trim().is_empty() {
                    return Vec::new();
                }
                let post = Post::Tournament { name: self.name.trim().to_owned(), year, pool, reason: w.with("desk-tournament-reason", &[("name", self.name.trim().to_owned())]) };
                if self.posting || self.loading { return Vec::new(); }
                self.pending_batch = Some((self.name.trim().chars().take(32).collect(), year));
                self.notice = None;
                self.post(post)
            }
            Message::Player(said) => {
                self.player = said;
                Vec::new()
            }
            Message::Role(role) => {
                self.role = Some(role);
                Vec::new()
            }
            Message::Grant => {
                let (who, Some(role)) = (self.player.trim().to_owned(), self.role) else { return Vec::new() };
                if who.is_empty() {
                    return Vec::new();
                }
                let reason = self.reason.trim().to_owned();
                self.post(Post::Grant { who, role: role.to_owned(), reason })
            }
            Message::Revoke(player, role) => {
                if self.revoking.as_ref() != Some(&(player, role.clone())) {
                    self.revoking = Some((player, role));
                    return Vec::new();
                }
                self.revoking = None;
                let reason = self.reason.trim().to_owned();
                self.post(Post::Revoke { player, role, reason })
            }
        }
    }

    fn stuck_shown(&self) -> Option<&desk::Stuck> {
        self.stuck.as_ref().and_then(|id| self.desk.stuck.iter().find(|found| found.id == *id)).or_else(|| self.desk.stuck.first())
    }
}

fn add_failure(w: &Words, why: &str) -> String {
    match why {
        "MAP_NOT_FOUND" | "NOT_STANDARD" | "MAP_LENGTH" | "TRIMMED" | "NO_FILE" | "PARSE_FAILED" | "REJECTED_STAYS" | "UNKNOWN_SLOT" | "SERVICE_RECOVERING" | "FORBIDDEN" | "STARS_RANGE" => {
            w.t(&format!("desk-add-map-{}", why.to_lowercase().replace('_', "-")))
        }
        "404" | "405" => w.t("desk-add-map-unsupported"),
        _ => w.with("desk-failed", &[("why", why.to_owned())]),
    }
}

pub fn version_name(w: &Words, version: &str) -> String {
    match version.strip_prefix("kamerton-").and_then(|number| number.parse::<u32>().ok()) {
        Some(number) => w.with("desk-kamerton", &[("number", number.to_string())]),
        None => short_version(version),
    }
}

pub fn short_version(version: &str) -> String {
    let parts: Vec<&str> = version.split('-').collect();
    match parts.as_slice() {
        [name, stamp, count] if stamp.len() == 12 && stamp.chars().all(|c| c.is_ascii_digit()) => format!("{name}-{}-{count}", &stamp[4..8]),
        _ => version.to_owned(),
    }
}

#[cfg(test)]
const TAGS_SHOWN: usize = 30;

#[cfg(test)]
fn shown_tags(raw: &str) -> String {
    let all: Vec<&str> = raw.split_whitespace().collect();
    match all.len().checked_sub(TAGS_SHOWN) {
        Some(left) if left > 0 => format!("{} +{left}", all[..TAGS_SHOWN].join(" ")),
        _ => all.join(" "),
    }
}

fn skill(w: &Words, slot: &str) -> String {
    let key = format!("desk-skill-{}", slot.to_lowercase());
    let said = w.t(&key);
    if said == format!("[{key}]") { String::new() } else { said }
}

fn slot_rule(w: &Words, slot: &str) -> Option<String> {
    (desk::SLOTS.contains(&slot) || RESERVE.contains(&slot))
        .then(|| w.t(&format!("desk-rule-{}", slot.to_ascii_lowercase())))
}

fn with_slot_rule<'a>(w: &Words, slot: &str, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    with_slot_rule_key(w, slot, None, content)
}

fn with_slot_rule_key<'a>(w: &Words, slot: &str, key: Option<String>, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    match slot_rule(w, slot) {
        Some(rule) => {
            let tip = crate::tip::Tip::new(content, rule);
            match key {
                Some(keys) => tip.keys(keys).into(),
                None => tip.into(),
            }
        }
        None => content.into(),
    }
}

fn stage_name(w: &Words, stage: &str) -> String {
    let key = format!("desk-stage-{}", stage.replace(' ', "-"));
    let said = w.t(&key);
    if said == key { stage.to_owned() } else { said }
}

fn feature(w: &Words, path: &str) -> String {
    if let Some((mods, inner)) = path.split_once(':') {
        return w.with("desk-feature-with", &[("feature", feature(w, inner)), ("mods", mods.trim_start_matches("NF").to_owned())]);
    }
    let key = format!("desk-feature-{}", path.replace(['.', '_'], "-"));
    let said = w.t(&key);
    if said == format!("[{key}]") { path.to_owned() } else { said }
}

fn ago(w: &Words, stamp: Option<&str>, now: i64) -> String {
    let Some(at) = stamp.and_then(crate::clock::parse_rfc3339_seconds) else { return String::new() };
    let seconds = (now - at).max(0);
    match seconds {
        0..120 => w.t("duels-just-now"),
        120..3600 => w.with("desk-minutes", &[("count", (seconds / 60).to_string())]),
        3600..86_400 => w.with("desk-hours", &[("count", (seconds / 3600).to_string())]),
        86_400..172_800 => w.t("desk-yesterday"),
        _ => w.n("desk-days", (seconds / 86_400) as u64),
    }
}

fn panel<'a>(inside: Element<'a, Message>) -> Element<'a, Message> {
    container(inside).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface)).into()
}

fn tight<'a>(said: String, size: f32, colour: Color) -> Element<'a, Message> {
    text(said).size(size).font(theme::SANS_SEMI).color(ui::faded(colour)).wrapping(iced::widget::text::Wrapping::None).into()
}

fn chip_k<'a>(said: String, on: bool, press: Message, k: f32) -> Element<'a, Message> {
    button(container(words(said, 13.0 * k, if on { INK } else { MUTED })).center_y(30.0 * k))
        .padding([0.0, 12.0 * k])
        .style(ui::button_faded(workspace::choice(on)))
        .on_press(press)
        .into()
}

fn main_button_k<'a>(said: String, on: Option<Message>, k: f32) -> Element<'a, Message> {
    primary_action(tight(said, theme::BODY * k, Color::WHITE), on, k)
}

fn primary_action<'a>(content: Element<'a, Message>, on: Option<Message>, k: f32) -> Element<'a, Message> {
    let made = button(container(content).center_x(Length::Fill).center_y((theme::CONTROL_HEIGHT + 6.0) * k))
        .width(Length::Fill)
        .padding([0.0, 14.0 * k])
        .style(ui::button_faded(theme::primary));
    match on {
        Some(message) => made.on_press(message).into(),
        None => made.into(),
    }
}

pub fn map_page(beatmap: i64) -> String {
    format!("https://osu.ppy.sh/b/{beatmap}")
}

pub fn game_page(beatmap: i64) -> String {
    format!("osu://b/{beatmap}")
}

fn link_button<'a>(w: &Words, state: &State, beatmap: i64, side: f32) -> Element<'a, Message> {
    let icon = 16.0 * (side / 38.0).max(32.0 / 38.0);
    let made = |mark: Icon, press: Message, said: String| -> Element<'a, Message> {
        ui::tip(button(container(glyph(mark, icon, INK)).center_x(side).center_y(side)).padding(0).style(quiet(false, theme::CONTROL_RADIUS)).on_press(press), said)
    };
    let site = made(Icon::External, Message::Open(beatmap), w.t("desk-open-site"));
    if state.supporter {
        row![site, made(Icon::Play, Message::OpenInGame(beatmap), w.t("desk-open-game"))].spacing(6).into()
    } else {
        site
    }
}

fn listen_button<'a>(w: &Words, state: &State, beatmap: i64, high: f32) -> Element<'a, Message> {
    let on = state.hearing == Some(beatmap);
    let said = if state.silent == Some(beatmap) { w.t("desk-no-preview") } else { w.t("desk-listen") };
    let k = (high / 38.0).max(32.0 / 38.0);
    let inside = row![glyph(Icon::Volume, 16.0 * k, INK), tight(said, theme::BODY * k, INK)].spacing(8).align_y(Alignment::Center);
    button(container(inside).center_x(Length::Fill).center_y(high))
        .width(Length::Fill)
        .padding([0, 12])
        .style(quiet(on, theme::CONTROL_RADIUS))
        .on_press(Message::Hear(beatmap))
        .into()
}

fn listen_mark<'a>(w: &Words, state: &State, beatmap: i64, side: f32) -> Element<'a, Message> {
    let said = if state.silent == Some(beatmap) { w.t("desk-no-preview") } else { w.t("desk-listen") };
    let made = button(container(glyph(Icon::Volume, 16.0 * (side / 38.0).max(32.0 / 38.0), INK)).center_x(side).center_y(side))
        .padding(0)
        .style(quiet(state.hearing == Some(beatmap), theme::CONTROL_RADIUS))
        .on_press(Message::Hear(beatmap));
    ui::tip(made, said)
}

fn line_button_k<'a>(said: String, on: Option<Message>, k: f32) -> Element<'a, Message> {
    button(container(tight(said, theme::BODY * k, INK)).center_x(Length::Fill).center_y((theme::CONTROL_HEIGHT + 6.0) * k)).padding([0.0, 12.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press_maybe(on).into()
}

fn quiet(on: bool, radius: f32) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    ui::button_faded(move |theme, status| {
        let mut style = workspace::choice(on)(theme, status);
        style.border.radius = radius.into();
        style
    })
}

fn field_k<'a>(hint: String, value: &str, on: fn(String) -> Message, k: f32) -> Element<'a, Message> {
    text_input(&hint, value).on_input(on).font(theme::SANS).size(15.0 * k).padding([11.0 * k, 14.0 * k]).width(Length::Fill).style(theme::field_faded(ui::fade())).into()
}

fn heading_k<'a>(k: f32, said: String) -> Element<'a, Message> {
    strong(said, 17.0 * k, INK)
}

fn main_button_kk<'a>(k: f32, said: String, on: Option<Message>) -> Element<'a, Message> {
    main_button_k(said, on, k)
}

fn field_kk<'a>(k: f32, hint: String, value: &str, on: fn(String) -> Message) -> Element<'a, Message> {
    field_k(hint, value, on, k)
}

fn labelled_k<'a>(k: f32, caption: String, inside: Element<'a, Message>) -> Element<'a, Message> {
    column![words(caption, 13.0 * k, FAINT), inside].spacing(6).width(Length::Fill).into()
}

fn tile<'a>(fill: Color, frame: Option<(Color, f32)>, inside: Element<'a, Message>, press: Option<Message>) -> Element<'a, Message> {
    let fill = ui::faded(fill);
    let frame = frame.map(|(colour, width)| (ui::faded(colour), width));
    let made = container(inside).padding([9, 9]).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: frame.map_or(Border { radius: 12.0.into(), ..Border::default() }, |(colour, width)| Border { color: colour, width, radius: 12.0.into() }),
        ..container::Style::default()
    });
    match press {
        Some(message) => mouse_area(made).on_press(message).interaction(mouse::Interaction::Pointer).into(),
        None => made.into(),
    }
}

fn cover<'a>(state: &State, set: Option<i64>, wide: f32, high: f32, radius: f32) -> Element<'a, Message> {
    let shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    framed(set.and_then(|set| state.covers.get(&set)), wide, high, radius, shown)
}

fn hero_cover<'a>(state: &State, set: Option<i64>, wide: f32, high: f32, radius: f32) -> Element<'a, Message> {
    let shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    framed(state.hero(set), wide, high, radius, shown)
}

fn framed<'a>(picture: Option<&image::Handle>, wide: f32, high: f32, radius: f32, shown: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    let base = container(Space::new()).width(wide).height(high).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: radius.into(), ..Border::default() },
        ..container::Style::default()
    });
    match picture {
        Some(handle) => stack![base, container(ui::inset_picture_seen(handle.clone(), radius, shown)).width(wide).height(high)].into(),
        None => base.into(),
    }
}

fn one_line<'a>(said: String, size: f32, colour: Color, font: iced::Font) -> Element<'a, Message> {
    ui::marquee(vec![ui::piece(said, font, size, colour)]).into()
}

fn map_heading<'a>(version: Option<&str>, title: Option<&str>, beatmap: i64, size: f32) -> Element<'a, Message> {
    map_heading_toned(version, title, beatmap, size, INK)
}

fn map_heading_toned<'a>(version: Option<&str>, title: Option<&str>, beatmap: i64, size: f32, colour: Color) -> Element<'a, Message> {
    let song = title.filter(|said| !said.is_empty()).map(str::to_owned).unwrap_or_else(|| beatmap.to_string());
    let pieces = match version.filter(|said| !said.is_empty()) {
        Some(diff) => vec![
            ui::piece(song, theme::SANS_SEMI, size, colour),
            ui::piece(format!("  {diff}"), theme::SANS, (size * 0.92).max(11.0), MUTED),
        ],
        None => vec![ui::piece(song, theme::SANS_SEMI, size, colour)],
    };
    ui::marquee(pieces).into()
}

fn stars_of<'a>(stars: Option<f32>, size: f32) -> Element<'a, Message> {
    match stars {
        Some(value) => crate::dossier::star_pill(format!("{value:.2}").replace('.', ","), value, size),
        None => Space::new().into(),
    }
}

fn tabs<'a>(w: &Words, state: &State, roles: &[String], k: f32) -> Element<'a, Message> {
    let mut line = row![].spacing(4).align_y(Alignment::Center);
    for tab in Tab::ALL.into_iter().filter(|tab| tab.open(roles)) {
        let on = tab == state.tab;
        let mut inside = row![strong(w.t(tab.key()), 15.0 * k, if on { INK } else { MUTED })].spacing(8).align_y(Alignment::Center);
        let count = match tab {
            Tab::Queue => state.tasks().len(),
            Tab::Duels => state.desk.stuck.iter().filter(|duel| duel.stuck).count(),
            _ => 0,
        };
        if count > 0 {
            let fill = ui::faded(ACCENT);
            inside = inside.push(container(strong(count.to_string(), 12.0 * k, Color::WHITE)).padding([1.0 * k, 7.0 * k]).style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { radius: 9.0.into(), ..Border::default() },
                ..container::Style::default()
            }));
        }
        let made = button(container(inside).center_y(40.0 * k)).padding([0.0, 14.0 * k]).on_press(Message::Tab(tab)).style(ui::button_faded(move |theme, status| { let mut style = workspace::choice(on)(theme, status); style.border.width = 0.0; style }));
        line = line.push(occupancy::mark(state, made.into(), on, 8.0, |person| person.section == tab.key().trim_start_matches("desk-tab-")));
    }
    container(container(line.wrap().vertical_spacing(6)).id(iced::widget::Id::new("desk-tabs"))).center_x(Length::Fill).into()
}

fn reason_colour(task: &Task) -> Color {
    match task.reason.as_str() {
        "uncertain_revealed" | "uncertain" | "doubted" => UNSURE,
        "unassigned" => MUTED,
        "manual" => MUTED,
        _ => BAD,
    }
}

fn filter_tile<'a>(label: String, count: usize, on: bool, press: Message, k: f32) -> Element<'a, Message> {
    let badge = tight(count.to_string(), 12.0 * k, if on { INK } else if count > 0 { FAINT } else { Color::from_rgba(1.0, 1.0, 1.0, 0.25) });
    let inside = row![
        container(one_line(label, 12.5 * k, if on { INK } else { MUTED }, if on { theme::SANS_SEMI } else { theme::SANS })).width(Length::Fill),
        badge,
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    button(container(inside).padding([0.0, 9.0 * k]).width(Length::Fill).center_y(32.0 * k))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if on {
                Color::from_rgba(ACCENT.r, ACCENT.g, ACCENT.b, if hovered { 0.20 } else { 0.14 })
            } else if hovered {
                selected_fill()
            } else {
                ROW
            };
            let border = if on {
                PICKED
            } else if hovered {
                Color::from_rgba(1.0, 1.0, 1.0, 0.10)
            } else {
                Color::from_rgba(1.0, 1.0, 1.0, 0.03)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border, width: 1.0, radius: theme::CONTROL_RADIUS.into() },
                text_color: if on { INK } else { MUTED },
                ..button::Style::default()
            }
        }))
        .on_press(press)
        .into()
}

fn status_banner<'a>(said: String, tone: Color, press: Option<Message>, k: f32) -> Element<'a, Message> {
    let dot_col = ui::faded(tone);
    let dot = container(Space::new().width(7.0 * k).height(7.0 * k)).style(move |_| container::Style {
        background: Some(Background::Color(dot_col)),
        border: Border { radius: 999.0.into(), ..Border::default() },
        ..container::Style::default()
    });
    let inside = row![dot, words(said, 12.5 * k, tone)].spacing(8).align_y(Alignment::Center);
    let make_style = move |hovered: bool| {
        let bg = Color::from_rgba(tone.r, tone.g, tone.b, if hovered { 0.16 } else { 0.10 });
        let border = Color::from_rgba(tone.r, tone.g, tone.b, if hovered { 0.42 } else { 0.26 });
        (bg, border)
    };
    if let Some(message) = press {
        button(container(inside).padding([8.0 * k, 11.0 * k]).width(Length::Fill))
            .width(Length::Fill)
            .padding(0)
            .style(ui::button_faded(move |_, status| {
                let (bg, border) = make_style(matches!(status, button::Status::Hovered | button::Status::Pressed));
                button::Style {
                    background: Some(Background::Color(bg)),
                    border: Border { color: border, width: 1.0, radius: 10.0.into() },
                    text_color: tone,
                    ..button::Style::default()
                }
            }))
            .on_press(message)
            .into()
    } else {
        let (bg, border) = make_style(false);
        let bg = ui::faded(bg);
        let border = ui::faded(border);
        container(inside)
            .padding([8.0 * k, 11.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border, width: 1.0, radius: 10.0.into() },
                ..container::Style::default()
            })
            .into()
    }
}

fn queue_view<'a>(w: &Words, state: &'a State, now: i64, k: f32, wide: f32) -> Element<'a, Message> {
    let count_for = |filter: Filter| -> usize {
        let mut sets = HashSet::new();
        state.matching_tasks(filter).into_iter().filter(|task| {
            sets.insert(task.map.beatmapset_id.map(|id| (true, id)).unwrap_or((false, task.map.beatmap_id)))
        }).count()
    };
    let mut filters = column![].spacing(6);
    for pair in Filter::ALL.chunks(2) {
        let mut line = row![].spacing(6);
        for &filter in pair {
            line = line.push(filter_tile(w.t(filter.key()), count_for(filter), state.filter == filter, Message::Filter(filter), k));
        }
        filters = filters.push(line);
    }
    let picked = state.task().map(|task| task.map.beatmap_id);
    let mut list = column![].spacing(6);
    for task in state.tasks() {
        let map = state.shown_map(&task.map);
        let on = picked == Some(task.map.beatmap_id) || state.task().is_some_and(|chosen| task.map.beatmapset_id.is_some() && task.map.beatmapset_id == chosen.map.beatmapset_id);
        let mut tags = row![].spacing(6).align_y(Alignment::Center);
        if let Some(slot) = task.slot.as_deref().filter(|_| task.kind != "unassigned") {
            tags = tags.push(tag(slot, k));
        }
        if task.reason != "doubted" {
            tags = tags.push(strong(w.t(&format!("desk-reason-{}", task.reason.replace('_', "-"))), 12.0 * k, reason_colour(task)));
        }
        let mut meta_col = column![map_heading(map.version.as_deref(), map.title.as_deref(), map.beatmap_id, 13.5 * k)].spacing(2).width(Length::Fill);
        if let Some(artist) = map.artist.as_deref().filter(|said| !said.is_empty()) {
            meta_col = meta_col.push(one_line(artist.to_owned(), 12.0 * k, MUTED, theme::SANS));
        }
        meta_col = meta_col.push(tags);
        let inside = row![
            cover(state, map.beatmapset_id, 60.0 * k, 38.0 * k, 7.0),
            meta_col,
            tight(ago(w, task.since.as_deref(), now), 12.0 * k, FAINT),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let fill = if on { selected_fill() } else { ROW };
        list = list.push(occupancy::mark(state, tile(fill, None, inside.into(), Some(Message::Pick(task.map.beatmap_id))), on, 12.0, |person| person.beatmap == Some(map.beatmap_id)));
    }
    if state.tasks().is_empty() {
        list = list.push(if state.loading {
            ui::loading_centered(24.0 * k)
        } else {
            words(w.t("desk-queue-empty"), 14.0, FAINT)
        });
    }
    let (low, high) = state.stars.unwrap_or((0.0, crate::carousel::STARS_TOP));
    let edge = |value| if value >= crate::carousel::STARS_TOP { "∞".to_owned() } else { w.decimal(value, 1) };
    let mut range_head = row![
        words(w.t("filter-stars"), 12.5 * k, MUTED),
        Space::new().width(Length::Fill),
        tight(format!("{}–{}", edge(low), edge(high)), 12.5 * k, if state.stars.is_some() { ACCENT } else { INK }),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if state.stars.is_some() {
        range_head = range_head.push(
            button(tight("×".to_owned(), 13.0 * k, MUTED))
                .padding([0.0, 5.0 * k])
                .style(quiet(false, 6.0))
                .on_press(Message::StarsReset),
        );
    }
    let range_fill = ui::faded(ROW);
    let range_border = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    let ranges = container(
        column![
            range_head,
            iced::widget::canvas(crate::main_screen::select::StarBar { low, high, alpha: ui::fade(), on_at: Message::StarsAt, on_done: || Message::StarsDone }).width(Length::Fill).height(crate::main_screen::select::BAR_H),
        ]
        .spacing(6),
    )
    .padding([9.0 * k, 11.0 * k])
    .width(Length::Fill)
    .id(iced::widget::Id::new("desk-star-range"))
    .style(move |_| container::Style {
        background: Some(Background::Color(range_fill)),
        border: Border { color: range_border, width: 1.0, radius: 10.0.into() },
        ..container::Style::default()
    });
    let aside = container(column![filters, ranges, scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)].spacing(10)).padding(14).width(344.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    let detail: Element<'a, Message> = match state.task() {
        Some(task) => task_detail(w, state, task, k, wide),
        None => container(if state.loading {
            ui::loading_centered(28.0 * k)
        } else {
            words(w.t("desk-queue-empty"), 14.0, FAINT)
        }).padding(20).width(Length::Fill).into(),
    };
    row![aside, container(detail).max_width(1040.0)].spacing(14).height(Length::Fill).into()
}

fn task_detail<'a>(w: &Words, state: &'a State, task: &Task, k: f32, wide: f32) -> Element<'a, Message> {
    let map = &state.shown_map(&task.map);
    let veil = crate::duel_view::veil_fill();
    let card = stack![
        hero_cover(state, map.beatmapset_id, 280.0 * k, 160.0 * k, 14.0),
        container(column![
            row![task.slot.as_deref().filter(|_| task.kind != "unassigned").map(|slot| tag(slot, k)).unwrap_or_else(|| Space::new().into()), Space::new().width(Length::Fill), container(stars_of(map.stars, 12.0 * k)).id(iced::widget::Id::new("desk-map-stars"))].align_y(Alignment::Center),
            Space::new().height(Length::Fill),
            map_heading(map.version.as_deref(), map.title.as_deref(), map.beatmap_id, 16.0 * k),
            row![
                container(one_line(map.artist.clone().unwrap_or_default(), 13.0 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true),
                map.ranked_status.as_deref().filter(|status| !status.is_empty()).map(|status| status_pill(w, status, k)).unwrap_or_else(|| Space::new().into()),
            ].spacing(8).align_y(Alignment::Center),
        ].spacing(4))
        .padding(12.0 * k)
        .width(280.0 * k)
        .height(160.0 * k)
        .align_y(iced::alignment::Vertical::Bottom)
        .style(move |_| container::Style { background: Some(veil), border: Border { radius: 14.0.into(), ..Border::default() }, ..container::Style::default() }),
    ];
    let card = occupancy::mark(state, card.into(), true, 14.0, |person| person.beatmap == Some(map.beatmap_id));
    let mut difficulties = row![].spacing(6);
    if let Some(set) = map.beatmapset_id {
        let versions: Vec<_> = state.matching_tasks(state.filter).into_iter().filter(|other| other.map.beatmapset_id == Some(set)).collect();
        for other in versions.iter().filter(|_| versions.len() > 1) {
            difficulties = difficulties.push(chip_k(other.map.version.clone().unwrap_or_else(|| other.map.beatmap_id.to_string()), other.map.beatmap_id == map.beatmap_id, Message::Pick(other.map.beatmap_id), k));
        }
    }
    let ready = !state.posting;
    let ask = |message: Message| ready.then_some(message);
    let (caption, question, answers): (String, String, Element<'a, Message>) = match (task.kind.as_str(), task.slot.clone()) {
        ("review", Some(slot)) if state.moving => {
            let mut buttons = row![].spacing(6).align_y(Alignment::Center);
            for other in desk::SLOTS.into_iter().filter(|other| *other != slot) {
                let made = button(container(tag(other, k)).center_y(36.0 * k)).padding([0.0, 6.0 * k]).style(quiet(false, 9.0));
                buttons = buttons.push(with_slot_rule(w, other, made.on_press_maybe(ask(Message::Decide("MOVE", Some(other.to_owned()))))));
            }
            buttons = buttons.push(container(line_button_k(w.t("desk-fits-none"), ask(Message::Decide("REJECT", None)), k)).width(Length::Shrink));
            buttons = buttons.push(container(line_button_k(w.t("desk-back"), Some(Message::NotThis(false)), k)).width(Length::Shrink));
            let answers = column![buttons.wrap().vertical_spacing(6), spare_slots(w, state, "MOVE", ready, k)].spacing(10);
            (w.with("desk-not-slot", &[("slot", slot.clone())]), w.t("desk-which-then"), answers.into())
        }
        ("review", Some(slot)) => {
            let caption = if task.reason == "manual" { w.t("desk-edit-map") } else if task.reason.starts_with("uncertain") || task.reason == "doubted" { w.with("desk-ask-uncertain", &[("slot", slot.clone())]) } else { w.with("desk-ask-feedback", &[("slot", slot.clone())]) };
            let buttons = row![
                container(process_button(w, state, w.with("desk-yes", &[("slot", slot.clone())]), ask(Message::Decide("APPROVE", None)), k)).width(Length::Shrink),
                container(line_button_k(w.with("desk-no", &[("slot", slot.clone())]), (!state.posting).then_some(Message::NotThis(true)), k)).width(Length::Shrink),
                container(line_button_k(w.t("desk-quarantine"), ask(Message::Decide("QUARANTINE", None)), k)).width(Length::Shrink),
                container(line_button_k(w.t("desk-remove-map"), ask(Message::Decide("REJECT", None)), k)).width(Length::Shrink),
            ]
            .spacing(8)
            .wrap()
            .vertical_spacing(8);
            (caption, w.with("desk-is-it", &[("skill", first_lower(&skill(w, &slot)))]), buttons.into())
        }
        _ => {
            let mut buttons = row![].spacing(6).align_y(Alignment::Center);
            let tagged = |slot: &str| map.tags.as_ref().is_some_and(|tags| tags.slots.iter().any(|held| held == slot));
            for slot in desk::SLOTS {
                let made = button(container(tag(slot, k)).center_y(36.0 * k)).padding([0.0, 6.0 * k]).style(quiet(tagged(slot), 9.0));
                buttons = buttons.push(with_slot_rule(w, slot, made.on_press_maybe(ask(Message::Decide("APPROVE", Some(slot.to_owned()))))));
            }
            buttons = buttons.push(container(line_button_k(w.t("desk-quarantine"), ask(Message::Decide("QUARANTINE", None)), k)).width(Length::Shrink));
            let answers = column![buttons.wrap().vertical_spacing(6), spare_slots(w, state, "APPROVE", ready, k)].spacing(10);
            (w.t("desk-ask-unassigned"), w.t("desk-which-slot"), answers.into())
        }
    };
    let under = row![listen_button(w, state, map.beatmap_id, 38.0 * k), link_button(w, state, map.beatmap_id, 38.0 * k)].spacing(8).width(280.0 * k);
    let mut facts = row![].spacing(6).width(280.0 * k);
    for (key, name) in [("cs", "CS"), ("ar", "AR"), ("od", "OD"), ("hp", "HP")] {
        if let Some(value) = map.settings.get(key) {
            facts = facts.push(fact(name.to_owned(), w.decimal(f64::from(*value), 1), k));
        }
    }
    if let Some(bpm) = map.bpm.filter(|bpm| bpm.is_finite() && *bpm > 0.0) {
        facts = facts.push(fact("BPM".into(), w.decimal(f64::from(bpm), 0), k));
    }
    if let Some(length) = map.length.filter(|length| *length > 0.0) {
        let seconds = length.round() as u32;
        facts = facts.push(fact(w.t("desk-length"), format!("{}:{:02}", seconds / 60, seconds % 60), k));
    }
    let reason = column![words(w.t("desk-reason"), 13.0 * k, MUTED), field_k(String::new(), &state.reason, Message::Reason, k)].spacing(6);
    let _ = caption;
    let guide_slot = (!state.moving).then(|| task.slot.as_deref()).flatten().filter(|slot| slot_rule(w, slot).is_some());
    let decision: Element<'a, Message> = if state.slot_guide {
        if let Some(slot) = guide_slot {
            container(slot_guide_view(w, slot, "desk-back", k))
                .width(Length::Fill)
                .height(Length::Fixed(460.0 * k))
                .into()
        } else {
            column![bold(question, 24.0 * k, INK), container(answers).padding(Padding { top: 4.0 * k, bottom: 8.0 * k, ..Padding::ZERO }), grade_row(w, state, task, k), secondary_row(w, state, task, k), reason]
                .spacing(8)
                .width(Length::Fill)
                .into()
        }
    } else {
        let mut q_row = row![bold(question, 24.0 * k, INK)].spacing(8).align_y(Alignment::Center);
        if guide_slot.is_some() {
            let help_btn = ui::tip(
                button(container(glyph(Icon::Help, 16.0 * k, MUTED)).center_x(28.0 * k).center_y(28.0 * k))
                    .padding(0)
                    .style(quiet(false, 8.0))
                    .on_press(Message::SlotGuide(true)),
                w.t("desk-guide-open"),
            );
            q_row = q_row.push(help_btn);
        }
        let mut dec = column![q_row].spacing(8).width(Length::Fill);
        if !task.warnings.is_empty() {
            let mut warns = row![].spacing(6).align_y(Alignment::Center);
            for code in &task.warnings {
                warns = warns.push(warning_badge(w, code, k));
            }
            dec = dec.push(warns.wrap().vertical_spacing(4));
        }
        dec.push(container(answers).padding(Padding { top: 4.0 * k, bottom: 8.0 * k, ..Padding::ZERO }))
            .push(grade_row(w, state, task, k))
            .push(secondary_row(w, state, task, k))
            .push(reason)
            .into()
    };
    let mut summary = column![card].spacing(8);
    if let (false, Some(plain)) = (map.mods.is_empty(), map.plain_stars) {
        summary = summary.push(row![meta_pill("NM".into(), k), stars_of(Some(plain), 12.0 * k)].spacing(8).align_y(Alignment::Center));
    }
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    let mut told = false;
    if let Some(tags) = map.tags.as_ref() {
        for said in tags.tournaments.iter().map(|tag| tag_tournament(tag)).chain(tags.stages.iter().map(|stage| tag_stage(w, stage))) {
            chips = chips.push(meta_pill(said, k));
            told = true;
        }
        for slot in &tags.slots {
            chips = chips.push(tag(slot, k));
            told = true;
        }
    }
    if told {
        summary = summary.push(container(chips.wrap().vertical_spacing(6)).width(280.0 * k));
    }
    let summary = summary.push(facts.wrap().vertical_spacing(6)).push(under);
    let top: Element<'a, Message> = if wide < 800.0 {
        column![summary, decision].spacing(16).into()
    } else { row![summary, decision].spacing(22.0 * k).into() };
    let mut why = column![].spacing(8);
    if let Some(guess) = &map.model {
        for odds in guess.top.iter().filter(|odds| odds.slot != desk::OTHER) {
            let chosen = Some(&odds.slot) == task.slot.as_ref() || (task.slot.is_none() && Some(&odds.slot) == guess.slot.as_ref());
            why = why.push(row![container(tag(&odds.slot, k)).width(56.0 * k), bar(odds.probability, if chosen { ACCENT } else { MUTED }), container(strong(format!("{:.0}%", odds.probability * 100.0), 14.0 * k, INK)).width(44.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(10).align_y(Alignment::Center));
        }
        let mut reasons = column![].spacing(5).padding(Padding { top: 6.0 * k, ..Padding::ZERO });
        for reason in guess.reasons.iter().take(3) {
            let (sign, colour) = if reason.weight >= 0.0 { ("+", GOOD) } else { ("−", BAD) };
            let level = match reason.level {
                Some(level) if level > 0.5 => w.t("desk-level-above"),
                Some(level) if level < -0.5 => w.t("desk-level-below"),
                Some(_) => w.t("desk-level-usual"),
                None => String::new(),
            };
            reasons = reasons.push(row![container(strong(sign.to_owned(), 14.0 * k, colour)).width(14.0 * k), words(feature(w, &reason.feature), 14.0 * k, MUTED), words(level, 13.0 * k, FAINT)].spacing(10).align_y(Alignment::Center));
        }
        why = why.push(reasons);
    } else {
        why = why.push(words(w.t("desk-no-model"), 14.0 * k, FAINT));
    }
    let version = map.model.as_ref().map(|guess| version_name(w, &guess.version)).unwrap_or_default();
    let model_side = block(row![strong(w.t("desk-why"), 17.0 * k, INK), container(tight(version, 13.0 * k, FAINT)).width(Length::Fill).align_x(iced::alignment::Horizontal::Right).clip(true)].spacing(12).align_y(Alignment::Center).into(), why.into(), k);
    let has_opinions = task.opinions.as_ref().is_some_and(|op| op.played > 0 || op.fits + op.off > 0 || !op.comments.is_empty());
    let info: Element<'a, Message> = if let Some(opinions) = task.opinions.as_ref().filter(|_| has_opinions) {
        let voted = opinions.fits + opinions.off;
        let difficulty = opinions.difficulty.iter().max_by_key(|(_, count)| **count).map(|(label, _)| w.t(&format!("desk-difficulty-{label}"))).unwrap_or_else(|| "—".to_owned());
        let slot = task.slot.clone().unwrap_or_default();
        let stat = |value: String, label: String, colour: Color| -> Element<'a, Message> { row![words(label, 14.0 * k, MUTED), Space::new().width(Length::Fill), bold(value, 18.0 * k, colour)].spacing(12).align_y(Alignment::Center).into() };
        let said = column![
            stat(opinions.played.to_string(), w.t("desk-played"), INK),
            stat(w.with("desk-of", &[("count", opinions.off.to_string()), ("total", voted.to_string())]), w.with("desk-off", &[("slot", slot)]), if opinions.off > 0 { BAD } else { INK }),
            stat(difficulty, w.t("desk-difficulty"), INK),
        ]
        .spacing(12.0 * k)
        .into();
        let players = block(strong(w.t("desk-players-say"), 17.0 * k, INK), said, k);
        if wide >= 1300.0 {
            row![container(model_side).width(Length::FillPortion(2)), container(players).width(Length::Fill)].spacing(14).into()
        } else {
            column![model_side, players].spacing(14).into()
        }
    } else {
        model_side
    };
    container(scrollable(column![difficulties.wrap(), top, info].spacing(18.0 * k)).direction(ui::hidden_bar()))
        .padding(workspace::INSET).width(Length::Fill).style(ui::box_faded(workspace::surface)).into()
}

fn grade_row<'a>(w: &Words, state: &State, task: &Task, k: f32) -> Element<'a, Message> {
    let chosen = state.tier_for(task);
    let mut tiers = row![].spacing(6).align_y(Alignment::Center);
    for tier in desk::TIERS {
        let made = button(container(words(w.t(&format!("desk-tier-{tier}")), 13.0 * k, if chosen == tier { INK } else { MUTED })).center_y(30.0 * k))
            .padding([0.0, 12.0 * k])
            .style(ui::button_faded(workspace::choice(chosen == tier)));
        tiers = tiers.push(if state.posting { made } else { made.on_press(Message::Tier(tier.to_owned())) });
    }
    let marks = state.marks_for(task);
    let full = marks.len() >= desk::MOST_MARKS;
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for mark in desk::MARKS {
        let on = marks.iter().any(|held| held == mark);
        let made = button(container(words(w.t(&format!("desk-mark-{}", mark.replace('_', "-"))), 13.0 * k, if on { INK } else { MUTED })).center_y(30.0 * k))
            .padding([0.0, 12.0 * k])
            .style(ui::button_faded(workspace::choice(on)));
        chips = chips.push(if state.posting || (full && !on) { made } else { made.on_press(Message::Mark(mark.to_owned())) });
    }
    let body = column![
        column![row![words(w.t("desk-tier"), 13.0 * k, FAINT), ui::explained(w.t("desk-tier-explained"), 14.0 * k)].spacing(6).align_y(Alignment::Center), tiers.wrap().vertical_spacing(6)].spacing(6),
        column![words(w.t("desk-marks"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6),
    ].spacing(14.0 * k);
    container(body).padding(Padding { bottom: 6.0 * k, ..Padding::ZERO }).into()
}

fn secondary_row<'a>(w: &Words, state: &State, task: &Task, k: f32) -> Element<'a, Message> {
    let primary = task.slot.clone().or_else(|| task.map.model.as_ref().and_then(|guess| guess.slot.clone()));
    let chosen = state.secondary_for(task);
    let hint = task.map.model.as_ref().and_then(|guess| {
        guess.top.iter().filter(|odds| odds.slot != desk::OTHER && Some(&odds.slot) != primary.as_ref())
            .max_by(|a, b| a.probability.total_cmp(&b.probability)).filter(|odds| odds.probability >= 0.25).cloned()
    });
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for slot in desk::SLOTS.iter().map(|slot| (*slot).to_owned()).chain(state.reserve()) {
        if Some(&slot) == primary.as_ref() {
            continue;
        }
        let on = chosen.as_ref() == Some(&slot);
        let suggested = hint.as_ref().is_some_and(|odds| odds.slot == slot);
        let made = button(container(tag(&slot, k)).center_y(30.0 * k)).padding([0.0, 5.0 * k]).style(quiet(on || suggested, 9.0));
        chips = chips.push(if state.posting { made } else { made.on_press(Message::Secondary(Some(slot))) });
    }
    chips = chips.push(chip_k(w.t("desk-secondary-none"), chosen.is_none(), Message::Secondary(None), k));
    let body = column![words(w.t("desk-secondary"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6);
    container(body).padding(Padding { bottom: 6.0 * k, ..Padding::ZERO }).into()
}

fn spare_slots<'a>(w: &Words, state: &State, decision: &'static str, ready: bool, k: f32) -> Element<'a, Message> {
    let mut chips = row![].spacing(6).align_y(Alignment::Center);
    for slot in state.reserve() {
        let made = button(container(tag(&slot, k)).center_y(32.0 * k)).padding([0.0, 6.0 * k]).style(quiet(false, 9.0));
        chips = chips.push(with_slot_rule(w, &slot, made.on_press_maybe(ready.then(|| Message::Decide(decision, Some(slot.clone()))))));
    }
    column![words(w.t("desk-reserve"), 13.0 * k, FAINT), chips.wrap().vertical_spacing(6)].spacing(6).into()
}

fn tag_tournament(tag: &str) -> String {
    for (prefix, name) in [("owc", "OWC"), ("moe", "MOE"), ("roundtable", "The Roundtable"), ("perennial", "Perennial")] {
        if let Some(rest) = tag.strip_prefix(prefix) {
            return if rest.is_empty() { name.to_owned() } else { format!("{name} {rest}") };
        }
    }
    tag.to_uppercase()
}

fn tag_stage(w: &Words, stage: &str) -> String {
    let key = match stage {
        "qualifiers" => "qualifiers",
        "ro32" => "round-of-32",
        "ro16" => "round-of-16",
        "qf" => "quarterfinals",
        "sf" => "semifinals",
        "f" => "finals",
        "gf" => "grand-finals",
        other => return other.to_uppercase(),
    };
    w.t(&format!("desk-stage-{key}"))
}

fn first_upper(said: &str) -> String {
    let mut letters = said.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

fn first_lower(said: &str) -> String {
    let mut letters = said.chars();
    letters.next().map(|first| first.to_lowercase().chain(letters).collect()).unwrap_or_default()
}

fn fact<'a>(name: String, value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    container(column![tight(value, 15.0 * k, INK), tight(name, 11.0 * k, FAINT)].spacing(1).align_x(iced::alignment::Horizontal::Center))
        .padding([6.0 * k, 0.0])
        .center_x(88.0 * k)
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 9.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

fn block<'a>(title: Element<'a, Message>, inside: Element<'a, Message>, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    container(column![title, inside].spacing(12.0 * k))
        .padding(18.0 * k)
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 14.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

fn tag<'a>(slot: &str, k: f32) -> Element<'a, Message> {
    let base = crate::duel_view::slot_colour(slot);
    let fill = ui::faded(ui::mix(base, theme::GROUND, 0.74));
    container(strong(slot.to_owned(), 12.0 * k, ui::mix(base, Color::WHITE, 0.45)))
        .center_x(42.0 * k)
        .padding([3.0 * k, 0.0])
        .style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 6.0.into(), ..Border::default() }, ..container::Style::default() })
        .into()
}

fn bar<'a>(share: f32, colour: Color) -> Element<'a, Message> {
    let share = share.clamp(0.0, 1.0);
    let filled = (share * 1000.0).round() as u16;
    let fill = ui::faded(colour);
    let back = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.08));
    let track = row![
        container(Space::new()).width(Length::FillPortion(filled.max(1))).height(8).style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 4.0.into(), ..Border::default() }, ..container::Style::default() }),
        Space::new().width(Length::FillPortion((1000 - filled).max(1))),
    ];
    container(track).width(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(back)), border: Border { radius: 4.0.into(), ..Border::default() }, ..container::Style::default() }).into()
}

fn note<'a>(value: String, label: String, colour: Color, k: f32) -> Element<'a, Message> {
    container(column![bold(value, 19.0 * k, colour), words(label, 13.0 * k, FAINT)].spacing(2))
        .padding([10.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(ui::box_faded(workspace::surface))
        .into()
}

fn tournament_name(w: &Words, tournament: &crate::desk_screen::Tournament) -> String {
    match &tournament.stage {
        Some(stage) if tournament.year == 0 => stage.clone(),
        Some(stage) => format!("{stage} {}", tournament.year),
        None => w.with("desk-owc-year", &[("year", tournament.year.to_string())]),
    }
}

fn minutes(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn stat_badge<'a>(name: &str, value: String, k: f32) -> Element<'a, Message> {
    stat_pill(words(name.to_owned(), 11.5 * k, FAINT), value, k)
}

fn stat_badge_icon<'a>(icon: Icon, value: String, k: f32) -> Element<'a, Message> {
    stat_pill(glyph(icon, 12.5 * k, FAINT), value, k)
}

fn stat_pill<'a>(prefix: Element<'a, Message>, value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(Color::from_rgba(0.06, 0.06, 0.08, 0.72));
    let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.12));
    container(row![prefix, strong(value, 12.5 * k, INK)].spacing(5).align_y(Alignment::Center))
        .padding([3.0 * k, 8.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 7.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn duel_slot_button<'a>(w: &Words, state: &'a State, slot: &'static str, number: usize, current: bool, suggested: bool, k: f32) -> Element<'a, Message> {
    let accent = crate::duel_view::slot_colour(slot);
    let key_colour = if current { MUTED } else { Color { a: 0.36, ..MUTED } };
    let inside = row![
        tag(slot, k),
        container(one_line(skill(w, slot), 13.0 * k, if current { INK } else { MUTED }, theme::SANS_SEMI))
            .width(Length::Fill)
            .clip(true),
        tight(number.to_string(), 11.5 * k, key_colour),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let made = button(container(inside).padding([9.0 * k, 11.0 * k]).width(Length::Fill))
        .width(Length::Fill)
        .padding(0)
        .style(ui::button_faded(move |_, status| {
            let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let bg = if current { selected_fill() } else if lit { workspace::HOVER } else { ROW };
            let (border_color, width) = if current {
                (PICKED, 1.5)
            } else if lit {
                (Color { a: 0.55, ..accent }, 1.0)
            } else if suggested {
                (Color { a: 0.42, ..accent }, 1.2)
            } else {
                (Color::from_rgba(1.0, 1.0, 1.0, 0.028), 1.0)
            };
            button::Style {
                background: Some(Background::Color(bg)),
                border: Border { color: border_color, width, radius: 10.0.into() },
                text_color: INK,
                ..button::Style::default()
            }
        }));
    let made = if state.posting { made } else { made.on_press(Message::MapLabel(slot.to_owned())) };
    container(with_slot_rule_key(w, slot, Some(number.to_string()), made)).width(Length::FillPortion(1)).into()
}

fn label_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    if state.adding {
        return tournament_view(w, state, k);
    }
    let tournaments = state.tournaments();
    let at = state.tournament.unwrap_or(0);
    let Some(tournament) = tournaments.get(at) else {
        let content = column![strong(w.t("desk-batches"), 22.0 * k, INK),
            container(if state.loading {
                ui::loading_centered(26.0 * k)
            } else {
                words(w.t("desk-label-empty"), 16.0 * k, MUTED)
            }).center_x(Length::Fill),
            container(line_button_k(w.t("desk-add-tournament"), Some(Message::Adding(true)), k)).width(280.0 * k)]
            .spacing(24).align_x(Alignment::Center);
        let panel = container(content).padding(32).width(600.0 * k).center_y(260.0 * k)
            .id(iced::widget::Id::new("desk-empty-batches")).style(ui::box_faded(workspace::surface));
        return container(panel).center_x(Length::Fill).center_y(Length::Fill)
            .id(iced::widget::Id::new("desk-label-area")).into();
    };
    let held = state.held_by(tournament);
    let done_verified = held.iter().filter(|(_, map)| map.verified).count();
    let remaining_count = held.len().saturating_sub(done_verified);
    let current_id = state.next_map().map(|(_, map)| map.beatmap_id);
    let main: Element<'a, Message> = match state.next_map() {
        Some((_, map)) => {
            let about = state.about(map.beatmap_id);
            let pick = |own: &Option<String>, other: Option<&String>| own.clone().filter(|said| !said.is_empty()).or_else(|| other.cloned()).unwrap_or_default();
            let title = pick(&map.title, about.map(|found| &found.title));
            let version = pick(&map.version, about.map(|found| &found.version));
            let artist = pick(&map.artist, about.map(|found| &found.artist));
            let listen_btn = crate::tip::Tip::new(
                container(listen_button(w, state, map.beatmap_id, theme::CONTROL_HEIGHT)).width(Length::Shrink),
                w.t("desk-listen"),
            )
            .keys("Space");
            let listen = row![listen_btn, link_button(w, state, map.beatmap_id, theme::CONTROL_HEIGHT)].spacing(8);
            let mut facts = row![].spacing(8).align_y(Alignment::Center);
            if desk::SLOTS.contains(&map.label.as_str()) || RESERVE.contains(&map.label.as_str()) {
                facts = facts.push(tag(&map.label, k));
            }
            let stars = map.stars.or_else(|| about.and_then(|found| found.stars));
            let cs = map.cs.or_else(|| about.and_then(|found| found.cs));
            let ar = map.ar.or_else(|| about.and_then(|found| found.ar));
            let od = map.od.or_else(|| about.and_then(|found| found.od));
            let bpm = map.bpm.or_else(|| about.and_then(|found| found.bpm));
            let seconds = map.seconds.or_else(|| about.and_then(|found| found.seconds));
            if stars.is_some() {
                facts = facts.push(stars_of(stars, 13.0 * k));
            }
            if let Some(value) = cs { facts = facts.push(stat_badge("CS", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = ar { facts = facts.push(stat_badge("AR", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = od { facts = facts.push(stat_badge("OD", w.decimal(f64::from(value), 1), k)); }
            if let Some(value) = bpm { facts = facts.push(stat_badge_icon(Icon::Metronome, format!("{value:.0}"), k)); }
            if let Some(value) = seconds { facts = facts.push(stat_badge_icon(Icon::Clock, minutes(value), k)); }
            let words_block = column![
                map_heading((!version.is_empty()).then_some(version.as_str()), (!title.is_empty()).then_some(title.as_str()), map.beatmap_id, 26.0 * k),
                words(artist, 15.0 * k, MUTED),
            ]
            .spacing(4);
            let veil = crate::duel_view::veil_fill();
            let shown = container(column![row![facts.wrap(), Space::new().width(Length::Fill), listen].spacing(10).align_y(Alignment::Center), Space::new().height(Length::Fill), words_block])
                .padding([18, 22])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(move |_| container::Style { background: Some(veil), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() });
            let set = map.beatmapset_id.or_else(|| about.and_then(|found| found.set));
            let row_fill = ui::faded(ROW);
            let cover_shown = set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
            let picture: Element<'a, Message> = match state.hero(set) {
                Some(handle) => container(ui::inset_picture_seen(handle.clone(), 16.0, cover_shown)).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..Default::default() }).into(),
                None => container(Space::new()).width(Length::Fill).height(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() }).into(),
            };
            let hero = occupancy::mark(state, stack![picture, shown].height(250.0 * k).into(), true, 16.0, |person| person.beatmap == Some(map.beatmap_id));

            let top_guess = (!map.verified).then(|| map.guess.first().map(|item| item.slot.as_str())).flatten();
            let mut body = column![hero].spacing(12).width(Length::Fill);

            if !map.guess.is_empty() {
                let mut hint_row = row![words(w.t("desk-label-kamerton"), 13.0 * k, MUTED)].spacing(8).align_y(Alignment::Center);
                for odds in map.guess.iter().take(2) {
                    let pct = format!("{}%", (odds.probability * 100.0).round() as u32);
                    let chip = row![tag(&odds.slot, k), strong(pct, 12.5 * k, INK)].spacing(6).align_y(Alignment::Center);
                    let press = (!state.posting).then(|| Message::MapLabel(odds.slot.clone()));
                    let btn = button(container(chip).padding([4.0 * k, 8.0 * k])).padding(0).style(quiet(false, 8.0)).on_press_maybe(press);
                    hint_row = hint_row.push(with_slot_rule(w, &odds.slot, btn));
                }
                let strip_fill = ui::faded(ROW);
                let strip_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
                let strip = container(hint_row.wrap())
                    .padding([8.0 * k, 12.0 * k])
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(strip_fill)),
                        border: Border { color: strip_edge, width: 1.0, radius: 10.0.into() },
                        ..container::Style::default()
                    });
                body = body.push(strip);
            }

            let mut duel_grid = column![strong(w.t("desk-label-duel-slots"), 13.0 * k, MUTED)].spacing(8).width(Length::Fill);
            for (row_idx, chunk) in desk::SLOTS.chunks(3).enumerate() {
                let mut line = row![].spacing(8).width(Length::Fill);
                for (col_idx, &slot) in chunk.iter().enumerate() {
                    let num = row_idx * 3 + col_idx + 1;
                    let current = map.verified && map.label == slot;
                    let suggested = top_guess == Some(slot);
                    line = line.push(duel_slot_button(w, state, slot, num, current, suggested, k));
                }
                duel_grid = duel_grid.push(line);
            }
            body = body.push(duel_grid);

            let mut reserve_keys = row![].spacing(6);
            for slot in RESERVE {
                let current = map.verified && map.label == slot;
                let made = button(container(tag(slot, k)).center_x(56.0 * k).center_y(32.0 * k)).padding(0).style(quiet(current, 8.0));
                let made = if state.posting { made } else { made.on_press(Message::MapLabel(slot.to_owned())) };
                reserve_keys = reserve_keys.push(with_slot_rule(w, slot, occupancy::mark(state, made.into(), current, 8.0, |_| false)));
            }
            let reserve_block = column![words(w.t("desk-label-reserve-slots"), 12.5 * k, FAINT), reserve_keys.wrap()].spacing(6).width(Length::Fill);
            body = body.push(reserve_block);

            let revisiting = state.revisiting.is_some();
            let other_on = map.verified && map.label == desk::OTHER;
            let other_btn = crate::tip::Tip::new(
                button(container(strong(w.t("desk-fits-none"), 13.5 * k, INK)).padding([8.0 * k, 14.0 * k]))
                    .padding(0)
                    .style(quiet(other_on, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then(|| Message::MapLabel(desk::OTHER.to_owned()))),
                w.t("desk-fits-none"),
            )
            .keys("0");
            let next_label = w.t(if revisiting { "desk-resume-labels" } else { "desk-skip" });
            let next_btn = crate::tip::Tip::new(
                button(container(strong(next_label.clone(), 13.5 * k, INK)).padding([8.0 * k, 14.0 * k]))
                    .padding(0)
                    .style(quiet(false, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then_some(if revisiting { Message::ResumeLabels } else { Message::Skip })),
                next_label,
            )
            .keys("→");
            let actions = row![other_btn, next_btn, Space::new().width(Length::Fill), busy(w, state, k)].spacing(8).align_y(Alignment::Center);
            body.push(actions).into()
        }
        None => {
            let next_unfinished = tournaments.iter().enumerate()
                .find(|(idx, t)| *idx != at && state.held_by(t).iter().any(|(_, m)| !m.verified));
            let all_done = next_unfinished.is_none() && remaining_count == 0;
            let badge_bg = ui::faded(Color::from_rgba(GOOD.r, GOOD.g, GOOD.b, 0.14));
            let badge_edge = ui::faded(Color::from_rgba(GOOD.r, GOOD.g, GOOD.b, 0.35));
            let check_badge = container(glyph(Icon::Check, 22.0 * k, GOOD))
                .center_x(48.0 * k)
                .center_y(48.0 * k)
                .style(move |_| container::Style {
                    background: Some(Background::Color(badge_bg)),
                    border: Border { color: badge_edge, width: 1.0, radius: 999.0.into() },
                    ..container::Style::default()
                });
            let (title_text, sub_text) = if all_done {
                (w.t("desk-label-all-done"), w.t("desk-label-all-done-note"))
            } else {
                (tournament_name(w, tournament), w.t("desk-label-done"))
            };
            let mut cta = row![].spacing(10).align_y(Alignment::Center);
            if let Some((next_idx, _)) = next_unfinished {
                cta = cta.push(container(main_button_k(w.t("desk-label-next-batch"), Some(Message::Tournament(next_idx)), k)).width(Length::Shrink));
                cta = cta.push(container(line_button_k(w.t("desk-label-open-batches"), Some(Message::Tab(Tab::Batches)), k)).width(Length::Shrink));
            } else {
                cta = cta.push(container(main_button_k(w.t("desk-label-open-batches"), Some(Message::Tab(Tab::Batches)), k)).width(Length::Shrink));
                cta = cta.push(container(line_button_k(w.t("desk-add-tournament"), (!state.posting).then_some(Message::Adding(true)), k)).width(Length::Shrink));
            }
            let done_card = column![
                check_badge,
                bold(title_text, 22.0 * k, INK),
                words(sub_text, 14.5 * k, MUTED),
                container(cta).padding(Padding::ZERO.top(6.0 * k)),
            ]
            .spacing(10)
            .align_x(Alignment::Center);
            container(done_card)
                .padding([42.0 * k, 32.0 * k])
                .width(Length::Fill)
                .center_x(Length::Fill)
                .style(ui::box_faded(workspace::surface))
                .into()
        }
    };
    let title = mouse_area(row![container(heading_k(k, tournament_name(w, tournament))).width(Length::Fill), glyph(Icon::Chevron, 16.0 * k, MUTED)].spacing(8).align_y(Alignment::Center))
        .on_press(Message::Picking(!state.picking))
        .interaction(mouse::Interaction::Pointer);
    let mut aside = column![title].spacing(10);
    if !state.picking {
        aside = aside.push(line_button_k(w.t("desk-add-tournament"), (!state.posting).then_some(Message::Adding(true)), k));
    }
    if state.picking {
        let mut list = column![].spacing(2);
        for (index, each) in tournaments.iter().enumerate() {
            let on = index == at;
            list = list.push(tile(if on { selected_fill() } else { Color::TRANSPARENT }, None, words(tournament_name(w, each), 14.0 * k, if on { INK } else { MUTED }), Some(Message::Tournament(index))));
        }
        list = list.push(tile(Color::TRANSPARENT, None, strong(w.t("desk-add-tournament"), 14.0 * k, INK), Some(Message::Adding(true))));
        aside = aside.push(list);
    } else {
        let total = held.len().max(1);
        let show_saved = state.label_saved_tab || (remaining_count == 0 && done_verified > 0);
        aside = aside
            .push(row![
                bold(done_verified.to_string(), 24.0 * k, INK),
                container(words(w.with("desk-of-total", &[("total", held.len().to_string())]), 14.0 * k, FAINT))
                    .padding(Padding::ZERO.bottom(ui::baseline_lift(24.0 * k, 14.0 * k))),
            ].spacing(8).align_y(Alignment::End))
            .push(bar(done_verified as f32 / total as f32, if remaining_count == 0 { GOOD } else { ACCENT }))
            .push(
                row![
                    filter_tile(w.t("desk-label-remaining"), remaining_count, !show_saved, Message::LabelListTab(false), k),
                    filter_tile(w.t("desk-label-saved"), done_verified, show_saved, Message::LabelListTab(true), k),
                ]
                .spacing(6),
            );
        let mut items = column![].spacing(6);
        let mut shown_any = false;
        for (cell, map) in held.iter().filter(|(_, map)| map.verified == show_saved) {
            shown_any = true;
            let about = state.about(map.beatmap_id);
            let title = map.title.as_deref().filter(|s| !s.is_empty()).or_else(|| about.map(|f| f.title.as_str()).filter(|s| !s.is_empty()));
            let version = map.version.as_deref().filter(|s| !s.is_empty()).or_else(|| about.map(|f| f.version.as_str()).filter(|s| !s.is_empty()));
            let on = current_id == Some(map.beatmap_id)
                && state.revisiting.as_ref().is_none_or(|(target, id)| *id == map.beatmap_id && target.stage == cell.stage && target.slot == cell.slot);
            let mut inside = row![container(map_heading(version, title, map.beatmap_id, 13.0 * k)).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
            if desk::SLOTS.contains(&map.label.as_str()) || RESERVE.contains(&map.label.as_str()) {
                inside = inside.push(tag(&map.label, k));
            } else if map.verified && map.label == desk::OTHER {
                inside = inside.push(tight("—".to_owned(), 12.0 * k, FAINT));
            }
            items = items.push(occupancy::mark(
                state,
                button(container(inside).padding([7.0 * k, 9.0 * k]).width(Length::Fill))
                    .padding(0)
                    .style(quiet(on, theme::CONTROL_RADIUS))
                    .on_press_maybe((!state.posting).then(|| Message::Revisit((*cell).clone(), map.beatmap_id)))
                    .into(),
                on,
                8.0,
                |person| person.beatmap == Some(map.beatmap_id),
            ));
        }
        if !shown_any {
            items = items.push(words(w.t("desk-label-list-empty"), 13.0 * k, FAINT));
        }
        aside = aside.push(scrollable(items).direction(ui::hidden_bar()).height(Length::Fill));
    }
    let aside = container(aside).padding(16).width(316.0 * k).style(ui::box_faded(theme::slab));
    container(row![container(scrollable(main).direction(ui::hidden_bar())).width(Length::Fill).height(Length::Fill), aside].spacing(14).height(Length::Fill)).max_width(1240.0).height(Length::Fill).into()
}

fn archive_picker<'a>(w: &Words, state: &'a State, k: f32) -> iced::widget::Column<'a, Message> {
    let mut list = column![ui::told(heading_k(k, w.t("desk-archive-title")), w.t("desk-archive-hint"), 15.0 * k)].spacing(8);
    for packed in &state.archive {
        let on = state.archive_picked.contains(&packed.beatmap);
        let note = if packed.standard { format!("#{}", packed.beatmap) } else { w.t("desk-archive-other-mode") };
        let inside = row![
            glyph(if on { Icon::Check } else { Icon::Circle }, 16.0 * k, if on { ACCENT } else { FAINT }),
            column![one_line(packed.version.clone(), 14.0 * k, if packed.standard { INK } else { FAINT }, theme::SANS_SEMI), words(note, 12.0 * k, FAINT)].spacing(1).width(Length::Fill),
            stars_of(packed.stars, 12.0 * k),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let made = button(container(inside).padding(8).width(Length::Fill)).padding(0).style(quiet(on, theme::CONTROL_RADIUS));
        list = list.push(if packed.standard { made.on_press(Message::ArchivePick(packed.beatmap)) } else { made });
    }
    let count = state.archive_picked.len();
    list.push(main_button_k(w.with("desk-archive-take", &[("count", count.to_string())]), (count > 0).then_some(Message::ArchiveTake), k))
        .push(line_button_k(w.t("desk-archive-drop"), Some(Message::ArchiveDrop), k))
}

fn tournament_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let found = read_pool(&state.pool.text());
    let lines = state.pool.filled();
    let ready = !state.name.trim().is_empty() && (state.year_text.is_empty() || state.year_text.len() == 4) && !found.is_empty() && !state.posting && !state.loading;
    let editor = sheet(w, state, k);
    let archive = button(container(row![glyph(Icon::Download, 16.0 * k, INK), strong(w.t("desk-from-archive"), theme::BODY, INK)].spacing(8).align_y(Alignment::Center)).center_y(theme::CONTROL_HEIGHT - 2.0)).padding([0, 12]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::Archive);
    let wiki_ready = !state.wiki_loading && !state.posting && !state.wiki_url.trim().is_empty();
    let wiki_input = text_input(&w.t("desk-wiki-hint"), &state.wiki_url)
        .on_input(Message::WikiUrl)
        .on_submit(Message::WikiLoad)
        .font(theme::SANS)
        .size(13.5 * k)
        .padding([8.0 * k, 10.0 * k])
        .style(theme::field_faded(ui::fade()));
    let wiki_btn = button(
        container(strong(w.t(if state.wiki_loading { "desk-wiki-loading" } else { "desk-wiki-load" }), 13.5 * k, INK))
            .center_y(theme::CONTROL_HEIGHT - 2.0),
    )
    .padding([0, 14])
    .style(quiet(false, theme::CONTROL_RADIUS))
    .on_press_maybe(wiki_ready.then_some(Message::WikiLoad));
    let mut wiki_box = column![
        words(w.t("desk-wiki-title"), 13.0 * k, FAINT),
        row![container(wiki_input).width(Length::Fill), wiki_btn].spacing(8).align_y(Alignment::Center),
    ]
    .spacing(5);
    if let Some(err) = &state.wiki_error {
        wiki_box = wiki_box.push(words(err.clone(), 12.5 * k, BAD));
    }
    let form = panel(column![
        row![heading_k(k, w.t("desk-add-tournament")), Space::new().width(Length::Fill),
            container(button(container(strong(w.t("desk-back"), 14.0 * k, INK)).center_y(34.0 * k)).padding([0, 14]).style(quiet(false, theme::CONTROL_RADIUS)).on_press_maybe((!state.posting).then_some(Message::Adding(false)))).id(iced::widget::Id::new("desk-batch-back"))].spacing(12).align_y(Alignment::Center),
        wiki_box,
        row![labelled_k(k, w.t("desk-name"), field_kk(k, String::new(), &state.name, Message::Name)), container(labelled_k(k, w.t("desk-year"), field_kk(k, String::new(), &state.year_text, Message::YearText))).width(180.0 * k)].spacing(10),
        column![words(w.t("desk-pool"), 13.0 * k, FAINT), editor].spacing(6).height(Length::Fill),
        row![archive, Space::new().width(Length::Fill), container(process_button(w, state, w.with("desk-add-maps", &[("count", found.len().to_string())]), ready.then_some(Message::AddTournament), k)).width(Length::Shrink)].align_y(Alignment::Center),
    ].spacing(12).into());
    let mut parsed = column![row![heading_k(k, w.t("desk-parsed")), Space::new().width(Length::Fill), words(w.with("desk-of", &[("count", found.len().to_string()), ("total", lines.to_string())]), 13.0 * k, FAINT)].align_y(Alignment::Center)].spacing(4);
    for (slot, beatmap) in &found {
        let about = state.about(*beatmap);
        let title = about.map(|found| found.title.as_str()).filter(|title| !title.is_empty());
        let version = about.map(|found| found.version.as_str()).filter(|v| !v.is_empty());
        parsed = parsed.push(row![
            cover(state, about.and_then(|found| found.set), 72.0 * k, 40.0 * k, 7.0),
            if slot == "PENDING" { words(w.t("desk-filter-unassigned"), 12.0 * k, MUTED) } else { tag(slot, k) },
            container(map_heading(version, title, *beatmap, 13.5 * k)).width(Length::Fill),
            stars_of(about.and_then(|found| found.stars), 12.0 * k),
        ].spacing(10).height(46).align_y(Alignment::Center));
    }
    let aside = if state.archive.is_empty() { parsed } else { archive_picker(w, state, k) };
    let aside = container(scrollable(aside).direction(ui::hidden_bar())).padding(18).width(316.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    container(row![form, aside].spacing(14).height(Length::Fill)).max_width(1240.0).max_height(700.0).height(Length::Fill).into()
}

fn sheet_style(alpha: f32) -> impl Fn(&iced::Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let field = theme::field_faded(alpha)(theme, status);
        let focused = matches!(status, text_input::Status::Focused { .. });
        let lit = matches!(status, text_input::Status::Hovered);
        let dim = |c: Color| Color { a: c.a * alpha, ..c };
        text_input::Style {
            background: Background::Color(if lit { dim(theme::LINE) } else { Color::TRANSPARENT }),
            border: Border { color: if focused { dim(ACCENT) } else { Color::TRANSPARENT }, width: if focused { 1.5 } else { 0.0 }, radius: 0.0.into() },
            ..field
        }
    }
}

fn sheet_rule<'a>(wide: Length, high: Length) -> Element<'a, Message> {
    let fill = ui::faded(theme::LINE_HIGH);
    container(Space::new()).width(wide).height(high).style(move |_| container::Style {
        background: Some(Background::Color(fill)), ..container::Style::default()
    }).into()
}

fn sheet<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let (number, slot, high) = (Length::Fixed(38.0 * k), Length::Fixed(104.0 * k), 36.0 * k);
    let across = || sheet_rule(Length::Fill, Length::Fixed(1.0));
    let down = || sheet_rule(Length::Fixed(1.0), Length::Fixed(high));
    let head = |said: String, wide: Length| -> Element<'a, Message> {
        container(tight(said, 12.0 * k, MUTED)).padding([0.0, 10.0 * k]).width(wide).height(high).align_y(Alignment::Center).into()
    };
    let mut grid = column![row![head(String::new(), number), down(), head(w.t("desk-sheet-slot"), slot), down(), head(w.t("desk-sheet-map"), Length::Fill)], across()];
    for at in 0..state.pool.shown() {
        let cell = |column: usize, hint: String, wide: Length| -> Element<'a, Message> {
            let input = text_input(&hint, state.pool.cell(at, column))
                .id(iced::widget::Id::from(sheet_cell(at, column)))
                .on_input(move |value| Message::SheetCell(at, column, value))
                .on_paste(move |value| Message::SheetPaste(at, column, value))
                .on_submit(Message::SheetNext(at, column))
                .font(theme::SANS)
                .size(14.0 * k)
                .padding([0.0, 10.0 * k])
                .line_height(iced::widget::text::LineHeight::Absolute((high - 2.0).into()))
                .style(sheet_style(ui::fade()));
            container(input).width(wide).height(high).into()
        };
        let label = container(tight((at + 1).to_string(), 12.0 * k, FAINT)).width(number).height(high).center_x(number).center_y(high);
        let (slot_hint, map_hint) = if at == 0 { ("NM1".to_owned(), w.t("desk-pool-hint")) } else { (String::new(), String::new()) };
        grid = grid.push(row![label, down(), cell(0, slot_hint, slot), down(), cell(1, map_hint, Length::Fill)]);
        grid = grid.push(across());
    }
    let sunk = ui::faded(theme::SUNK);
    let line = ui::faded(theme::LINE_HIGH);
    let framed = container(grid).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(sunk)), border: Border { color: line, width: 1.0, radius: theme::CONTROL_RADIUS.into() }, ..container::Style::default()
    });
    container(scrollable(framed).direction(ui::hidden_bar())).height(Length::Fill).into()
}

pub use crate::desk::read_pool;

fn owc_order(slot: &str) -> usize {
    ["NM", "HD", "HR", "DT", "FM", "EZ", "FL", "TB"].iter().position(|prefix| slot.starts_with(prefix)).unwrap_or(6)
}

const ENOUGH: u32 = 5;
const PLENTY: u32 = 20;

fn tone(count: u32) -> (Color, Color) {
    match count {
        0 => (iced::color!(0x442224), BAD),
        1..ENOUGH => (ui::mix(iced::color!(0x30261a), iced::color!(0x4a3819), count as f32 / ENOUGH as f32), UNSURE),
        _ => (ui::mix(iced::color!(0x28331f), iced::color!(0x2f5426), (count - ENOUGH) as f32 / (PLENTY - ENOUGH) as f32), iced::color!(0xb6e59a)),
    }
}

fn band_name(w: &Words, band: usize) -> String {
    let edge = |value: f32| w.decimal(f64::from(value), 1);
    let next = desk::BANDS.get(band + 1).copied().unwrap_or(desk::TOP);
    format!("{}–{}", edge(desk::BANDS[band]), if next == desk::TOP { w.decimal(f64::from(next), 0) } else { edge(next) })
}

fn band_pill<'a>(said: String, on: bool, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(if on { ui::mix(theme::accent(), theme::ground(), 0.7) } else { workspace::ITEM });
    container(text(said).font(theme::SANS_SEMI).size(11.5 * k).color(ui::faded(if on { INK } else { MUTED })).wrapping(text::Wrapping::None))
        .padding([4.0 * k, 5.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
        })
        .into()
}

fn cell_style(fill: Color, ink: Color, chosen: bool, crossed: bool) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    ui::button_faded(move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let shown = if lit { ui::mix(fill, Color::WHITE, 0.1) } else if crossed { ui::mix(fill, Color::WHITE, 0.04) } else { fill };
        let (edge, width) = if chosen { (INK, 2.0) } else if lit { (Color { a: 0.45, ..ink }, 1.0) } else { (Color::TRANSPARENT, 0.0) };
        button::Style { background: Some(Background::Color(shown)), text_color: ink, border: Border { color: edge, width, radius: 8.0.into() }, ..button::Style::default() }
    })
}

fn count_of(coverage: &desk::Coverage, slot: &str, band: usize) -> u32 {
    coverage.grid.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default()
}

fn status_pill<'a>(w: &Words, status: &str, k: f32) -> Element<'a, Message> {
    let (colour, key) = match status {
        "ranked" | "approved" => (GOOD, status),
        "loved" => (iced::color!(0xff7eb6), status),
        "qualified" => (UNSURE, status),
        "graveyard" | "wip" | "pending" => (MUTED, status),
        _ => (FAINT, "unknown"),
    };
    let fill = ui::faded(workspace::ITEM);
    container(strong(w.t(&format!("desk-status-{key}")), 12.0 * k, colour)).padding([3.0 * k, 8.0 * k]).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 10.0.into(), ..Border::default() }, ..container::Style::default()
    }).into()
}

fn health_colour(score: u8) -> Color {
    if score >= 80 { GOOD } else if score >= 50 { UNSURE } else { BAD }
}

fn warning_badge<'a>(w: &Words, code: &str, k: f32) -> Element<'a, Message> {
    let (label, colour) = match code {
        "ar_high" => (w.t("desk-warn-ar-high"), BAD),
        "cs_low" => (w.t("desk-warn-cs-low"), BAD),
        "trimmed" => (w.t("desk-warn-trimmed"), BAD),
        "short" => (w.t("desk-warn-short"), UNSURE),
        "spiky" => (w.t("desk-warn-spiky"), UNSURE),
        "off_feedback" => (w.t("desk-warn-off-feedback"), UNSURE),
        other => (other.to_owned(), UNSURE),
    };
    let fill = ui::faded(Color { a: 0.14, ..colour });
    let edge = ui::faded(Color { a: 0.28, ..colour });
    container(strong(label, 11.0 * k, colour))
        .padding([2.5 * k, 7.0 * k])
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 6.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn held_card<'a>(w: &Words, state: &'a State, map: &Held, k: f32) -> Element<'a, Message> {
    let shown = state.shown_map(&desk::Map { beatmap_id: map.beatmap_id, beatmapset_id: map.beatmapset_id, title: map.title.clone(), artist: map.artist.clone(), version: map.version.clone(), ..Default::default() });
    let colour = match map.level.as_str() { "human" => GOOD, "uncertain" => UNSURE, _ => MUTED };
    let fresh = state.added == Some(map.beatmap_id);
    let mut facts = row![stars_of(Some(map.stars), 12.0 * k)].spacing(8).align_y(Alignment::Center);
    if let Some((tier, ink)) = map.tier.as_deref().and_then(|tier| match tier { "exemplary" => Some((tier, GOOD)), "borderline" => Some((tier, UNSURE)), _ => None }) {
        facts = facts.push(strong(w.t(&format!("desk-tier-{tier}")), 12.0 * k, ink));
    }
    if let Some(main) = map.main_slot.as_deref() {
        facts = facts.push(row![words(w.t("desk-held-main-slot"), 12.0 * k, MUTED), tag(main, k)].spacing(6).align_y(Alignment::Center));
    }
    facts = facts.push(strong(if map.level == "human" { map.reviewer.as_ref().map_or_else(|| w.t("desk-level-human"), |name| w.with("desk-reviewed-by", &[("name", name.clone())])) } else { w.t(&format!("desk-level-{}", map.level)) }, 12.0 * k, colour));
    let mut info = column![map_heading(shown.version.as_deref(), shown.title.as_deref(), map.beatmap_id, 13.5 * k)].spacing(2).width(Length::Fill);
    if let Some(artist) = shown.artist.as_deref().filter(|said| !said.is_empty()) {
        info = info.push(one_line(artist.to_owned(), 12.0 * k, MUTED, theme::SANS));
    }
    info = info.push(facts.wrap().vertical_spacing(4));
    let top = row![
        cover(state, shown.beatmapset_id, 76.0 * k, 46.0 * k, 8.0),
        info,
    ].spacing(10).align_y(Alignment::Center);
    let edit = button(container(row![glyph(Icon::Sliders, 15.0 * k, INK), tight(w.t("desk-edit-short"), 13.0 * k, INK)].spacing(6).align_y(Alignment::Center)).center_x(Length::Fill).center_y(32.0 * k))
        .width(Length::Fill)
        .padding([0.0, 12.0 * k])
        .style(quiet(false, theme::CONTROL_RADIUS))
        .on_press_maybe((!state.posting).then_some(Message::Inspect(map.beatmap_id)));
    let actions = row![listen_mark(w, state, map.beatmap_id, 32.0 * k), edit, link_button(w, state, map.beatmap_id, 32.0 * k)].spacing(6).align_y(Alignment::Center);
    let mut inner = column![top].spacing(7);
    if !map.warnings.is_empty() {
        let mut warns = row![].spacing(5);
        for code in &map.warnings {
            warns = warns.push(warning_badge(w, code, k));
        }
        inner = inner.push(warns.wrap().vertical_spacing(4));
    }
    inner = inner.push(actions);
    let has_warnings = !map.warnings.is_empty();
    let card_fill = ui::faded(if fresh { selected_fill() } else { ROW });
    let edge = ui::faded(if has_warnings { Color { a: 0.22, ..UNSURE } } else { Color::TRANSPARENT });
    let card = container(inner).padding(10).width(Length::Fill).style(move |_| container::Style {
        background: Some(Background::Color(card_fill)),
        border: Border { color: edge, width: if has_warnings { 1.0 } else { 0.0 }, radius: 12.0.into() },
        ..container::Style::default()
    }).into();
    occupancy::mark(state, card, fresh, 12.0, |person| person.beatmap == Some(map.beatmap_id))
}

fn slot_guide_view<'a>(w: &Words, slot: &str, back_key: &str, k: f32) -> Element<'a, Message> {
    let close = ui::close_square(Some(Message::SlotGuide(false)), ui::CLOSE_SIDE * k);
    let head = row![
        tag(slot, k),
        container(one_line(skill(w, slot), 15.0 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true),
        close,
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let guide_key = format!("desk-guide-{}", slot.to_ascii_lowercase());
    let raw = w.t(&guide_key);
    let parts: Vec<&str> = raw.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let card = |content: Element<'a, Message>| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        container(content)
            .padding([11.0 * k, 13.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 10.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let mut body = column![].spacing(8);
    if let Some(&focus) = parts.first() {
        let mut skill_box = column![
            strong(w.t("desk-guide-focus"), 12.0 * k, GOOD),
            words(focus.to_owned(), 13.0 * k, INK),
        ]
        .spacing(5);
        if let Some(&decides) = parts.get(1) {
            skill_box = skill_box
                .push(Space::new().height(4.0 * k))
                .push(strong(w.t("desk-guide-decides"), 11.5 * k, MUTED))
                .push(words(decides.to_owned(), 12.5 * k, MUTED));
        }
        body = body.push(card(skill_box.into()));
    }
    if let Some(&bounds) = parts.get(2) {
        let chip_fill = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.045));
        let mut chips = row![].spacing(5);
        for item in bounds.split('|').map(str::trim).filter(|s| !s.is_empty()) {
            chips = chips.push(
                container(tight(item.to_owned(), 12.0 * k, INK))
                    .padding([3.5 * k, 8.0 * k])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(chip_fill)),
                        border: Border { radius: 6.0.into(), ..Border::default() },
                        ..container::Style::default()
                    }),
            );
        }
        body = body.push(card(column![strong(w.t("desk-guide-bounds"), 12.0 * k, MUTED), chips.wrap().vertical_spacing(5)].spacing(7).into()));
    }
    if let Some(&avoid) = parts.get(3) {
        body = body.push(card(column![strong(w.t("desk-guide-avoid"), 12.0 * k, UNSURE), words(avoid.to_owned(), 12.5 * k, MUTED)].spacing(5).into()));
    }
    let common_raw = w.t("desk-guide-common");
    let dot_fill = ui::faded(FAINT);
    let mut common_lines = column![strong(w.t("desk-guide-common-title"), 12.0 * k, MUTED)].spacing(7);
    for line in common_raw.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let dot = container(Space::new().width(4.0 * k).height(4.0 * k))
            .style(move |_| container::Style {
                background: Some(Background::Color(dot_fill)),
                border: Border { radius: 999.0.into(), ..Border::default() },
                ..container::Style::default()
            });
        common_lines = common_lines.push(
            row![container(dot).padding(Padding::ZERO.top(6.0 * k)), words(line.to_owned(), 12.0 * k, MUTED)]
                .spacing(8)
                .align_y(Alignment::Start),
        );
    }
    body = body.push(card(common_lines.into()));
    column![
        head,
        scrollable(body).direction(ui::hidden_bar()).height(Length::Fill),
        line_button_k(w.t(back_key), Some(Message::SlotGuide(false)), k),
    ]
    .spacing(12)
    .into()
}

fn cell_view<'a>(w: &Words, state: &'a State, coverage: &desk::Coverage, slot: &str, band: usize, k: f32) -> Element<'a, Message> {
    if state.slot_guide {
        return slot_guide_view(w, slot, "desk-guide-back", k);
    }
    let count = count_of(coverage, slot, band);
    let (_, ink) = tone(count);
    let mut list = column![].spacing(8);
    for map in &state.held {
        list = list.push(held_card(w, state, map, k));
    }
    let extra = coverage.secondary.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default();
    if state.held.is_empty() {
        list = list.push(if count + extra == 0 {
            words(w.t("desk-cell-empty"), 13.0 * k, FAINT)
        } else {
            ui::loading_centered(22.0 * k)
        });
    }
    let range = format!("{}★", band_name(w, band));
    let search = button(container(if state.posting { busy(w, state, k) } else { row![glyph(Icon::Download, 16.0 * k, INK), strong(w.t("desk-search"), 14.0 * k, INK), meta_pill(range, k)].spacing(8).align_y(Alignment::Center).into() }).center_x(Length::Fill).center_y(40.0 * k))
        .padding(0)
        .style(ui::button_faded(theme::primary))
        .on_press_maybe((!state.posting).then_some(Message::Discover));
    let more = column![
        line_button_k(w.t("desk-add-map-here"), (!state.posting).then_some(Message::AddingMap(true)), k),
        line_button_k(w.t("desk-label-waiting"), Some(Message::Tab(Tab::Queue)), k),
    ].spacing(8);
    let title_text = container(one_line(skill(w, slot), 15.0 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true);
    let mut head_row = row![tag(slot, k), title_text].spacing(8).align_y(Alignment::Center);
    if slot_rule(w, slot).is_some() {
        let help_btn = ui::tip(
            button(container(glyph(Icon::Help, 15.0 * k, MUTED)).center_x(26.0 * k).center_y(26.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press(Message::SlotGuide(true)),
            w.t("desk-guide-open"),
        );
        head_row = head_row.push(help_btn);
    }
    let cell_health = coverage.health.get(slot).and_then(|sh| sh.cells.get(band));
    let mut progress = column![
        row![strong(w.with("desk-band-count", &[("count", count.to_string())]), 14.0 * k, ink), words(if extra > 0 { format!("+{extra}") } else { String::new() }, 12.0 * k, ink)].spacing(4).align_y(Alignment::Center),
        bar(count as f32 / ENOUGH as f32, ink),
    ].spacing(6);
    if let Some(ch) = cell_health.filter(|_| count > 0) {
        let score_el = strong(w.with("desk-cell-efficiency", &[("pct", ch.score.to_string())]), 12.0 * k, health_colour(ch.score));
        let mapper_label = strong(
            w.with("desk-cell-mappers", &[("count", ch.mappers.to_string())]),
            12.0 * k,
            if ch.skew { UNSURE } else { MUTED },
        );
        let mapper_el: Element<'a, Message> = if ch.skew {
            ui::tip(mapper_label, w.t("desk-cell-mapper-skew"))
        } else {
            mapper_label
        };
        let issues_el = if ch.issues > 0 {
            strong(w.with("desk-cell-issues", &[("count", ch.issues.to_string())]), 12.0 * k, UNSURE)
        } else {
            strong(w.t("desk-cell-clean"), 12.0 * k, GOOD)
        };
        let health_fill = ui::faded(ROW);
        let health_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        progress = progress.push(
            container(row![score_el, mapper_el, issues_el].spacing(10).wrap().vertical_spacing(4))
                .padding([7.0 * k, 10.0 * k])
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(health_fill)),
                    border: Border { color: health_edge, width: 1.0, radius: 8.0.into() },
                    ..container::Style::default()
                }),
        );
    }
    column![
        head_row,
        progress,
        crate::glide::brim(scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)).on(Color { a: 1.0, ..workspace::SURFACE }).bottom().high(44.0 * k),
        search,
        more,
    ].spacing(12).into()
}

fn gaps_view<'a>(w: &Words, state: &State, coverage: &desk::Coverage, k: f32) -> Element<'a, Message> {
    let mut gaps: Vec<(u32, usize, usize)> = Vec::new();
    let mut flagged: Vec<(u32, String, usize)> = Vec::new();
    for (at, slot) in desk::SLOTS.iter().enumerate() {
        for band in 0..desk::BANDS.len() {
            let count = count_of(coverage, slot, band);
            if count < ENOUGH { gaps.push((count, at, band)); }
        }
    }
    for slot in &coverage.slots {
        if let Some(sh) = coverage.health.get(slot) {
            for (band, ch) in sh.cells.iter().enumerate() {
                if ch.issues > 0 {
                    flagged.push((ch.issues, slot.clone(), band));
                }
            }
        }
    }
    gaps.sort();
    flagged.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    let mut body = column![ui::told(heading_k(k, w.t("desk-gaps-title")), w.t("desk-gaps-hint"), 15.0 * k)].spacing(12);
    if gaps.is_empty() {
        body = body.push(words(w.t("desk-gaps-none"), 14.0 * k, GOOD));
    } else {
        let mut list = column![].spacing(4);
        for (count, at, band) in gaps.iter().take(5).copied() {
            let slot = desk::SLOTS[at];
            let (fill, ink) = tone(count);
            let amount_fill = ui::faded(fill);
            let amount = container(bold(count.to_string(), 14.0 * k, ink)).center_x(34.0 * k).center_y(26.0 * k).style(move |_| container::Style {
                background: Some(Background::Color(amount_fill)), border: Border { radius: 7.0.into(), ..Border::default() }, ..container::Style::default()
            });
            let inside = row![tag(slot, k), band_pill(band_name(w, band), false, k), container(one_line(skill(w, slot), 13.0 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true), amount].spacing(8).align_y(Alignment::Center);
            list = list.push(button(container(inside).padding([6.0 * k, 8.0 * k]).width(Length::Fill)).padding(0).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::Band(slot.to_owned(), band)));
        }
        body = body.push(list);
    }
    if !flagged.is_empty() {
        let mut issues_col = column![strong(w.t("desk-audit-issues-title"), 13.0 * k, UNSURE)].spacing(4);
        let badge_fill = ui::faded(Color { a: 0.16, ..UNSURE });
        for (issues, slot, band) in flagged.into_iter().take(4) {
            let count_box = container(bold(issues.to_string(), 13.0 * k, UNSURE))
                .center_x(30.0 * k)
                .center_y(24.0 * k)
                .style(move |_| container::Style {
                    background: Some(Background::Color(badge_fill)),
                    border: Border { radius: 7.0.into(), ..Border::default() },
                    ..container::Style::default()
                });
            let inside = row![
                tag(&slot, k),
                band_pill(band_name(w, band), false, k),
                container(one_line(skill(w, &slot), 12.5 * k, MUTED, theme::SANS)).width(Length::Fill).clip(true),
                count_box,
            ].spacing(8).align_y(Alignment::Center);
            issues_col = issues_col.push(
                button(container(inside).padding([5.0 * k, 8.0 * k]).width(Length::Fill))
                    .padding(0)
                    .style(quiet(false, theme::CONTROL_RADIUS))
                    .on_press(Message::Band(slot, band)),
            );
        }
        body = body.push(issues_col);
    }
    body.push(line_button_k(w.t("desk-add-map"), (!state.posting).then_some(Message::AddingMap(true)), k))
        .into()
}

fn map_preview<'a>(w: &Words, state: &State, found: &desk::About, k: f32) -> Element<'a, Message> {
    let high = 150.0 * k;
    let row_fill = ui::faded(ROW);
    let cover_shown = found.set.map_or(1.0, |set| state.cover_came.shown_of(&set.to_string(), std::time::Instant::now()));
    let picture: Element<'a, Message> = match state.hero(found.set) {
        Some(handle) => container(ui::inset_picture_seen(handle.clone(), 12.0, cover_shown)).width(Length::Fill).height(high).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..Default::default() }).into(),
        None => container(Space::new()).width(Length::Fill).height(high).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() }).into(),
    };
    let mut facts = row![status_pill(w, &found.status, k), stars_of(found.stars, 12.0 * k)].spacing(8).align_y(Alignment::Center);
    if let Some(seconds) = found.seconds {
        facts = facts.push(words(minutes(seconds), 13.0 * k, MUTED));
    }
    if let Some(bpm) = found.bpm {
        facts = facts.push(words(w.with("desk-bpm", &[("bpm", format!("{bpm:.0}"))]), 13.0 * k, MUTED));
    }
    let shown = column![
        facts,
        Space::new().height(Length::Fill),
        map_heading((!found.version.is_empty()).then_some(found.version.as_str()), (!found.title.is_empty()).then_some(found.title.as_str()), 0, 15.5 * k),
        one_line(found.artist.clone(), 12.5 * k, MUTED, theme::SANS),
    ].spacing(3);
    let veil_bg = crate::duel_view::veil_fill();
    let veil = container(shown).padding(12.0 * k).width(Length::Fill).height(high).style(move |_| container::Style {
        background: Some(veil_bg), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
    });
    stack![picture, veil].into()
}

fn add_map_view<'a>(w: &Words, state: &'a State, k: f32) -> Element<'a, Message> {
    let beatmap = desk::read_map(&state.map_link);
    let about = beatmap.and_then(|beatmap| state.about(beatmap));
    let foreign = about.is_some_and(|found| !found.standard);
    let unranked = about.is_some_and(|found| !found.status.is_empty() && found.status != "ranked");
    let nominal = about.and_then(|found| found.stars);
    let too_hard = nominal.is_some_and(|stars| stars > desk::TOP);
    let too_easy = nominal.is_some_and(|stars| stars < desk::BANDS[0])
        && state.map_slot.as_deref().is_some_and(|slot| !slot.starts_with("DT") && !slot.starts_with("HR"));
    let ready = beatmap.is_some() && !foreign && !too_hard && !state.posting;
    let field = text_input(&w.t("desk-map-link-hint"), &state.map_link)
        .on_input(Message::MapLink)
        .on_submit(Message::LookMap)
        .font(theme::SANS)
        .size(15.0 * k)
        .padding([11.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(theme::field_faded(ui::fade()));
    let asked = state.map_asked || state.map_link.contains('/');
    let preview: Element<'a, Message> = match (beatmap, about) {
        (None, _) if state.map_link.trim().is_empty() => Space::new().into(),
        (None, _) => words(w.t("desk-map-link-bad"), 13.0 * k, BAD),
        (Some(_), Some(found)) => map_preview(w, state, found, k),
        (Some(id), None) if state.missing.contains(&id) => words(w.t("desk-map-missing"), 13.0 * k, UNSURE),
        (Some(_), None) if asked => words(w.t("desk-map-looking"), 13.0 * k, MUTED),
        (Some(_), None) => words(w.t("desk-map-press-enter"), 13.0 * k, FAINT),
    };
    let mut slots = row![].spacing(6).align_y(Alignment::Center);
    for slot in state.catalog_slots().iter().map(String::as_str) {
        let on = state.map_slot.as_deref() == Some(slot);
        slots = slots.push(button(container(tag(slot, k)).center_y(34.0 * k)).padding([0.0, 5.0 * k]).style(quiet(on, 9.0)).on_press(Message::MapSlot(Some(slot.to_owned()))));
    }
    slots = slots.push(chip_k(w.t("desk-map-slot-model"), state.map_slot.is_none(), Message::MapSlot(None), k));
    let close = ui::close_square((!state.posting).then_some(Message::AddingMap(false)), ui::CLOSE_SIDE * k);
    let warning = |said: String, colour: Color| -> Element<'a, Message> {
        row![glyph(Icon::Warn, 16.0 * k, colour), container(words(said, 13.0 * k, colour)).width(Length::Fill)].spacing(8).align_y(Alignment::Center).into()
    };
    let mut body = column![
        row![glyph(Icon::Plus, 18.0 * k, ACCENT), container(ui::told(heading_k(k, w.t("desk-add-map")), format!("{} {}", w.t("desk-add-map-about"), w.t("desk-map-link-about")), 15.0 * k)).width(Length::Fill), close].spacing(8).align_y(Alignment::Center),
        labelled_k(k, w.t("desk-map-link"), field.into()),
        preview,
        labelled_k(k, w.t("desk-map-slot"), slots.wrap().vertical_spacing(6).into()),
    ]
    .spacing(14);
    if let Some(rule) = state.map_slot.as_deref().and_then(|slot| slot_rule(w, slot)) {
        body = body.push(words(rule, 13.0 * k, MUTED));
    }
    if foreign {
        body = body.push(warning(w.t("desk-add-map-not-standard"), BAD));
    } else if too_hard || too_easy {
        body = body.push(warning(w.t("desk-map-stars-range"), if too_hard { BAD } else { UNSURE }));
    } else if unranked && state.map_slot.is_none() {
        body = body.push(warning(w.t("desk-map-unranked-note"), UNSURE));
    }
    body = body.push(labelled_k(k, w.t("desk-reason"), field_k(String::new(), &state.reason, Message::Reason, k)));
    if let Some(why) = &state.map_failed {
        body = body.push(warning(why.clone(), BAD));
    }
    let label = match &state.map_slot {
        Some(slot) => w.with("desk-add-map-to", &[("slot", slot.clone())]),
        None => w.t("desk-add-map-model"),
    };
    body = body.push(process_button(w, state, label, ready.then_some(Message::AddMap), k));
    scrollable(body).direction(ui::hidden_bar()).height(Length::Fill).into()
}

const CATALOG_WIDEST: f32 = 1380.0;

fn catalog_view<'a>(w: &Words, state: &'a State, wide: f32, k: f32) -> Element<'a, Message> {
    let Some(coverage) = &state.desk.coverage else { return panel(ui::loading_centered(28.0 * k)) };
    let totals = &coverage.totals;
    let group = |value: u32| w.lang().group(u64::from(value));
    let tiles = row![
        note(group(totals.playable), w.t("desk-total-playable"), INK, k),
        note(group(totals.human), w.t("desk-total-human"), GOOD, k),
        note(group(totals.uncertain), w.t("desk-total-uncertain"), UNSURE, k),
        note(group(totals.quarantined), w.t("desk-total-quarantined"), BAD, k),
        note(group(totals.unassigned), w.t("desk-total-unassigned"), MUTED, k),
    ]
    .spacing(10);
    let chosen = state.band.as_ref().map(|(slot, band)| (slot.as_str(), *band));
    let (label_wide, cell_wide, cell_high, sum_wide, eff_wide) = (182.0 * k, 60.0 * k, 42.0 * k, 46.0 * k, 46.0 * k);
    let slots = state.catalog_slots();
    let reserve_slots: Vec<&str> = slots.iter().map(String::as_str).filter(|slot| !desk::SLOTS.contains(slot)).collect();
    let mut folded = Vec::new();
    let mut columns = vec![0u32; desk::BANDS.len()];
    let mut eff_sum = 0u32;
    let mut eff_count = 0u32;
    let mut rows = column![].spacing(5);
    for slot in slots.iter().map(String::as_str) {
        if state.folded.contains(slot) {
            folded.push(slot);
            for (band, total) in columns.iter_mut().enumerate() {
                *total += count_of(coverage, slot, band);
            }
            continue;
        }
        let on_row = chosen.is_some_and(|(held, _)| held == slot);
        let label = row![tag(slot, k), container(one_line(skill(w, slot), 12.5 * k, if on_row { INK } else { MUTED }, theme::SANS)).width(Length::Fill).clip(true)].spacing(8).align_y(Alignment::Center);
        let label = button(label).padding(0).width(label_wide).style(ui::button_faded(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed).then(|| Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
            border: Border { radius: 6.0.into(), ..Border::default() },
            ..button::Style::default()
        })).on_press(Message::Fold(slot.to_owned()));
        let mut line = row![with_slot_rule(w, slot, label)].spacing(5).align_y(Alignment::Center);
        let slot_health = coverage.health.get(slot);
        let mut sum = 0u32;
        for band in 0..desk::BANDS.len() {
            let count = count_of(coverage, slot, band);
            sum += count;
            columns[band] += count;
            let (fill, ink) = tone(count);
            let picked = chosen == Some((slot, band));
            let crossed = !picked && (on_row || chosen.is_some_and(|(_, at)| at == band));
            let more = coverage.secondary.get(slot).and_then(|counts| counts.get(band)).copied().unwrap_or_default();
            let issues = slot_health.and_then(|sh| sh.cells.get(band)).map_or(0, |ch| ch.issues);
            let shown: Element<'a, Message> = if more > 0 {
                row![bold(count.to_string(), 15.0 * k, ink), words(format!("+{more}"), 11.0 * k, ink)].spacing(2).align_y(Alignment::Center).into()
            } else {
                bold(count.to_string(), 15.0 * k, ink)
            };
            let cell_body: Element<'a, Message> = if issues > 0 {
                let dot_colour = ui::faded(if issues >= 2 { BAD } else { UNSURE });
                let dot = container(Space::new().width(5.0 * k).height(5.0 * k))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dot_colour)),
                        border: Border { radius: 999.0.into(), ..Border::default() },
                        ..container::Style::default()
                    });
                stack![
                    container(shown).center_x(cell_wide).center_y(cell_high),
                    container(dot)
                        .width(cell_wide)
                        .height(cell_high)
                        .align_x(iced::alignment::Horizontal::Right)
                        .align_y(iced::alignment::Vertical::Top)
                        .padding(Padding::ZERO.top(5.0 * k).right(5.0 * k)),
                ]
                .into()
            } else {
                container(shown).center_x(cell_wide).center_y(cell_high).into()
            };
            let made = button(container(cell_body).id(iced::widget::Id::from(format!("desk-cell-{slot}-{band}"))))
                .padding(0)
                .style(cell_style(fill, ink, false, crossed))
                .on_press(Message::Band(slot.to_owned(), band));
            line = line.push(occupancy::mark(state, made.into(), picked, 8.0, |person| person.section == "catalog" && person.slot.as_deref() == Some(slot) && person.band == Some(band)));
        }
        line = line.push(container(strong(group(sum), 14.0 * k, if on_row { INK } else { MUTED })).center_x(sum_wide).center_y(cell_high));
        let eff_cell: Element<'a, Message> = match slot_health {
            Some(sh) => {
                eff_sum += u32::from(sh.score);
                eff_count += 1;
                let tip_text = w.with(
                    "desk-slot-health-tip",
                    &[
                        ("ready", sh.ready.to_string()),
                        ("total", desk::BANDS.len().to_string()),
                        ("mappers", sh.mappers.to_string()),
                        ("issues", sh.issues.to_string()),
                    ],
                );
                ui::tip(
                    container(strong(format!("{}%", sh.score), 13.0 * k, health_colour(sh.score))).center_x(eff_wide).center_y(cell_high),
                    tip_text,
                )
            }
            None => container(words("—".to_owned(), 13.0 * k, FAINT)).center_x(eff_wide).center_y(cell_high).into(),
        };
        line = line.push(eff_cell);
        rows = rows.push(line);
    }
    let reserve_only_folded = !reserve_slots.is_empty()
        && reserve_slots.iter().all(|slot| state.folded.contains(*slot))
        && folded.len() == reserve_slots.len();
    let duel_only_btn = button(tight(w.t("desk-fold-duels-only"), 12.0 * k, if reserve_only_folded { INK } else { MUTED }))
        .padding([4.0 * k, 10.0 * k])
        .style(quiet(reserve_only_folded, theme::CONTROL_RADIUS))
        .on_press(Message::FoldReserve);
    let mut head = row![container(duel_only_btn).width(label_wide).align_y(Alignment::Center)].spacing(5).align_y(Alignment::Center);
    for band in 0..desk::BANDS.len() {
        head = head.push(container(band_pill(band_name(w, band), chosen.is_some_and(|(_, at)| at == band), k)).center_x(cell_wide));
    }
    head = head.push(container(tight(w.t("desk-catalog-sum"), 13.0 * k, FAINT)).center_x(sum_wide));
    head = head.push(ui::tip(container(tight(w.t("desk-catalog-health"), 13.0 * k, FAINT)).center_x(eff_wide), w.t("desk-catalog-health-tip")));
    let mut foot = row![container(words(w.t("desk-catalog-total"), 13.0 * k, FAINT)).width(label_wide)].spacing(5).align_y(Alignment::Center);
    for total in &columns {
        foot = foot.push(container(strong(group(*total), 13.0 * k, MUTED)).center_x(cell_wide).center_y(28.0 * k));
    }
    foot = foot.push(container(strong(group(columns.iter().sum::<u32>()), 13.0 * k, INK)).center_x(sum_wide).center_y(28.0 * k));
    let avg_eff: Element<'a, Message> = if eff_count > 0 {
        let avg = (eff_sum as f32 / eff_count as f32).round() as u8;
        container(strong(format!("{avg}%"), 13.0 * k, health_colour(avg))).center_x(eff_wide).center_y(28.0 * k).into()
    } else {
        container(words("—".to_owned(), 13.0 * k, FAINT)).center_x(eff_wide).center_y(28.0 * k).into()
    };
    foot = foot.push(avg_eff);
    let body_rows = scrollable(rows).direction(ui::hidden_bar());
    let mut table_col = column![head, body_rows, container(foot).id(iced::widget::Id::new("desk-catalog-totals"))].spacing(6.0 * k);
    let inner_table_wide = label_wide + (desk::BANDS.len() as f32) * cell_wide + sum_wide + eff_wide + ((desk::BANDS.len() + 2) as f32) * 5.0;
    if !reserve_only_folded && !folded.is_empty() {
        let mut strip = row![words(w.t("desk-folded"), 12.5 * k, FAINT)].spacing(6).align_y(Alignment::Center);
        for slot in folded {
            strip = strip.push(button(tag(slot, k)).padding(0).style(|_, _| button::Style::default()).on_press(Message::Fold(slot.to_owned())));
        }
        strip = strip.push(button(tight(w.t("desk-unfold-all"), 12.5 * k, MUTED)).padding([4.0 * k, 9.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::UnfoldAll));
        table_col = column![container(strip.wrap().vertical_spacing(4)).width(Length::Fixed(inner_table_wide)), table_col].spacing(8.0 * k);
    }
    let aside_wide = if wide < 1160.0 { 280.0 * k } else { 320.0 * k };
    let table_natural = inner_table_wide + 2.0 * workspace::INSET;
    let avail = (wide - 80.0).max(400.0);
    let needs_hscroll = table_natural + workspace::GAP + aside_wide > avail;
    let table_body: Element<'a, Message> = if needs_hscroll {
        scrollable(table_col)
            .direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new().width(5).scroller_width(5),
            ))
            .width(Length::Fill)
            .into()
    } else {
        table_col.into()
    };
    let table = container(table_body)
        .padding([14.0 * k, workspace::INSET])
        .width(if needs_hscroll { Length::Fill } else { Length::Shrink })
        .height(Length::Shrink)
        .max_height(620.0 * k)
        .id(iced::widget::Id::new("desk-catalog-table"))
        .style(ui::box_faded(workspace::surface));
    let (aside, tall): (Element<'a, Message>, bool) = if state.adding_map {
        (add_map_view(w, state, k), true)
    } else {
        match &state.band {
            Some((slot, band)) => (cell_view(w, state, coverage, slot, *band, k), true),
            None => (gaps_view(w, state, coverage, k), false),
        }
    };
    let aside: Element<'a, Message> = container(aside)
        .padding(18)
        .width(aside_wide)
        .height(if tall { Length::Fill } else { Length::Shrink })
        .max_height(if state.adding_map { 760.0 } else { 620.0 } * k)
        .id(iced::widget::Id::new("desk-catalog-aside"))
        .style(ui::box_faded(workspace::surface))
        .into();
    let aside = container(occupancy::mark(state, aside, state.band.is_some(), 12.0, |person| {
        person.section == "catalog" && state.band.as_ref().is_some_and(|(slot, band)| person.slot.as_ref() == Some(slot) && person.band == Some(*band))
    }))
        .width(aside_wide)
        .height(if tall { Length::Fill } else { Length::Shrink })
        .max_height(if state.adding_map { 760.0 } else { 620.0 } * k);
    let content = row![table, aside].spacing(workspace::GAP).height(Length::Fill);
    let total_wide = (table_natural + workspace::GAP + aside_wide).min(CATALOG_WIDEST);
    container(column![tiles, content].spacing(12).height(Length::Fill)).max_width(total_wide).height(Length::Fill).into()
}

fn percent(value: Option<f64>) -> (String, Color) {
    match value {
        Some(value) => (format!("{:.0}%", value * 100.0), if value >= 0.7 { GOOD } else if value >= 0.5 { UNSURE } else { BAD }),
        None => ("—".to_owned(), FAINT),
    }
}

fn trusted(report: &serde_json::Value, slot: &str) -> Option<(u64, u64, bool)> {
    let found = report.pointer(&format!("/test/confident/slots/{slot}"))
        .or_else(|| report.pointer(&format!("/test/confident/reserve_slots/{slot}")))?;
    let count = found.get("count").and_then(serde_json::Value::as_u64)?;
    let right = found.get("right").and_then(serde_json::Value::as_u64)?;
    Some((right, count, count >= TRUSTED_LEAST && right as f64 >= TRUSTED_PRECISION * count as f64))
}

fn trusted_cell(w: &Words, report: &serde_json::Value, slot: &str) -> (String, Color) {
    match trusted(report, slot) {
        Some((right, count, open)) => (w.with("desk-trusted-count", &[("right", right.to_string()), ("count", count.to_string())]), if open { GOOD } else { BAD }),
        None => ("—".to_owned(), FAINT),
    }
}

fn state_colour(state: &str) -> Color {
    match state {
        "published" => GOOD,
        "shadow" => UNSURE,
        _ => FAINT,
    }
}

fn model_view<'a>(w: &Words, state: &'a State, roles: &[String], now: i64, k: f32) -> Element<'a, Message> {
    let chosen = state.version.clone().or_else(|| state.desk.versions.first().map(|found| found.version.clone()));
    let mut list = column![strong(w.t("desk-versions"), 17.0 * k, INK)].spacing(8);
    if let Some(active) = &state.training { list = list.push(training::card(w, active, state.training_selected, k)); }
    for version in &state.desk.versions {
        let on = Some(&version.version) == chosen.as_ref() && !(state.training_selected && state.training.is_some());
        let (score, colour) = percent(version.report.pointer("/test/macro_f1").and_then(serde_json::Value::as_f64));
        let inside = row![
            column![one_line(version_name(w, &version.version), 16.0 * k, INK, theme::SANS_SEMI), tight(w.t(&format!("desk-model-{}", version.state.to_lowercase())), 13.0 * k, state_colour(&version.state))].spacing(3).width(Length::Fill),
            column![tight(score, 18.0 * k, colour), tight(ago(w, version.created_at.as_deref(), now), 12.0 * k, FAINT)].spacing(3).align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(12)
        .align_y(Alignment::Center);
        let fill = if on { selected_fill() } else { ROW };
        list = list.push(tile(fill, on.then_some((PICKED, 1.5)), container(inside).padding([2.0 * k, 4.0 * k]).into(), Some(Message::Version(version.version.clone()))));
    }
    if state.desk.versions.is_empty() && state.training.is_none() {
        list = list.push(if state.loading {
            ui::loading_centered(24.0 * k)
        } else {
            words(w.t("desk-no-versions"), 14.0 * k, FAINT)
        });
    }
    let may = desk::allows(roles, desk::PUBLISHER) && !state.posting;
    let published = state.desk.versions.iter().any(|version| version.state == "published");
    let mut general = column![row![
        container(line_button_k(w.t("desk-train"), (desk::allows(roles, desk::REVIEWER) && !state.posting && state.training.is_none()).then_some(Message::Train), k)).width(Length::Fill),
        container(line_button_k(w.t("desk-rollback"), (may && published).then_some(Message::Rollback), k)).width(Length::Fill),
    ]
    .spacing(8)]
    .spacing(8);
    if let Some(active) = state.training.as_ref().filter(|active| active.disconnected) {
        let _ = active;
        general = general.push(status_banner(w.t("desk-training-reconnecting"), UNSURE, Some(Message::TrainingFocus), k));
    } else if state.training.is_none() {
        if let Some(version) = &state.training_done {
            general = general.push(status_banner(
                w.with("desk-training-done", &[("version", version_name(w, version))]),
                GOOD,
                Some(Message::Version(version.clone())),
                k,
            ));
        } else if let Some(error) = &state.training_failed {
            general = general.push(status_banner(w.with("desk-training-failed", &[("error", error.clone())]), BAD, None, k));
        } else if state.training_lost {
            general = general.push(status_banner(w.t("desk-training-lost"), BAD, None, k));
        } else if state.nothing_new {
            general = general.push(status_banner(w.t("desk-nothing-new"), FAINT, None, k));
        }
    }
    let aside = container(column![scrollable(list).direction(ui::hidden_bar()).height(Length::Fill), general].spacing(12)).padding(18).width(300.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    if let Some(active) = state.training.as_ref().filter(|_| state.training_selected) {
        return row![aside, training::detail(w, active, k)].spacing(14).height(Length::Fill).into();
    }
    let Some(version) = state.desk.versions.iter().find(|version| Some(&version.version) == chosen.as_ref()) else {
        return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into();
    };
    let report = &version.report;
    let live = version.state == "published";
    let mut buttons = row![].spacing(8);
    if !live {
        buttons = buttons.push(container(line_button_k(w.t(if state.confirming { "desk-delete-sure" } else { "desk-delete" }), may.then_some(Message::Delete), k)).width(170.0 * k));
        buttons = buttons.push(container(process_button(w, state, w.t("desk-publish"), may.then_some(Message::Publish), k)).width(170.0 * k));
    }
    let header = row![
        column![
            bold(version_name(w, &version.version), 30.0 * k, INK),
            tight(w.t(&format!("desk-model-{}", version.state.to_lowercase())), 15.0 * k, state_colour(&version.state)),
        ]
        .spacing(4)
        .width(Length::Fill),
        buttons,
    ]
    .align_y(Alignment::Center);
    let number = |path: &str| report.pointer(path).and_then(serde_json::Value::as_u64);
    let maps = number("/maps").or_else(|| number("/train")).unwrap_or(u64::from(version.labels));
    let people = if version.version.starts_with("kamerton-") { u64::from(version.labels) } else { number("/verified").unwrap_or_default() };
    let figure = |value: String, colour: Color, label: String| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.028));
        container(column![bold(value, 30.0 * k, colour), words(label, 13.0 * k, FAINT)].spacing(2))
            .padding([14.0 * k, 18.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 14.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let (score, score_colour) = percent(report.pointer("/test/macro_f1").and_then(serde_json::Value::as_f64));
    let (sure, sure_colour) = percent(report.pointer("/test/confident/precision").and_then(serde_json::Value::as_f64));
    let figures = row![
        figure(score, score_colour, w.t("desk-figure-score")),
        figure(sure, sure_colour, w.t("desk-sure-right")),
        figure(w.lang().group(maps), INK, w.t("desk-figure-maps")),
        figure(w.lang().group(people), INK, w.t("desk-verified")),
    ]
    .spacing(10);
    let mini_figure = |value: String, colour: Color, label: String| -> Element<'a, Message> {
        let fill = ui::faded(ROW);
        let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
        container(column![bold(value, 18.0 * k, colour), words(label, 12.0 * k, FAINT)].spacing(2))
            .padding([10.0 * k, 14.0 * k])
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: 11.0.into() },
                ..container::Style::default()
            })
            .into()
    };
    let figures = match report.pointer("/test/admitted") {
        Some(admitted) => {
            let count = admitted.pointer("/count").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let checked = admitted.pointer("/checked").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let refused = admitted.pointer("/refused/count").and_then(serde_json::Value::as_u64).unwrap_or_default();
            let (prec_text, prec_colour) = percent(admitted.pointer("/precision").and_then(serde_json::Value::as_f64));
            let sub = row![
                mini_figure(format!("{} / {}", w.lang().group(count), w.lang().group(checked)), INK, w.t("desk-admitted-count")),
                mini_figure(prec_text, prec_colour, w.t("desk-admitted-precision")),
                mini_figure(w.lang().group(refused), MUTED, w.t("desk-admitted-refused")),
            ]
            .spacing(10);
            column![figures, sub].spacing(10)
        }
        None => column![figures],
    };
    let cell = |said: String, colour: Color| -> Element<'a, Message> { container(tight(said, 16.0 * k, colour)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right).into() };
    let mut slots = column![row![Space::new().width(Length::Fill), container(tight(w.t("desk-precision"), 13.0 * k, FAINT)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right), container(tight(w.t("desk-recall"), 13.0 * k, FAINT)).width(96.0 * k).align_x(iced::alignment::Horizontal::Right), container(tight(w.t("desk-trusted"), 13.0 * k, FAINT)).width(110.0 * k).align_x(iced::alignment::Horizontal::Right)]].spacing(4);
    let line = |slot: &str| -> Element<'a, Message> {
        let held = report.pointer(&format!("/test/per_slot/{slot}"));
        let (precision, pc) = percent(held.and_then(|held| held.get("precision")).and_then(serde_json::Value::as_f64));
        let (recall, rc) = percent(held.and_then(|held| held.get("recall")).and_then(serde_json::Value::as_f64));
        let (sure, sc) = trusted_cell(w, report, slot);
        row![container(row![tag(slot, k), one_line(skill(w, slot), 14.0 * k, MUTED, theme::SANS)].spacing(10).align_y(Alignment::Center)).width(Length::Fill).clip(true), cell(precision, pc), cell(recall, rc), container(tight(sure, 16.0 * k, sc)).width(110.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(8).height(36.0 * k).align_y(Alignment::Center).into()
    };
    for slot in desk::SLOTS {
        slots = slots.push(line(slot));
    }
    let mut spare: Vec<String> = report.pointer("/test/per_slot").and_then(serde_json::Value::as_object)
        .map(|found| found.keys().filter(|slot| !desk::SLOTS.contains(&slot.as_str()) && !desk::RETIRED.contains(&slot.as_str()) && slot.as_str() != desk::OTHER).cloned().collect())
        .unwrap_or_default();
    spare.extend(state.reserve());
    spare.sort_by_key(|slot| (owc_order(slot), slot.clone()));
    spare.dedup();
    if !spare.is_empty() {
        slots = slots.push(container(words(w.t("desk-reserve"), 13.0 * k, FAINT)).padding(Padding { top: 12.0 * k, ..Padding::ZERO }));
        for slot in &spare {
            slots = slots.push(line(slot));
        }
    }
    let mut years = column![].spacing(10);
    if let Some(found) = report.get("years").and_then(serde_json::Value::as_object) {
        for (fold, scored) in found {
            let value = scored.get("macro_f1").and_then(serde_json::Value::as_f64);
            let (said, colour) = percent(value);
            let name = if fold == "queue" { w.t("desk-fold-queue") } else { fold.clone() };
            years = years.push(row![container(tight(name, 14.0 * k, MUTED)).width(76.0 * k), bar(value.unwrap_or_default() as f32, colour), container(tight(said, 16.0 * k, colour)).width(56.0 * k).align_x(iced::alignment::Horizontal::Right)].spacing(12).height(36.0 * k).align_y(Alignment::Center));
        }
    }
    let body = column![
        column![ui::told(strong(w.t("desk-slots"), 17.0 * k, INK), w.t("desk-trusted-rule"), 15.0 * k), slots].spacing(10),
        column![strong(w.t("desk-by-year"), 17.0 * k, INK), years].spacing(10),
    ].spacing(24.0 * k);
    let reason = row![words(w.t("desk-reason"), 13.0 * k, FAINT), field_k(w.t("desk-reason-hint"), &state.reason, Message::Reason, k)].spacing(12).align_y(Alignment::Center);
    let page = column![header, figures, scrollable(body).direction(ui::hidden_bar()).height(Length::Fill), reason].spacing(22.0 * k);
    row![aside, panel(page.into())].spacing(14).height(Length::Fill).into()
}

fn role_name(w: &Words, role: &str) -> String {
    w.t(&format!("desk-role-{}", role.to_lowercase().replace('_', "-")))
}

fn people_list<'a>(w: &Words, state: &'a State, owner: bool, k: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(8.0 * k);
    for held in &state.desk.people {
        let name = held.name.clone().unwrap_or_else(|| held.player.to_string());
        let mut line = row![player_face(&name, held.osu_id, 38.0 * k), container(strong(name.clone(), 17.0 * k, INK)).width(Length::Fill)].spacing(12.0 * k).align_y(Alignment::Center);
        for role in &held.roles {
            if !owner || role == desk::OWNER {
                let fill = ui::faded(selected_fill());
                line = line.push(container(strong(role_name(w, role), 14.0 * k, INK)).padding([6.0 * k, 12.0 * k]).style(move |_| container::Style { background: Some(Background::Color(fill)), border: Border { radius: 8.0.into(), ..Border::default() }, ..container::Style::default() }));
                continue;
            }
            let asking = state.revoking.as_ref() == Some(&(held.player, role.clone()));
            let said = if asking { w.t("desk-revoke-sure") } else { role_name(w, role) };
            let inside = row![strong(said, 14.0 * k, if asking { BAD } else { INK }), glyph(Icon::Close, 13.0 * k, if asking { BAD } else { MUTED })].spacing(8).align_y(Alignment::Center);
            line = line.push(button(inside).padding([6.0 * k, 12.0 * k]).style(ui::button_faded(move |_, status| {
                let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
                button::Style { background: Some(Background::Color(if asking { ui::mix(theme::accent(), theme::ground(), 0.82) } else if lit { workspace::HOVER } else { workspace::ITEM })), text_color: INK, border: Border { radius: 8.0.into(), ..Border::default() }, ..button::Style::default() }
            })).on_press_maybe((!state.posting).then(|| Message::Revoke(held.player, role.clone()))));
        }
        let row_fill = ui::faded(ROW);
        list = list.push(container(line).padding([10.0 * k, 14.0 * k]).width(Length::Fill).style(move |_| container::Style { background: Some(Background::Color(row_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() }));
    }
    list.into()
}

fn journal_map_id(entry: &desk::Entry) -> Option<i64> {
    let id = if entry.action.starts_with("map_") {
        entry.target.parse().ok()
    } else if matches!(entry.action.as_str(), "batch_delete" | "batch_exclude" | "batch_include") {
        let (_, rest) = entry.target.split_once(':')?;
        rest.rsplit_once(':')?.1.parse().ok()
    } else { None };
    id.filter(|id| *id > 0)
}

fn did(w: &Words, state: &State, entry: &desk::Entry) -> String {
    let key = format!("desk-did-{}", entry.action.replace('_', "-"));
    let after = |field: &str| entry.after.get(field).and_then(serde_json::Value::as_str).unwrap_or_default().to_owned();
    if entry.action.starts_with("map_") {
        let title = entry.target.parse::<i64>().ok().and_then(|beatmap| state.about(beatmap)).map(|found| found.title.clone()).filter(|title| !title.is_empty()).unwrap_or_else(|| entry.target.clone());
        return w.with(&key, &[("slot", after("slot")), ("title", title)]);
    }
    if entry.action == "corpus_label" {
        let mut parts = entry.target.split(':');
        let (year, stage, slot) = (parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default(), parts.next().unwrap_or_default().to_owned());
        let label = after("label");
        let label = if label == desk::EXCLUDED { w.t("desk-no-slot") } else { label };
        return w.with(&key, &[("year", year), ("stage", stage_name(w, stage).to_lowercase()), ("slot", slot), ("label", label)]);
    }
    if entry.action == "discover_result" {
        let outcomes = entry.after.get("outcomes").and_then(serde_json::Value::as_object);
        let count = |accept: fn(&str) -> bool| outcomes.map(|all| all.iter().filter(|(key, _)| accept(key)).filter_map(|(_, value)| value.as_u64()).sum::<u64>()).unwrap_or_default().to_string();
        let band = entry.after.get("band").and_then(serde_json::Value::as_u64).filter(|band| *band < desk::BANDS.len() as u64).map(|band| band_name(w, band as usize)).unwrap_or_default();
        let summary = w.with(&key, &[
            ("slot", after("slot")), ("band", band),
            ("assigned", count(|key| key.starts_with("proposed "))),
            ("waiting", count(|key| matches!(key, "no_slot" | "unassigned" | "below_threshold" | "reserve_slot" | "unknown_slot"))),
            ("known", count(|key| key == "known")),
            ("failed", count(|key| matches!(key, "failed" | "download_failed" | "no_file" | "parse_failed" | "mirrors_unavailable"))),
        ]);
        return summary;
    }
    if entry.action == "auto_discover" {
        let (slot, band) = entry.target.split_once(':').unwrap_or((entry.target.as_str(), ""));
        let band = band.parse::<usize>().ok().filter(|band| *band < desk::BANDS.len()).map(|band| band_name(w, band)).unwrap_or_default();
        let added = entry.after.get("added").and_then(serde_json::Value::as_u64).unwrap_or_default();
        return w.with(&key, &[("slot", slot.to_owned()), ("band", band), ("added", added.to_string())]);
    }
    if entry.action.starts_with("batch_") {
        let (year, rest) = entry.target.split_once(':').unwrap_or(("0", entry.target.as_str()));
        let (stage, beatmap) = match rest.rsplit_once(':') {
            Some((stage, tail)) if tail.parse::<i64>().is_ok() => (stage, tail.parse::<i64>().ok()),
            _ => (rest, None),
        };
        let batch = if year == "0" { stage.to_owned() } else { format!("{stage} {year}") };
        let target = match beatmap {
            Some(id) => {
                let title = state.about(id).map(|found| found.title.clone()).filter(|title| !title.is_empty()).unwrap_or_else(|| format!("#{id}"));
                w.with("desk-batch-map", &[("title", title), ("batch", batch)])
            }
            None => w.with("desk-batch-whole", &[("batch", batch)]),
        };
        let renamed = format!("{} {}", after("name"), entry.after.get("year").and_then(serde_json::Value::as_i64).unwrap_or_default());
        return w.with(&key, &[("target", target), ("name", renamed.trim_end_matches(" 0").to_owned())]);
    }
    if matches!(entry.action.as_str(), "grant" | "revoke") {
        let (player, role) = entry.target.split_once(':').unwrap_or((entry.target.as_str(), ""));
        let name = player.parse::<i64>().ok().and_then(|player| state.desk.people.iter().find(|held| held.player == player)).and_then(|held| held.name.clone()).unwrap_or_else(|| player.to_owned());
        return w.with(&key, &[("target", format!("{name}, {}", role_name(w, role).to_lowercase()))]);
    }
    let target = if matches!(entry.action.as_str(), "publish_model" | "delete_model") { version_name(w, &entry.target) } else { entry.target.clone() };
    w.with(&key, &[("target", target)])
}

fn batch_stat<'a>(label: String, value: String, tone: Color, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(ROW);
    let edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    container(column![bold(value, 20.0 * k, tone), words(label, 12.0 * k, FAINT)].spacing(2))
        .padding([10.0 * k, 14.0 * k])
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: 12.0.into() },
            ..container::Style::default()
        })
        .into()
}

fn batches_view<'a>(w: &Words, state: &'a State, now: i64, k: f32) -> Element<'a, Message> {
    if state.desk.batches.is_empty() {
        let content = column![
            strong(w.t("desk-batches"), 22.0 * k, INK),
            container(if state.loading {
                ui::loading_centered(26.0 * k)
            } else {
                words(w.t("desk-batches-none"), 15.0 * k, MUTED)
            }).center_x(Length::Fill),
            container(main_button_k(w.t("desk-add-tournament"), Some(Message::Adding(true)), k)).width(260.0 * k),
        ]
        .spacing(20)
        .align_x(Alignment::Center);
        let panel = container(content).padding(32).width(560.0 * k).center_y(240.0 * k).style(ui::box_faded(workspace::surface));
        return container(panel).center_x(Length::Fill).center_y(Length::Fill).into();
    }
    let shown = state.batch_shown();
    let add_btn = button(
        container(row![glyph(Icon::Plus, 14.0 * k, INK), strong(w.t("desk-batches-add"), 13.0 * k, INK)].spacing(6).align_y(Alignment::Center))
            .padding([6.0 * k, 11.0 * k]),
    )
    .padding(0)
    .style(quiet(false, 8.0))
    .on_press_maybe((!state.posting).then_some(Message::Adding(true)));
    let list_head = row![container(heading_k(k, w.t("desk-batches"))).width(Length::Fill), add_btn].spacing(8).align_y(Alignment::Center);
    let mut list = column![].spacing(8);
    for batch in &state.desk.batches {
        let on = shown.is_some_and(|held| held.name == batch.name && held.year == batch.year);
        let title = if batch.year == 0 { batch.name.clone() } else { format!("{} {}", batch.name, batch.year) };
        let who = batch.author.as_ref().and_then(|author| author.name.clone()).unwrap_or_else(|| w.t("desk-batches-unknown"));
        let when = unix_of(batch.added_at.as_deref()).map(|at| w.day(at, now)).unwrap_or_default();
        let complete = batch.maps > 0 && batch.labelled >= batch.maps;
        let all_out = batch.maps > 0 && batch.excluded >= batch.maps;
        let counter_colour = if all_out { FAINT } else if complete { GOOD } else { MUTED };
        let mut meta = row![
            player_face(&who, batch.author.as_ref().and_then(|author| author.osu_id), 18.0 * k),
            container(one_line(if when.is_empty() { who } else { format!("{who}, {when}") }, 12.0 * k, FAINT, theme::SANS)).width(Length::Fill).clip(true),
        ]
        .spacing(6)
        .align_y(Alignment::Center);
        if batch.excluded > 0 {
            meta = meta.push(tight(w.with("desk-batches-excluded", &[("count", batch.excluded.to_string())]), 11.5 * k, UNSURE));
        }
        let progress = batch.labelled as f32 / batch.maps.max(1) as f32;
        let inside = column![
            row![
                container(one_line(title, 14.5 * k, INK, theme::SANS_SEMI)).width(Length::Fill).clip(true),
                tight(format!("{}/{}", batch.labelled, batch.maps), 12.5 * k, counter_colour),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            meta,
            bar(progress, if all_out { FAINT } else if complete { GOOD } else { ACCENT }),
        ]
        .spacing(7);
        list = list.push(tile(if on { selected_fill() } else { ROW }, on.then_some((PICKED, 1.5)), inside.into(), Some(Message::Batch(batch.name.clone(), batch.year))));
    }
    let aside = container(column![list_head, scrollable(list).direction(ui::hidden_bar()).height(Length::Fill)].spacing(12))
        .padding(16)
        .width(332.0 * k)
        .height(Length::Fill)
        .style(ui::box_faded(theme::slab));
    let Some(batch) = shown else { return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into() };
    let ready = !state.posting;
    let held = state.batch.is_some();
    let (name_shown, year_shown) = if held { (state.batch_name.clone(), state.batch_year.clone()) } else { (batch.name.clone(), batch.year.to_string()) };
    let renamed = held && state.batch_year.parse::<i32>().is_ok() && !state.batch_name.trim().is_empty()
        && (state.batch_name.trim() != batch.name || state.batch_year != batch.year.to_string());
    let whole_out = batch.excluded >= batch.maps && batch.maps > 0;
    let deleting = state.batch_sure == Some(None);

    let author = batch.author.as_ref().and_then(|author| author.name.clone()).unwrap_or_else(|| w.t("desk-batches-unknown"));
    let added_when = unix_of(batch.added_at.as_deref()).map(|at| w.day(at, now)).unwrap_or_default();
    let batch_title = if batch.year == 0 { batch.name.clone() } else { format!("{} {}", batch.name, batch.year) };

    let open_label_btn = button(
        container(row![strong(w.t("desk-batches-open-label"), 13.5 * k, INK), glyph(Icon::Right, 14.0 * k, INK)].spacing(6).align_y(Alignment::Center))
            .padding([8.0 * k, 13.0 * k]),
    )
    .padding(0)
    .style(ui::button_faded(theme::primary))
    .on_press_maybe(ready.then(|| Message::OpenBatchInLabel(batch.name.clone(), batch.year, None)));

    let toggle_whole_btn = ui::tip(
        button(
            container(
                row![
                    glyph(if whole_out { Icon::Undo } else { Icon::Ban }, 14.0 * k, if whole_out { GOOD } else { INK }),
                    strong(w.t(if whole_out { "desk-batches-include" } else { "desk-batches-exclude" }), 13.0 * k, INK),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([8.0 * k, 12.0 * k]),
        )
        .padding(0)
        .style(quiet(false, theme::CONTROL_RADIUS))
        .on_press_maybe(ready.then_some(Message::ExcludeBatch(None, !whole_out))),
        w.t(if whole_out { "desk-batches-include" } else { "desk-batches-exclude" }),
    );

    let delete_whole_btn = button(
        container(
            row![
                glyph(Icon::Close, 14.0 * k, if deleting { BAD } else { MUTED }),
                strong(w.t(if deleting { "desk-batches-delete-map-sure" } else { "desk-batches-delete" }), 13.0 * k, if deleting { BAD } else { MUTED }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([8.0 * k, 12.0 * k]),
    )
    .padding(0)
    .style(quiet(deleting, theme::CONTROL_RADIUS))
    .on_press_maybe(ready.then_some(Message::DeleteBatch(None)));

    let head = row![
        player_face(&author, batch.author.as_ref().and_then(|author| author.osu_id), 42.0 * k),
        column![
            bold(batch_title, 22.0 * k, INK),
            words(w.with("desk-batches-by", &[("name", author), ("when", added_when)]), 13.0 * k, FAINT),
        ]
        .spacing(2)
        .width(Length::Fill),
        row![open_label_btn, toggle_whole_btn, delete_whole_btn].spacing(8).align_y(Alignment::Center),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    let active_in_training = batch.maps.saturating_sub(batch.excluded);
    let mut stats = row![
        batch_stat(w.t("desk-batches-total"), batch.maps.to_string(), INK, k),
        batch_stat(
            w.t("desk-batches-labelled"),
            format!("{}/{}", batch.labelled, batch.maps),
            if batch.maps > 0 && batch.labelled >= batch.maps { GOOD } else { INK },
            k,
        ),
        batch_stat(
            w.t("desk-batches-in-training"),
            active_in_training.to_string(),
            if batch.excluded > 0 { UNSURE } else { GOOD },
            k,
        ),
    ]
    .spacing(10);
    if batch.excluded > 0 {
        stats = stats.push(batch_stat(w.t("desk-batches-out-badge"), batch.excluded.to_string(), UNSURE, k));
    }

    let edit_fill = ui::faded(ROW);
    let edit_edge = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.025));
    let rename_strip = container(
        row![
            container(field_kk(k, w.t("desk-name"), &name_shown, Message::BatchName)).width(Length::Fill),
            container(field_kk(k, w.t("desk-year"), &year_shown, Message::BatchYear)).width(92.0 * k),
            container(line_button_k(w.t("desk-batches-save"), (ready && renamed).then_some(Message::RenameBatch), k)).width(Length::Shrink),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([10.0 * k, 12.0 * k])
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(edit_fill)),
        border: Border { color: edit_edge, width: 1.0, radius: 12.0.into() },
        ..container::Style::default()
    });

    let mut maps = column![].spacing(6);
    for (_, map) in state.batch_maps() {
        let about = state.about(map.beatmap_id);
        let title = map.title.as_deref().filter(|t| !t.is_empty()).or_else(|| about.map(|f| f.title.as_str()).filter(|t| !t.is_empty()));
        let version = map.version.as_deref().filter(|v| !v.is_empty()).or_else(|| about.map(|f| f.version.as_str()).filter(|v| !v.is_empty()));
        let artist = map.artist.as_deref().filter(|a| !a.is_empty()).or_else(|| about.map(|f| f.artist.as_str()).filter(|a| !a.is_empty()));
        let set = map.beatmapset_id.or_else(|| about.and_then(|found| found.set));
        let shade = if map.excluded { FAINT } else { INK };

        let mut map_info = column![map_heading_toned(version, title, map.beatmap_id, 13.5 * k, shade)].spacing(2).width(Length::Fill).clip(true);
        if let Some(artist) = artist {
            map_info = map_info.push(one_line(artist.to_owned(), 12.0 * k, if map.excluded { FAINT } else { MUTED }, theme::SANS));
        }

        let mut badges = row![].spacing(6).align_y(Alignment::Center);
        if map.excluded {
            let out_bg = ui::faded(Color::from_rgba(UNSURE.r, UNSURE.g, UNSURE.b, 0.14));
            badges = badges.push(
                container(tight(w.t("desk-batches-out-badge"), 11.5 * k, UNSURE))
                    .padding([3.0 * k, 8.0 * k])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(out_bg)),
                        border: Border { radius: 6.0.into(), ..Border::default() },
                        ..container::Style::default()
                    }),
            );
        }
        if desk::SLOTS.contains(&map.label.as_str()) || RESERVE.contains(&map.label.as_str()) {
            badges = badges.push(tag(&map.label, k));
        } else if map.verified && map.label == desk::OTHER {
            badges = badges.push(tight("—".to_owned(), 12.5 * k, FAINT));
        } else {
            badges = badges.push(tight(w.t("desk-batches-waiting-badge"), 12.0 * k, FAINT));
        }

        let sure = state.batch_sure == Some(Some(map.beatmap_id));
        let open_one = ui::tip(
            button(container(glyph(Icon::Right, 14.0 * k, MUTED)).center_x(30.0 * k).center_y(30.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press_maybe(ready.then(|| Message::OpenBatchInLabel(batch.name.clone(), batch.year, Some(map.beatmap_id)))),
            w.t("desk-batches-open-map"),
        );
        let toggle = ui::tip(
            button(container(glyph(if map.excluded { Icon::Undo } else { Icon::Ban }, 14.0 * k, if map.excluded { GOOD } else { MUTED })).center_x(30.0 * k).center_y(30.0 * k))
                .padding(0)
                .style(quiet(false, 8.0))
                .on_press_maybe(ready.then_some(Message::ExcludeBatch(Some(map.beatmap_id), !map.excluded))),
            w.t(if map.excluded { "desk-batches-include" } else { "desk-batches-exclude" }),
        );
        let remove = button(
            container(if sure { tight(w.t("desk-batches-delete-map-sure"), 12.0 * k, BAD) } else { glyph(Icon::Close, 14.0 * k, MUTED) })
                .center_y(30.0 * k)
                .padding([0.0, 8.0 * k]),
        )
        .padding(0)
        .style(quiet(sure, 8.0))
        .on_press_maybe(ready.then_some(Message::DeleteBatch(Some(map.beatmap_id))));

        let line = row![
            cover(state, set, 56.0 * k, 34.0 * k, 7.0),
            map_info,
            badges,
            row![open_one, toggle, remove].spacing(4).align_y(Alignment::Center),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        let row_fill = ui::faded(ROW);
        maps = maps.push(container(line).padding([7.0 * k, 10.0 * k]).width(Length::Fill).style(move |_| container::Style {
            background: Some(Background::Color(row_fill)),
            border: Border { radius: 10.0.into(), ..Border::default() },
            ..container::Style::default()
        }));
    }

    let maps_head = row![
        strong(w.t("desk-batches-maps-title"), 15.5 * k, INK),
        meta_pill(batch.maps.to_string(), k),
        Space::new().width(Length::Fill),
        busy(w, state, k),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let body = column![
        head,
        stats,
        rename_strip,
        column![maps_head, maps].spacing(10),
    ]
    .spacing(16);
    let detail = container(scrollable(body).direction(ui::hidden_bar())).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface));
    row![aside, detail].spacing(14).height(Length::Fill).into()
}

fn spoken(w: &Words, key: &str, fallback: &str) -> String {
    let said = w.t(key);
    if said == format!("[{key}]") { fallback.to_owned() } else { said }
}

fn unix_of(stamp: Option<&str>) -> Option<i64> {
    stamp.and_then(crate::clock::parse_rfc3339_seconds)
}

fn mark_of(action: &str) -> (Icon, Color) {
    match action {
        "map_approve" => (Icon::Check, GOOD),
        "map_move" => (Icon::Right, UNSURE),
        "map_reject" => (Icon::Ban, BAD),
        "map_restore" => (Icon::Undo, GOOD),
        "map_quarantine" => (Icon::Warn, UNSURE),
        "map_add" => (Icon::Plus, GOOD),
        "discover" | "discover_result" => (Icon::Search, MUTED),
        "auto_discover" => (Icon::Search, ACCENT),
        "corpus_label" | "add_tournament" | "batch_rename" => (Icon::Shapes, MUTED),
        "batch_delete" => (Icon::Ban, BAD),
        "batch_exclude" => (Icon::Warn, UNSURE),
        "batch_include" => (Icon::Undo, GOOD),
        "publish_model" | "rollback_model" | "train_model" | "delete_model" => (Icon::Chart, INK),
        "cancel" | "manual_finalize" => (Icon::Swords, BAD),
        "grant" | "revoke" => (Icon::People, MUTED),
        _ => (Icon::Circle, FAINT),
    }
}

fn badge<'a>(icon: Icon, colour: Color, k: f32) -> Element<'a, Message> {
    let fill = ui::dim(ui::mix(theme::live(colour), theme::ground(), 0.82), ui::fade());
    container(glyph(icon, 16.0 * k, colour)).center_x(34.0 * k).center_y(34.0 * k).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: (17.0 * k).into(), ..Border::default() },
        ..container::Style::default()
    }).into()
}

fn journal_row<'a>(w: &Words, state: &'a State, entry: &desk::Entry, open: bool, restorable: bool, k: f32) -> Element<'a, Message> {
    let (icon, colour) = mark_of(&entry.action);
    let who = if entry.role == "SYSTEM" { "Kamerton".to_owned() } else { entry.name.clone().unwrap_or_else(|| entry.actor.to_string()) };
    let mut meta = vec![who, role_name(w, &entry.role)];
    if let Some(at) = unix_of(entry.at.as_deref()) {
        meta.push(w.clock(at));
    }
    let beatmap = entry.action.starts_with("map_").then(|| entry.target.parse::<i64>().ok()).flatten();
    let about = beatmap.and_then(|id| state.about(id));
    let headline: Element<'a, Message> = match beatmap {
        Some(id) => {
            let slot_of = |value: &serde_json::Value| value.get("slot").and_then(serde_json::Value::as_str).map(str::to_owned);
            let mut line = row![strong(spoken(w, &format!("desk-verb-{}", entry.action.replace('_', "-")), &entry.action), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center);
            match (slot_of(&entry.before), slot_of(&entry.after)) {
                (Some(from), Some(to)) if from != to => line = line.push(tag(&from, k)).push(glyph(Icon::Right, 14.0 * k, FAINT)).push(tag(&to, k)),
                (_, Some(to)) => line = line.push(tag(&to, k)),
                _ => {}
            }
            let title = about.map(|found| found.title.as_str()).filter(|title| !title.is_empty());
            let version = about.map(|found| found.version.as_str()).filter(|version| !version.is_empty());
            line.push(container(map_heading(version, title, id, 14.0 * k)).width(Length::Fill).clip(true)).into()
        }
        None => strong(did(w, state, entry), 14.0 * k, INK),
    };
    let mut text = column![headline, words(meta.join(", "), 12.0 * k, FAINT)].spacing(3).width(Length::Fill);
    if !entry.reason.trim().is_empty() {
        text = text.push(words(w.with("desk-quoted", &[("text", entry.reason.trim().to_owned())]), 13.0 * k, MUTED));
    }
    let mut line = row![badge(icon, colour, k), text].spacing(12).align_y(Alignment::Center);
    if let Some(set) = about.and_then(|found| found.set) {
        line = line.push(cover(state, Some(set), 64.0 * k, 38.0 * k, 7.0));
    }
    let made = container(line).padding([10.0 * k, 12.0 * k]).width(Length::Fill);
    let main: Element<'a, Message> = match beatmap.filter(|_| open && !state.posting) {
        Some(id) => button(made).padding(0).style(ui::button_faded(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered | button::Status::Pressed).then_some(Background::Color(workspace::HOVER)),
            text_color: INK,
            border: Border { radius: theme::CONTROL_RADIUS.into(), ..Border::default() },
            ..button::Style::default()
        })).on_press(Message::Inspect(id)).into(),
        None => made.into(),
    };
    let Some(id) = beatmap.filter(|_| restorable) else { return main };
    let sure = state.restoring == Some(id);
    let may = !state.posting && !state.loading;
    let mut side = row![container(line_button_k(w.t(if sure { "desk-journal-restore-sure" } else { "desk-journal-restore" }), may.then_some(Message::Restore(id)), k)).width(150.0 * k)].spacing(6).align_y(Alignment::Center);
    if sure {
        side = side.push(container(line_button_k(w.t("desk-journal-restore-abort"), may.then_some(Message::RestoreAbort), k)).width(100.0 * k));
    }
    row![main, side].spacing(8).align_y(Alignment::Center).into()
}

fn journal_view<'a>(w: &Words, state: &'a State, roles: &[String], now: i64, k: f32) -> Element<'a, Message> {
    let open = desk::allows(roles, desk::REVIEWER);
    let mut chips = row![].spacing(6);
    for kind in Kind::ALL {
        chips = chips.push(chip_k(w.t(kind.key()), state.journal_kind == kind, Message::JournalKind(kind), k));
    }
    if let Some(player) = state.journal_person {
        let name = state.desk.people.iter().find(|person| person.player == player).and_then(|person| person.name.clone())
            .or_else(|| state.desk.journal.iter().find(|entry| entry.actor == player).and_then(|entry| entry.name.clone()))
            .unwrap_or_else(|| player.to_string());
        let inside = row![words(name, 13.0 * k, INK), glyph(Icon::Close, 12.0 * k, MUTED)].spacing(6).align_y(Alignment::Center);
        chips = chips.push(button(container(inside).center_y(30.0 * k)).padding([0.0, 12.0 * k]).style(ui::button_faded(workspace::choice(true))).on_press(Message::JournalPerson(None)));
    }
    let shown = state.journal_shown();
    let mut log = column![].spacing(2);
    let mut day: Option<String> = None;
    for entry in &shown {
        let label = unix_of(entry.at.as_deref()).map(|at| first_upper(&if w.days_back(at, now) == 1 { w.t("desk-yesterday") } else { w.day(at, now) }));
        if label != day {
            if let Some(said) = &label {
                log = log.push(container(strong(said.clone(), 13.0 * k, MUTED)).padding(Padding { top: 14.0 * k, bottom: 4.0 * k, left: 12.0 * k, right: 0.0 }));
            }
            day = label;
        }
        let restorable = open && entry.action == "map_reject" && !state.desk.journal.iter().any(|later| {
            later.id > entry.id && later.target == entry.target && matches!(later.action.as_str(), "map_restore" | "map_approve" | "map_move" | "map_add")
        });
        log = log.push(journal_row(w, state, entry, open, restorable, k));
    }
    if shown.is_empty() {
        if state.loading {
            log = log.push(ui::loading_centered(24.0 * k));
        } else {
            let said = if state.desk.journal.is_empty() { "desk-journal-empty" } else { "desk-journal-none-here" };
            log = log.push(container(words(w.t(said), 14.0 * k, FAINT)).padding(12));
        }
    }
    if !state.desk.journal.is_empty() && !state.journal_end {
        let more: Element<'a, Message> = if state.journal_more {
            container(ui::loading(18.0 * k)).center_x(Length::Fill).padding([8, 0]).into()
        } else {
            line_button_k(w.t("desk-journal-more"), Some(Message::JournalMore), k)
        };
        log = log.push(container(container(more).width(240.0 * k)).center_x(Length::Fill).padding([12, 0]));
    }
    let main = panel(column![heading_k(k, w.t("desk-journal")), chips.wrap().vertical_spacing(6), scrollable(log).direction(ui::hidden_bar()).height(Length::Fill)].spacing(12).into());
    let mut people = column![ui::told(heading_k(k, w.t("desk-journal-who")), w.t("desk-journal-who-hint"), 15.0 * k)].spacing(8);
    for held in &state.desk.people {
        let name = held.name.clone().unwrap_or_else(|| held.player.to_string());
        let count = state.desk.journal.iter().filter(|entry| entry.actor == held.player).count();
        let on = state.journal_person == Some(held.player);
        let roles = held.roles.iter().map(|role| role_name(w, role)).collect::<Vec<_>>().join(", ");
        let inside = row![player_face(&name, held.osu_id, 30.0 * k), column![strong(name.clone(), 14.0 * k, INK), words(roles, 12.0 * k, FAINT)].spacing(1).width(Length::Fill), meta_pill(count.to_string(), k)]
            .spacing(10)
            .align_y(Alignment::Center);
        people = people.push(button(container(inside).padding(8).width(Length::Fill)).padding(0).style(quiet(on, theme::CONTROL_RADIUS)).on_press(Message::JournalPerson(if on { None } else { Some(held.player) })));
    }
    people = people.push(Space::new().height(4)).push(line_button_k(w.t("desk-grant"), Some(Message::Tab(Tab::People)), k));
    let aside = container(people).padding(18).width(320.0 * k).style(ui::box_faded(theme::slab));
    row![main, column![aside].height(Length::Fill)].spacing(14).height(Length::Fill).into()
}

fn happened(w: &Words, event: &desk::Happened) -> String {
    let reason = event.reason.clone().unwrap_or_default();
    if event.kind == "state" {
        return spoken(w, &format!("desk-state-{}", reason.to_lowercase().replace('_', "-")), &reason);
    }
    spoken(w, &format!("desk-event-{}", event.kind.replace('_', "-")), &event.kind)
}

fn due_text(w: &Words, due: &desk::Due, now: i64) -> String {
    let what = spoken(w, &format!("desk-due-{}", due.kind.replace('_', "-")), &due.kind);
    match unix_of(due.at.as_deref()) {
        Some(at) if at > now => w.with("desk-due-in", &[("what", what), ("minutes", ((at - now + 59) / 60).to_string())]),
        Some(_) => w.with("desk-due-passed", &[("what", what)]),
        None => what,
    }
}

fn presence_line<'a>(w: &Words, seat: Option<&crate::duels::Seat>, k: f32) -> Element<'a, Message> {
    let Some(on) = seat.and_then(|seat| seat.present) else { return Space::new().into() };
    words(w.t(if on { "desk-present" } else { "desk-absent" }), 12.0 * k, if on { GOOD } else { BAD })
}

fn duel_state(w: &Words, duel: &desk::Stuck) -> String {
    spoken(w, &format!("desk-state-{}", duel.state.to_lowercase().replace('_', "-")), &duel.state)
}

fn duel_tile<'a>(w: &Words, duel: &desk::Stuck, on: bool, now: i64, k: f32) -> Element<'a, Message> {
    let names: Vec<String> = duel.players.iter().map(|seat| seat.name.clone().unwrap_or_default()).collect();
    let a = names.first().cloned().unwrap_or_default();
    let b = names.get(1).cloned().unwrap_or_default();
    let face_a = duel.players.first().and_then(|seat| seat.osu_id);
    let face_b = duel.players.get(1).and_then(|seat| seat.osu_id);
    let faces = stack![row![player_face(&a, face_a, 32.0 * k)], row![Space::new().width(24.0 * k), player_face(&b, face_b, 32.0 * k)]].width(56.0 * k).height(32);
    let mut about = column![strong(w.with("desk-pair", &[("a", a), ("b", b)]), 15.0 * k, INK)].spacing(2).width(Length::Fill);
    if duel.stuck {
        about = about.push(strong(w.with(&format!("desk-stuck-{}", duel.reason.replace('_', "-")), &[("waited", ago(w, duel.since.as_deref(), now))]), 13.0 * k, if duel.reason == "verifying" { UNSURE } else { BAD }));
    } else {
        about = about.push(words(duel_state(w, duel), 13.0 * k, MUTED));
    }
    if let Some(attempt) = duel.round.as_ref().map(|round| round.attempt).filter(|attempt| *attempt > 1) {
        about = about.push(strong(w.with("desk-attempt", &[("count", attempt.to_string())]), 13.0 * k, UNSURE));
    }
    let inside = row![
        faces,
        about,
        bold(format!("{} : {}", duel.wins.a, duel.wins.b), 15.0 * k, INK),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    let fill = if on { selected_fill() } else { ROW };
    tile(fill, on.then_some((PICKED, 1.5)), inside.into(), Some(Message::Stuck(duel.id.clone())))
}

fn duels_view<'a>(w: &Words, state: &'a State, now: i64, k: f32) -> Element<'a, Message> {
    if state.desk.stuck.is_empty() {
        return container(if state.loading {
            ui::loading_centered(32.0 * k)
        } else {
            let icon_bg = ui::faded(Color::from_rgba(1.0, 1.0, 1.0, 0.04));
            let icon_badge = container(glyph(Icon::Swords, 24.0 * k, FAINT))
                .center_x(52.0 * k)
                .center_y(52.0 * k)
                .style(move |_| container::Style {
                    background: Some(Background::Color(icon_bg)),
                    border: Border { radius: 999.0.into(), ..Border::default() },
                    ..container::Style::default()
                });
            let content = column![
                icon_badge,
                text(w.t("desk-duels-empty-title"))
                    .font(theme::SANS_SEMI)
                    .size(20.0 * k)
                    .color(ui::faded(INK))
                    .align_x(iced::alignment::Horizontal::Center),
                text(w.t("desk-duels-empty-note"))
                    .font(theme::SANS)
                    .size(14.0 * k)
                    .color(ui::faded(FAINT))
                    .align_x(iced::alignment::Horizontal::Center),
            ]
            .spacing(10)
            .align_x(Alignment::Center);
            container(content)
                .padding([36.0 * k, 36.0 * k])
                .center_x(460.0 * k)
                .center_y(240.0 * k)
                .style(ui::box_faded(workspace::surface))
                .into()
        })
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into();
    }
    let shown = state.stuck_shown().map(|found| found.id.clone());
    let mut list = column![].spacing(8);
    let (late, going): (Vec<&desk::Stuck>, Vec<&desk::Stuck>) = state.desk.stuck.iter().partition(|duel| duel.stuck);
    if !late.is_empty() {
        list = list.push(heading_k(k, w.t("desk-stuck")));
        for duel in late {
            list = list.push(duel_tile(w, duel, Some(&duel.id) == shown.as_ref(), now, k));
        }
    }
    if !going.is_empty() || state.desk.stuck.is_empty() {
        let head = container(heading_k(k, w.t("desk-running"))).padding(Padding::ZERO.top(if state.desk.stuck.len() > going.len() { 10.0 * k } else { 0.0 }));
        list = list.push(head);
    }
    for duel in going {
        list = list.push(duel_tile(w, duel, Some(&duel.id) == shown.as_ref(), now, k));
    }
    if state.desk.stuck.is_empty() {
        list = list.push(if state.loading {
            ui::loading_centered(22.0 * k)
        } else {
            words(w.t("desk-running-none"), 14.0 * k, FAINT)
        });
    }
    let aside = container(scrollable(list).direction(ui::hidden_bar())).padding(18).width(300.0 * k).height(Length::Fill).style(ui::box_faded(theme::slab));
    let Some(duel) = state.stuck_shown() else { return row![aside, panel(Space::new().into())].spacing(14).height(Length::Fill).into() };
    let seat_a = duel.players.first();
    let seat_b = duel.players.get(1);
    let a = seat_a.and_then(|seat| seat.name.clone()).unwrap_or_default();
    let b = seat_b.and_then(|seat| seat.name.clone()).unwrap_or_default();
    let ordinal = duel.round.as_ref().map_or(duel.wins.a + duel.wins.b + 1, |round| round.ordinal);
    let mut playing = row![words(w.with("desk-round", &[("round", ordinal.to_string())]), 13.0 * k, FAINT)].spacing(6).align_y(Alignment::Center);
    if let Some(round) = &duel.round {
        playing = playing.push(tag(&round.slot, k));
        if let Some(title) = &round.title {
            playing = playing.push(words(title.clone(), 13.0 * k, MUTED));
        }
    }
    let head_fill = ui::faded(ROW);
    let head = container(row![
        container(row![player_face(&a, seat_a.and_then(|seat| seat.osu_id), 42.0 * k), column![strong(a.clone(), 18.0 * k, crate::duels_screen::SIDE_A), presence_line(w, seat_a, k)].spacing(3)].spacing(14).align_y(Alignment::Center)).width(Length::Fill),
        column![bold(format!("{} : {}", duel.wins.a, duel.wins.b), 34.0 * k, INK), playing].spacing(2).align_x(Alignment::Center),
        container(row![column![strong(b.clone(), 18.0 * k, crate::duels_screen::SIDE_B), presence_line(w, seat_b, k)].spacing(3).align_x(Alignment::End), player_face(&b, seat_b.and_then(|seat| seat.osu_id), 42.0 * k)].spacing(14).align_y(Alignment::Center)).width(Length::Fill).align_x(iced::alignment::Horizontal::Right),
    ].align_y(Alignment::Center))
    .padding([12, 20])
    .width(Length::Fill)
    .style(move |_| container::Style { background: Some(Background::Color(head_fill)), border: Border { radius: 16.0.into(), ..Border::default() }, ..container::Style::default() });
    let mut about = if duel.stuck {
        column![words(w.with(&format!("desk-stuck-{}-note", duel.reason.replace('_', "-")), &[("round", ordinal.to_string()), ("waited", ago(w, duel.since.as_deref(), now))]), 15.0 * k, MUTED)].spacing(4)
    } else {
        let mut said = row![strong(duel_state(w, duel), 15.0 * k, INK)].spacing(10).align_y(Alignment::Center);
        if let Some(round) = duel.round.as_ref().filter(|round| round.attempt > 1) {
            said = said.push(strong(w.with("desk-attempt", &[("count", round.attempt.to_string())]), 14.0 * k, UNSURE));
        }
        if let Some(round) = duel.round.as_ref().filter(|round| round.ties > 0) {
            said = said.push(words(w.with("desk-ties", &[("count", round.ties.to_string())]), 14.0 * k, MUTED));
        }
        let mut about = column![said].spacing(4);
        if unix_of(duel.since.as_deref()).is_some_and(|since| now - since >= 120) {
            about = about.push(words(w.with("desk-since", &[("waited", ago(w, duel.since.as_deref(), now))]), 13.0 * k, FAINT));
        }
        about
    };
    if let Some(due) = duel.deadline.as_ref().filter(|due| due.kind != "room_join" || duel.state == "WAITING_PLAYERS") {
        about = about.push(words(due_text(w, due, now), 13.0 * k, UNSURE));
    }
    let watch = row![glyph(Icon::Eye, 16.0 * k, INK), words(w.t("desk-watch"), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center);
    let watch = button(container(watch).center_y((theme::CONTROL_HEIGHT + 12.0) * k)).padding([0.0, 14.0 * k]).style(quiet(false, theme::CONTROL_RADIUS)).on_press(Message::WatchDuel(duel.id.clone()));
    let sign = if duel.stuck { glyph(Icon::Clock, 20.0 * k, UNSURE) } else { glyph(Icon::Swords, 20.0 * k, MUTED) };
    let warn_fill = ui::faded(ROW);
    let warning = container(row![sign, about.width(Length::Fill), watch].spacing(12).align_y(Alignment::Center))
        .padding([12, 16])
        .width(Length::Fill)
        .style(move |_| container::Style { background: Some(Background::Color(warn_fill)), border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default() });
    let mut story = column![].spacing(6);
    for event in &duel.events {
        let at = unix_of(event.at.as_deref()).map(|at| w.clock(at)).unwrap_or_default();
        story = story.push(row![container(words(at, 13.0 * k, FAINT)).width(52.0 * k), words(happened(w, event), 14.0 * k, INK)].spacing(10).align_y(Alignment::Center));
    }
    if duel.events.is_empty() {
        story = story.push(words(w.t("desk-happened-none"), 13.0 * k, FAINT));
    }
    let ready = !state.posting;
    let mut body = column![head, warning, block(strong(w.t("desk-happened"), 16.0 * k, INK), story.into(), k),
        labelled_k(k, w.t("desk-reason"), field_kk(k, w.t("desk-reason-hint"), &state.reason, Message::Reason))].spacing(16);
    let room_match = duel.room.as_ref().and_then(|room| room.match_id);
    if duel.client == crate::duels::Client::Stable && (duel.stuck || duel.state == "VERIFYING") && (room_match.is_some() || matches!(duel.reason.as_str(), "verifying" | "absent" | "disconnect" | "aborting")) {
        let numbers = !state.match_id.is_empty() && !state.game_id.is_empty();
        let mut matched = row![container(labelled_k(k, w.t("desk-match"), field_kk(k, String::new(), &state.match_id, Message::MatchId))).width(Length::Fill)].spacing(8).align_y(Alignment::End);
        if let Ok(found) = state.match_id.parse::<i64>() {
            let open = button(container(row![glyph(Icon::External, 16.0 * k, INK), words(w.t("desk-open-match"), 14.0 * k, INK)].spacing(8).align_y(Alignment::Center)).center_y((theme::CONTROL_HEIGHT + 12.0) * k))
                .padding([0.0, 12.0 * k])
                .style(quiet(false, theme::CONTROL_RADIUS))
                .on_press(Message::OpenMatch(found));
            matched = matched.push(open);
        }
        let label = if state.finalize_sure { w.with("desk-finalize-sure", &[("round", ordinal.to_string())]) } else { w.t("desk-finalize") };
        let count = column![
            matched,
            labelled_k(k, w.t("desk-game"), field_kk(k, w.t("desk-game-hint"), &state.game_id, Message::GameId)),
            container(main_button_kk(k, label, (ready && numbers).then_some(Message::Finalize))).width(Length::Shrink),
        ]
        .spacing(10);
        body = body.push(block(ui::told(strong(w.t("desk-finalize-title"), 16.0 * k, INK), w.t("desk-finalize-about"), 15.0 * k), count.into(), k));
    }
    let stop = column![
        container(line_button_k(w.t(if state.confirming { "desk-cancel-sure" } else { "desk-cancel-duel" }), ready.then_some(Message::CancelDuel), k)).width(Length::Shrink),
    ]
    .spacing(10);
    body = body.push(block(ui::told(strong(w.t("desk-cancel-title"), 16.0 * k, INK), w.t("desk-cancel-about"), 15.0 * k), stop.into(), k)).push(busy(w, state, k));
    let detail = container(scrollable(body).direction(ui::hidden_bar())).padding(workspace::INSET).width(Length::Fill).height(Length::Fill).style(ui::box_faded(workspace::surface));
    row![aside, detail].spacing(14).height(Length::Fill).into()
}

fn people_view<'a>(w: &Words, state: &'a State, roles: &[String], k: f32) -> Element<'a, Message> {
    let owner = roles.iter().any(|role| role == desk::OWNER);
    let mut choices = column![].spacing(8.0 * k);
    for role in desk::GRANTED {
        let on = state.role == Some(role);
        let inside = column![
            strong(role_name(w, role), 16.0 * k, INK),
            words(w.t(&format!("desk-role-{}-means", role.to_lowercase().replace('_', "-"))), 13.0 * k, if on { MUTED } else { FAINT }),
        ]
        .spacing(3);
        choices = choices.push(button(container(inside).padding([10.0 * k, 14.0 * k]).width(Length::Fill)).padding(0).width(Length::Fill).style(quiet(on, 12.0)).on_press(Message::Role(role)));
    }
    let ready = owner && !state.player.trim().is_empty() && state.role.is_some() && !state.posting;
    let form = container(column![
        strong(w.t("desk-grant"), 20.0 * k, INK),
        column![words(w.t("desk-player"), 13.0 * k, FAINT), field_k(w.t("desk-player-hint"), &state.player, Message::Player, k)].spacing(6),
        column![words(w.t("desk-role"), 13.0 * k, FAINT), choices].spacing(6),
        column![words(w.t("desk-reason"), 13.0 * k, FAINT), field_k(w.t("desk-reason-hint"), &state.reason, Message::Reason, k)].spacing(6),
        main_button_k(w.t("desk-grant"), ready.then_some(Message::Grant), k),
    ].spacing(16.0 * k))
    .padding(22.0 * k)
    .width(440.0 * k)
    .height(Length::Fill)
    .style(ui::box_faded(theme::slab));
    let list: Element<'a, Message> = if state.desk.people.is_empty() {
        if state.loading {
            ui::loading_centered(26.0 * k)
        } else {
            words(w.t("desk-people-none"), 15.0 * k, FAINT)
        }
    } else { people_list(w, state, owner, k) };
    row![panel(column![strong(w.t("desk-people"), 20.0 * k, INK), scrollable(list).direction(ui::hidden_bar())].spacing(14.0 * k).into()), form].spacing(14).height(Length::Fill).into()
}

fn meta_pill<'a>(value: String, k: f32) -> Element<'a, Message> {
    let fill = ui::faded(workspace::ITEM);
    container(strong(value, 13.0 * k, INK)).padding([4.0 * k, 9.0 * k]).style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 12.0.into(), ..Border::default() }, ..container::Style::default()
    }).into()
}

fn process_button<'a>(w: &Words, state: &State, label: String, press: Option<Message>, k: f32) -> Element<'a, Message> {
    // Keep the label's intrinsic width while the request is in flight.
    let action = if state.posting {
        let footprint = tight(label, theme::BODY * k, Color::TRANSPARENT);
        let spinner = container(busy(w, state, k)).center(Length::Fill).id("desk-process-spinner");
        primary_action(stack![footprint, spinner].into(), None, k)
    } else {
        main_button_k(label, press, k)
    };
    container(action).id("desk-process-action").into()
}

fn busy<'a>(_w: &Words, state: &State, k: f32) -> Element<'a, Message> {
    if !state.posting && !state.loading && state.inspecting.is_none() { return Space::new().into(); }
    ui::loading(18.0 * k)
}

fn workers<'a>(w: &Words, state: &State, k: f32) -> Element<'a, Message> {
    let context = state.presence_context().0;
    let section = context.split(':').next().unwrap_or_default();
    let mut line = row![].spacing(8).align_y(Alignment::Center);
    for person in state.presence.iter().filter(|person| !person.mine && person.section == section) {
        let colour = occupancy::colour(person.player);
        let edge = ui::faded(colour);
        let name = container(strong(person.name.clone(), 13.0 * k, colour)).padding([4, 9]).style(move |_| container::Style { border: Border { color: edge, width: 1.0, radius: 8.0.into() }, ..Default::default() });
        line = line.push(name);
    }
    if state.server_offline() { line = line.push(words(w.t("desk-server-offline"), 12.0 * k, MUTED)); }
    line.wrap().into()
}

pub fn view<'a>(state: &'a State, roles: &[String], w: &Words, now: i64, wide: f32) -> Element<'a, Message> {
    let k = 1.0;
    let body: Element<'a, Message> = match state.tab {
        Tab::Queue => queue_view(w, state, now, k, wide),
        Tab::Label => label_view(w, state, k),
        Tab::Batches => batches_view(w, state, now, k),
        Tab::Catalog => catalog_view(w, state, wide, k),
        Tab::Model => model_view(w, state, roles, now, k),
        Tab::Duels => duels_view(w, state, now, k),
        Tab::Journal => journal_view(w, state, roles, now, k),
        Tab::People => people_view(w, state, roles, k),
    };
    let mut page = column![tabs(w, state, roles, k), workers(w, state, k)].spacing(14).width(Length::Fill).height(Length::Fill);
    if let Some(notice) = &state.notice { page = page.push(words(notice.clone(), 13.0, GOOD)); }
    if let Some(why) = &state.failed {
        page = page.push(strong(w.with("desk-failed", &[("why", why.clone())]), 14.0, BAD));
    }
    if state.inspecting.is_some() {
        page = page.push(ui::loading(18.0));
    }
    page = page.push(body);
    let limit = match state.tab { Tab::Catalog => CATALOG_WIDEST, Tab::Label => 1240.0, _ => 1400.0 };
    container(container(page).max_width(limit).id(iced::widget::Id::new("desk-workspace"))).padding(Padding { top: 6.0, right: 40.0, bottom: 24.0, left: 40.0 }).center_x(Length::Fill).height(Length::Fill).id(iced::widget::Id::new("desk-work-area")).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presence(revision: &str) -> Message {
        Message::Presence(Ok(desk::PresenceUpdate { revision: Some(revision.into()), ..Default::default() }))
    }

    #[test]
    fn catalogue_presence_tracks_cells_and_navigation_without_changing_duel_slots() {
        let mut state = State::default();
        state.tab = Tab::Catalog;
        state.band = Some(("FM3".into(), 9));
        assert_eq!(state.presence_context(), ("catalog:FM3:9".into(), None));
        let slots = state.catalog_slots();
        assert_eq!(slots.len(), 19);
        for slot in ["HD3", "HR3", "DT3", "FM3"] { assert!(slots.contains(&slot.to_owned())); }
        for slot in ["FM4", "HD4", "HR4", "DT4", "EZ1", "FL1"] { assert!(!slots.contains(&slot.to_owned())); }
        assert_eq!(desk::SLOTS.len(), 9);
        state.tab = Tab::Model;
        assert_eq!(state.presence_context(), ("model".into(), None));
        assert_ne!(occupancy::colour(1), occupancy::colour(2));
        assert_ne!(occupancy::colour(2), occupancy::colour(3));
    }

    #[test]
    fn refresh_keeps_selection_and_drafts_and_rejects_a_pre_save_response() {
        let w = Words::new(crate::lang::Lang::En);
        let task = |id| Task { map: desk::Map { beatmap_id: id, title: Some("Song".into()), stars: Some(5.5), ..Default::default() }, ..Default::default() };
        let mut state = State::default();
        state.desk.tasks = vec![task(1), task(2)];
        state.reason = "my explanation".into();
        state.name = "my batch".into();
        assert_eq!(state.update(presence("one"), &w), vec![Effect::Refresh(1)]);
        assert!(state.update(presence("two"), &w).is_empty(), "only one refresh may run at a time");
        let mut fresh = state.desk.clone();
        fresh.tasks.reverse();
        state.update(Message::Refreshed(1, Ok(fresh)), &w);
        assert_eq!(state.task().unwrap().map.beatmap_id, 1);
        assert_eq!(state.reason, "my explanation");
        assert_eq!(state.name, "my batch");
        assert!(state.update(presence("one"), &w).is_empty());
        assert_eq!(state.update(presence("two"), &w), vec![Effect::Refresh(2)]);
        state.update(Message::Decide("APPROVE", Some("NM1".into())), &w);
        assert!(state.update(Message::Refreshed(2, Ok(Desk::default())), &w).is_empty());
        assert_eq!(state.desk.tasks.len(), 2);
        state.posting = false;
        assert_eq!(state.update(presence("two"), &w), vec![Effect::Refresh(3)]);
        state.update(Message::Refreshed(3, Ok(Desk::default())), &w);
        assert!(state.task().is_none());
        assert!(state.reason.is_empty(), "a draft must not attach itself to a different map");
    }

    #[test]
    fn refresh_failure_retries_and_catalogue_replies_cannot_replace_another_cell() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        state.update(presence("one"), &w);
        state.update(Message::Refreshed(1, Err("offline".into())), &w);
        assert!(state.refresh_failed);
        assert_eq!(state.update(presence("one"), &w), vec![Effect::Refresh(2)]);
        state.band = Some(("NM1".into(), 0));
        state.update(Message::Held("DT1".into(), 0, Ok(vec![Held::default()])), &w);
        assert!(state.held.is_empty());
    }

    #[test]
    fn batches_exclude_reference_owc_and_survive_refresh_reordering() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        state.desk.cells = vec![Cell { corpus: "owc-2021-2025-v1".into(), year: 2025, ..Default::default() }, Cell { corpus: "own-v1".into(), stage: "My batch".into(), ..Default::default() }];
        assert_eq!(state.tournaments().len(), 1);
        assert_eq!(state.tournaments()[0].stage.as_deref(), Some("My batch"));
        state.update(presence("one"), &w);
        let mut fresh = state.desk.clone();
        fresh.cells.push(Cell { corpus: "own-v1".into(), stage: "New batch".into(), year: 2026, ..Default::default() });
        state.update(Message::Refreshed(1, Ok(fresh)), &w);
        assert_eq!(state.tournaments()[state.tournament.unwrap()].stage.as_deref(), Some("My batch"));
    }

    #[test]
    fn a_saved_batch_opens_after_reload_and_a_rejected_batch_keeps_input() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State { adding: true, name: "Samples".into(), pool: Pool::with_text("123"), ..Default::default() };
        assert!(matches!(state.update(Message::AddTournament, &w).first(), Some(Effect::Post(Post::Tournament { year: 0, .. }))));
        state.update(Message::Posted(Err("BATCH_UNSUPPORTED".into())), &w);
        assert!(state.adding && state.pool.text().contains("123"));
        assert_eq!(state.failed.as_deref(), Some(w.t("desk-batch-unsupported").as_str()));
        state.update(Message::AddTournament, &w);
        state.update(Message::Posted(Ok(())), &w);
        assert!(state.posting && state.loading);
        assert!(!state.update(Message::AddTournament, &w).iter().any(|e| matches!(e, Effect::Post(_))));
        let mut offline = state.clone();
        offline.update(Message::Loaded(Err("offline".into())), &w);
        assert!(!offline.adding && !offline.posting && !offline.loading);
        assert!(offline.pending_batch.is_none() && offline.notice.is_some());
        state.update(Message::Loaded(Ok(Desk { cells: vec![Cell { corpus: "own-v1".into(), year: 0, stage: "Samples".into(), ..Default::default() }], ..Default::default() })), &w);
        assert!(!state.posting && !state.loading);
        assert!(!state.adding && state.tournament == Some(0) && state.notice.is_some());
    }

    #[test]
    fn queue_groups_sets_after_filtering_and_keeps_difficulty_selection() {
        let mut state = State::default();
        for (id, set, stars) in [(1, Some(10), 4.2), (2, Some(10), 5.2), (3, Some(20), 5.4), (4, None, 5.3), (5, None, 5.3)] {
            state.desk.tasks.push(Task { map: desk::Map { beatmap_id: id, beatmapset_id: set, stars: Some(stars), ..Default::default() }, ..Default::default() });
        }
        assert_eq!(state.tasks().len(), 4);
        state.stars = Some((5.0, 5.49));
        assert_eq!(state.tasks().iter().map(|task| task.map.beatmap_id).collect::<Vec<_>>(), [2, 3, 4, 5]);
        state.picked = Some(2);
        assert_eq!(state.task().unwrap().map.beatmap_id, 2);
        state.stars = None;
        assert_eq!(state.task().unwrap().map.beatmap_id, 2);
    }

    #[test]
    fn star_handles_stay_ordered_and_full_range_includes_unknown_ratings() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        state.update(Message::StarsAt(0.4, true), &w);
        assert_eq!(state.stars, Some((4.0, 10.0)));
        state.update(Message::StarsAt(0.8, true), &w);
        assert_eq!(state.stars, Some((4.0, 8.0)));
        state.update(Message::StarsAt(0.2, false), &w);
        assert_eq!(state.stars, Some((4.0, 4.0)));
        state.update(Message::StarsAt(f32::NAN, true), &w);
        assert_eq!(state.stars, Some((4.0, 4.0)));
        state.update(Message::StarsAt(-1.0, true), &w);
        state.update(Message::StarsAt(2.0, true), &w);
        assert_eq!(state.stars, None);
        state.desk.tasks.push(Task { map: desk::Map { beatmap_id: 1, ..Default::default() }, ..Default::default() });
        assert_eq!(state.tasks().len(), 1);
    }

    #[test]
    fn reviewed_card_stays_until_reload_and_a_failed_reload_releases_buttons() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        state.inspected = Some(Task { map: desk::Map { beatmap_id: 7, ..Default::default() }, ..Default::default() });
        state.update(Message::Decide("APPROVE", Some("TB".into())), &w);
        assert!(state.posting);
        state.update(Message::Posted(Ok(())), &w);
        assert_eq!(state.task().unwrap().map.beatmap_id, 7);
        assert!(state.posting && state.loading);
        state.update(Message::Loaded(Err("offline".into())), &w);
        assert!(!state.posting && !state.loading);
        assert_eq!(state.task().unwrap().map.beatmap_id, 7);
        state.update(Message::Decide("APPROVE", Some("TB".into())), &w);
        state.update(Message::Posted(Ok(())), &w);
        state.update(Message::Loaded(Ok(Desk::default())), &w);
        assert!(state.task().is_none() && !state.posting && !state.loading);
    }

    #[test]
    fn batches_accept_unlabelled_maps_but_not_set_ids_or_duplicates() {
        assert_eq!(read_pool("123\nhttps://osu.ppy.sh/beatmaps/456\nDT1 789\n123\nhttps://osu.ppy.sh/beatmapsets/999\n-2"),
            [("PENDING".into(), 123), ("PENDING".into(), 456), ("DT1".into(), 789)]);
    }

    #[test]
    fn a_model_version_is_shown_by_its_day_and_labels() {
        assert_eq!(short_version("owc-202610231200-606"), "owc-1023-606");
        assert_eq!(short_version("handmade"), "handmade");
    }

    #[test]
    fn a_pool_is_read_slot_by_slot_from_links_and_bare_numbers() {
        let found = read_pool("NM1 https://osu.ppy.sh/b/1222416\nhd2 https://osu.ppy.sh/beatmapsets/80#osu/8\nTB 5397135\nтекст без ссылки\n");
        assert_eq!(found, [("NM1".to_owned(), 1_222_416), ("HD2".to_owned(), 8), ("TB".to_owned(), 5_397_135)]);
    }

    #[test]
    fn a_decision_goes_without_a_reason_and_only_one_post_runs_at_a_time() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        state.desk.tasks = vec![Task { kind: "review".into(), reason: "uncertain_revealed".into(), slot: Some("NM3".into()), map: desk::Map { beatmap_id: 7, title: Some("Song".into()), stars: Some(5.5), ..desk::Map::default() }, ..Task::default() }];
        assert!(state.update(Message::NotThis(true), &w).is_empty() && state.moving);
        let effects = state.update(Message::Decide("MOVE", Some("NM2".into())), &w);
        assert_eq!(effects, [Effect::Post(Post::Review { beatmap: 7, decision: "MOVE", slot: Some("NM2".into()), secondary: Some(None), grade: Some(("fits".into(), Vec::new())), reason: String::new() })]);
        assert!(state.update(Message::Decide("REJECT", None), &w).is_empty());
        assert_eq!(state.update(Message::Posted(Ok(())), &w), [Effect::Load]);
        assert!(state.posting && !state.moving);
        assert_eq!(state.task().unwrap().map.beatmap_id, 7);
        assert!(state.update(Message::Decide("APPROVE", None), &w).is_empty());
        let desk = state.desk.clone();
        state.update(Message::Loaded(Ok(desk)), &w);
        assert!(!state.posting && state.pending_review.is_none());
        let _ = state.update(Message::Reason("короткие группы".into()), &w);
        let effects = state.update(Message::Decide("APPROVE", None), &w);
        assert_eq!(effects, [Effect::Post(Post::Review { beatmap: 7, decision: "APPROVE", slot: None, secondary: Some(None), grade: Some(("fits".into(), Vec::new())), reason: "короткие группы".into() })]);
    }

    #[test]
    fn a_role_is_given_by_osu_id_or_name_and_taken_back_with_a_second_press() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        let _ = state.update(Message::Player(" NaumRedlo ".into()), &w);
        let _ = state.update(Message::Role(desk::REVIEWER), &w);
        assert_eq!(state.update(Message::Grant, &w), [Effect::Post(Post::Grant { who: "NaumRedlo".into(), role: desk::REVIEWER.into(), reason: String::new() })]);
        let _ = state.update(Message::Posted(Ok(())), &w);
        assert!(state.update(Message::Revoke(2, desk::REVIEWER.into()), &w).is_empty());
        assert_eq!(state.update(Message::Revoke(2, desk::REVIEWER.into()), &w), [Effect::Post(Post::Revoke { player: 2, role: desk::REVIEWER.into(), reason: String::new() })]);
    }

    #[test]
    fn training_on_unchanged_labels_is_answered_without_waiting() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        assert_eq!(state.update(Message::Train, &w), [Effect::Train(String::new())]);
        assert!(state.training.is_some());
        let _ = state.update(Message::TrainStarted(Err("NOTHING_NEW".into())), &w);
        assert!(state.training.is_none() && state.nothing_new && state.failed.is_none());
    }

    #[test]
    fn a_training_is_followed_by_its_job_until_the_server_says_it_ended() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State { reason: "новые метки".into(), ..State::default() };
        assert_eq!(state.update(Message::Train, &w), [Effect::Train("новые метки".into())]);
        assert!(state.update(Message::Train, &w).is_empty(), "one training at a time");
        assert_eq!(state.update(Message::TrainStarted(Ok(Some("j1".into()))), &w), [Effect::Load]);
        state.loading = false;
        let job = |state: &str, version: Option<&str>, error: Option<&str>| desk::Job { job: "j1".into(), state: state.into(), version: version.map(Into::into), error: error.map(Into::into), ..Default::default() };
        assert_eq!(state.update(Message::PresenceTick, &w), [Effect::TrainingJob("j1".into())]);
        assert!(state.update(Message::PresenceTick, &w).is_empty(), "no second question while the first is unanswered");
        let _ = state.update(Message::Loaded(Ok(Desk { versions: vec![desk::Version::default(); 30], ..Desk::default() })), &w);
        assert!(state.training.is_some(), "a longer list of versions says nothing once there is a job");
        assert!(state.update(Message::TrainingState("j1".into(), Ok(job("running", None, None))), &w).is_empty());
        assert!(state.update(Message::TrainingState("j1".into(), Err("offline".into())), &w).is_empty() && state.training.is_some());
        assert_eq!(state.update(Message::PresenceTick, &w), [Effect::TrainingJob("j1".into())]);
        state.loading = false;
        assert_eq!(state.update(Message::TrainingState("j1".into(), Ok(job("done", Some("kamerton-21"), None))), &w), [Effect::Load]);
        assert!(state.training.is_none() && state.version.as_deref() == Some("kamerton-21"));
        let mut failing = State::default();
        let _ = failing.update(Message::Train, &w);
        let _ = failing.update(Message::TrainStarted(Ok(Some("j1".into()))), &w);
        let _ = failing.update(Message::TrainingState("j1".into(), Ok(job("failed", None, Some("ValueError: no maps")))), &w);
        assert!(failing.training.is_none() && failing.training_failed.as_deref() == Some("ValueError: no maps"));
        let mut forgotten = State::default();
        let _ = forgotten.update(Message::Train, &w);
        let _ = forgotten.update(Message::TrainStarted(Ok(Some("j2".into()))), &w);
        assert!(forgotten.update(Message::TrainingState("j1".into(), Err("UNKNOWN_JOB".into())), &w).is_empty() && forgotten.training.is_some(), "another job's answer is not ours");
        let _ = forgotten.update(Message::TrainingState("j2".into(), Err("UNKNOWN_JOB".into())), &w);
        assert!(forgotten.training.is_none() && forgotten.training_lost);
    }

    #[test]
    fn a_slot_without_a_name_shows_only_its_tag() {
        let w = Words::new(crate::lang::Lang::Ru);
        assert_eq!(shown_tags("a  b c"), "a b c");
        assert_eq!(shown_tags(&vec!["x"; TAGS_SHOWN + 2].join(" ")), format!("{} +2", vec!["x"; TAGS_SHOWN].join(" ")));
        assert_eq!(skill(&w, "NM5"), "Стамина на высоком BPM");
        assert_eq!(skill(&w, "HD3"), "Техникал и альт на HD");
        assert_eq!(skill(&w, "HR3"), "Техникал на HR");
        assert_eq!(feature(&w, "snaps.triplet"), "Доля триплетов");
        assert_eq!(feature(&w, "snaps.change"), "Смены деления ритма");
        assert_eq!(skill(&w, "FM2"), "Пресижн и низкий AR во фримоде");
        assert_eq!((skill(&w, "HD1"), skill(&w, "HD2")), ("Аим-контроль на HD".to_owned(), "Чтение на низком AR".to_owned()));
        for retired in ["FM4", "HD4", "HR4", "DT4"] { assert_eq!(skill(&w, retired), ""); }
        assert_eq!(skill(&w, "EZ1"), "");
        assert_eq!(skill(&w, "NM9"), "");
        assert_eq!(feature(&w, "no.such_path"), "no.such_path");
    }

    #[test]
    fn restoring_a_map_from_the_journal_takes_a_second_press_and_can_be_dropped() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        assert!(state.update(Message::Restore(7), &w).is_empty() && state.restoring == Some(7));
        assert!(state.update(Message::RestoreAbort, &w).is_empty() && state.restoring.is_none());
        state.update(Message::Restore(7), &w);
        state.update(Message::Restore(8), &w);
        assert_eq!(state.restoring, Some(8), "asking about another map moves the question");
        let effects = state.update(Message::Restore(8), &w);
        assert_eq!(effects, [Effect::Post(Post::Review { beatmap: 8, decision: "RESTORE", slot: None, secondary: None, grade: None, reason: String::new() })]);
        assert!(state.restoring.is_none() && state.posting);
    }

    #[test]
    fn deleting_a_version_takes_a_second_press() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        state.version = Some("kamerton-2".into());
        assert!(state.update(Message::Delete, &w).is_empty() && state.confirming);
        assert_eq!(state.update(Message::Delete, &w), [Effect::Post(Post::Delete { version: "kamerton-2".into(), reason: String::new() })]);
    }


    #[test]
    fn a_training_that_never_lands_stops_being_awaited() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State::default();
        state.training = Some(Training::new(0));
        assert_eq!(state.update(Message::Again, &w), [Effect::Load]);
        state.loading = false;
        state.training = std::time::Instant::now().checked_sub(TRAINING_WAIT * 2).map(|since| Training { since, ..Training::new(0) });
        if state.training.is_some() {
            assert!(state.update(Message::Again, &w).is_empty());
            assert!(state.training.is_none() && state.training_lost);
        }
    }

    #[test]
    fn labelling_walks_a_tournament_and_skips_what_is_checked() {
        let w = Words::new(crate::lang::Lang::Ru);
        let map = |id: i64, verified: bool| desk::CorpusMap { beatmap_id: id, verified, label: "NM1".into(), ..desk::CorpusMap::default() };
        let mut state = State::default();
        state.desk.cells = vec![Cell { corpus: "own-v1".into(), year: 2024, stage: "Russian Cup".into(), slot: "NM1".into(), label: None, maps: vec![map(1, true), map(2, false), map(3, false)] }];
        assert_eq!(state.next_map().map(|(_, map)| map.beatmap_id), Some(2));
        let effects = state.update(Message::MapLabel("NM2".into()), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Label { beatmap: Some(2), label, .. }) if label == "NM2"));
        assert_eq!(state.next_map().map(|(_, map)| map.beatmap_id), Some(2));
        let _ = state.update(Message::Posted(Ok(())), &w);
        assert_eq!(state.next_map().map(|(_, map)| map.beatmap_id), Some(3));
        let _ = state.update(Message::Skip, &w);
        assert!(state.next_map().is_none());
    }

    #[test]
    fn saved_labels_can_be_corrected_and_failed_saves_keep_the_original() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        let map = desk::CorpusMap { beatmap_id: 7, verified: true, label: "NM1".into(), ..desk::CorpusMap::default() };
        let cell = Cell { corpus: "own-v1".into(), year: 2024, stage: "Cup".into(), slot: "FM3".into(), maps: vec![map], ..Cell::default() };
        state.desk.cells.push(cell.clone());
        assert!(state.next_map().is_none());
        state.update(Message::Revisit(cell, 7), &w);
        let effects = state.update(Message::MapLabel("FM3".into()), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Label { beatmap: Some(7), label, .. }) if label == "FM3"));
        assert!(state.update(Message::MapLabel("DT2".into()), &w).is_empty());
        state.update(Message::Posted(Err("offline".into())), &w);
        assert_eq!(state.next_map().unwrap().1.label, "NM1");
        state.update(Message::MapLabel("FM3".into()), &w);
        state.update(Message::Posted(Ok(())), &w);
        assert_eq!(state.desk.cells[0].maps[0].label, "FM3");
        assert!(state.next_map().is_none());
    }

    #[test]
    fn catalogue_review_uses_the_requested_map_and_ignores_an_older_response() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        assert_eq!(state.update(Message::Inspect(7), &w), vec![Effect::Inspect(7)]);
        assert_eq!(state.presence_context(), ("queue".into(), Some(7)));
        state.update(Message::Inspect(8), &w);
        state.update(Message::Inspected(7, Ok(Task::default())), &w);
        assert!(state.inspected.is_none());
        let task = Task { kind: "review".into(), reason: "manual".into(), slot: Some("NM1".into()), map: desk::Map { beatmap_id: 8, ..Default::default() }, ..Default::default() };
        state.update(Message::Inspected(8, Ok(task)), &w);
        let effects = state.update(Message::Decide("MOVE", Some("FM3".into())), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { beatmap: 8, decision: "MOVE", slot: Some(slot), .. }) if slot == "FM3"));
    }

    #[test]
    fn presence_failure_discards_stale_map_occupancy() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        state.presence_busy = true;
        state.update(Message::Presence(Ok(desk::PresenceUpdate { people: vec![desk::Presence { name: "Reviewer".into(), beatmap: Some(7), ..Default::default() }], ..Default::default() })), &w);
        assert!(!state.presence_busy && !state.presence_failed && state.presence.len() == 1);
        state.update(Message::Presence(Err("offline".into())), &w);
        assert!(state.presence_failed && state.presence.is_empty());
    }

    #[test]
    fn the_journal_filters_by_kind_and_person_and_keeps_older_pages_through_refreshes() {
        let w = Words::new(crate::lang::Lang::En);
        let entry = |id: i64, actor: i64, action: &str| desk::Entry { id, actor, action: action.into(), ..Default::default() };
        let mut state = State { tab: Tab::Journal, ..State::default() };
        state.update(Message::Loaded(Ok(Desk { journal: vec![entry(12, 1, "map_move"), entry(11, 2, "grant"), entry(10, 1, "publish_model")], ..Desk::default() })), &w);
        state.update(Message::JournalKind(Kind::Maps), &w);
        assert_eq!(state.journal_shown().iter().map(|entry| entry.id).collect::<Vec<_>>(), [12]);
        state.update(Message::JournalKind(Kind::All), &w);
        state.update(Message::JournalPerson(Some(1)), &w);
        assert_eq!(state.journal_shown().iter().map(|entry| entry.id).collect::<Vec<_>>(), [12, 10]);
        assert_eq!(state.update(Message::JournalMore, &w), vec![Effect::Older(10)]);
        assert!(state.update(Message::JournalMore, &w).is_empty(), "one page at a time");
        state.update(Message::JournalOlder(Ok(vec![entry(9, 1, "map_add"), entry(8, 2, "discover")])), &w);
        state.update(Message::Loaded(Ok(Desk { journal: vec![entry(13, 2, "map_approve"), entry(12, 1, "map_move")], ..Desk::default() })), &w);
        assert_eq!(state.desk.journal.iter().map(|entry| entry.id).collect::<Vec<_>>(), [13, 12, 11, 10, 9, 8], "older pages survive a refresh");
        state.update(Message::JournalMore, &w);
        state.update(Message::JournalOlder(Ok(Vec::new())), &w);
        assert!(state.journal_end && state.update(Message::JournalMore, &w).is_empty());
        assert_eq!((Kind::of("corpus_label"), Kind::of("manual_finalize"), Kind::of("map_quarantine")), (Kind::Labels, Kind::Duels, Kind::Maps));
    }

    #[test]
    fn an_operator_gets_the_room_match_and_confirms_before_counting_a_round() {
        let w = Words::new(crate::lang::Lang::En);
        let stuck = desk::Stuck { id: "s1".into(), room: Some(desk::StuckRoom { match_id: Some(114_482_093), ..Default::default() }), ..Default::default() };
        let mut state = State { tab: Tab::Duels, ..State::default() };
        state.update(Message::Loaded(Ok(Desk { stuck: vec![stuck], ..Desk::default() })), &w);
        assert_eq!(state.match_id, "114482093");
        state.update(Message::MatchId("https://osu.ppy.sh/community/matches/120000001".into()), &w);
        assert_eq!(state.match_id, "120000001", "a pasted link keeps only the match id");
        state.update(Message::GameId("602118554".into()), &w);
        assert!(state.update(Message::Finalize, &w).is_empty() && state.finalize_sure, "the first press only asks");
        let effects = state.update(Message::Finalize, &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Finalize { match_id: 120_000_001, game_id: 602_118_554, .. })));
        assert_eq!(state.update(Message::OpenMatch(5), &w), vec![Effect::Open("https://osu.ppy.sh/community/matches/5".into())]);
        assert_eq!((desk::match_of("https://osu.ppy.sh/mp/77/"), desk::match_of("77"), desk::match_of("https://example.com/77")), (Some(77), Some(77), None));
    }

    #[test]
    fn the_batch_sheet_takes_pasted_columns_like_a_spreadsheet() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State { tab: Tab::Label, adding: true, ..State::default() };
        assert_eq!(state.update(Message::SheetPaste(0, 0, "NM1NM2TB".into()), &w), vec![Effect::ReadPaste(0, 0)]);
        assert_eq!(state.update(Message::SheetPasted(0, 0, "NM1\r\nNM2\nTB\n".into()), &w).last(), Some(&Effect::Focus(sheet_cell(2, 0))));
        state.update(Message::SheetPaste(0, 1, "x".into()), &w);
        state.update(Message::SheetPasted(0, 1, "4212498\nhttps://osu.ppy.sh/b/2988681\n4146401".into()), &w);
        assert_eq!(state.pool.text(), "NM1 4212498\nNM2 https://osu.ppy.sh/b/2988681\nTB 4146401");
        assert_eq!(read_pool(&state.pool.text()), [("NM1".to_owned(), 4212498), ("NM2".to_owned(), 2988681), ("TB".to_owned(), 4146401)]);
        state.update(Message::SheetPasted(4, 0, "HD2\t5824105\nDT1\t5860624\textra".into()), &w);
        assert_eq!((state.pool.cell(4, 0), state.pool.cell(4, 1), state.pool.cell(5, 1)), ("HD2", "5824105", "5860624"), "two copied columns land side by side and a third is dropped");
        state.update(Message::SheetCell(1, 0, "nm3".into()), &w);
        assert!(state.pool.text().starts_with("NM1 4212498\nnm3 https://"));
        assert!(state.update(Message::SheetPasted(7, 1, "one line".into()), &w).is_empty(), "a plain paste is left to the cell");
        assert_eq!(state.update(Message::SheetNext(2, 1), &w), vec![Effect::Focus(sheet_cell(3, 1))]);
        assert_eq!(state.pool.filled(), 5);
        assert_eq!(state.pool.shown(), SHEET_ROWS);
        let pool = Pool::with_text("NM1 https://osu.ppy.sh/b/1\n\n77\nhd2 https://osu.ppy.sh/beatmapsets/80#osu/8");
        assert_eq!(pool.rows, [["NM1".to_owned(), "https://osu.ppy.sh/b/1".to_owned()], [String::new(), "77".to_owned()], ["HD2".to_owned(), "https://osu.ppy.sh/beatmapsets/80#osu/8".to_owned()]]);
        let mut grown = pool.clone();
        grown.append(&["https://osu.ppy.sh/b/3".to_owned()]);
        assert_eq!(grown.cell(3, 1), "https://osu.ppy.sh/b/3");
    }

    #[test]
    fn catalog_rows_fold_and_unfold_and_the_choice_is_kept() {
        let w = Words::new(crate::lang::Lang::Ru);
        let mut state = State { tab: Tab::Catalog, ..State::default() };
        assert_eq!(state.update(Message::Fold("NM6".into()), &w), vec![Effect::Folded(vec!["NM6".into()])]);
        assert_eq!(state.update(Message::Fold("HD1".into()), &w), vec![Effect::Folded(vec!["HD1".into(), "NM6".into()])]);
        assert_eq!(state.update(Message::Fold("NM6".into()), &w), vec![Effect::Folded(vec!["HD1".into()])]);
        assert_eq!(state.update(Message::UnfoldAll, &w), vec![Effect::Folded(Vec::new())]);
        let folded_reserve = state.update(Message::FoldReserve, &w);
        assert_eq!(folded_reserve.len(), 1);
        assert!(desk::RESERVE.iter().all(|slot| state.folded.contains(*slot)) && desk::SLOTS.iter().all(|slot| !state.folded.contains(*slot)));
        assert_eq!(state.update(Message::FoldReserve, &w), vec![Effect::Folded(Vec::new())]);
        state.stars = Some((5.5, 7.0));
        assert!(state.update(Message::StarsReset, &w).is_empty() && state.stars.is_none());
        assert!(state.folded.is_empty());
    }

    #[test]
    fn every_running_duel_is_listed_and_can_be_watched_from_the_desk() {
        let w = Words::new(crate::lang::Lang::En);
        let said = r#"[{"id":"r1","state":"PLAYING","reason":"playing","stuck":false,"watching":2,"wins":{"A":1,"B":0},"mode":"rated",
            "players":[{"player":3,"side":"A","name":"ssnowy"},{"player":9,"side":"B","name":"Lunarine"}],
            "round":{"ordinal":2,"slot":"DT1","state":"playing","beatmap_id":4606518,"title":"Kyouran","attempt":2,"ties":0}},
            {"id":"s1","state":"PAUSED","reason":"disconnect"}]"#;
        let found: Vec<desk::Stuck> = serde_json::from_str(said).unwrap();
        assert_eq!(found.iter().map(|duel| duel.stuck).collect::<Vec<_>>(), [false, true], "an older server only lists stuck duels");
        let mut state = State { tab: Tab::Duels, ..State::default() };
        state.update(Message::Loaded(Ok(Desk { stuck: found, ..Desk::default() })), &w);
        let effects = state.update(Message::WatchDuel("r1".into()), &w);
        let [Effect::Watch(running)] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!((running.id.as_str(), running.beatmap_id, running.slot.as_deref(), running.watching), ("r1", Some(4_606_518), Some("DT1"), 2));
        assert_eq!(running.players.len(), 2);
        assert!(state.update(Message::WatchDuel("gone".into()), &w).is_empty());
    }

    #[test]
    fn balance_reviewers_see_the_batches_they_add_and_operators_do_not() {
        assert!(Tab::Batches.open(&[desk::REVIEWER.to_owned()]));
        assert!(Tab::Batches.open(&[desk::OWNER.to_owned()]));
        assert!(!Tab::Batches.open(&[desk::OPERATOR.to_owned()]));
        assert!(!Tab::Batches.open(&[]));
    }

    #[test]
    fn the_owner_renames_excludes_and_deletes_batches_and_single_maps_with_a_second_press_to_delete() {
        let w = Words::new(crate::lang::Lang::En);
        let batch = |name: &str, year: i32| desk::Batch { name: name.into(), year, maps: 2, ..Default::default() };
        let mut state = State { tab: Tab::Batches, ..State::default() };
        state.update(Message::Loaded(Ok(Desk { batches: vec![batch("Cup", 2024), batch("Other", 0)], ..Desk::default() })), &w);
        assert!(state.update(Message::RenameBatch, &w).is_empty(), "nothing changed yet");
        state.update(Message::BatchName("Cup Finals".into()), &w);
        assert_eq!((state.batch.clone(), state.batch_year.as_str()), (Some(("Cup".to_owned(), 2024)), "2024"), "typing holds the shown batch");
        let effects = state.update(Message::RenameBatch, &w);
        assert!(matches!(&effects[0], Effect::Post(Post::RenameBatch { name, year: 2024, new_name, new_year: 2024, .. }) if name == "Cup" && new_name == "Cup Finals"));
        state.posting = false;
        state.update(Message::Batch("Other".into(), 0), &w);
        assert!(state.update(Message::DeleteBatch(Some(7)), &w).is_empty() && state.batch_sure == Some(Some(7)));
        assert!(state.update(Message::DeleteBatch(None), &w).is_empty(), "another target asks again");
        let effects = state.update(Message::DeleteBatch(None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::DeleteBatch { year: 0, beatmap: None, .. })));
        state.posting = false;
        let effects = state.update(Message::ExcludeBatch(Some(7), true), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::ExcludeBatch { beatmap: Some(7), excluded: true, .. })));
        assert_eq!(state.presence_context().0, "label", "the batches tab reports itself as labelling to older servers");
    }

    #[test]
    fn an_archive_inserts_only_the_ticked_difficulties_and_a_failed_lookup_is_tried_again_later() {
        let w = Words::new(crate::lang::Lang::En);
        let packed = |beatmap: i64, stars: Option<f32>, standard: bool| desk::Packed { beatmap, version: format!("v{beatmap}"), stars, standard };
        let mut state = State { tab: Tab::Label, adding: true, ..State::default() };
        state.update(Message::Archived(vec![packed(3, Some(5.9), true), packed(1, Some(3.2), true), packed(9, None, false)]), &w);
        assert_eq!(state.archive_picked.iter().copied().collect::<Vec<_>>(), [3], "the hardest standard difficulty is ticked");
        state.update(Message::ArchivePick(1), &w);
        state.update(Message::ArchiveTake, &w);
        assert_eq!(state.pool.text().trim_end(), "https://osu.ppy.sh/b/3\nhttps://osu.ppy.sh/b/1");
        assert!(state.archive.is_empty());
        state.update(Message::Archived(Vec::new()), &w);
        assert_eq!(state.notice.as_deref(), Some(w.t("desk-archive-empty").as_str()));
        let mut state = State { tab: Tab::Journal, ..State::default() };
        let entry = desk::Entry { id: 1, action: "map_add".into(), target: "42".into(), ..Default::default() };
        assert_eq!(state.update(Message::Loaded(Ok(Desk { journal: vec![entry], ..Desk::default() })), &w), vec![Effect::About(42)]);
        assert!(state.update(Message::About(42, None), &w).is_empty(), "a failed lookup waits before trying again");
        state.missed_at.insert(42, std::time::Instant::now() - ABOUT_RETRY - std::time::Duration::from_secs(1));
        assert_eq!(state.update(Message::PresenceTick, &w), vec![Effect::About(42)], "and is tried again after a minute");
    }

    #[test]
    fn a_secondary_slot_is_kept_unless_the_reviewer_changes_it_and_never_sent_when_removing_a_map() {
        let w = Words::new(crate::lang::Lang::En);
        let task = |id: i64, secondary: Option<&str>| Task { kind: "review".into(), reason: "manual".into(), slot: Some("NM1".into()),
            secondary: secondary.map(Into::into), map: desk::Map { beatmap_id: id, ..Default::default() }, ..Default::default() };
        let mut state = State::default();
        state.desk.tasks = vec![task(7, Some("HR1")), task(8, None)];
        let effects = state.update(Message::Decide("APPROVE", None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { beatmap: 7, secondary: Some(Some(slot)), .. }) if slot == "HR1"), "an untouched choice keeps the map's own");
        state.posting = false;
        state.update(Message::Secondary(None), &w);
        let effects = state.update(Message::Decide("APPROVE", None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { secondary: Some(None), .. })));
        state.posting = false;
        state.update(Message::Pick(8), &w);
        assert_eq!(state.secondary_for(state.task().unwrap()), None, "a choice belongs to its own map");
        state.update(Message::Secondary(Some("HD2".into())), &w);
        let effects = state.update(Message::Decide("MOVE", Some("HD2".into())), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { secondary: Some(None), .. })), "a secondary equal to the new primary is dropped");
        state.posting = false;
        let effects = state.update(Message::Decide("REJECT", None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { decision: "REJECT", secondary: None, .. })));
    }

    #[test]
    fn a_map_opens_on_the_website_or_in_the_game() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State::default();
        assert_eq!(state.update(Message::Open(7), &w), vec![Effect::Open("https://osu.ppy.sh/b/7".into())]);
        assert_eq!(state.update(Message::OpenInGame(7), &w), vec![Effect::Open("osu://b/7".into())]);
    }

    #[test]
    fn a_reviewer_grades_the_map_and_picks_at_most_three_reasons_for_its_own_map() {
        let w = Words::new(crate::lang::Lang::En);
        let task = |id: i64, tier: Option<&str>, reasons: &[&str]| Task { kind: "review".into(), reason: "manual".into(), slot: Some("NM1".into()),
            tier: tier.map(Into::into), reasons: reasons.iter().map(|reason| (*reason).to_owned()).collect(),
            map: desk::Map { beatmap_id: id, ..Default::default() }, ..Default::default() };
        let mut state = State::default();
        state.desk.tasks = vec![task(7, Some("exemplary"), &["jumps"]), task(8, None, &[])];
        let effects = state.update(Message::Decide("APPROVE", None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { grade: Some((tier, marks)), .. }) if tier == "exemplary" && marks == &["jumps"]), "an untouched map keeps its own grade");
        state.posting = false;
        state.update(Message::Tier("borderline".into()), &w);
        state.update(Message::Tier("great".into()), &w);
        for mark in ["turns", "sliders", "stamina", "vibes"] {
            state.update(Message::Mark(mark.into()), &w);
        }
        assert_eq!(state.marks_for(state.task().unwrap()), ["jumps", "turns", "sliders"], "a fourth reason waits until one is taken off");
        state.update(Message::Mark("jumps".into()), &w);
        state.update(Message::Mark("stamina".into()), &w);
        let effects = state.update(Message::Decide("MOVE", Some("NM4".into())), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { grade: Some((tier, marks)), .. }) if tier == "borderline" && marks == &["turns", "sliders", "stamina"]));
        state.posting = false;
        state.update(Message::Pick(8), &w);
        assert_eq!((state.tier_for(state.task().unwrap()), state.marks_for(state.task().unwrap())), ("fits".to_owned(), Vec::new()), "a grade belongs to its own map");
        let effects = state.update(Message::Decide("QUARANTINE", None), &w);
        assert!(matches!(&effects[0], Effect::Post(Post::Review { grade: None, .. })));
    }

    #[test]
    fn one_map_joins_the_catalogue_in_the_chosen_cell_or_opens_for_a_slot() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State { tab: Tab::Catalog, band: Some(("NM3".into(), 2)), ..State::default() };
        state.update(Message::AddingMap(true), &w);
        assert_eq!(state.map_slot.as_deref(), Some("NM3"), "the open cell lends its slot");
        assert!(state.update(Message::MapLink("568".into()), &w).is_empty(), "a bare number waits for Enter");
        assert_eq!(state.update(Message::MapLink("5687673".into()), &w), Vec::new());
        assert_eq!(state.update(Message::LookMap, &w), vec![Effect::About(5687673)]);
        assert_eq!(state.update(Message::MapLink("https://osu.ppy.sh/b/75".into()), &w), vec![Effect::About(75)]);
        state.update(Message::About(75, Some(desk::About { standard: false, ..Default::default() })), &w);
        assert!(state.update(Message::AddMap, &w).is_empty(), "another mode is never sent");
        state.update(Message::MapLink("https://osu.ppy.sh/beatmapsets/2612145#osu/5687673".into()), &w);
        state.update(Message::Reason("aim".into()), &w);
        let effects = state.update(Message::AddMap, &w);
        assert_eq!(effects, vec![Effect::AddMap { beatmap: 5687673, slot: Some("NM3".into()), reason: "aim".into() }]);
        assert!(state.update(Message::AddMap, &w).is_empty(), "one request at a time");
        state.update(Message::MapAdded(5687673, Err("NOT_STANDARD".into())), &w);
        assert_eq!(state.map_failed.as_deref(), Some(w.t("desk-add-map-not-standard").as_str()));
        assert!(state.adding_map && !state.map_link.is_empty(), "a refusal keeps the input");
        state.update(Message::AddMap, &w);
        let task = Task { slot: Some("NM3".into()), map: desk::Map { beatmap_id: 5687673, stars: Some(5.71), ..Default::default() }, ..Default::default() };
        let effects = state.update(Message::MapAdded(5687673, Ok(desk::Added { outcome: "unassigned".into(), status: None, task: Some(task) })), &w);
        assert_eq!(effects, vec![Effect::Load, Effect::Cell("NM3".into(), 1)]);
        assert_eq!((state.band.clone(), state.added, state.adding_map, state.tab), (Some(("NM3".into(), 1)), Some(5687673), false, Tab::Catalog));
        assert!(state.map_link.is_empty() && state.reason.is_empty());
        state.loading = false;
        state.update(Message::AddingMap(true), &w);
        state.update(Message::MapSlot(None), &w);
        state.update(Message::MapLink("2".into()), &w);
        assert_eq!(state.update(Message::AddMap, &w), vec![Effect::AddMap { beatmap: 2, slot: None, reason: String::new() }]);
        let task = Task { kind: "review".into(), reason: "manual".into(), map: desk::Map { beatmap_id: 2, ..Default::default() }, ..Default::default() };
        state.update(Message::MapAdded(2, Ok(desk::Added { task: Some(task), ..Default::default() })), &w);
        assert_eq!((state.tab, state.task().map(|task| task.map.beatmap_id)), (Tab::Queue, Some(2)), "without a slot the map opens for a decision");
        assert_eq!(add_failure(&w, "404"), w.t("desk-add-map-unsupported"));
    }
    #[test]
    fn linked_maps_restore_titles_and_keep_mod_stars_separate_across_refreshes() {
        let w = Words::new(crate::lang::Lang::En);
        let map = desk::Map { beatmap_id: 7, title: Some("7".into()), mods: vec!["DT".into()], revision: Some("old".into()), ..Default::default() };
        let mut state = State::default();
        state.desk.tasks.push(Task { map: map.clone(), ..Default::default() });
        let effects = state.wanted();
        assert!(effects.contains(&Effect::Details(7, "old".into())));
        assert!(effects.contains(&Effect::About(7)));
        assert!(state.wanted().is_empty(), "do not repeat requests on every frame");
        state.update(Message::About(7, Some(desk::About { title: "Voiceless Fish".into(), version: "Insane".into(), status: "graveyard".into(), stars: Some(5.08), ..Default::default() })), &w);
        state.update(Message::Details(7, "old".into(), Some(desk::details::Details { stars: [("DT".into(), 6.92)].into_iter().collect(), ..Default::default() })), &w);
        let shown = state.shown_map(&map);
        assert_eq!(shown.title.as_deref(), Some("Voiceless Fish"));
        assert_eq!((shown.stars, shown.plain_stars), (Some(6.92), Some(5.08)));
        assert_eq!(shown.ranked_status.as_deref(), Some("graveyard"));
        let mut changed = map.clone();
        changed.revision = Some("new".into());
        assert_eq!(state.shown_map(&changed).stars, None, "another revision needs its own calculation");
        changed.stars = Some(7.1);
        assert_eq!(state.shown_map(&changed).stars, Some(7.1), "preserve stars received from the server");
    }

    #[test]
    fn the_open_map_gets_a_sharp_cover_while_rows_keep_small_ones_and_only_a_few_sharp_ones_are_held() {
        let w = Words::new(crate::lang::Lang::En);
        let one = |side: u32| image::Handle::from_rgba(side, side, vec![0; (side * side * 4) as usize]);
        let mut state = State::default();
        assert!(state.hero(None).is_none() && state.heroes_missed().is_empty());
        state.covers.insert(7, one(2));
        assert!(matches!(state.hero(Some(7)), Some(image::Handle::Rgba { width: 2, .. })), "until the sharp cover comes the row's one is shown");
        assert_eq!(state.heroes_missed(), vec![7]);
        let _ = state.hero(Some(7));
        assert!(state.heroes_missed().is_empty(), "a cover on its way is not asked for twice");
        state.update(Message::Hero(7, Some(one(4))), &w);
        assert!(matches!(state.hero(Some(7)), Some(image::Handle::Rgba { width: 4, .. })));
        assert!(state.heroes_missed().is_empty());
        for set in 100..100 + HEROES_MOST as i64 {
            state.update(Message::Hero(set, Some(one(4))), &w);
        }
        assert_eq!(state.heroes.len(), HEROES_MOST);
        assert!(!state.heroes.contains_key(&7), "the oldest sharp cover makes room");
        let _ = state.hero(Some(7));
        assert_eq!(state.heroes_missed(), vec![7], "and is asked for again when its map is opened");
        state.update(Message::Hero(7, None), &w);
        let _ = state.hero(Some(7));
        assert!(state.heroes_missed().is_empty(), "a cover that failed to load is not asked for on every frame");
        state.hero_failed.insert(7, std::time::Instant::now() - HERO_RETRY - std::time::Duration::from_secs(1));
        let _ = state.hero(Some(7));
        assert_eq!(state.heroes_missed(), vec![7], "but it is asked for again after a while");
    }

    #[test]
    fn journal_resolves_batch_maps_and_retries_incomplete_names_without_flooding_mirrors() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State { tab: Tab::Journal, ..Default::default() };
        state.desk.journal = (1..=8).map(|id| desk::Entry {
            id, action: "batch_exclude".into(), target: format!("0:Practice:{id}"), ..Default::default()
        }).collect();
        assert_eq!(state.wanted(), (1..=4).map(Effect::About).collect::<Vec<_>>());
        assert!(state.wanted().is_empty());
        let incomplete = desk::About { version: "Insane".into(), ..Default::default() };
        assert_eq!(state.update(Message::About(1, Some(incomplete)), &w), vec![Effect::About(5)]);
        assert!(!state.looked.contains(&1));
        assert_eq!(state.about(1).unwrap().version, "Insane", "retain useful partial metadata");
        assert_eq!(state.update(Message::About(2, None), &w), vec![Effect::About(6)], "cooling-down requests do not block later entries");
        for id in 3..=8 {
            state.update(Message::About(id, Some(desk::About { title: format!("Song {id}"), ..Default::default() })), &w);
        }
        assert!(state.about_pending.is_empty() && state.wanted().is_empty());
        for id in [1, 2] { state.missed_at.insert(id, std::time::Instant::now() - ABOUT_RETRY); }
        assert_eq!(state.wanted(), vec![Effect::About(1), Effect::About(2)]);
        state.update(Message::About(1, Some(desk::About { title: "Recovered song".into(), ..Default::default() })), &w);
        assert!(did(&w, &state, &state.desk.journal[0]).contains("Recovered song"));
        assert!(!did(&w, &state, &state.desk.journal[0]).contains("#1"));
        let whole = desk::Entry { action: "batch_delete".into(), target: "0:2026".into(), ..Default::default() };
        assert_eq!(journal_map_id(&whole), None, "a numeric batch name is not a map ID");
        let renamed = desk::Entry { action: "batch_rename".into(), target: "0:Practice:2026".into(), ..Default::default() };
        assert_eq!(journal_map_id(&renamed), None);
    }

    #[test]
    fn label_hotkeys_and_wiki_import_populate_and_route_cleanly() {
        let w = Words::new(crate::lang::Lang::Ru);
        let cell = Cell {
            corpus: "own-v1".into(),
            year: 2026,
            stage: "OWC".into(),
            slot: "PENDING".into(),
            label: None,
            maps: vec![
                desk::CorpusMap { beatmap_id: 101, verified: false, label: "NONE".into(), title: Some("First".into()), ..Default::default() },
                desk::CorpusMap { beatmap_id: 102, verified: false, label: "NONE".into(), title: Some("Second".into()), ..Default::default() },
            ],
        };
        let mut state = State { tab: Tab::Label, ..Default::default() };
        state.desk.cells = vec![cell.clone()];
        assert!(state.label_hot_ready());

        // Space triggers audio preview for current map
        let hear = state.update(Message::LabelHot(LabelHot::Hear), &w);
        assert!(hear.contains(&Effect::Hear(Some(101))));

        // ArrowRight skips to next map
        state.update(Message::LabelHot(LabelHot::Next), &w);
        assert_eq!(state.next_map().map(|(_, m)| m.beatmap_id), Some(102));

        // Digit 1 labels current map as NM1
        let labelled = state.update(Message::LabelHot(LabelHot::Slot(0)), &w);
        assert!(labelled.iter().any(|e| matches!(e, Effect::Post(Post::Label { beatmap: Some(102), label, .. }) if label == "NM1")));

        // While posting, hotkeys are ignored
        assert!(!state.label_hot_ready());
        state.posting = false;

        // Sidebar tab switches cleanly
        state.update(Message::LabelListTab(true), &w);
        assert!(state.label_saved_tab);

        // Wiki import fills empty name/year and populates sheet
        state.update(Message::Adding(true), &w);
        assert!(!state.label_hot_ready());
        state.update(Message::WikiUrl("https://osu.ppy.sh/wiki/en/Tournaments/OWC/2026".into()), &w);
        assert_eq!(state.update(Message::WikiLoad, &w), vec![Effect::LoadWiki("https://osu.ppy.sh/wiki/en/Tournaments/OWC/2026".into())]);
        state.update(
            Message::WikiLoaded(Ok(desk::WikiPool {
                name: "OWC".into(),
                year: 2026,
                maps: vec![
                    desk::WikiMap { slot: "NM1".into(), beatmap_id: 5001 },
                    desk::WikiMap { slot: "TB".into(), beatmap_id: 5002 },
                ],
            })),
            &w,
        );
        assert_eq!(state.name, "OWC");
        assert_eq!(state.year_text, "2026");
        assert_eq!(read_pool(&state.pool.text()), vec![("NM1".into(), 5001), ("TB".into(), 5002)]);

        // Jumping from Batches to Label opens the exact batch and map
        state.tab = Tab::Batches;
        state.update(Message::OpenBatchInLabel("OWC".into(), 2026, Some(101)), &w);
        assert_eq!(state.tab, Tab::Label);
        assert_eq!(state.next_map().map(|(_, m)| m.beatmap_id), Some(101));

        // Server-cached map with title + set_id + stars skips mirror About lookup
        let mut cached = State { tab: Tab::Label, ..Default::default() };
        cached.desk.cells = vec![Cell {
            corpus: "own-v1".into(), year: 2026, stage: "Cached".into(), slot: "NM1".into(), label: None,
            maps: vec![desk::CorpusMap {
                beatmap_id: 777, beatmapset_id: Some(7770), verified: false, label: "NM1".into(),
                title: Some("Ready".into()), stars: Some(6.2), ..Default::default()
            }],
        }];
        assert!(cached.wanted().is_empty(), "cached server metadata needs no mirror call");

        // Opening Batches requests covers for server-cached batch maps even without mirror About
        cached.desk.batches = vec![desk::Batch { name: "Cached".into(), year: 2026, maps: 1, labelled: 0, ..Default::default() }];
        let batch_effects = cached.update(Message::Tab(Tab::Batches), &w);
        assert!(batch_effects.contains(&Effect::Cover(7770)), "Batches tab must load covers from server beatmapset_id");

        // Slot guide opens/closes cleanly and every duel + reserve slot has 4 guide sections in both languages
        cached.update(Message::SlotGuide(true), &w);
        assert!(cached.slot_guide);
        cached.update(Message::AddingMap(true), &w);
        assert!(!cached.slot_guide);
        for lang in [crate::lang::Lang::Ru, crate::lang::Lang::En] {
            let words = Words::new(lang);
            for slot in desk::SLOTS.into_iter().chain(RESERVE) {
                let raw = words.t(&format!("desk-guide-{}", slot.to_ascii_lowercase()));
                let lines: Vec<_> = raw.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                assert_eq!(lines.len(), 4, "slot guide for {slot} must have 4 sections");
            }
        }

        // Reserve slots also display auto-admit metrics from reserve_slots in Model tab
        let rep = serde_json::json!({ "test": { "confident": { "slots": {}, "reserve_slots": { "DT3": { "count": 12, "right": 11 } } } } });
        assert_eq!(trusted(&rep, "DT3"), Some((11, 12, true)));
        assert_eq!(trusted_cell(&w, &rep, "DT3").1, GOOD);
        assert_eq!(trusted_cell(&w, &rep, "NM5").0, "—");

        // Catalog health and map warnings deserialize cleanly and map to status colours
        let cov: desk::Coverage = serde_json::from_value(serde_json::json!({
            "slots": ["HR2"],
            "grid": { "HR2": [1, 0, 0, 0, 0, 0, 0, 0, 0, 0] },
            "health": { "HR2": { "score": 65, "ready": 0, "issues": 1, "mappers": 1, "cells": [{ "score": 65, "issues": 1, "mappers": 1, "skew": false }] } }
        })).expect("coverage health");
        assert_eq!(cov.health["HR2"].score, 65);
        assert_eq!(cov.health["HR2"].cells[0].issues, 1);
        assert_eq!(health_colour(85), GOOD);
        assert_eq!(health_colour(65), UNSURE);
        assert_eq!(health_colour(30), BAD);
        let held: desk::Held = serde_json::from_value(serde_json::json!({
            "beatmap_id": 99, "stars": 6.2, "level": "human", "warnings": ["cs_low", "spiky"]
        })).expect("held warnings");
        assert_eq!(held.warnings, vec!["cs_low", "spiky"]);

        // Server-offline notice unifies refresh/presence failures and clears upon successful refresh or load
        let mut offline_state = State::default();
        assert!(!offline_state.server_offline());
        offline_state.update(Message::Presence(Err("offline".into())), &w);
        assert!(offline_state.server_offline());
        offline_state.update(Message::Loaded(Ok(Desk::default())), &w);
        assert!(!offline_state.server_offline());
        offline_state.update(presence("rev-1"), &w);
        offline_state.update(Message::Refreshed(1, Err("offline".into())), &w);
        assert!(offline_state.server_offline());
        offline_state.update(presence("rev-1"), &w);
        offline_state.update(Message::Refreshed(2, Ok(Desk::default())), &w);
        assert!(!offline_state.server_offline());
        let ru = Words::new(crate::lang::Lang::Ru);
        assert_ne!(ru.t("desk-server-offline"), "Присутствие недоступно");
        assert!(!ru.t("desk-server-offline").is_empty());
        assert!(!w.t("desk-server-offline").is_empty());
    }
}
