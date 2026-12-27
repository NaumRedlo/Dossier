pub mod archive;

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{color, Alignment, Color, Element, Length, Padding};

use crate::duels::{Duel, Live, Me, Running};
use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::theme::{self, FAINT, INK, MUTED};
use crate::ui;

pub const SIDE_A: Color = color!(0xf05a5a);
pub const SIDE_B: Color = color!(0x5b9bf0);
pub(crate) const WON: Color = theme::GRADE_A;
pub(crate) const LOST: Color = color!(0xf06868);
pub(crate) const CLOCK: Color = theme::GRADE_S;
const LIVE_WIDTH: f32 = 370.0;
const PAGE_WIDTH: f32 = 1320.0;

#[derive(Debug, Clone, Default)]
pub struct State {
    pub me: Option<Me>,
    pub live: Live,
    pub archive: archive::State,
    pub mine: Vec<Duel>,
    pub player: Option<i64>,
    pub searching: Option<i64>,
    pub client: crate::duels::Client,
    pub lazer_supported: bool,
    pub room_link: String,
    pub loading: bool,
    pub behind: bool,
    pub acting: bool,
    pub failed: Option<String>,
    pub roles_failed: Option<String>,
    pub duel: Option<Duel>,
    pub reading: bool,
    pub stale: bool,
    pub clock_offset: i64,
    pub clock_offset_ms: Option<i64>,
    pub score_stars: crate::rating::ScoreStars,
    pub covers: std::collections::HashMap<i64, iced::widget::image::Handle>,
    pub asked: std::collections::HashSet<i64>,
    pub banners: std::collections::HashMap<String, iced::widget::image::Handle>,
    pub banners_asked: std::collections::HashSet<String>,
    pub acked: Option<String>,
    pub linked: bool,
    pub rated: std::collections::HashMap<String, (Option<String>, Option<String>)>,
    pub closed: Option<String>,
    pub watching: Option<Running>,
    pub broadcast: crate::duels::Broadcast,
    pub rounds: std::collections::HashMap<i64, u32>,
    pub heard_states: std::collections::HashMap<i64, serde_json::Value>,
    pub watch_stage: Option<(i64, Option<std::sync::Arc<crate::duel_watch::Stage>>)>,
    pub watch_asked: Option<i64>,
    pub watch_frames: [Option<crate::duel_watch::RenderedFrame>; 2],
    pub watch_focus: Option<usize>,
    pub watch_ended: bool,
    pub watch_pending: Option<Running>,
    pub roles: Vec<String>,
    pub played_ms: Option<i64>,
    pub hovered: Option<(i64, std::time::Instant)>,
    pub moments: Moments,
    pub chimed: Option<String>,
}

pub const MEET: f32 = 4.7;
pub const REVEAL: f32 = 1.9;
pub const TURN: f32 = 1.0;
pub const ROUND: f32 = 2.4;
pub const RESULT: f32 = 3.3;
pub const SEND: f32 = 0.35;

#[derive(Debug, Clone, Default)]
pub struct Moments {
    pub duel: Option<String>,
    pub phase: Option<Phase>,
    pub from: Option<Phase>,
    pub phase_at: Option<std::time::Instant>,
    pub met_at: Option<std::time::Instant>,
    pub frozen_met: Option<f32>,
    pub turns: usize,
    pub turn_at: Option<std::time::Instant>,
    pub sent: Option<String>,
    pub sent_at: Option<std::time::Instant>,
    pub clock_visible: bool,
    pub clock_from: f32,
    pub clock_at: Option<std::time::Instant>,
    pub clock_deadline: Option<i64>,
}

