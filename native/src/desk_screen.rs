use std::collections::{HashMap, HashSet};

use crate::button::button;
use iced::widget::{column, container, image, row, scrollable, stack, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::desk::{self, Cell, Desk, Held, Task};
use crate::duels_screen::{strong, words, ROW};
use crate::lang::Words;
use crate::theme::workspace;
use crate::theme::{self, ACCENT, FAINT, INK, MUTED};
use crate::ui;

mod batches;
mod catalog;
mod duels;
mod journal;
mod label;
mod model;
mod occupancy;
mod people;
mod queue;
mod shared;
mod training;

use shared::{band_name, bar, quiet, tabs, workers};

const TRAINING_WAIT: std::time::Duration = std::time::Duration::from_secs(240);
const HEROES_MOST: usize = 8;
const HERO_RETRY: std::time::Duration = std::time::Duration::from_secs(30);

const GOOD: Color = theme::GRADE_A;
const UNSURE: Color = theme::GRADE_S;
const BAD: Color = iced::color!(0xf38a8a);
const PICKED: Color = Color { a: 0.55, ..ACCENT };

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
    pub duel_confirming: bool,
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
                self.restoring = None;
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
                self.batch_sure = None;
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
                if self.tab != tab {
                    self.confirming = false;
                    self.duel_confirming = false;
                    self.finalize_sure = false;
                    self.batch_sure = None;
                    self.revoking = None;
                    self.restoring = None;
                    self.reason.clear();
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
                        self.duel_confirming = false;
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
                self.duel_confirming = false;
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
                if !self.duel_confirming {
                    self.duel_confirming = true;
                    return Vec::new();
                }
                self.duel_confirming = false;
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
                if on {
                    self.tab = Tab::Label;
                    self.batch_sure = None;
                }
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

pub fn map_page(beatmap: i64) -> String {
    format!("https://osu.ppy.sh/b/{beatmap}")
}

pub fn game_page(beatmap: i64) -> String {
    format!("osu://b/{beatmap}")
}

pub use crate::desk::read_pool;

fn owc_order(slot: &str) -> usize {
    ["NM", "HD", "HR", "DT", "FM", "EZ", "FL", "TB"].iter().position(|prefix| slot.starts_with(prefix)).unwrap_or(6)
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

pub fn view<'a>(state: &'a State, roles: &[String], w: &Words, now: i64, wide: f32) -> Element<'a, Message> {
    let k = 1.0;
    let body: Element<'a, Message> = match state.tab {
        Tab::Queue => queue::queue_view(w, state, now, k, wide),
        Tab::Label => label::label_view(w, state, k),
        Tab::Batches => batches::batches_view(w, state, now, k),
        Tab::Catalog => catalog::catalog_view(w, state, wide, k),
        Tab::Model => model::model_view(w, state, roles, now, k),
        Tab::Duels => duels::duels_view(w, state, now, k),
        Tab::Journal => journal::journal_view(w, state, roles, now, k),
        Tab::People => people::people_view(w, state, roles, k),
    };
    let status: Element<'a, Message> = if let Some(why) = &state.failed {
        ui::states::Notice::Error.line(w.with("desk-failed", &[("why", why.clone())]), k)
    } else if state.inspecting.is_some() {
        ui::loading(18.0)
    } else if let Some(notice) = &state.notice {
        words(notice.clone(), 13.0, GOOD)
    } else {
        Space::new().into()
    };
    let status_slot = container(status).height(22.0).align_y(Alignment::Center);
    let page = column![tabs(w, state, roles, k), workers(w, state, k), status_slot, body]
        .spacing(12)
        .width(Length::Fill)
        .height(Length::Fill);
    let limit = match state.tab { Tab::Catalog => catalog::CATALOG_WIDEST, Tab::Label => 1240.0, _ => 1400.0 };
    container(container(page).max_width(limit).id(iced::widget::Id::new("desk-workspace"))).padding(Padding { top: 6.0, right: 40.0, bottom: 24.0, left: 40.0 }).center_x(Length::Fill).height(Length::Fill).id(iced::widget::Id::new("desk-work-area")).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::catalog::health_colour;
    use super::journal::did;
    use super::model::{trusted, trusted_cell};
    use super::queue::feature;
    use super::shared::skill;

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

    #[test]
    fn switching_tabs_clears_confirmations_and_model_delete_does_not_arm_duel_cancel() {
        let w = Words::new(crate::lang::Lang::En);
        let mut state = State {
            tab: Tab::Model,
            version: Some("kamerton-2".into()),
            reason: "delete old model".into(),
            finalize_sure: true,
            batch_sure: Some(None),
            revoking: Some((4, desk::REVIEWER.into())),
            restoring: Some(99),
            ..State::default()
        };
        state.desk.stuck.push(desk::Stuck { id: "d1".into(), ..Default::default() });

        assert!(state.update(Message::Delete, &w).is_empty());
        assert!(state.confirming && !state.duel_confirming);

        state.update(Message::Tab(Tab::Duels), &w);
        assert_eq!(state.tab, Tab::Duels);
        assert!(!state.confirming);
        assert!(!state.duel_confirming);
        assert!(!state.finalize_sure);
        assert!(state.batch_sure.is_none());
        assert!(state.revoking.is_none());
        assert!(state.restoring.is_none());
        assert!(state.reason.is_empty());

        // First CancelDuel press only arms duel_confirming and does not cancel immediately
        assert!(state.update(Message::CancelDuel, &w).is_empty());
        assert!(state.duel_confirming && !state.confirming);

        // Second press cancels the duel and disarms duel_confirming
        assert_eq!(
            state.update(Message::CancelDuel, &w),
            [Effect::Post(Post::Cancel { duel: "d1".into(), reason: String::new() })],
        );
        assert!(!state.duel_confirming);
    }
}
