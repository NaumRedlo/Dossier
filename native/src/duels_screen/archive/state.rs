//! Navigation, request lifecycle and the bounded artwork window.
//! No widgets are built while handling a message.
use super::{label, ArchivePage, ArchiveQuery, Effect, Overview, ResultSheet, Running};
use iced::widget::image;
use std::collections::{HashMap, HashSet, VecDeque};

// Archive covers are decoded at up to 480,000 RGBA pixels each. The window
// below bounds the cache to 66 MiB and the closed history to 11 MiB.
pub(crate) const COVER_PIXELS: u32 = 480_000;
pub(super) const INITIAL_ROWS: usize = 24;
pub(super) const BUFFER: usize = 4;
pub(super) const COVER_CACHE_LIMIT: usize = 36;
pub(super) const CLOSED_COVERS: usize = 6;
pub(super) const COVER_RETRY_AFTER: std::time::Duration = std::time::Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StatsMetric {
    #[default]
    Score,
    Accuracy,
    Combo,
    Misses,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Tab {
    #[default]
    Rounds,
    Pool,
    Stats,
}

#[derive(Debug, Clone, Default)]
pub(super) enum Page {
    #[default]
    Closed,
    History,
    Result(Box<Selected>),
}

#[derive(Debug, Clone)]
pub(super) struct Selected {
    pub(super) request: RequestId,
    pub(super) duel: Running,
    pub(super) sheet: Option<Result<ResultSheet, String>>,
    pub(super) from_history: bool,
    pub(super) tab: Tab,
    pub(super) metric: StatsMetric,
}

/// Two identical searches (or two visits to the same result) can finish in
/// either order. The list and the detail may also be loading in parallel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RequestId(u64);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum Request {
    #[default]
    Idle,
    Debouncing(RequestId),
    Fetching(RequestId),
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct State {
    sequence: u64,
    pub(super) page: Page,
    pub(crate) reveal: crate::ui::collection::Reveal,
    pub(super) rows: Vec<Running>,
    // Positions in the last successful response while the next one is pending.
    // Editing a filter must not discard rows that can match again on Backspace.
    preview: Option<Vec<usize>>,
    pub(super) overview: Option<Overview>,
    pub(super) query: ArchiveQuery,
    pub(super) request: Request,
    pub(super) next: Option<String>,
    pub(super) limited: bool,
    pub(super) first_visible: usize,
    pub(super) visible: usize,
    pub(super) scroll_y: f32,
    pub(super) layout: std::sync::OnceLock<std::sync::Arc<[super::layout::Band]>>,
    pub(super) covers: HashMap<i64, image::Handle>,
    pub(super) cover_order: VecDeque<i64>,
    pub(super) fetching: HashSet<i64>,
    pub(super) failed: HashMap<i64, std::time::Instant>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Open,
    Back,
    More,
    Reset,
    Filter(Option<&'static str>),
    Type(String),
    Search(RequestId),
    Loaded(RequestId, Result<ArchivePage, String>),
    Select(Running),
    Result(RequestId, Result<ResultSheet, String>),
    Scrolled { first: usize, visible: usize, offset: f32 },
    Cover(i64, Option<image::Handle>),
    Tab(Tab),
    StatsMetric(StatsMetric),
}

impl State {
    pub(in crate::duels_screen) fn scroll_y(&self) -> f32 {
        self.scroll_y
    }

    pub fn is_browsing(&self) -> bool {
        !matches!(self.page, Page::Closed)
    }

    pub(super) fn selected(&self) -> Option<&Selected> {
        match &self.page {
            Page::Result(selected) => Some(selected),
            _ => None,
        }
    }

    pub(crate) fn artwork(&self) -> impl Iterator<Item = &image::Handle> {
        self.covers.values()
    }

    pub(super) fn count(&self) -> usize {
        self.preview.as_ref().map_or(self.rows.len(), Vec::len)
    }

    pub(super) fn row(&self, index: usize) -> &Running {
        let at = self.preview.as_ref().map_or(index, |indices| indices[index]);
        &self.rows[at]
    }

    /// Keep confirmed matches visible during the debounce and the request.
    /// The first server page replaces the preview. Only More appends.
    fn start_over(&mut self) {
        self.query.before = None;
        self.next = None;
        self.limited = false;
        self.first_visible = 0;
        self.scroll_y = 0.;
        self.preview = if self.query.mode.is_none() && self.query.name.trim().is_empty() {
            None
        } else {
            let matches = matches_query(&self.query);
            Some(
                self.rows
                    .iter()
                    .enumerate()
                    .filter_map(|(i, game)| matches(game).then_some(i))
                    .collect(),
            )
        };
        self.layout.take();
    }

    fn issue(&mut self) -> RequestId {
        self.sequence = self.sequence.wrapping_add(1);
        RequestId(self.sequence)
    }

    fn fetch(&mut self) -> Option<Effect> {
        let id = self.issue();
        self.request = Request::Fetching(id);
        Some(Effect::ArchivePage(id, self.query.clone()))
    }

    fn leave(&mut self, page: Page) {
        // Keep the first cached rows in list order even if downloads finished
        // out of order. Never retain the complete pool of a closed detail.
        let mut order = VecDeque::new();
        for id in self.rows.iter().filter_map(|row| row.cover_set) {
            if self.covers.contains_key(&id) && !order.contains(&id) {
                order.push_back(id);
                if order.len() == CLOSED_COVERS {
                    break;
                }
            }
        }
        self.covers.retain(|id, _| order.contains(id));
        let covers = std::mem::take(&mut self.covers);
        *self = Self {
            page,
            sequence: self.sequence,
            covers,
            cover_order: order,
            ..Self::default()
        };
    }

    pub(in crate::duels_screen) fn update(&mut self, message: Message) -> Option<Effect> {
        match message {
            Message::Open => {
                if self.is_browsing() {
                    self.leave(Page::History);
                } else {
                    self.page = Page::History;
                }
                return self.fetch();
            }
            Message::Back => {
                if self.selected().is_some_and(|s| s.from_history) {
                    self.page = Page::History;
                    return Some(Effect::ArchiveScroll(self.scroll_y));
                }
                self.leave(Page::Closed);
            }
            Message::Filter(mode) if matches!(self.page, Page::History) && self.query.mode != mode => {
                self.query.mode = mode;
                self.start_over();
                return self.fetch();
            }
            Message::Reset if matches!(self.page, Page::History) => {
                self.query = ArchiveQuery::default();
                self.start_over();
                return self.fetch();
            }
            Message::Type(name) if matches!(self.page, Page::History) => {
                let name: String = name.chars().take(64).collect();
                if self.query.name == name {
                    return None;
                }
                self.query.name = name;
                self.start_over();
                if self.query.name.trim().is_empty() {
                    return self.fetch();
                }
                let id = self.issue();
                self.request = Request::Debouncing(id);
                return Some(Effect::ArchiveSearch(id));
            }
            Message::Search(id) if self.request == Request::Debouncing(id) => {
                return self.fetch();
            }
            Message::More if matches!(self.page, Page::History) => match self.request {
                Request::Failed(_) => return self.fetch(),
                Request::Idle if self.next.is_some() => {
                    self.query.before = self.next.clone();
                    return self.fetch();
                }
                _ => {}
            },
            Message::Loaded(id, said) if self.request == Request::Fetching(id) => match said {
                Ok(page) => {
                    self.request = Request::Idle;
                    let first_content = self.count() == 0;
                    self.preview = None;
                    if page.overview.is_some() {
                        self.overview = page.overview;
                    }
                    self.next = page.next;
                    self.limited = page.limited;
                    if self.query.before.is_none() {
                        self.rows.clear();
                    }
                    self.rows.extend(page.duels.into_iter().filter(matches_query(&self.query)));
                    self.layout.take();
                    if first_content && !self.rows.is_empty() && matches!(self.page, Page::History) {
                        self.reveal.begin(std::time::Instant::now());
                    }
                }
                Err(why) => self.request = Request::Failed(why),
            },
            Message::Select(duel) => {
                let from_history = match &self.page {
                    Page::History => true,
                    Page::Result(selected) => selected.from_history,
                    Page::Closed => false,
                };
                let id = duel.id.clone();
                let request = self.issue();
                self.page = Page::Result(Box::new(Selected {
                    request,
                    duel,
                    from_history,
                    sheet: None,
                    tab: Tab::Rounds,
                    metric: StatsMetric::Score,
                }));
                return Some(Effect::ArchiveResult(request, id));
            }
            Message::Result(request, said) => {
                if let Page::Result(selected) = &mut self.page {
                    if selected.request == request && selected.sheet.is_none() {
                        if said.is_ok() {
                            self.reveal.begin(std::time::Instant::now());
                        }
                        if let Some(detail) = said
                            .as_ref()
                            .ok()
                            .and_then(|sheet| sheet.duel.as_ref())
                            .filter(|d| d.id == selected.duel.id)
                        {
                            selected.duel = detail.clone();
                        }
                        selected.sheet = Some(said);
                    }
                }
            }
            Message::Scrolled { first, visible, offset } if matches!(self.page, Page::History) => {
                self.first_visible = first;
                self.visible = visible;
                self.scroll_y = offset;
            }
            Message::Tab(tab) => {
                if let Page::Result(selected) = &mut self.page {
                    if tab != selected.tab {
                        selected.tab = tab;
                        self.reveal.begin(std::time::Instant::now());
                    }
                }
            }
            Message::StatsMetric(metric) => {
                if let Page::Result(selected) = &mut self.page {
                    selected.metric = metric;
                }
            }
            Message::Cover(id, handle) if self.is_browsing() => {
                self.fetching.remove(&id);
                if let Some(handle) = handle {
                    self.failed.remove(&id);
                    self.covers.insert(id, handle);
                    self.cover_order.retain(|&seen| seen != id);
                    self.cover_order.push_back(id);
                } else {
                    self.failed.insert(id, std::time::Instant::now());
                }
            }
            _ => {}
        }
        None
    }

    pub(super) fn ahead(&self) -> usize {
        if self.visible == 0 {
            INITIAL_ROWS
        } else {
            self.visible.saturating_add(BUFFER).min(COVER_CACHE_LIMIT - BUFFER)
        }
    }

    pub(in crate::duels_screen) fn fetch_covers(&mut self, existing: &HashMap<i64, image::Handle>, effects: &mut Vec<Effect>) {
        if !self.is_browsing() {
            return;
        }
        let detail = self.selected().into_iter().flat_map(|selected| {
            selected.duel.cover_set.into_iter().chain(
                selected
                    .sheet
                    .as_ref()
                    .and_then(|r| r.as_ref().ok())
                    .into_iter()
                    .flat_map(|r| r.pool.iter().filter_map(|e| e.beatmapset_id)),
            )
        });
        // Loading a page should not launch requests all the way to its end.
        let first = self.first_visible.min(self.count());
        let visible = (first..self.count())
            .take(self.ahead())
            .chain((0..first).rev().take(BUFFER))
            .filter_map(|i| self.row(i).cover_set);
        let mut seen = HashSet::new();
        let wanted: Vec<_> = detail
            .chain(visible)
            .filter(|&id| id > 0 && seen.insert(id))
            .take(COVER_CACHE_LIMIT)
            .collect();
        let wanted_set: HashSet<i64> = seen;
        if self.covers.len() > COVER_CACHE_LIMIT {
            let mut idx = 0;
            while self.covers.len() > COVER_CACHE_LIMIT && idx < self.cover_order.len() {
                let oldest = self.cover_order[idx];
                if wanted_set.contains(&oldest) {
                    idx += 1;
                } else {
                    self.cover_order.remove(idx);
                    self.covers.remove(&oldest);
                }
            }
        }
        let now = std::time::Instant::now();
        self.failed
            .retain(|id, at| wanted_set.contains(id) && now.saturating_duration_since(*at) < COVER_RETRY_AFTER);
        for id in wanted {
            if self.fetching.len() >= 4 {
                break;
            }
            if !existing.contains_key(&id)
                && !self.covers.contains_key(&id)
                && !self.failed.contains_key(&id)
                && self.fetching.insert(id)
            {
                effects.push(Effect::ArchiveCover(id));
            }
        }
    }
}

fn matches_query(query: &ArchiveQuery) -> impl Fn(&Running) -> bool {
    let name = crate::ui::collection::Query::new(&query.name);
    let mode = query.mode;
    move |d| {
        mode.is_none_or(|m| m == d.mode)
            && (name.is_empty()
                || d.players
                    .iter()
                    .any(|p| match p.name.as_deref().filter(|s| !s.trim().is_empty()) {
                        Some(nick) => name.matches(nick),
                        None => name.matches(&label(p)),
                    }))
    }
}