pub fn since(at: Option<std::time::Instant>) -> f32 {
    at.map_or(f32::MAX, |at| at.elapsed().as_secs_f32())
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub lazer_supported: bool,
    pub queue: Option<crate::duels::Queue>,
    pub me: Me,
    pub live: Live,
    pub mine: Vec<Duel>,
    pub notices: Vec<crate::duels::Notice>,
    pub server_clock: Option<(i64, i64)>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Loaded(Result<Snapshot, String>),
    Roles(Result<Vec<String>, String>),
    Search,
    SelectClient(crate::duels::Client),
    RoomLink(String),
    SubmitRoom,
    OpenRoom(crate::duels::Client, i64),
    OpenMap(i64),
    Cancel,
    Queued(Result<Option<crate::duels::Queue>, String>),
    Answer(String, u32, bool),
    Answered(Result<Duel, String>),
    Again,
    Changed,
    Watch(String),
    Archive(archive::Message),
    Spectate(Running),
    Staged(i64, Option<std::sync::Arc<crate::duel_watch::Stage>>),
    Read(Result<Duel, String>),
    Heard(crate::duels::Heard),
    Act(&'static str, serde_json::Value),
    Acted(Result<Duel, String>),
    PoolAcked(String, Result<Duel, String>),
    FeedbackSent(Result<(), String>),
    Cover(i64, Option<iced::widget::image::Handle>),
    Banner(String, Option<iced::widget::image::Handle>),
    Hover(Option<i64>),
    Copy(String),
    Rate(String, Option<String>, Option<String>),
    Close,
    Open,
    Stay,
    Leave,
    Challenge(i64),
    Unwatch,
    WatchFocus(Option<usize>),
    Frame,
    Clock,
    Profile(i64),
    Choose(String),
    Resume(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    Load,
    Queue(bool, crate::duels::Client),
    Answer(String, u32, bool),
    Read(String),
    ArchivePage(archive::RequestId, crate::duels::ArchiveQuery),
    ArchiveScroll(f32),
    ArchiveSearch(archive::RequestId),
    ArchiveCover(i64),
    ArchiveResult(archive::RequestId, String),
    Act(String, &'static str, serde_json::Value, Option<u32>),
    Feedback(String, serde_json::Value),
    Cover(i64),
    Banner(String),
    Copy(String),
    Link(bool),
    Playing(Option<(String, u32)>),
    Invite(i64, crate::duels::Client),
    OpenRoom(crate::duels::Client, i64),
    OpenMap(i64),
    Tell(Vec<(&'static str, String)>, Vec<i64>),
    Order(crate::duels::Order),
    Stage(i64),
    Chime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Generating,
    Room,
    Reveal,
    Draft,
    Ready,
    Recovery,
    Playing,
    Result,
}

pub fn phase_of(state: &str) -> Phase {
    match state {
        "ACCEPTED" | "GENERATING_POOL" | "RANGE_OFFERED" => Phase::Generating,
        "PREPARING" => Phase::Reveal,
        "DRAFTING" | "SELECTING" => Phase::Draft,
        "ROUND_SETUP" | "WAITING_READY" | "STARTING" => Phase::Ready,
        "RECOVERING" => Phase::Recovery,
        "PLAYING" | "VERIFYING" | "ABORTING" | "PAUSED" | "FINALIZING" => Phase::Playing,
        "COMPLETED" | "CANCELLED" | "DECLINED" | "EXPIRED" => Phase::Result,
        _ => Phase::Room,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Searching,
    Offer,
    Waiting,
    Challenged,
    Challenging,
    Busy,
}

#[derive(Debug)]
pub enum Mode<'a> {
    Archive,
    Active(&'a Duel),
    Watching(&'a Running),
    Lobby,
}

impl State {
    pub fn mode(&self) -> Mode<'_> {
        if self.archive.is_browsing() {
            Mode::Archive
        } else if let Some(duel) = self.shown() {
            Mode::Active(duel)
        } else if let Some(running) = self.watching.as_ref() {
            Mode::Watching(running)
        } else {
            Mode::Lobby
        }
    }

    fn stop_watching(&mut self) -> Vec<Effect> {
        let Some(previous) = self.watching.take() else { return Vec::new() };
        self.watch_stage = None;
        self.watch_asked = None;
        self.watch_frames = [None, None];
        self.watch_focus = None;
        self.watch_ended = false;
        self.watch_pending = None;
        self.broadcast = Default::default();
        self.rounds.clear();
        self.heard_states.clear();
        vec![Effect::Order(crate::duels::Order::Unwatch(previous.id))]
    }
    pub fn open(&mut self, player: Option<i64>) -> Vec<Effect> {
        self.player = self.me.as_ref().and_then(|me| me.player).or(player);
        if self.watching.is_some() {
            return self.update(Message::Unwatch, 0);
        }
        if self.duel.as_ref().is_some_and(|duel| phase_of(&duel.state) == Phase::Result) {
            return self.update(Message::Close, 0);
        }
        if self.loading {
            return Vec::new();
        }
        self.loading = true;
        vec![Effect::Load]
    }

    pub fn update(&mut self, message: Message, now: i64) -> Vec<Effect> {
        let mut effects = self.step(message, self.server_now(now));
        self.observe(self.server_now(now));
        effects.extend(self.chime());
        effects
    }

    fn chime(&mut self) -> Option<Effect> {
        if self.stage() != Stage::Offer {
            return None;
        }
        let id = self.current()?.id.clone();
        if self.chimed.as_ref() == Some(&id) {
            return None;
        }
        self.chimed = Some(id);
        Some(Effect::Chime)
    }

    fn observe(&mut self, now: i64) {
        let instant = std::time::Instant::now();
        let Some(duel) = self.shown() else {
            self.moments = Moments::default();
            return;
        };
        let phase = phase_of(&duel.state);
        let turns = duel.draft.len();
        let deadline = display_seconds_left(duel, now).map(|left| now + left);
        if self.moments.duel.as_deref() != Some(duel.id.as_str()) {
            self.moments = Moments {
                duel: Some(duel.id.clone()),
                phase: Some(phase),
                phase_at: Some(instant),
                met_at: matches!(phase, Phase::Generating | Phase::Room).then_some(instant),
                turns,
                clock_visible: deadline.is_some(),
                clock_from: if deadline.is_some() { 1.0 } else { 0.0 },
                clock_deadline: deadline,
                ..Moments::default()
            };
            return;
        }
        if self.moments.clock_visible != deadline.is_some() {
            self.moments.clock_from = self.clock_mix();
            self.moments.clock_visible = deadline.is_some();
            self.moments.clock_at = Some(instant);
        }
        if deadline.is_some() { self.moments.clock_deadline = deadline; }
        if self.moments.phase != Some(phase) {
            self.moments.from = self.moments.phase;
            self.moments.phase = Some(phase);
            self.moments.phase_at = Some(instant);
        }
        if turns > self.moments.turns {
            self.moments.turns = turns;
            self.moments.turn_at = Some(instant);
            self.moments.sent = None;
        }
    }

    pub fn clock_mix(&self) -> f32 {
        let target = if self.moments.clock_visible { 1.0 } else { 0.0 };
        let t = (since(self.moments.clock_at) / 0.35).clamp(0.0, 1.0);
        self.moments.clock_from + (target - self.moments.clock_from) * (1.0 - (1.0 - t).powi(3))
    }

    pub fn animating(&self) -> bool {
        let moments = &self.moments;
        let phase_time = since(moments.phase_at);
        since(moments.clock_at) < 0.35
            || since(moments.met_at) < MEET
            || moments.phase == Some(Phase::Generating)
            || (moments.phase == Some(Phase::Reveal) && phase_time < REVEAL)
            || (moments.phase == Some(Phase::Ready) && moments.from == Some(Phase::Draft) && phase_time < ROUND)
            || (moments.phase == Some(Phase::Result) && moments.from.is_some_and(|from| from != Phase::Result) && phase_time < RESULT)
            || since(moments.turn_at) < TURN
            || (moments.sent.is_some() && since(moments.sent_at) < SEND)
    }

    // The active pool and the archive have separate lifetimes. Keep shared
    // sets across snapshots, including requests that are still in flight.
    fn sync_artwork(&mut self, duel: Option<&Duel>, effects: &mut Vec<Effect>) {
        let players = duel.and_then(|d| d.meeting.as_ref()).into_iter()
            .flat_map(|m| m.players.values())
            .filter_map(|record| record.cover.as_deref()).filter(|url| !url.is_empty());
        self.banners_asked.retain(|url| players.clone().any(|wanted| wanted == url));
        self.banners.retain(|url, _| self.banners_asked.contains(url));
        for url in players {
            if self.banners_asked.insert(url.to_owned()) {
                effects.push(Effect::Banner(url.to_owned()));
            }
        }

        let sets = duel.and_then(|d| d.pool.as_ref()).into_iter()
            .flat_map(|pool| &pool.entries).filter_map(|entry| entry.beatmapset_id);
        self.asked.retain(|id| sets.clone().any(|wanted| wanted == *id));
        self.covers.retain(|id, _| self.asked.contains(id));
        for set in sets {
            if self.asked.insert(set) {
                effects.push(Effect::Cover(set));
            }
        }
    }

    fn step(&mut self, message: Message, now: i64) -> Vec<Effect> {
        match message {
            Message::Archive(message) => {
                let reset_scroll = matches!(&message, archive::Message::Filter(_) | archive::Message::Type(_) | archive::Message::Reset)
                    && self.archive.scroll_y() > 0.;
                let mut effects: Vec<_> = self.archive.update(message).into_iter().collect();
                if reset_scroll && self.archive.scroll_y() == 0. {
                    effects.push(Effect::ArchiveScroll(0.));
                }
                self.archive.fetch_covers(&self.covers, &mut effects);
                effects
            }
            Message::Clock => Vec::new(),
            Message::Roles(Ok(roles)) => {
                self.roles = roles;
                self.roles_failed = None;
                Vec::new()
            }
            Message::Roles(Err(why)) => {
                self.roles_failed = Some(why);
                Vec::new()
            }
            Message::Loaded(Ok(snapshot)) => {
                if let Some((server_ms, local_ms)) = snapshot.server_clock {
                    self.set_clock(server_ms, local_ms);
                }
                self.loading = false;
                self.failed = None;
                self.player = snapshot.me.player.or(self.player);
                self.me = Some(snapshot.me);
                self.live = snapshot.live;
                self.mine = snapshot.mine;
                self.lazer_supported = snapshot.lazer_supported;
                if !self.lazer_supported { self.client = crate::duels::Client::Stable; }
                if !self.acting {
                    self.searching = snapshot.queue.as_ref().and_then(crate::duels::Queue::since_unix);
                    if let Some(queue) = &snapshot.queue { self.client = if self.lazer_supported { queue.client } else { crate::duels::Client::Stable }; }
                }
                let mut effects = self.follow();
                if let Some(held) = self.watching.clone() {
                    let instant = std::time::Instant::now();
                    if let Some(fresh) = self.live.running.iter().find(|duel| duel.id == held.id).cloned() {
                        self.watch_ended = false;
                        if fresh.beatmap_id != held.beatmap_id {
                            if self.watch_draining(instant) {
                                self.watch_pending = Some(fresh);
                            } else {
                                effects.extend(self.switch_watch_map(fresh));
                            }
                        } else {
                            self.watch_pending = None;
                            self.watching = Some(fresh);
                            effects.extend(self.ask_stage());
                        }
                    } else if self.watch_draining(instant) {
                        self.watch_ended = true;
                    } else {
                        effects.extend(self.step(Message::Unwatch, now));
                    }
                }
                if std::mem::take(&mut self.behind) {
                    self.loading = true;
                    effects.push(Effect::Load);
                }
                if !snapshot.notices.is_empty() {
                    let ids = snapshot.notices.iter().map(|notice| notice.id).collect();
                    let told = snapshot.notices.iter().filter_map(|notice| self.told(notice)).collect();
                    effects.push(Effect::Tell(told, ids));
                }
                effects
            }
            Message::Loaded(Err(why)) => {
                self.loading = false;
                self.behind = false;
                self.failed = Some(why);
                Vec::new()
            }
            Message::OpenRoom(client, id) if id > 0 => vec![Effect::OpenRoom(client, id)],
            Message::OpenRoom(_, _) => Vec::new(),
            Message::OpenMap(id) if id > 0 => vec![Effect::OpenMap(id)],
            Message::OpenMap(_) => Vec::new(),
            Message::RoomLink(link) => {
                self.room_link = link;
                Vec::new()
            }
            Message::SubmitRoom if !self.room_link.trim().is_empty() => {
                self.step(Message::Act("external-room", serde_json::json!({ "match": self.room_link.trim() })), now)
            }
            Message::SelectClient(client) if !self.acting && self.searching.is_none() && (client == crate::duels::Client::Stable || self.lazer_supported) => {
                self.client = client;
                Vec::new()
            }
            Message::Search if !self.acting && self.searching.is_none() => {
                self.acting = true;
                vec![Effect::Queue(true, self.client)]
            }
            Message::Cancel if !self.acting && self.searching.is_some() => {
                self.acting = true;
                vec![Effect::Queue(false, self.client)]
            }
            Message::Queued(said) => {
                self.acting = false;
                match said {
                    Ok(queue) => {
                        if let Some((server_ms, local_ms)) = queue.as_ref().and_then(|q| q.server_clock) {
                            self.set_clock(server_ms, local_ms);
                        }
                        self.searching = queue.as_ref().and_then(crate::duels::Queue::since_unix);
                        if let Some(queue) = &queue { self.client = if self.lazer_supported { queue.client } else { crate::duels::Client::Stable }; }
                        self.failed = None;
                    }
                    Err(why) => {
                        self.failed = Some(why);
                        self.loading = true;
                        return vec![Effect::Load];
                    },
                }
                Vec::new()
            }
            Message::Answer(duel, version, accept) if !self.acting => {
                self.acting = true;
                vec![Effect::Answer(duel, version, accept)]
            }
            Message::Answered(said) => {
                self.acting = false;
                match said {
                    Ok(duel) => {
                        if let Some(held) = self.mine.iter_mut().find(|held| held.id == duel.id) {
                            *held = duel;
                        } else {
                            self.mine.push(duel);
                        }
                        self.failed = None;
                    }
                    Err(why) => self.failed = Some(why),
                }
                self.loading = true;
                vec![Effect::Load]
            }
            Message::Again => {
                if let Some(id) = self.duel.as_ref().filter(|duel| phase_of(&duel.state) != Phase::Result).map(|duel| duel.id.clone()) {
                    return self.read(id);
                }
                if self.loading {
                    return Vec::new();
                }
                self.loading = true;
                vec![Effect::Load]
            }
            Message::Changed => {
                if let Some(id) = self.duel.as_ref().filter(|duel| phase_of(&duel.state) != Phase::Result).map(|duel| duel.id.clone()) {
                    return self.read(id);
                }
                if self.loading {
                    self.behind = true;
                    return Vec::new();
                }
                self.loading = true;
                vec![Effect::Load]
            }
            Message::Read(Ok(duel)) => {
                self.player = duel.viewer.or(self.player);
                self.reading = false;
                self.failed = None;
                if let Some(held) = self.mine.iter_mut().find(|held| held.id == duel.id) {
                    *held = duel.clone();
                }
                if self.closed.as_deref() == Some(&duel.id) {
                    self.stale = false;
                    return Vec::new();
                }
                let mut effects = self.stop_watching();
                if std::mem::take(&mut self.stale) {
                    effects.extend(self.read(duel.id.clone()));
                }
                self.sync_artwork(Some(&duel), &mut effects);
                if let Some(pool) = &duel.pool {
                    if duel.actions.iter().any(|action| action == "pool_ack") && self.acked.as_deref() != Some(pool.manifest.as_str()) {
                        self.acked = Some(pool.manifest.clone());
                        effects.push(Effect::Act(duel.id.clone(), "pool-ack", serde_json::json!({ "manifest_hash": pool.manifest }), Some(duel.version)));
                    }
                }
                let playing = duel.rounds.last().filter(|_| duel.state == "PLAYING").map(|round| (duel.id.clone(), round.ordinal));
                effects.push(Effect::Playing(playing));
                if phase_of(&duel.state) == Phase::Result && !self.keeps_link() {
                    effects.push(Effect::Link(false));
                    self.linked = false;
                }
                self.duel = Some(duel);
                effects
            }
            Message::Read(Err(why)) => {
                self.reading = false;
                self.failed = Some(why);
                match self.duel.as_ref().map(|duel| duel.id.clone()).filter(|_| std::mem::take(&mut self.stale)) {
                    Some(id) => self.read(id),
                    None => Vec::new(),
                }
            }
            Message::Heard(crate::duels::Heard::Event { duel, .. }) if self.duel.as_ref().is_some_and(|held| held.id == duel) => self.read(duel),
            Message::Heard(crate::duels::Heard::Event { duel, .. }) if self.watching.as_ref().is_some_and(|held| held.id == duel) => self.step(Message::Changed, now),
            Message::Heard(crate::duels::Heard::Connected) => {
                self.linked = true;
                let mut effects = match self.duel.as_ref().map(|duel| duel.id.clone()) {
                    Some(id) => self.read(id),
                    None => Vec::new(),
                };
                if !self.loading {
                    self.loading = true;
                    effects.push(Effect::Load);
                }
                effects
            }
            Message::Heard(crate::duels::Heard::Clock(server_ms)) => {
                let local_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64);
                self.set_clock(server_ms, local_ms);
                Vec::new()
            }
            Message::Heard(crate::duels::Heard::Lost(_)) => {
                self.linked = false;
                Vec::new()
            }
            Message::Heard(crate::duels::Heard::Frames { duel, player, round, frames }) if self.watching.as_ref().is_some_and(|held| held.id == duel) => {
                let round = round.unwrap_or_default();
                let seen = self.rounds.entry(player).or_default();
                if round < *seen {
                    return Vec::new();
                }
                *seen = round;
                let rate = self.watching.as_ref().map_or(1.0, |game| crate::duel_watch::player_mods(game, self.heard_states.get(&player)).speed_multiplier());
                self.broadcast.take_at_rate(player, round, &frames, std::time::Instant::now(), rate);
                Vec::new()
            }
            Message::Heard(crate::duels::Heard::Witness { duel, player, state }) if self.watching.as_ref().is_some_and(|held| held.id == duel) => {
                self.heard_states.insert(player, state);
                Vec::new()
            }
            Message::Heard(_) => Vec::new(),
            Message::Watch(id) => {
                if self.watching.as_ref().is_some_and(|held| held.id == id) {
                    return Vec::new();
                }
                let Some(running) = self.live.running.iter().find(|duel| duel.id == id).cloned() else { return Vec::new() };
                self.watch(running)
            }
            Message::Spectate(running) => {
                let running = self.live.running.iter().find(|duel| duel.id == running.id).cloned().unwrap_or(running);
                self.watch(running)
            }
            Message::Staged(beatmap, stage) => {
                if self.watch_asked == Some(beatmap) {
                    self.watch_stage = Some((beatmap, stage));
                }
                Vec::new()
            }
            Message::Unwatch => {
                let mut effects = self.stop_watching();
                if effects.is_empty() {
                    return Vec::new();
                }
                if self.linked && self.current().filter(|_| self.stage() == Stage::Busy).is_none() {
                    self.linked = false;
                    effects.push(Effect::Link(false));
                }
                effects
            }
            Message::WatchFocus(focus) => {
                self.watch_focus = focus;
                Vec::new()
            }
            Message::Frame => {
                if (self.watch_ended || self.watch_pending.is_some()) && !self.watch_draining(std::time::Instant::now()) {
                    if let Some(next) = self.watch_pending.take() {
                        return self.switch_watch_map(next);
                    }
                    if self.watch_ended {
                        self.watch_ended = false;
                        return self.step(Message::Unwatch, now);
                    }
                }
                Vec::new()
            }
            Message::Choose(slot) => {
                if self.moments.sent.is_some() || self.acting {
                    return Vec::new();
                }
                self.moments.sent = Some(slot.clone());
                self.moments.sent_at = Some(std::time::Instant::now());
                self.step(Message::Act("draft-actions", serde_json::json!({ "slot": slot })), now)
            }
            Message::Resume(id) => {
                self.closed = None;
                let mut effects = self.stop_watching();
                if !self.linked {
                    self.linked = true;
                    effects.push(Effect::Link(true));
                }
                effects.extend(self.read(id));
                effects
            }
            Message::Act(action, body) if !self.acting => {
                let Some(duel) = &self.duel else { return Vec::new() };
                self.acting = true;
                vec![Effect::Act(duel.id.clone(), action, body, Some(duel.version))]
            }
            Message::PoolAcked(manifest, said) => match said {
                Ok(duel) => {
                    if self.closed.as_deref() == Some(&duel.id) {
                        return Vec::new();
                    }
                    if !duel.id.is_empty() && self.duel.as_ref().is_none_or(|cur| cur.id == duel.id && duel.version >= cur.version) {
                        let id = duel.id.clone();
                        self.duel = Some(duel);
                        self.read(id)
                    } else {
                        self.duel.as_ref().map(|d| d.id.clone()).map(|id| self.read(id)).unwrap_or_default()
                    }
                }
                Err(_) => {
                    if self.acked.as_deref() == Some(manifest.as_str()) {
                        self.acked = None;
                    }
                    self.duel.as_ref().map(|d| d.id.clone()).map(|id| self.read(id)).unwrap_or_default()
                }
            },
            Message::Acted(said) => {
                self.acting = false;
                if said.is_err() {
                    self.moments.sent = None;
                }
                match said {
                    Ok(duel) if duel.id.is_empty() => self.duel.as_ref().map(|duel| duel.id.clone()).map(|id| self.read(id)).unwrap_or_default(),
                    Ok(duel) => {
                        let id = duel.id.clone();
                        self.duel = Some(duel);
                        self.read(id)
                    }
                    Err(why) => {
                        self.failed = Some(why);
                        self.duel.as_ref().map(|duel| duel.id.clone()).map(|id| self.read(id)).unwrap_or_default()
                    }
                }
            }
            Message::Cover(set, handle) if self.asked.contains(&set) => {
                if let Some(handle) = handle {
                    self.covers.insert(set, handle);
                }
                Vec::new()
            }
            Message::Banner(url, handle) if self.banners_asked.contains(&url) => {
                if let Some(handle) = handle {
                    self.banners.insert(url, handle);
                }
                Vec::new()
            }
            Message::Hover(beatmap) => {
                self.hovered = beatmap.map(|id| (id, std::time::Instant::now()));
                Vec::new()
            }
            Message::Copy(text) => vec![Effect::Copy(text)],
            Message::Rate(slot, fit, difficulty) => {
                let held = self.rated.entry(slot.clone()).or_default();
                if fit.is_some() {
                    held.0 = fit;
                }
                if difficulty.is_some() {
                    held.1 = difficulty;
                }
                let (fit, difficulty) = held.clone();
                let Some(duel) = &self.duel else { return Vec::new() };
                let mut body = serde_json::json!({ "slot": slot });
                if let Some(fit) = fit {
                    body["fit"] = serde_json::json!(fit);
                }
                if let Some(difficulty) = difficulty {
                    body["difficulty"] = serde_json::json!(difficulty);
                }
                vec![Effect::Feedback(duel.id.clone(), body)]
            }
            Message::FeedbackSent(said) => {
                if let Err(why) = said {
                    self.failed = Some(why);
                }
                Vec::new()
            }
            Message::Challenge(player) if !self.acting => {
                self.acting = true;
                vec![Effect::Invite(player, self.client)]
            }
            Message::Close => {
                self.closed = self.duel.as_ref().map(|duel| duel.id.clone());
                self.duel = None;
                self.rated.clear();
                self.loading = true;
                let mut effects = Vec::new();
                self.sync_artwork(None, &mut effects);
                if !self.keeps_link() {
                    self.linked = false;
                    effects.push(Effect::Link(false));
                }
                effects.push(Effect::Load);
                if self.archive.is_browsing() {
                    self.archive.fetch_covers(&self.covers, &mut effects);
                }
                effects
            }
            _ => Vec::new(),
        }
    }

    pub fn server_now(&self, local: i64) -> i64 {
        local + self.clock_offset
    }

    pub fn searching_local(&self) -> Option<i64> {
        self.searching.map(|since| since - self.clock_offset)
    }

    fn set_clock(&mut self, server_ms: i64, local_ms: i64) {
        let offset = server_ms - local_ms;
        let smoothed = match self.clock_offset_ms {
            Some(held) if (offset - held).abs() <= 10_000 => (held * 3 + offset) / 4,
            _ => offset,
        };
        self.clock_offset_ms = Some(smoothed);
        if (smoothed - self.clock_offset * 1000).abs() > 750 {
            self.clock_offset = (smoothed as f64 / 1000.0).round() as i64;
        }
    }

    fn keeps_link(&self) -> bool {
        self.watching.is_some() || (self.current().is_some() && self.stage() == Stage::Busy)
    }

    pub fn watch_draining(&self, now: std::time::Instant) -> bool {
        let Some(running) = &self.watching else { return false };
        running.players.iter().any(|seat| {
            let Some(&round) = self.rounds.get(&seat.player) else { return false };
            let rate = crate::duel_watch::player_mods(running, self.heard_states.get(&seat.player)).speed_multiplier();
            self.broadcast.has_unplayed(seat.player, round, now, rate, 800)
        })
    }

    pub fn watch_active(&self, now: std::time::Instant) -> bool {
        self.watching.as_ref().is_some_and(|running| running.state == "PLAYING") || self.watch_draining(now)
    }

    fn switch_watch_map(&mut self, fresh: Running) -> Vec<Effect> {
        self.broadcast = Default::default();
        self.rounds.clear();
        self.heard_states.clear();
        self.watch_stage = None;
        self.watch_asked = None;
        self.watch_frames = [None, None];
        self.watch_pending = None;
        self.watch_ended = false;
        self.watching = Some(fresh);
        self.ask_stage()
    }

    fn watch(&mut self, running: Running) -> Vec<Effect> {
        let mut effects = Vec::new();
        if let Some(previous) = self.watching.take() {
            effects.push(Effect::Order(crate::duels::Order::Unwatch(previous.id)));
        }
        let id = running.id.clone();
        self.broadcast = crate::duels::Broadcast::default();
        self.rounds.clear();
        self.heard_states.clear();
        self.watch_frames = [None, None];
        self.watch_focus = None;
        self.watch_ended = false;
        self.watch_pending = None;
        self.watching = Some(running);
        if !self.linked {
            self.linked = true;
            effects.push(Effect::Link(true));
        }
        effects.push(Effect::Order(crate::duels::Order::Watch(id)));
        effects.extend(self.ask_stage());
        effects
    }

    fn ask_stage(&mut self) -> Vec<Effect> {
        let Some(beatmap) = self.watching.as_ref().and_then(|running| running.beatmap_id) else { return Vec::new() };
        if self.watch_asked == Some(beatmap) {
            return Vec::new();
        }
        self.watch_asked = Some(beatmap);
        vec![Effect::Stage(beatmap)]
    }

    fn read(&mut self, id: String) -> Vec<Effect> {
        if self.reading {
            self.stale = true;
            return Vec::new();
        }
        self.reading = true;
        vec![Effect::Read(id)]
    }

    fn follow(&mut self) -> Vec<Effect> {
        let busy = self.current().filter(|_| self.stage() == Stage::Busy).map(|duel| duel.id.clone());
        let mut effects = Vec::new();
        match busy {
            Some(id) => {
                if !self.linked {
                    self.linked = true;
                    effects.push(Effect::Link(true));
                }
                effects.extend(self.read(id));
            }
            None => {
                if self.linked && self.watching.is_none() {
                    self.linked = false;
                    effects.push(Effect::Link(false));
                }
                if let Some(id) = self.duel.as_ref().filter(|duel| phase_of(&duel.state) != Phase::Result).map(|duel| duel.id.clone()) {
                    effects.extend(self.read(id));
                }
            }
        }
        effects
    }

    fn told(&self, notice: &crate::duels::Notice) -> Option<(&'static str, String)> {
        let kind = notice.payload.get("kind").and_then(serde_json::Value::as_str)?;
        let by = notice.payload.get("by").and_then(serde_json::Value::as_i64);
        let name = self.mine.iter().flat_map(|duel| duel.participants.iter())
            .find(|person| Some(person.player) == by || (by.is_none() && Some(person.player) != self.player))
            .and_then(|person| person.name.clone())
            .unwrap_or_default();
        let key = match kind {
            "invitation" => "duels-told-invitation",
            "accepted" => "duels-told-accepted",
            "declined" => "duels-told-declined",
            "invitation_expired" => "duels-told-expired",
            "matched" => "duels-told-matched",
            "room_ready" => "duels-told-room",
            "finished" => "duels-told-finished",
            "cancelled" => "duels-told-cancelled",
            _ => return None,
        };
        Some((key, name))
    }

    pub fn shown(&self) -> Option<&Duel> {
        self.duel.as_ref().filter(|duel| self.closed.as_deref() != Some(duel.id.as_str()))
    }

    pub fn side_of(&self, duel: &Duel) -> Option<String> {
        duel.participants.iter().find(|person| Some(person.player) == self.player).and_then(|person| person.side.clone())
    }

    pub fn current(&self) -> Option<&Duel> {
        self.mine.iter().filter(|duel| !matches!(duel.state.as_str(), "COMPLETED" | "CANCELLED" | "DECLINED" | "EXPIRED"))
            .max_by_key(|duel| match duel.state.as_str() {
                "PLAYING" | "ABORTING" => 9,
                "VERIFYING" | "FINALIZING" => 8,
                "WAITING_READY" | "STARTING" | "ROUND_SETUP" => 7,
                "DRAFTING" | "SELECTING" => 6,
                "PREPARING" => 5,
                "RECOVERING" | "PAUSED" => 4,
                "WAITING_ROOM" | "ROOM_SETUP" | "WAITING_PLAYERS" => 3,
                "ACCEPTED" | "GENERATING_POOL" | "RANGE_OFFERED" => 2,
                "MATCH_OFFERED" | "INVITED" => 1,
                _ => 0,
            })
    }

    pub fn stage(&self) -> Stage {
        let Some(duel) = self.current() else {
            return if self.searching.is_some() { Stage::Searching } else { Stage::Idle };
        };
        let answers = duel.actions.iter().any(|action| action == "accept");
        match (duel.state.as_str(), answers) {
            ("MATCH_OFFERED", true) => Stage::Offer,
            ("MATCH_OFFERED", false) => Stage::Waiting,
            ("INVITED", true) => Stage::Challenged,
            ("INVITED", false) => Stage::Challenging,
            _ => Stage::Busy,
        }
    }

    pub fn running(&self) -> Option<String> {
        let opened = self.shown().filter(|duel| phase_of(&duel.state) != Phase::Result && !matches!(duel.state.as_str(), "INVITED" | "MATCH_OFFERED"));
        self.current().filter(|_| self.stage() == Stage::Busy).or(opened).map(|duel| duel.id.clone())
    }

    pub fn opponent<'a>(&self, duel: &'a Duel) -> Option<&'a crate::duels::Participant> {
        duel.participants.iter().find(|person| Some(person.player) != self.player && self.player.is_some())
    }

    pub fn lively(&self) -> bool {
        self.hovered.is_some_and(|(_, at)| at.elapsed().as_millis() < 200)
    }

    pub fn clock_running(&self) -> bool {
        self.searching.is_some() || self.shown().or_else(|| self.current()).is_some_and(|duel| phase_of(&duel.state) != Phase::Result && !duel.deadlines.is_empty())
    }

    pub fn polling(&self) -> bool {
        self.watching.is_some() || self.searching.is_some() || self.current().is_some() || self.duel.is_some()
    }
}

pub fn seconds_left(duel: &Duel, now: i64) -> Option<i64> {
    duel.deadlines
        .iter()
        .filter_map(|deadline| deadline.at.as_deref())
        .filter_map(crate::clock::parse_rfc3339_seconds)
        .map(|at| (at - now).max(0))
        .min()
}

pub fn display_seconds_left(duel: &Duel, now: i64) -> Option<i64> {
    if matches!(phase_of(&duel.state), Phase::Playing | Phase::Result) { return None; }
    duel.deadlines.iter().filter(|deadline| deadline.kind != "room_linger" && deadline.kind != "playing")
        .filter_map(|deadline| deadline.at.as_deref())
        .filter_map(crate::clock::parse_rfc3339_seconds)
        .map(|at| (at - now).max(0)).min()
}

pub fn clock(seconds: i64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

pub fn side_colour(side: Option<&str>) -> Color {
    match side {
        Some("B") => SIDE_B,
        _ => SIDE_A,
    }
}

pub(crate) fn initial(name: &str) -> String {
    name.chars().find(|letter| letter.is_alphanumeric()).map(|first| first.to_uppercase().to_string()).unwrap_or_default()
}

pub(crate) fn fa(colour: Color) -> Color {
    let colour = theme::live(colour);
    Color { a: colour.a * ui::fade(), ..colour }
}

pub(crate) fn words<'a, M: 'a>(said: String, size: f32, colour: Color) -> Element<'a, M> {
    text(said).size(size).font(theme::SANS).color(fa(colour)).into()
}

pub(crate) fn strong<'a, M: 'a>(said: String, size: f32, colour: Color) -> Element<'a, M> {
    text(said).size(size).font(theme::SANS_SEMI).color(fa(colour)).into()
}

pub(crate) fn bold<'a, M: 'a>(said: String, size: f32, colour: Color) -> Element<'a, M> {
    text(said).size(size).font(theme::SANS_SEMI).color(fa(colour)).into()
}

const FACES: [Color; 8] = [color!(0x4f72c4), color!(0x2f8a8a), color!(0xa04878), color!(0xb0682c), color!(0x7a5ac8), color!(0x4a8a3a), color!(0x8a6a2a), color!(0xc0504a)];
pub(crate) const ROW: Color = theme::workspace::ITEM;
pub(crate) const OUTLINE: Color = Color { a: 0.45, ..FAINT };

fn face_colour(name: &str) -> Color {
    let sum = name.bytes().fold(2_166_136_261u32, |acc, byte| (acc ^ byte as u32).wrapping_mul(16_777_619));
    FACES[(sum % FACES.len() as u32) as usize]
}

pub(crate) fn person<'a, M: 'a>(name: &str, side: f32) -> Element<'a, M> {
    face(name, side, 0.0)
}

pub(crate) fn player_face<'a, M: 'a>(name: &str, osu_id: Option<i64>, side: f32) -> Element<'a, M> {
    match osu_id.and_then(crate::mapper_faces::of_player) {
        Some(handle) => iced::widget::image(crate::crops::circle(&handle)).content_fit(iced::ContentFit::Cover).width(side).height(side).opacity(ui::fade()).into(),
        None => person(name, side),
    }
}

pub(crate) fn mapper_face<'a, M: 'a>(name: &str, beatmap: i64, side: f32) -> Element<'a, M> {
    match crate::mapper_faces::of(beatmap) {
        Some(handle) => iced::widget::image(crate::crops::circle(&handle)).content_fit(iced::ContentFit::Cover).width(side).height(side).opacity(ui::fade()).into(),
        None => face(name, side, 0.0),
    }
}

struct FaceDisc {
    letter: String,
    fill: Color,
    edge: Color,
    ring: f32,
    ink: Color,
}

impl<M> iced::widget::canvas::Program<M> for FaceDisc {
    type State = ();

    fn draw(&self, _: &(), renderer: &iced::Renderer, _: &iced::Theme, bounds: iced::Rectangle, _: iced::mouse::Cursor) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke, Text};
        let mut frame = Frame::new(renderer, bounds.size());
        let side = bounds.width.min(bounds.height);
        let centre = iced::Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let outer = (side / 2.0 - 0.5).max(1.0);
        let fill_r = (outer - self.ring).max(1.0);
        frame.fill(&Path::circle(centre, fill_r), self.fill);
        if self.ring > 0.0 {
            let stroke_r = (outer - self.ring / 2.0).max(1.0);
            frame.stroke(&Path::circle(centre, stroke_r), Stroke::default().with_color(self.edge).with_width(self.ring));
        }
        if !self.letter.is_empty() {
            frame.fill_text(Text {
                content: self.letter.clone(),
                position: centre,
                color: self.ink,
                size: (side * 0.42).into(),
                font: theme::SANS_SEMI,
                align_x: iced::alignment::Horizontal::Center.into(),
                align_y: iced::alignment::Vertical::Center,
                ..Text::default()
            });
        }
        vec![frame.into_geometry()]
    }
}

fn face<'a, M: 'a>(name: &str, side: f32, ring: f32) -> Element<'a, M> {
    iced::widget::Canvas::new(FaceDisc {
        letter: initial(name),
        fill: fa(face_colour(name)),
        edge: fa(theme::GROUND),
        ring,
        ink: fa(Color::WHITE),
    })
    .width(side)
    .height(side)
    .into()
}

pub(crate) fn slab_faded() -> impl Fn(&iced::Theme) -> container::Style + 'static {
    ui::box_faded(theme::workspace::panel)
}

pub(crate) fn strip<'a>(parts: Vec<Element<'a, Message>>, lit: Option<Color>) -> Element<'a, Message> {
    let line = row(parts).spacing(18).align_y(Alignment::Center);
    let base = slab_faded();
    let lit = lit.map(|colour| fa(Color { a: 0.6, ..colour }));
    container(line)
        .padding(Padding { top: 16.0, right: 20.0, bottom: 16.0, left: 20.0 })
        .max_width(640.0)
        .style(move |theme| {
            let mut style = base(theme);
            if let Some(colour) = lit {
                style.border = iced::Border { color: colour, width: 1.5, radius: 16.0.into() };
            }
            style
        })
        .into()
}

pub(crate) fn outlined<'a, M: Clone + 'a>(inside: Element<'a, M>, on: Option<M>) -> Element<'a, M> {
    outlined_wide(container(inside).center_y(theme::CONTROL_HEIGHT - 2.0).into(), on)
}

pub(crate) fn outlined_wide<'a, M: Clone + 'a>(inside: Element<'a, M>, on: Option<M>) -> Element<'a, M> {
    let (item_fill, hover_fill) = (fa(theme::workspace::ITEM), fa(theme::workspace::HOVER));
    let made = crate::button::button(inside).padding([0, 12]).style(move |_, status| {
        let lit = matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
        iced::widget::button::Style {
            background: Some(iced::Background::Color(if lit { hover_fill } else { item_fill })),
            text_color: INK,
            border: iced::Border { radius: theme::CONTROL_RADIUS.into(), ..iced::Border::default() },
            ..iced::widget::button::Style::default()
        }
    });
    match on {
        Some(message) => made.on_press(message).into(),
        None => made.into(),
    }
}

fn find_button<'a>(w: &Words, on: Option<Message>) -> Element<'a, Message> {
    let inside = row![glyph(Icon::Swords, 17.0, Color::WHITE), strong(w.t("duels-find"), 15.0, Color::WHITE)].spacing(9).align_y(Alignment::Center);
    let made = crate::button::button(container(inside).center_y(44.0)).padding([0, 22]).style(ui::button_faded(theme::primary));
    match on {
        Some(message) => made.on_press(message).into(),
        None => made.into(),
    }
}

fn client_toggle<'a>(w: &Words, state: &State) -> Element<'a, Message> {
    let k = ui::fade();
    let idle = state.stage() == Stage::Idle && !state.acting;
    let active = match state.client {
        crate::duels::Client::Stable => 0,
        crate::duels::Client::Lazer => 1,
    };
    let make = |client: crate::duels::Client, label: &'static str, supported: bool| -> Element<'a, Message> {
        let on = state.client == client;
        let press = (idle && supported).then_some(Message::SelectClient(client));
        let ink = if on { INK } else if supported { MUTED } else { FAINT };
        let btn = crate::button::button(
            text(label).font(theme::SANS_SEMI).size(12.5).wrapping(iced::widget::text::Wrapping::None),
        )
        .padding([5, 12])
        .style(ui::button_faded(move |_, status| {
            let lit = supported && idle && matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
            iced::widget::button::Style {
                background: (!on && lit).then_some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.05))),
                text_color: if lit { INK } else { ink },
                border: iced::Border { radius: 8.0.into(), ..iced::Border::default() },
                ..iced::widget::button::Style::default()
            }
        }))
        .on_press_maybe(press);
        if supported { btn.into() } else { ui::tip(btn, w.t("duels-lazer-unavailable")) }
    };
    let line = row![
        make(crate::duels::Client::Stable, "osu!stable", true),
        make(crate::duels::Client::Lazer, "osu!lazer", state.lazer_supported),
    ]
    .spacing(2)
    .align_y(Alignment::Center);
    let pill = ui::Pill {
        fill: theme::accent_alpha(0.22),
        edge: theme::accent_alpha(0.52),
        radius: 8.0,
        underline: None,
    };
    container(ui::sliding(line, active, pill))
        .padding(3)
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.34 * k))),
            border: crate::theme::edge(Color::from_rgba(1.0, 1.0, 1.0, 0.07 * k), 1.0, 11.0),
            ..container::Style::default()
        })
        .into()
}

fn action<'a>(w: &Words, state: &State, now: i64) -> Element<'a, Message> {
    let busy = state.acting;
    match state.stage() {
        Stage::Idle => find_button(w, (!busy).then_some(Message::Search)),
        Stage::Searching => {
            let since = state.searching.map_or(0, |at| (now - at).max(0));
            strip(vec![
                bold(clock(since), 28.0, INK),
                column![strong(w.t("duels-searching"), 17.0, INK), words(w.t("duels-searching-range"), 14.0, FAINT)].spacing(3).width(Length::Fill).into(),
                outlined(strong(w.t("duels-cancel"), theme::BODY, INK), (!busy).then_some(Message::Cancel)),
            ], None)
        }
        Stage::Offer | Stage::Challenged | Stage::Waiting | Stage::Challenging | Stage::Busy => {
            let duel = state.current().expect("a current duel");
            let them = state.opponent(duel);
            let name = them.and_then(|person| person.name.clone()).unwrap_or_default();
            let left = seconds_left(duel, now);
            let stage = state.stage();
            let (heading, note) = match stage {
                Stage::Offer => (name.clone(), w.t("duels-offer")),
                Stage::Waiting => (w.with("duels-waiting-for", &[("name", name.clone())]), w.t("duels-waiting-note")),
                Stage::Challenged => (w.with("duels-challenged-by", &[("name", name.clone())]), w.t("duels-friendly")),
                Stage::Challenging => (w.with("duels-challenge-sent", &[("name", name.clone())]), w.t("duels-friendly")),
                _ => (w.with("duels-busy", &[("name", name.clone())]), format!("{}:{}", duel.wins.a, duel.wins.b)),
            };
            let note_row: Element<'a, Message> = if stage != Stage::Busy {
                let pill_fill = fa(Color::from_rgba(1.0, 1.0, 1.0, 0.06));
                let client_badge = container(strong(client_name(duel.client).to_owned(), 11.5, MUTED))
                    .padding([2, 7])
                    .style(move |_| container::Style {
                        background: Some(iced::Background::Color(pill_fill)),
                        border: iced::Border { radius: 6.0.into(), ..iced::Border::default() },
                        ..container::Style::default()
                    });
                row![words(note, 14.0, FAINT), client_badge].spacing(8).align_y(Alignment::Center).into()
            } else {
                words(note, 14.0, FAINT)
            };
            let mut parts: Vec<Element<'a, Message>> = vec![
                player_face(&name, them.map(|person| person.osu_user_id), 48.0),
                column![strong(heading, 18.0, INK), note_row].spacing(4).width(Length::Fill).into(),
            ];
            if let Some(seconds) = left.filter(|_| stage != Stage::Busy) {
                parts.push(bold(clock(seconds), 22.0, CLOCK));
            }
            match stage {
                Stage::Offer | Stage::Challenged => {
                    parts.push(outlined(strong(w.t("duels-decline"), theme::BODY, INK), (!busy).then(|| Message::Answer(duel.id.clone(), duel.version, false))));
                    parts.push(ui::primary(w.t("duels-accept"), (!busy).then(|| Message::Answer(duel.id.clone(), duel.version, true))));
                }
                Stage::Busy => parts.push(ui::primary(w.t("duels-return"), (!busy).then(|| Message::Resume(duel.id.clone())))),
                _ => {}
            }
            let lit = matches!(stage, Stage::Offer | Stage::Challenged).then_some(theme::ACCENT);
            strip(parts, lit)
        }
    }
}

pub(crate) fn client_name(client: crate::duels::Client) -> &'static str {
    match client { crate::duels::Client::Stable => "osu!stable", crate::duels::Client::Lazer => "osu!lazer" }
}

pub(crate) fn tally<'a>(value: u32, label: String, colour: Color) -> Element<'a, Message> {
    column![bold(value.to_string(), 28.0, colour), words(label, 14.0, FAINT)].spacing(2).into()
}

pub(crate) fn standing<'a>(w: &Words, me: Option<&Me>, toggle: Element<'a, Message>) -> Element<'a, Message> {
    let top_row = |lead: Element<'a, Message>| -> Element<'a, Message> {
        row![lead, Space::new().width(Length::Fill), toggle].spacing(12).align_y(Alignment::Center).into()
    };
    let Some(me) = me else {
        return column![top_row(words(w.t("duels-rating"), 15.0, FAINT)), bold("…".to_owned(), 96.0, INK)].spacing(8).into();
    };
    let total = me.won + me.lost;
    let mut tallies = row![tally(me.won, w.t("duels-won"), WON), tally(me.lost, w.t("duels-lost"), LOST)].spacing(30);
    if total > 0 {
        let pct = ((me.won as f32 / total as f32) * 100.0).round() as u32;
        tallies = tallies.push(column![
            bold(format!("{pct}%"), 28.0, if pct >= 50 { INK } else { MUTED }),
            words(w.t("duels-winrate"), 14.0, FAINT),
        ].spacing(2));
    }
    if me.rating.calibrating {
        let filled = me.rating.played.min(me.rating.needed.max(1));
        let marks = (0..me.rating.needed.max(1)).map(|at| {
            let fill = fa(if at < filled { theme::ACCENT } else { ROW });
            container(Space::new().width(Length::Fill).height(10))
                .style(move |_| container::Style { background: Some(iced::Background::Color(fill)), border: iced::Border { radius: 5.0.into(), ..iced::Border::default() }, ..container::Style::default() })
                .width(Length::Fill)
                .into()
        });
        let line = row(marks.collect::<Vec<Element<'a, Message>>>()).spacing(6);
        return column![
            top_row(ui::told(words(w.t("duels-calibration"), 15.0, FAINT), w.t("duels-calibration-note"), 15.0)),
            row![bold(filled.to_string(), 96.0, INK), container(strong(w.with("duels-calibration-out-of", &[("needed", me.rating.needed.to_string())]), 24.0, MUTED)).padding(Padding { bottom: ui::baseline_lift(96.0, 24.0), ..Padding::ZERO })].spacing(16).align_y(Alignment::End),
            line,
        ].spacing(14).into();
    }
    let rating = me.rating.rating.map(|value| w.lang().group(value.max(0) as u64)).unwrap_or_default();
    let spread = me.rating.rd.map(|rd| format!("± {rd}")).unwrap_or_default();
    column![
        top_row(words(w.t("duels-rating"), 15.0, FAINT)),
        row![bold(rating, 96.0, INK), container(strong(spread, 24.0, MUTED)).padding(Padding { bottom: ui::baseline_lift(96.0, 24.0), ..Padding::ZERO })].spacing(16).align_y(Alignment::End),
        tallies,
    ].spacing(14).into()
}

fn seats(duel: &Running) -> Vec<(String, Option<String>)> {
    duel.players.iter().map(|seat| (seat.name.clone().unwrap_or_default(), seat.side.clone())).collect()
}

pub(crate) fn names<'a>(w: &Words, duel: &Running, size: f32) -> Element<'a, Message> {
    let people = seats(duel);
    let mut line = row![].spacing(5).align_y(Alignment::Center);
    for (at, (name, _)) in people.iter().enumerate() {
        if at > 0 {
            line = line.push(words(w.t("duels-and"), size - 1.0, FAINT));
        }
        line = line.push(player_face(name, duel.players[at].osu_id, size + 8.0));
        line = line.push(strong(name.clone(), size, archive::player_colour(&duel.players[at])));
    }
    line.into()
}

fn ago(w: &Words, seconds: Option<i64>) -> String {
    match seconds {
        Some(seconds) if seconds < 120 => w.t("duels-just-now"),
        Some(seconds) if seconds < 3600 => w.with("duels-minutes-ago", &[("count", (seconds / 60).to_string())]),
        Some(seconds) => w.with("duels-hours-ago", &[("count", (seconds / 3600).to_string())]),
        None => String::new(),
    }
}

fn running_panel<'a>(w: &Words, state: &State) -> Element<'a, Message> {
    let live = &state.live;
    let mut list = column![strong(w.t("duels-running"), 17.0, INK)].spacing(12);
    if live.running.is_empty() {
        list = list.push(ui::states::empty_notice(
            Icon::Eye,
            w.t("duels-quiet"),
            w.t("duels-quiet-note"),
            None,
            14,
        ));
    } else {
        let mut rows = column![].spacing(6);
        for duel in &live.running {
            let active = state.watching.as_ref().is_some_and(|held| held.id == duel.id);
            let note = duel.title.clone().filter(|title| !title.is_empty()).or_else(|| duel.slot.clone()).unwrap_or_else(|| w.t("duels-drafting"));
            let eye_ink = if active { theme::ACCENT } else { FAINT };
            let viewers = row![glyph(Icon::Eye, 13.0, eye_ink), words(duel.watching.to_string(), 12.5, eye_ink)].spacing(4).align_y(Alignment::Center);
            let inside = row![
                column![names(w, duel, 14.0), ui::marquee(vec![ui::piece(note, theme::SANS, 12.0, FAINT)])].spacing(2).width(Length::Fill),
                bold(format!("{}:{}", duel.wins.a, duel.wins.b), 15.0, INK),
                viewers,
            ].spacing(10).align_y(Alignment::Center);
            let row_fill = fa(ROW);
            let active_edge = fa(Color { a: 0.45, ..theme::ACCENT });
            rows = rows.push(
                crate::button::button(container(inside).padding([7, 10]).width(Length::Fill))
                    .padding(0)
                    .width(Length::Fill)
                    .style(move |_, status| {
                        let lit = matches!(status, iced::widget::button::Status::Hovered | iced::widget::button::Status::Pressed);
                        iced::widget::button::Style {
                            background: Some(iced::Background::Color(if active || lit { row_fill } else { Color::TRANSPARENT })),
                            text_color: INK,
                            border: iced::Border { color: if active { active_edge } else { Color::TRANSPARENT }, width: if active { 1.0 } else { 0.0 }, radius: 10.0.into() },
                            ..iced::widget::button::Style::default()
                        }
                    })
                    .on_press(if active { Message::Unwatch } else { Message::Watch(duel.id.clone()) }),
            );
        }
        list = list.push(scrollable(rows).direction(ui::hidden_bar()));
    }
    container(list).padding(22.0).width(Length::Fill).style(slab_faded()).into()
}

fn finished_panel<'a>(w: &Words, state: &State) -> Element<'a, Message> {
    let live = &state.live;
    let header = row![
        strong(w.t("duels-finished"), 17.0, INK),
        Space::new().width(Length::Fill),
        ui::small_button(w.t("duels-history"), Message::Archive(archive::Message::Open)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let mut list = column![header].spacing(12);
    if live.finished.is_empty() {
        list = list.push(ui::states::Notice::Empty(Icon::Swords).line(w.t("duels-finished-none"), 1.));
    } else {
        let mut rows = column![].spacing(6);
        for duel in live.finished.iter().take(6) {
            rows = rows.push(archive::match_row(w, duel, ago(w, duel.seconds_ago)));
        }
        list = list.push(scrollable(rows).direction(ui::hidden_bar()));
    }
    container(list).padding(22.0).width(Length::Fill).style(slab_faded()).into()
}

fn my_recent_panel<'a>(w: &Words, state: &State) -> Option<Element<'a, Message>> {
    let me = state.player?;
    let mine: Vec<&Running> = state.live.finished.iter().filter(|duel| duel.players.iter().any(|p| p.player == me)).take(4).collect();
    if mine.is_empty() {
        return None;
    }
    let header = row![
        strong(w.t("duels-my-recent"), 16.5, INK),
        Space::new().width(Length::Fill),
        ui::small_button(w.t("duels-history"), Message::Archive(archive::Message::Open)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);
    let mut rows = column![].spacing(6);
    for duel in mine {
        let them = duel.players.iter().find(|p| p.player != me);
        let opp_name = them.and_then(|p| p.name.clone()).unwrap_or_default();
        let my_side_a = duel.players.iter().find(|p| p.player == me).and_then(|p| p.side.as_deref()) == Some("A");
        let (my_w, their_w) = if my_side_a { (duel.wins.a, duel.wins.b) } else { (duel.wins.b, duel.wins.a) };
        let won = duel.winner == Some(me) || (duel.winner.is_none() && my_w > their_w);
        let lost = (duel.winner.is_some() && duel.winner != Some(me)) || (duel.winner.is_none() && their_w > my_w);
        let (badge_text, badge_colour) = if won {
            (w.t("duels-badge-win"), WON)
        } else if lost {
            (w.t("duels-badge-loss"), LOST)
        } else {
            ("—".to_owned(), FAINT)
        };
        let badge_fill = fa(Color { a: 0.16, ..badge_colour });
        let badge = container(strong(badge_text, 12.0, badge_colour))
            .center_x(28.0)
            .center_y(24.0)
            .style(move |_| container::Style {
                background: Some(iced::Background::Color(badge_fill)),
                border: iced::Border { radius: 6.0.into(), ..iced::Border::default() },
                ..container::Style::default()
            });
        let inside = row![
            badge,
            player_face(&opp_name, them.and_then(|p| p.osu_id), 26.0),
            container(strong(opp_name, 14.0, INK)).width(Length::Fill).clip(true),
            bold(format!("{my_w} : {their_w}"), 15.0, if won { WON } else if lost { LOST } else { INK }),
            words(ago(w, duel.seconds_ago), 12.0, FAINT),
        ]
        .spacing(10)
        .align_y(Alignment::Center);
        rows = rows.push(
            crate::button::button(container(inside).padding([6, 10]).width(Length::Fill))
                .style(ui::button_faded(theme::quiet))
                .padding(0)
                .width(Length::Fill)
                .on_press(Message::Archive(archive::Message::Select((*duel).clone()))),
        );
    }
    Some(container(column![header, rows].spacing(10)).padding(20.0).width(Length::Fill).style(slab_faded()).into())
}

fn live_panels<'a>(w: &Words, state: &State) -> Element<'a, Message> {
    column![running_panel(w, state), finished_panel(w, state)].spacing(16).width(Length::Fill).into()
}

pub fn view<'a>(state: &State, w: &Words, now: i64, wide: f32) -> Element<'a, Message> {
    let now = state.server_now(now);
    let grown = home_scale(wide);
    let archive_scale = grown * 0.94;
    match state.mode() {
        Mode::Archive => {
            if let Some(history) = state.archive.view(state, w, now, (wide / archive_scale - 80.).max(1.)) {
                let frame = container(history).padding(Padding { top: 6., right: 40., bottom: 22., left: 40. })
                    .center_x(Length::Fill).height(Length::Fill);
                return ui::scaled(frame, archive_scale).into();
            }
        }
        Mode::Active(duel) => {
            return crate::duel_view::view(state, duel, w, now, wide);
        }
        Mode::Watching(running) => {
            let pad = 24.0;
            let full = (wide + 80.0 - pad * 2.0).max(1.0);
            let stage = scrollable(crate::duel_watch::view(state, running, w, full))
                .direction(ui::hidden_bar())
                .width(Length::Fill)
                .height(Length::Fill);
            return container(stage)
                .padding(Padding { top: 6.0, right: pad, bottom: 20.0, left: pad })
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }
        Mode::Lobby => {}
    }
    let wide = wide / grown;
    let hero = container(column![standing(w, state.me.as_ref(), client_toggle(w, state)), action(w, state, now)].spacing(24)).padding(28).width(Length::Fill).style(slab_faded());
    let mut left = column![hero].spacing(16).width(Length::Fill);
    if let Some(recent) = my_recent_panel(w, state) {
        left = left.push(recent);
    }
    if let Some(why) = state.failed.as_ref().or(state.roles_failed.as_ref()) {
        let retry = (state.failed.is_some() && !state.loading)
            .then(|| ui::states::action(w.t("community-retry"), Message::Again));
        left = left.push(ui::states::Notice::Error.view(
            w.with("duels-failed", &[("reason", why.clone())]), None, retry,
        ));
    }
    let content_width = (wide - 80.0).clamp(1.0, PAGE_WIDTH);
    let stacked = content_width < 820.0;
    let directory = live_panels(w, state);
    let body: Element<'a, Message> = if stacked {
        scrollable(column![left, directory].spacing(16)).direction(ui::hidden_bar()).into()
    } else {
        row![scrollable(left).direction(ui::hidden_bar()).width(Length::Fill), scrollable(container(directory).width(LIVE_WIDTH)).direction(ui::hidden_bar()).width(LIVE_WIDTH).height(Length::Fill)].spacing(24).height(Length::Fill).into()
    };
    let page = container(body).width(Length::Fill).max_width(PAGE_WIDTH);
    let home = container(page).padding(Padding { top: 6.0, right: 40.0, bottom: 28.0, left: 40.0 }).center_x(Length::Fill).height(Length::Fill);
    ui::scaled(home, grown).into()
}

const HOME_WIDE: f32 = PAGE_WIDTH + 80.0;
const HOME_GROWTH: f32 = 1.3;

fn home_scale(wide: f32) -> f32 {
    (wide / HOME_WIDE).clamp(1.0, HOME_GROWTH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duels::{Deadline, Participant};

    fn duel(state: &str, actions: &[&str]) -> Duel {
        Duel {
            id: "d".into(),
            state: state.into(),
            version: 3,
            participants: vec![Participant { player: 1, name: Some("NaumRedlo".into()), ..Participant::default() },
                               Participant { player: 2, name: Some("ssnowy".into()), ..Participant::default() }],
            actions: actions.iter().map(|action| (*action).to_owned()).collect(),
            deadlines: vec![Deadline { kind: "pair_confirm".into(), at: Some("2026-10-23T12:00:30Z".into()) }],
            ..Duel::default()
        }
    }

    #[test]
    fn a_match_runs_from_acceptance_until_its_result() {
        let mut state = State::default();
        assert_eq!(state.running(), None);
        state.mine = vec![duel("MATCH_OFFERED", &["accept"])];
        assert_eq!(state.running(), None, "an offer is not a match yet");
        state.mine = vec![duel("DRAFTING", &[])];
        assert_eq!(state.running().as_deref(), Some("d"));
        state.mine.clear();
        state.duel = Some(duel("PLAYING", &[]));
        assert_eq!(state.running().as_deref(), Some("d"), "an opened duel in play counts after a restart too");
        state.duel = Some(duel("COMPLETED", &[]));
        assert_eq!(state.running(), None);
    }

    #[test]
    fn server_identity_wins_over_an_old_local_account_and_does_not_guess_an_opponent() {
        let mut state = State::default();
        let mut incoming = duel("INVITED", &["accept", "decline"]);
        assert!(state.opponent(&incoming).is_none());
        incoming.viewer = Some(2);
        state.player = Some(1);
        state.update(Message::Read(Ok(incoming.clone())), 100);
        assert_eq!(state.player, Some(2));
        assert_eq!(state.opponent(&incoming).map(|p| p.player), Some(1));
        state.me = Some(Me { player: Some(2), ..Me::default() });
        state.open(Some(1));
        assert_eq!(state.player, Some(2));
    }

    #[test]
    fn a_change_the_server_tells_during_a_load_is_loaded_again_and_never_lost() {
        let snapshot = || Snapshot::default();
        let mut state = State::default();
        assert_eq!(state.update(Message::Changed, 0), vec![Effect::Load]);
        assert!(state.update(Message::Changed, 0).is_empty(), "one load at a time");
        assert_eq!(state.update(Message::Loaded(Ok(snapshot())), 0), vec![Effect::Load], "the change that came meanwhile is asked for");
        assert!(state.loading && !state.behind);
        assert!(state.update(Message::Loaded(Ok(snapshot())), 0).is_empty());
        assert!(!state.loading);
        state.update(Message::Changed, 0);
        state.update(Message::Changed, 0);
        assert!(state.update(Message::Loaded(Err("offline".into())), 0).is_empty(), "a failed load is not repeated in a loop");
        assert!(!state.behind);
        state.duel = Some(duel("DRAFTING", &[]));
        assert_eq!(state.update(Message::Changed, 0), vec![Effect::Read("d".into())], "an open duel is the one read again");
    }

    #[test]
    fn an_event_heard_during_a_read_is_read_again_and_a_reconnect_rereads_everything() {
        let mut state = State { duel: Some(duel("DRAFTING", &[])), ..State::default() };
        let event = || Message::Heard(crate::duels::Heard::Event { duel: "d".into(), sequence: 4, event: "state".into(), payload: serde_json::Value::Null, version: 4 });
        assert_eq!(state.update(event(), 100), vec![Effect::Read("d".into())]);
        assert!(state.update(event(), 100).is_empty(), "one read at a time");
        assert!(state.stale);
        let effects = state.update(Message::Read(Ok(duel("DRAFTING", &[]))), 100);
        assert!(effects.contains(&Effect::Read("d".into())), "the event that came during the read is not lost: {effects:?}");
        assert!(!state.stale && state.reading);
        state.update(Message::Read(Ok(duel("DRAFTING", &[]))), 100);
        assert!(!state.reading);
        let effects = state.update(Message::Heard(crate::duels::Heard::Connected), 100);
        assert!(effects.contains(&Effect::Read("d".into())) && effects.contains(&Effect::Load), "a reconnect catches up: {effects:?}");
    }

    #[test]
    fn display_clock_ignores_housekeeping_and_playing_deadlines() {
        let at = 1_792_756_800;
        let mut duel = duel("WAITING_READY", &[]);
        assert!(display_seconds_left(&duel, at).is_some());
        duel.deadlines[0].kind = "room_linger".into();
        assert_eq!(display_seconds_left(&duel, at), None);
        duel.deadlines[0].kind = "playing".into();
        assert_eq!(display_seconds_left(&duel, at), None);
        duel.deadlines[0].kind = "draft".into();
        duel.state = "PLAYING".into();
        assert_eq!(display_seconds_left(&duel, at), None);
    }

    #[test]
    fn timers_follow_the_server_clock_without_flickering_between_seconds() {
        let mut state = State::default();
        state.set_clock(1_000_000 + 3_400, 1_000_000);
        assert_eq!(state.server_now(100), 103);
        for jitter in [3_550, 3_450, 3_600, 3_380] {
            state.set_clock(2_000_000 + jitter, 2_000_000);
            assert_eq!(state.clock_offset, 3, "a few hundred milliseconds never move the clock");
        }
        for _ in 0..12 {
            state.set_clock(3_000_000 - 2_000, 3_000_000);
        }
        assert_eq!(state.server_now(100), 98, "a real change of the offset is followed");
        let left = seconds_left(&duel("WAITING_READY", &[]), State::default().server_now(1_792_756_825));
        assert_eq!(left, Some(5));
    }

    #[test]
    fn lazer_room_link_is_sent_as_an_external_room_action() {
        let mut state = State::default();
        state.duel = Some(duel("WAITING_ROOM", &["external_room"]));
        assert!(state.update(Message::SubmitRoom, 100).is_empty());
        state.update(Message::RoomLink(" https://osu.ppy.sh/multiplayer/rooms/123 ".into()), 100);
        assert_eq!(state.update(Message::SubmitRoom, 100), vec![Effect::Act("d".into(), "external-room", serde_json::json!({"match": "https://osu.ppy.sh/multiplayer/rooms/123"}), Some(3))]);
    }

    #[test]
    fn older_servers_only_allow_stable() {
        let mine: crate::duels::Mine = serde_json::from_str(r#"{"duels":[],"queue":null}"#).unwrap();
        assert!(!mine.supported_clients.contains(&crate::duels::Client::Lazer));
        let mut state = State::default();
        state.update(Message::SelectClient(crate::duels::Client::Lazer), 100);
        assert_eq!(state.update(Message::Search, 100), vec![Effect::Queue(true, crate::duels::Client::Stable)]);
        state.acting = false;
        assert_eq!(state.update(Message::Challenge(42), 100), vec![Effect::Invite(42, crate::duels::Client::Stable)]);
    }

    #[test]
    fn invitations_use_selected_client_and_room_opens_by_id() {
        let mut state = State { lazer_supported: true, ..Default::default() };
        state.update(Message::SelectClient(crate::duels::Client::Lazer), 100);
        assert_eq!(state.update(Message::Challenge(42), 100), vec![Effect::Invite(42, crate::duels::Client::Lazer)]);
        assert_eq!(state.update(Message::OpenRoom(crate::duels::Client::Lazer, 123), 100), vec![Effect::OpenRoom(crate::duels::Client::Lazer, 123)]);
        assert!(state.update(Message::OpenRoom(crate::duels::Client::Stable, 0), 100).is_empty());
        assert_eq!(state.update(Message::OpenMap(5386827), 100), vec![Effect::OpenMap(5386827)]);
        assert!(state.update(Message::OpenMap(0), 100).is_empty());
    }

    #[test]
    fn selected_client_is_sent_and_restored_from_queue() {
        use crate::duels::Client;
        let mut state = State { lazer_supported: true, ..Default::default() };
        state.update(Message::SelectClient(Client::Lazer), 100);
        assert_eq!(state.update(Message::Search, 100), vec![Effect::Queue(true, Client::Lazer)]);
        state.update(Message::Queued(Ok(Some(crate::duels::Queue { since: "1970-01-01T00:01:40Z".into(), status: "waiting".into(), client: Client::Lazer, server_clock: None }))), 100);
        state.update(Message::SelectClient(Client::Stable), 101);
        assert_eq!(state.client, Client::Lazer);
        assert_eq!(state.update(Message::Cancel, 101), vec![Effect::Queue(false, Client::Lazer)]);
    }

    #[test]
    fn queue_timer_handles_skewed_pc_clock() {
        let mut state = State::default();
        // Server time is 100s; PC clock is 5 minutes ahead (400s).
        let queue = crate::duels::Queue {
            since: "1970-01-01T00:01:40Z".into(),
            status: "waiting".into(),
            client: crate::duels::Client::Stable,
            server_clock: Some((100_000, 400_000)),
        };
        state.update(Message::Queued(Ok(Some(queue))), 400);
        assert_eq!(state.clock_offset, -300);
        assert_eq!(state.server_now(400) - state.searching.unwrap(), 0);
        assert_eq!(state.server_now(415) - state.searching.unwrap(), 15);
        assert_eq!(state.searching_local(), Some(400));

        // PC clock jumps to 5 minutes behind server (server 200s, local -100s -> 1000s vs 700s).
        state.update(
            Message::Loaded(Ok(Snapshot {
                queue: Some(crate::duels::Queue { since: "1970-01-01T00:16:30Z".into(), status: "waiting".into(), ..Default::default() }),
                server_clock: Some((1_000_000, 700_000)),
                ..Default::default()
            })),
            700,
        );
        assert_eq!(state.clock_offset, 300);
        assert_eq!(state.server_now(700) - state.searching.unwrap(), 10);
        assert_eq!(state.searching_local(), Some(690));
    }

    #[test]
    fn server_queue_restores_search_after_an_offer_and_clears_it_after_cancellation() {
        let queue = crate::duels::Queue { since: "1970-01-01T00:01:40Z".into(), status: "waiting".into(), ..Default::default() };
        let snapshot = |queue| Snapshot { queue, ..Default::default() };
        let mut state = State::default();
        state.update(Message::Loaded(Ok(snapshot(Some(queue.clone())))), 130);
        assert_eq!(state.searching, Some(100));
        assert_eq!(state.stage(), Stage::Searching);
        assert!(state.update(Message::Search, 130).is_empty());
        state.update(Message::Loaded(Ok(snapshot(None))), 140);
        assert_eq!(state.stage(), Stage::Idle);
        assert_eq!(state.update(Message::Search, 140), vec![Effect::Queue(true, crate::duels::Client::Stable)]);
        state.update(Message::Loaded(Ok(snapshot(None))), 141);
        state.update(Message::Queued(Ok(Some(queue))), 142);
        assert_eq!(state.searching, Some(100), "retries retain the server's original queue time");
        state.update(Message::Queued(Ok(None)), 150);
        assert_eq!(state.stage(), Stage::Idle);
        assert_eq!(state.update(Message::Queued(Err("busy".into())), 160), vec![Effect::Load]);
    }

    #[test]
    fn the_stage_follows_the_current_duel_and_the_queue() {
        let mut state = State { player: Some(1), ..State::default() };
        assert_eq!(state.stage(), Stage::Idle);
        assert_eq!(state.update(Message::Search, 100), vec![Effect::Queue(true, crate::duels::Client::Stable)]);
        assert!(state.update(Message::Search, 100).is_empty());
        state.update(Message::Queued(Ok(Some(crate::duels::Queue { since: "1970-01-01T00:01:40Z".into(), status: "waiting".into(), ..Default::default() }))), 100);
        assert_eq!((state.stage(), state.searching), (Stage::Searching, Some(100)));
        state.mine = vec![duel("MATCH_OFFERED", &["accept", "decline"])];
        assert_eq!(state.stage(), Stage::Offer);
        assert_eq!(state.opponent(state.current().unwrap()).and_then(|p| p.name.clone()), Some("ssnowy".into()));
        state.mine = vec![duel("MATCH_OFFERED", &[])];
        assert_eq!(state.stage(), Stage::Waiting);
        state.mine = vec![duel("INVITED", &["accept", "decline"])];
        assert_eq!(state.stage(), Stage::Challenged);
        state.mine = vec![duel("DRAFTING", &["draft"])];
        assert_eq!(state.stage(), Stage::Busy);
        state.mine = vec![duel("COMPLETED", &[])];
        state.searching = None;
        assert_eq!(state.stage(), Stage::Idle);
    }

    #[test]
    fn permissions_load_even_when_duel_data_fails() {
        let mut state = State::default();
        state.update(Message::Loaded(Err("profile failed".into())), 0);
        state.update(Message::Roles(Ok(vec!["OWNER".into()])), 0);
        assert_eq!(state.roles, vec!["OWNER"]);
        assert_eq!(state.failed.as_deref(), Some("profile failed"));
        state.update(Message::Roles(Err("roles failed".into())), 0);
        assert_eq!(state.roles_failed.as_deref(), Some("roles failed"));
        state.update(Message::Roles(Ok(Vec::new())), 0);
        assert!(state.roles.is_empty() && state.roles_failed.is_none());
    }

    #[test]
    fn answering_reloads_and_failures_are_kept() {
        let mut state = State { player: Some(1), ..State::default() };
        assert_eq!(state.update(Message::Answer("d".into(), 3, true), 0), vec![Effect::Answer("d".into(), 3, true)]);
        assert_eq!(state.update(Message::Answered(Err("busy".into())), 0), vec![Effect::Load]);
        assert_eq!(state.failed.as_deref(), Some("busy"));
        state.update(Message::Loaded(Err("offline".into())), 0);
        assert!(!state.loading && state.failed.as_deref() == Some("offline"));
    }

    #[test]
    fn duel_art_follows_the_pool_and_late_images_do_not_repopulate_a_closed_match() {
        use crate::duels::{Entry, Meeting, PoolView, Record};
        let game = |id: &str, sets: [i64; 2], banner: &str| {
            let mut game = duel("COMPLETED", &[]);
            game.id = id.into();
            game.pool = Some(PoolView {
                entries: sets.into_iter().map(|set| Entry { beatmapset_id: Some(set), ..Default::default() }).collect(),
                ..Default::default()
            });
            let mut meeting = Meeting::default();
            meeting.players.insert("A".into(), Record { cover: Some(banner.into()), ..Default::default() });
            game.meeting = Some(meeting);
            game
        };
        let art = iced::widget::image::Handle::from_rgba(1, 1, vec![255; 4]);
        let mut state = State::default();
        state.update(Message::Read(Ok(game("one", [1, 2], "a"))), 0);
        state.update(Message::Cover(1, Some(art.clone())), 0);
        state.update(Message::Cover(2, Some(art.clone())), 0);
        state.update(Message::Banner("a".into(), Some(art.clone())), 0);
        let second = game("two", [2, 3], "b");
        let effects = state.update(Message::Read(Ok(second.clone())), 0);
        assert!(effects.contains(&Effect::Cover(3)) && !effects.contains(&Effect::Cover(2)));
        assert!(effects.contains(&Effect::Banner("b".into())));
        assert_eq!(state.covers.len(), 1);
        assert_eq!(state.covers[&2].id(), art.id());
        assert!(state.banners.is_empty());
        state.update(Message::Close, 0);
        state.update(Message::Read(Ok(second)), 0);
        state.update(Message::Banner("b".into(), Some(art.clone())), 0);
        state.update(Message::Cover(3, Some(art)), 0);
        assert!(state.covers.is_empty() && state.asked.is_empty());
        assert!(state.banners.is_empty() && state.banners_asked.is_empty());
    }

    #[test]
    fn a_running_duel_is_followed_linked_read_acknowledged_and_closed() {
        use crate::duels::{Entry, PoolView};
        let mut state = State { player: Some(1), ..State::default() };
        let snapshot = |mine: Vec<Duel>, notices: Vec<crate::duels::Notice>| Snapshot { mine, notices, ..Default::default() };
        let effects = state.update(Message::Loaded(Ok(snapshot(vec![duel("PREPARING", &[])], Vec::new()))), 0);
        assert_eq!(effects, vec![Effect::Link(true), Effect::Read("d".into())]);
        let mut full = duel("PREPARING", &["pool_ack"]);
        full.pool = Some(PoolView { manifest: "m1".into(), entries: vec![Entry { slot: "NM1".into(), beatmap_id: 5, beatmapset_id: Some(50), ..Entry::default() }] });
        let effects = state.update(Message::Read(Ok(full.clone())), 0);
        assert!(effects.contains(&Effect::Cover(50)));
        assert!(effects.contains(&Effect::Act("d".into(), "pool-ack", serde_json::json!({ "manifest_hash": "m1" }), Some(3))));
        let again = state.update(Message::Read(Ok(full)), 0);
        assert!(!again.iter().any(|effect| matches!(effect, Effect::Cover(_) | Effect::Act(..))));
        assert_eq!(phase_of("DRAFTING"), Phase::Draft);
        let mut done = duel("COMPLETED", &["bonus"]);
        done.id = "d".into();
        let effects = state.update(Message::Read(Ok(done)), 0);
        assert!(effects.contains(&Effect::Link(false)) && state.shown().is_some());
        assert_eq!(state.update(Message::Close, 0), vec![Effect::Link(false), Effect::Load]);
        assert!(state.shown().is_none());
    }

    #[test]
    fn looking_at_a_finished_duel_keeps_the_link_of_the_one_being_played() {
        let mut state = State { player: Some(1), ..State::default() };
        let mut playing = duel("PLAYING", &[]);
        playing.id = "live".into();
        let mut old = duel("COMPLETED", &[]);
        old.id = "old".into();
        let effects = state.update(Message::Loaded(Ok(Snapshot { mine: vec![old.clone(), playing.clone()], ..Default::default() })), 0);
        assert!(effects.contains(&Effect::Link(true)), "the played duel is picked over the finished one: {effects:?}");
        state.reading = false;
        let effects = state.update(Message::Read(Ok(old)), 0);
        assert!(!effects.contains(&Effect::Link(false)) && state.linked);
        assert_eq!(state.update(Message::Close, 0), vec![Effect::Load]);
        assert!(state.linked);
    }

    #[test]
    fn spectators_follow_map_changes_and_leave_when_the_duel_ends() {
        let mut state = State::default();
        let mut game = Running { id: "watched".into(), state: "PLAYING".into(), beatmap_id: Some(11), ..Default::default() };
        state.update(Message::Spectate(game.clone()), 0);
        state.heard_states.insert(1, serde_json::json!({"score": 200}));
        game.beatmap_id = Some(12);
        let snapshot = |running| Message::Loaded(Ok(Snapshot { live: Live { running, ..Default::default() }, ..Default::default() }));
        assert!(state.update(snapshot(vec![game]), 0).contains(&Effect::Stage(12)));
        assert!(state.heard_states.is_empty());
        assert_eq!(state.watching.as_ref().unwrap().beatmap_id, Some(12));
        assert!(state.update(snapshot(vec![]), 0).contains(&Effect::Order(crate::duels::Order::Unwatch("watched".into()))));
        assert!(state.watching.is_none());
    }

    #[test]
    fn spectators_finish_draining_buffered_frames_before_map_change_or_leaving() {
        let mut state = State::default();
        let mut game = Running {
            id: "watched".into(),
            state: "PLAYING".into(),
            beatmap_id: Some(11),
            players: vec![crate::duels::Seat { player: 1, name: Some("A".into()), side: Some("A".into()), ..Default::default() }],
            ..Default::default()
        };
        state.update(Message::Spectate(game.clone()), 0);
        let now = std::time::Instant::now();
        state.broadcast.take(1, 1, &[(10_000, 256.0, 192.0, 0), (11_500, 256.0, 192.0, 0)], now);
        state.rounds.insert(1, 1);

        let snapshot = |running| Message::Loaded(Ok(Snapshot { live: Live { running, ..Default::default() }, ..Default::default() }));
        game.beatmap_id = Some(12);
        let effects = state.update(snapshot(vec![game]), 0);
        assert!(effects.is_empty(), "map change waits until buffered frames finish playing");
        assert_eq!(state.watching.as_ref().unwrap().beatmap_id, Some(11));
        assert_eq!(state.watch_pending.as_ref().unwrap().beatmap_id, Some(12));

        let effects = state.update(snapshot(vec![]), 0);
        assert!(effects.is_empty(), "duel end waits until buffered frames finish playing");
        assert!(state.watching.is_some());
        assert!(state.watch_ended);

        // Once the buffer drains (simulated by replacing broadcast with an older timestamp), Frame unwatch fires.
        state.broadcast = Default::default();
        state.watch_pending = None;
        let effects = state.update(Message::Frame, 0);
        assert!(effects.contains(&Effect::Order(crate::duels::Order::Unwatch("watched".into()))));
        assert!(state.watching.is_none());
    }

    #[test]
    fn a_duel_opened_from_the_balance_desk_is_watched_with_its_map() {
        let mut state = State { player: Some(9), ..State::default() };
        let running = Running { id: "far".into(), state: "PLAYING".into(), beatmap_id: Some(898_576), ..Running::default() };
        let effects = state.update(Message::Spectate(running), 0);
        assert_eq!(effects, vec![Effect::Link(true), Effect::Order(crate::duels::Order::Watch("far".into())), Effect::Stage(898_576)]);
        assert!(state.update(Message::Frame, 0).is_empty(), "the map is asked once");
        state.update(Message::Staged(5, None), 0);
        assert!(state.watch_stage.is_none(), "a map for another round is ignored");
        state.update(Message::Staged(898_576, None), 0);
        assert_eq!(state.watch_stage.as_ref().map(|(beatmap, stage)| (*beatmap, stage.is_none())), Some((898_576, true)));
        let effects = state.update(Message::Unwatch, 0);
        assert_eq!(effects, vec![Effect::Order(crate::duels::Order::Unwatch("far".into())), Effect::Link(false)]);
        assert!(state.watch_stage.is_none() && state.watch_asked.is_none());
    }

    #[test]
    fn challenges_and_notices_become_effects() {
        let mut state = State { player: Some(1), ..State::default() };
        assert_eq!(state.update(Message::Challenge(3), 0), vec![Effect::Invite(3, crate::duels::Client::Stable)]);
        state.acting = false;
        let notice = crate::duels::Notice { id: 9, duel: "d".into(), sequence: 1, payload: serde_json::json!({ "kind": "invitation", "by": 2 }) };
        let effects = state.update(Message::Loaded(Ok(Snapshot { mine: vec![duel("INVITED", &["accept"])], notices: vec![notice], ..Default::default() })), 0);
        assert_eq!(effects.last(), Some(&Effect::Tell(vec![("duels-told-invitation", "ssnowy".into())], vec![9])));
    }

    #[test]
    fn a_found_opponent_chimes_once_for_each_offer() {
        let mut state = State { player: Some(1), ..State::default() };
        let offered = |id: &str| Message::Loaded(Ok(Snapshot {
            mine: vec![Duel { id: id.into(), ..duel("MATCH_OFFERED", &["accept", "decline"]) }], ..Default::default() }));
        assert!(state.update(offered("d"), 0).contains(&Effect::Chime));
        assert!(!state.update(offered("d"), 1).contains(&Effect::Chime));
        assert!(state.update(offered("e"), 2).contains(&Effect::Chime));
        let waiting = Message::Loaded(Ok(Snapshot {
            mine: vec![Duel { id: "f".into(), ..duel("MATCH_OFFERED", &[]) }], ..Default::default() }));
        assert!(!state.update(waiting, 3).contains(&Effect::Chime), "an offer already answered does not chime");
    }

    #[test]
    fn rating_a_pool_is_sent_on_its_own_and_never_replaces_the_open_duel() {
        let mut state = State { player: Some(1), duel: Some(duel("COMPLETED", &[])), ..State::default() };
        let effects = state.update(Message::Rate("NM1".into(), Some("fits".into()), None), 0);
        assert_eq!(effects, vec![Effect::Feedback("d".into(), serde_json::json!({ "slot": "NM1", "fit": "fits" }))]);
        let _ = state.update(Message::FeedbackSent(Ok(())), 1);
        assert_eq!(state.duel.as_ref().map(|duel| duel.id.as_str()), Some("d"));
        let _ = state.update(Message::Acted(Ok(Duel::default())), 2);
        assert_eq!(state.duel.as_ref().map(|duel| (duel.id.as_str(), duel.state.as_str())), Some(("d", "COMPLETED")), "an answer that is not a duel leaves the duel shown");
    }

    #[test]
    fn clocks_counts_and_sides_read_right() {
        let at = crate::clock::parse_rfc3339_seconds("2026-10-23T12:00:00Z").unwrap();
        assert_eq!(seconds_left(&duel("MATCH_OFFERED", &[]), at), Some(30));
        assert_eq!(seconds_left(&duel("MATCH_OFFERED", &[]), at + 5), Some(25));
        assert_eq!(seconds_left(&duel("MATCH_OFFERED", &[]), at + 40), Some(0));
        let mut state = State { mine: vec![duel("MATCH_OFFERED", &["accept"])], chimed: Some("d".into()), ..Default::default() };
        assert!(state.clock_running());
        assert!(state.update(Message::Clock, at + 5).is_empty());
        state.mine[0].state = "EXPIRED".into();
        assert!(!state.clock_running());
        assert_eq!(clock(107), "1:47");
        assert_eq!((side_colour(Some("A")), side_colour(Some("B"))), (SIDE_A, SIDE_B));
    }

    #[test]
    fn resuming_an_active_duel_stops_spectating_and_switches_mode() {
        let mut state = State {
            watching: Some(Running { id: "live-1".into(), ..Running::default() }),
            linked: true,
            ..State::default()
        };
        assert!(matches!(state.mode(), Mode::Watching(r) if r.id == "live-1"));
        let effects = state.update(Message::Resume("d".into()), 0);
        assert!(state.watching.is_none());
        assert!(effects.contains(&Effect::Order(crate::duels::Order::Unwatch("live-1".into()))));
        assert!(effects.contains(&Effect::Read("d".into())));
        let _ = state.update(Message::Read(Ok(duel("DRAFTING", &[]))), 1);
        assert!(matches!(state.mode(), Mode::Active(d) if d.id == "d"));
    }
}
