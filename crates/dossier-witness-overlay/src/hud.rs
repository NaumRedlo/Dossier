use std::time::{Duration, Instant};

use dossier_hud::context::Packet;
use dossier_hud::hold::{Asked, Chord, Chords, Hold, Keys};
use dossier_hud::{Context, Lang, Look, Outcome, Panel, Sprite, Stage};
use dossier_overlay::{Frame, Message, Receiver, Screen, View, Viewport};

pub const SEND_KEY: &str = "Tab";
pub const TUNING_FOR: Duration = Duration::from_secs(8);
pub const HIDDEN_NOTE_FOR: Duration = Duration::from_secs(3);
pub const OWN_SCALE_FOR: Duration = Duration::from_secs(3);
pub const GREET_FOR: Duration = Duration::from_secs(5);
pub const TICK_FOR: Duration = Duration::from_secs(3);
pub const SHUT_FOR: Duration = Duration::from_secs(4);

fn has(look: &Look, flag: &str) -> bool {
    match flag {
        "pp" => look.pp,
        "rate" => look.rate,
        "hits" => look.hits,
        "notices" => look.notices,
        "card" => look.card,
        "maxpp" => look.maxpp,
        "maxcombo" => look.maxcombo,
        "profile" => look.profile,
        _ => look.duel,
    }
}

fn switch(look: &mut Look, flag: &str, on: bool) {
    match flag {
        "pp" => look.pp = on,
        "rate" => look.rate = on,
        "hits" => look.hits = on,
        "notices" => look.notices = on,
        "card" => look.card = on,
        "maxpp" => look.maxpp = on,
        "maxcombo" => look.maxcombo = on,
        "profile" => look.profile = on,
        _ => look.duel = on,
    }
}

fn eased(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub struct Hud {
    context: Context,
    view: Option<View>,
    stage: Stage,
    hold: Hold,
    offers: bool,
    last: Option<Instant>,
    receiver: Receiver,
    dirty: bool,
    packet: Option<Packet>,
    chords: Chords,
    hidden: bool,
    profile_open: bool,
    help_open: bool,
    pending: Vec<(&'static str, bool, Instant)>,
    told_switches: Vec<(&'static str, bool)>,
    duel_secs: Option<u64>,
    board_k: f32,
    profile_k: f32,
    panel: Option<(Panel, Instant)>,
    own_scale: Option<(u16, Instant)>,
    told_scale: Option<u16>,
    greeted: bool,
    greeting: Option<Instant>,
    saved_at: Option<Instant>,
}

impl Hud {
    pub fn new(lang: Lang, offers: bool) -> Hud {
        Hud { context: Context { lang, ..Context::default() }, view: None, stage: Stage::default(), hold: Hold::default(), offers, last: None, receiver: Receiver::default(), dirty: false, packet: None, chords: Chords::default(), hidden: false, profile_open: false, help_open: false, pending: Vec::new(), told_switches: Vec::new(), duel_secs: None, board_k: 0.0, profile_k: 0.0, panel: None, own_scale: None, told_scale: None, greeted: false, greeting: None, saved_at: None }
    }

    pub fn told(&mut self, frame: &Frame) -> bool {
        self.told_at(frame, Instant::now())
    }

    pub fn told_at(&mut self, frame: &Frame, now: Instant) -> bool {
        if self.receiver.accept(frame.clone(), now).is_err() || matches!(frame.message, Message::Kept { .. }) {
            return false;
        }
        if matches!(frame.message, Message::Hello { .. }) {
            self.greeted = false;
            self.greeting = None;
        }
        self.dirty = true;
        let Some(view) = self.receiver.visible(now).cloned() else {
            self.clear();
            return true;
        };
        let snapshot = &view.snapshot;
        let before = self.view.as_ref().map(|view| view.snapshot.screen);
        let restarted = self.view.as_ref().is_some_and(|old| {
            old.snapshot.beatmap != snapshot.beatmap ||
            old.snapshot.gameplay.as_ref().zip(snapshot.gameplay.as_ref())
                .is_some_and(|(old, new)| new.time_ms < old.time_ms.saturating_sub(500))
        });
        if restarted || (before != Some(snapshot.screen) && snapshot.screen != Screen::Results) {
            self.context.outcome = None;
            self.hold = Hold::default();
        }
        if snapshot.screen != Screen::Playing {
            self.context.play = None;
        }
        dossier_hud::told(&view, &mut self.context);
        self.view = Some(view);
        if !self.greeted {
            self.greeted = true;
            self.greeting = Some(now);
        }
        true
    }

    fn clear(&mut self) {
        self.view = None;
        self.context.play = None;
        self.context.outcome = None;
        self.hold = Hold::default();
        self.stage = Stage::default();
        self.saved_at = None;
        self.dirty = true;
    }

    pub fn heard(&mut self, packet: Packet) {
        self.packet = Some(packet);
        self.dirty = true;
    }

    fn look(&self) -> Look {
        let mut look = self.packet.as_ref().and_then(|packet| packet.look).unwrap_or_default();
        if let Some((scale, _)) = self.own_scale {
            look.scale = scale;
        }
        for (flag, on, _) in &self.pending {
            switch(&mut look, flag, *on);
        }
        look
    }

    /// Closes the plate called `key` at the press of its cross. The panel closes itself; any other plate is
    /// switched off here at once and Dossier is told, to leave its own switch off.
    pub fn close(&mut self, key: &'static str, now: Instant) {
        if key == "board" {
            self.panel = None;
        } else if key == "help" {
            self.help_open = false;
        } else if let Some(flag) = dossier_hud::switch_of(key) {
            self.set_plate(flag, false, now);
        }
        self.dirty = true;
    }

    fn set_plate(&mut self, flag: &'static str, on: bool, now: Instant) {
        if has(&self.look(), flag) != on {
            self.pending.retain(|(held, _, _)| *held != flag);
            self.pending.push((flag, on, now));
            self.told_switches.push((flag, on));
        }
    }

    pub fn take_switches(&mut self) -> Vec<(&'static str, bool)> {
        std::mem::take(&mut self.told_switches)
    }

    fn editing_selection(&self) -> bool {
        self.board_open() && self.view.as_ref().is_some_and(|view| view.snapshot.screen == Screen::Selection)
    }

    pub fn chord(&mut self, chord: Chord, front: bool, now: Instant) {
        let Some(asked) = self.chords.advance(chord, front) else {
            return;
        };
        let playing = self.view.as_ref().is_some_and(|view| view.snapshot.screen == Screen::Playing);
        match asked {
            Asked::Hide => {
                self.hidden = !self.hidden;
                self.panel = self.hidden.then_some((Panel::Hidden, now));
            }
            Asked::Profile if !self.hidden => {
                self.profile_open = !self.profile_open;
            }
            Asked::Help if !self.hidden => self.help_open = !self.help_open,
            Asked::PreviewPp | Asked::PreviewRate if self.editing_selection() => {
                let flag = if asked == Asked::PreviewPp { "pp" } else { "rate" };
                self.set_plate(flag, !has(&self.look(), flag), now);
            }
            Asked::Board if !self.hidden => {
                let open = matches!(self.panel, Some((Panel::Board, _)));
                self.panel = (!open).then_some((Panel::Board, now));
            }
            _ if playing || self.hidden => return,
            Asked::Board | Asked::Profile | Asked::Help | Asked::PreviewPp | Asked::PreviewRate => return,
            Asked::Bigger | Asked::Smaller => {
                let scale = dossier_hud::scale_step(self.look().scale, if asked == Asked::Bigger { 1 } else { -1 });
                self.own_scale = Some((scale, now));
                self.told_scale = Some(scale);
                if !self.board_open() {
                    self.panel = Some((Panel::Tuning, now));
                }
            }
        }
        self.dirty = true;
    }

    pub fn board_open(&self) -> bool {
        matches!(self.panel, Some((Panel::Board, _))) && !self.hidden
    }

    pub fn take_scale(&mut self) -> Option<u16> {
        self.told_scale.take()
    }

    fn settle(&mut self, now: Instant) {
        let lasting = match self.panel {
            Some((Panel::Board, _)) => Duration::MAX,
            Some((Panel::Tuning, _)) => TUNING_FOR,
            _ => HIDDEN_NOTE_FOR,
        };
        if self.panel.is_some_and(|(_, at)| now.saturating_duration_since(at) >= lasting) {
            self.panel = None;
            self.dirty = true;
        }
        let told_look = self.packet.as_ref().and_then(|packet| packet.look);
        let before = self.pending.len();
        self.pending.retain(|(flag, on, at)| now.saturating_duration_since(*at) < SHUT_FOR && told_look.is_none_or(|look| has(&look, flag) != *on));
        if self.pending.len() != before {
            self.dirty = true;
        }
        let told = told_look.map(|look| look.scale);
        if self.own_scale.is_some_and(|(scale, at)| told == Some(scale) || now.saturating_duration_since(at) >= OWN_SCALE_FOR) {
            self.own_scale = None;
            self.dirty = true;
        }
        if self.greeting.is_some_and(|at| now.saturating_duration_since(at) >= GREET_FOR) {
            self.greeting = None;
            self.dirty = true;
        }
        if self.saved_at.is_some_and(|at| now.saturating_duration_since(at) >= TICK_FOR) {
            self.saved_at = None;
            self.dirty = true;
        }
    }

    fn shown(&self) -> Context {
        let mut shown = self.context.clone();
        shown.look = self.look();
        shown.hidden = self.hidden;
        shown.panel = self.panel.map(|(panel, _)| panel);
        shown.board = eased(self.board_k);
        shown.help = self.help_open && !self.hidden;
        shown.editing = self.board_open();
        shown.profile_shown = eased(self.profile_k);
        let told = self.packet.as_ref().zip(self.view.as_ref()).and_then(|(packet, view)| packet.context(view, dossier_hud::context::now_ms()));
        shown.greet = self.greeting.is_some();
        shown.ticked = self.saved_at.is_some();
        if let Some(told) = told {
            shown.profile = told.profile;
            shown.duel = told.duel;
            shown.card = told.card;
            shown.notices = told.notices;
        }
        shown
    }

    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn kept(&mut self, passed: bool) {
        self.kept_at(passed, Instant::now());
    }

    pub fn kept_at(&mut self, passed: bool, now: Instant) {
        self.context.outcome = Some(Outcome { saved: true, offer: (self.offers && passed).then(|| SEND_KEY.to_owned()), holding: 0.0 });
        self.saved_at = Some(now);
        self.dirty = true;
    }

    pub fn step(&mut self, keys: Keys, now: Instant) -> bool {
        if self.view.is_some() && self.receiver.visible(now).is_none() {
            self.clear();
        }
        self.settle(now);
        let seconds = self.last.map_or(0.0, |was| now.saturating_duration_since(was).as_secs_f32()).min(0.25);
        self.last = Some(now);
        let (board_open, profile_open) = (self.board_open(), self.profile_open && !self.hidden);
        for (k, open) in [(&mut self.board_k, board_open), (&mut self.profile_k, profile_open)] {
            let aim = if open { 1.0 } else { 0.0 };
            if *k != aim {
                let step = seconds / dossier_hud::GLIDE_SECONDS;
                *k = if *k < aim { (*k + step).min(aim) } else { (*k - step).max(aim) };
                self.dirty = true;
            }
        }
        let shown = self.shown();
        if shown.duel != self.duel_secs {
            self.duel_secs = shown.duel;
            self.dirty = true;
        }
        self.stage.advance(self.view.as_ref(), &shown, now);
        let results = self.view.as_ref().is_some_and(|view| view.snapshot.screen == Screen::Results);
        let Some(outcome) = self.context.outcome.as_mut().filter(|outcome| !self.hidden && results && outcome.saved && outcome.offer.is_some()) else {
            self.hold = Hold::default();
            return false;
        };
        let fired = self.hold.advance(keys, seconds);
        outcome.holding = self.hold.share();
        if fired {
            outcome.offer = None;
        }
        fired
    }

    pub fn moving(&self) -> bool {
        self.stage.moving(self.view.as_ref(), &self.shown()) || self.hold.share() > 0.0 || self.board_k != f32::from(u8::from(self.board_open())) || self.profile_k != f32::from(u8::from(self.profile_open && !self.hidden))
    }

    pub fn sprites(&self, viewport: Viewport) -> Vec<Sprite> {
        dossier_hud::sprites(self.view.as_ref(), &self.shown(), &self.stage, viewport)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dossier_overlay::{Client, Gameplay, Message, Meter, Snapshot, STALE_AFTER};
    use std::time::Duration;

    const VIEWPORT: Viewport = Viewport { width: 1280, height: 720, scale: 1.0 };
    const UP: Keys = Keys { key: false, other: false, front: true };
    const DOWN: Keys = Keys { key: true, other: false, front: true };

    fn frame(sequence: u64, screen: Screen, resting: bool) -> Frame {
        let gameplay = (screen == Screen::Playing).then(|| Gameplay {
            ruleset: 0,
            time_ms: 1000,
            score: 100,
            combo: 10,
            max_combo: 10,
            accuracy: Some(99.0),
            misses: 0,
            hits: Some(dossier_overlay::HitCounts { n300: 9, n100: 1, n50: 0 }),
            legacy_mods: Some(0),
            mods: Vec::new(),
            unstable_rate: Some(90.0),
            resting: Some(resting),
            pp: Some(41.5),
            pp_clean: Some(120.0),
            pp_record: None,
        });
        Frame::new(1, sequence, Message::Snapshot { snapshot: Snapshot { screen, beatmap: None, gameplay, watching_replay: Some(false), meter: Some(Meter { shown: true, scale: 1.0 }), display: None } })
    }

    fn connected(lang: Lang, offers: bool) -> Hud {
        let mut hud = Hud::new(lang, offers);
        hud.told(&Frame::new(1, 0, Message::Hello { client: Client::Stable, pid: 7, build: String::new() }));
        hud
    }

    #[test]
    fn lost_telemetry_hides_plates_and_cancels_a_pending_send() {
        let mut hud = connected(Lang::Ru, true);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Results, false), now);
        hud.kept(true);
        hud.step(UP, now);
        hud.step(DOWN, now + Duration::from_millis(200));
        hud.take_dirty();
        assert!(!hud.step(DOWN, now + STALE_AFTER));
        assert!(keys(&hud).is_empty());
        assert!(hud.take_dirty());
        hud.told_at(&frame(2, Screen::Results, false), now + STALE_AFTER);
        assert_eq!(keys(&hud), ["tile"]);
        assert!(!hud.told_at(&frame(1, Screen::Playing, false), now + STALE_AFTER));
    }

    #[test]
    fn a_new_session_clears_the_previous_result_until_a_fresh_snapshot() {
        let mut hud = connected(Lang::Ru, true);
        hud.told(&frame(1, Screen::Results, false));
        hud.kept(true);
        assert_eq!(keys(&hud), ["tile", "offer"]);
        assert!(hud.told(&Frame::new(2, 0, Message::Hello { client: Client::Stable, pid: 8, build: String::new() })));
        assert!(keys(&hud).is_empty());
        assert!(!hud.told(&frame(2, Screen::Results, false)));
        let mut next = frame(1, Screen::Results, false);
        next.session = 2;
        assert!(hud.told(&next));
        assert_eq!(keys(&hud), ["tile"]);
    }

    fn packet() -> Packet {
        Packet {
            version: 1, pid: 7, at_ms: dossier_hud::context::now_ms(), lang: Lang::Ru, map_md5: None, card: None,
            notices: vec![dossier_hud::Notice { title: "Видео готово".into(), ..dossier_hud::Notice::default() }], look: None, profile: None, duel_since_ms: None,
        }
    }

    #[test]
    fn dossier_tells_the_notices_for_the_menu_and_a_sent_play_leaves_no_plate() {
        let mut hud = connected(Lang::Ru, true);
        hud.told(&frame(1, Screen::Menu, false));
        assert_eq!(keys(&hud), ["tile"]);
        hud.heard(packet());
        assert!(hud.take_dirty());
        assert_eq!(keys(&hud), ["notice-1", "tile"]);
        hud.told(&frame(2, Screen::Results, false));
        hud.kept(true);
        let now = Instant::now();
        hud.step(UP, now);
        let (fired, _) = run(&mut hud, DOWN, now, 1.0);
        assert_eq!(fired, 1);
        hud.heard(packet());
        assert_eq!(keys(&hud), ["tile"]);
    }

    #[test]
    fn the_greeting_comes_once_a_session_and_the_tick_stays_three_seconds() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        assert!(hud.shown().greet);
        let later = now + GREET_FOR;
        hud.told_at(&frame(2, Screen::Menu, false), later);
        hud.step(UP, later);
        assert!(!hud.shown().greet);
        hud.told_at(&frame(3, Screen::Selection, false), later);
        assert!(!hud.shown().greet, "it does not come back on another screen");
        hud.kept_at(true, later);
        assert!(hud.shown().ticked);
        hud.told_at(&frame(4, Screen::Results, false), later + TICK_FOR);
        hud.step(UP, later + TICK_FOR);
        assert!(!hud.shown().ticked);
        hud.told_at(&Frame::new(2, 0, Message::Hello { client: Client::Stable, pid: 8, build: String::new() }), later + TICK_FOR);
        let mut next = frame(1, Screen::Menu, false);
        next.session = 2;
        hud.told_at(&next, later + TICK_FOR);
        assert!(hud.shown().greet, "a new game greets again");
    }

    fn keys(hud: &Hud) -> Vec<&'static str> {
        hud.sprites(VIEWPORT).iter().map(|sprite| sprite.key).collect()
    }

    fn run(hud: &mut Hud, held: Keys, from: Instant, seconds: f32) -> (usize, Instant) {
        let steps = (seconds / 0.016).round() as u32;
        let fired = (1..=steps).filter(|step| hud.step(held, from + Duration::from_millis(16) * *step)).count();
        (fired, from + Duration::from_millis(16) * steps)
    }

    #[test]
    fn nothing_is_shown_before_the_client_is_seen_and_a_play_brings_its_plates() {
        let mut hud = connected(Lang::Ru, false);
        assert!(keys(&hud).is_empty());
        hud.told(&frame(1, Screen::Menu, false));
        assert_eq!(keys(&hud), ["tile"]);
        hud.told(&frame(2, Screen::Playing, true));
        let (_, now) = run(&mut hud, UP, Instant::now(), 0.5);
        assert_eq!(keys(&hud), ["hits", "rate", "tile", "pp"]);
        assert!(hud.moving(), "the recording tile breathes during a play");
        hud.told(&frame(3, Screen::Selection, false));
        run(&mut hud, UP, now, 0.5);
        assert_eq!(keys(&hud), ["tile"]);
        assert!(!hud.moving());
        hud.told(&Frame::new(1, 4, Message::Disconnected));
        assert!(keys(&hud).is_empty());
    }

    #[test]
    fn a_kept_play_offers_to_send_and_a_bare_hold_takes_the_offer_once() {
        let mut hud = connected(Lang::Ru, true);
        hud.told(&frame(1, Screen::Playing, false));
        hud.kept(true);
        hud.told(&frame(2, Screen::Results, false));
        let (fired, now) = run(&mut hud, UP, Instant::now(), 0.2);
        assert_eq!(fired, 0);
        assert_eq!(keys(&hud), ["tile", "offer"]);
        let (fired, now) = run(&mut hud, DOWN, now, 0.3);
        assert_eq!(fired, 0);
        assert!(hud.moving(), "the bar is filling");
        let (fired, now) = run(&mut hud, DOWN, now, 1.0);
        assert_eq!(fired, 1);
        assert_eq!(keys(&hud), ["tile"], "the offer is taken");
        let (fired, _) = run(&mut hud, DOWN, now, 1.0);
        assert_eq!(fired, 0);
    }

    #[test]
    fn a_failed_play_and_a_hud_without_offers_keep_the_play_and_offer_nothing() {
        for (offers, passed) in [(true, false), (false, true)] {
            let mut hud = connected(Lang::En, offers);
            hud.told(&frame(1, Screen::Playing, false));
            hud.told(&frame(2, Screen::Results, false));
            hud.kept(passed);
            let (fired, _) = run(&mut hud, DOWN, Instant::now(), 1.0);
            assert_eq!((fired, keys(&hud)), (0, vec!["tile"]));
        }
    }

    #[test]
    fn the_outcome_of_one_play_does_not_follow_the_player_to_another_screen() {
        let mut hud = connected(Lang::Ru, true);
        hud.told(&frame(1, Screen::Playing, false));
        hud.told(&frame(2, Screen::Results, false));
        hud.kept(true);
        assert_eq!(keys(&hud), ["tile", "offer"]);
        hud.told(&frame(3, Screen::Selection, false));
        hud.told(&frame(4, Screen::Results, false));
        assert_eq!(keys(&hud), ["tile"], "an older score opened from song select is not this play");
    }

    const CHORD: Chord = Chord { ctrl_shift: true, hide: false, board: false, profile: false, help: false, preview_pp: false, preview_rate: false, bigger: false, smaller: false };

    fn press(hud: &mut Hud, chord: Chord, now: Instant) {
        hud.chord(CHORD, true, now);
        hud.chord(chord, true, now);
        hud.chord(CHORD, true, now);
    }

    #[test]
    fn song_select_previews_use_the_gameplay_switches_and_close_with_the_editor() {
        let mut hud = connected(Lang::En, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Selection, false), now);
        let edit = Chord { board: true, ..CHORD };
        let toggle_pp = Chord { preview_pp: true, ..CHORD };
        let toggle_rate = Chord { preview_rate: true, ..CHORD };

        assert_eq!(keys(&hud), ["tile"]);
        press(&mut hud, toggle_pp, now);
        assert!(hud.take_switches().is_empty());
        press(&mut hud, edit, now);
        assert_eq!(keys(&hud), ["rate", "tile", "pp"]);
        hud.close("pp", now);
        press(&mut hud, toggle_rate, now);
        assert_eq!(keys(&hud), ["tile"]);
        assert_eq!(hud.take_switches(), [("pp", false), ("rate", false)]);
        press(&mut hud, toggle_pp, now);
        press(&mut hud, toggle_rate, now);
        assert_eq!(keys(&hud), ["rate", "tile", "pp"]);
        assert_eq!(hud.take_switches(), [("pp", true), ("rate", true)]);
        press(&mut hud, edit, now);
        assert_eq!(keys(&hud), ["tile"]);
    }

    #[test]
    fn help_is_a_separate_window_and_does_not_open_the_editor() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Selection, false), now);
        let help = Chord { help: true, ..CHORD };
        press(&mut hud, help, now);
        assert_eq!(keys(&hud), ["help", "tile"]);
        assert!(!hud.board_open());
        press(&mut hud, help, now);
        assert_eq!(keys(&hud), ["tile"]);
    }

    #[test]
    fn the_size_keys_change_the_scale_show_the_panel_and_tell_dossier_once() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        press(&mut hud, Chord { bigger: true, ..CHORD }, now);
        assert_eq!(keys(&hud), ["tuning", "tile"]);
        assert_eq!(hud.take_scale(), Some(115));
        assert_eq!(hud.take_scale(), None);
        assert_eq!(hud.shown().look.scale, 115, "the overlay follows its own word until Dossier answers");
        let mut told = packet();
        told.look = Some(Look { scale: 100, ..Look::default() });
        hud.heard(told.clone());
        hud.step(UP, now + Duration::from_secs(1));
        assert_eq!(hud.shown().look.scale, 115, "an older packet does not take the new scale back");
        told.look = Some(Look { scale: 115, ..Look::default() });
        hud.heard(told);
        hud.step(UP, now + Duration::from_secs(2));
        assert_eq!(hud.shown().look.scale, 115);
        assert!(hud.own_scale.is_none());
        let later = now + TUNING_FOR + Duration::from_secs(1);
        hud.told_at(&frame(2, Screen::Menu, false), later);
        hud.step(UP, later);
        assert_eq!(keys(&hud), ["notice-1", "tile"], "the panel closes by itself");
    }

    #[test]
    fn a_play_takes_no_tuning_but_the_plates_can_be_hidden_and_brought_back() {
        let mut hud = connected(Lang::Ru, true);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Playing, false), now);
        let (_, now) = run(&mut hud, UP, now, 0.5);
        press(&mut hud, Chord { bigger: true, ..CHORD }, now);
        press(&mut hud, Chord { bigger: true, ..CHORD }, now);
        assert_eq!(hud.take_scale(), None);
        assert_eq!(keys(&hud), ["hits", "rate", "tile", "pp"]);
        press(&mut hud, Chord { hide: true, ..CHORD }, now);
        assert_eq!(keys(&hud), ["hidden"]);
        let later = now + HIDDEN_NOTE_FOR + Duration::from_millis(100);
        hud.told_at(&frame(2, Screen::Results, false), later);
        hud.step(UP, later);
        assert!(keys(&hud).is_empty());
        hud.kept(true);
        let (fired, later) = run(&mut hud, DOWN, later, 1.0);
        assert_eq!(fired, 0, "a hidden offer sends nothing");
        hud.told_at(&frame(3, Screen::Results, false), later);
        press(&mut hud, Chord { hide: true, ..CHORD }, later);
        assert_eq!(keys(&hud), ["tile", "offer"]);
    }

    fn glide(hud: &mut Hud, now: Instant) -> Instant {
        let later = now + Duration::from_millis(400);
        hud.step(UP, later);
        hud.step(UP, later + Duration::from_millis(400));
        later + Duration::from_millis(400)
    }

    #[test]
    fn the_board_opens_and_closes_on_its_key_and_stays_until_asked_to_close() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        let now = glide(&mut hud, now);
        assert_eq!(keys(&hud), ["board", "tile"]);
        let later = now + Duration::from_secs(600);
        hud.told_at(&frame(2, Screen::Menu, false), later);
        hud.step(UP, later);
        assert_eq!(keys(&hud), ["board", "tile"], "unlike a note, the board does not close by itself");
        press(&mut hud, Chord { board: true, ..CHORD }, later);
        glide(&mut hud, later);
        assert_eq!(keys(&hud), ["tile"]);
    }

    #[test]
    fn the_board_fades_in_and_out_instead_of_jumping() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        hud.step(UP, now);
        assert!(hud.moving(), "the board has started to open");
        hud.step(UP, now + Duration::from_millis(100));
        let half = hud.shown().board;
        assert!(half > 0.05 && half < 0.95, "{half}");
        let now = glide(&mut hud, now);
        assert_eq!(hud.shown().board, 1.0);
        assert!(!hud.moving());
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        hud.step(UP, now + Duration::from_millis(100));
        assert!(hud.shown().board > 0.0 && hud.shown().board < 1.0, "it is still on its way out");
        assert!(keys(&hud).contains(&"board"));
    }

    #[test]
    fn the_profile_opens_over_a_play_without_the_board_and_closes_again() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Playing, false), now);
        let mut told = packet();
        told.profile = Some(dossier_hud::Profile { name: "hmosha".into(), pp: 10326.5, rank: 6546, country: "RU".into(), country_rank: 596, accuracy: 99.08, plays: 101_118, level: 101.0, ..Default::default() });
        hud.heard(told);
        let (_, now) = run(&mut hud, UP, now, 0.5);
        press(&mut hud, Chord { profile: true, ..CHORD }, now);
        let now = glide(&mut hud, now);
        assert!(keys(&hud).contains(&"profile"), "{:?}", keys(&hud));
        assert!(!hud.board_open(), "the profile does not take the mouse");
        press(&mut hud, Chord { profile: true, ..CHORD }, now);
        glide(&mut hud, now);
        assert!(!keys(&hud).contains(&"profile"));
    }

    #[test]
    fn hiding_the_overlay_takes_the_board_with_it() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        press(&mut hud, Chord { hide: true, ..CHORD }, now);
        assert_eq!(keys(&hud), ["hidden"]);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        assert_eq!(keys(&hud), ["hidden"], "a hidden overlay has no board to open");
    }

    #[test]
    fn the_board_can_be_opened_over_a_play_and_closed_again() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Playing, false), now);
        let (_, now) = run(&mut hud, UP, now, 0.5);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        let now = glide(&mut hud, now);
        assert!(keys(&hud).contains(&"board"));
        assert!(hud.board_open());
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        glide(&mut hud, now);
        assert!(!keys(&hud).contains(&"board"));
    }

    #[test]
    fn a_closed_plate_goes_at_once_and_comes_back_only_if_dossier_does_not_agree() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        hud.heard(packet());
        assert_eq!(keys(&hud), ["notice-1", "tile"]);
        hud.close("notice-1", now);
        hud.close("notice-1", now);
        assert_eq!(hud.take_switches(), vec![("notices", false)], "Dossier is told once");
        assert!(hud.take_switches().is_empty());
        assert_eq!(keys(&hud), ["tile"], "the notices go without waiting for Dossier");
        let mut told = packet();
        told.look = Some(Look { notices: false, ..Look::default() });
        hud.heard(told);
        hud.step(UP, now + Duration::from_secs(1));
        assert!(hud.pending.is_empty(), "Dossier has agreed, its word is enough now");
        assert_eq!(keys(&hud), ["tile"]);
        let mut again = packet();
        again.look = Some(Look::default());
        hud.heard(again);
        hud.close("notice-1", now);
        hud.take_switches();
        let later = now + SHUT_FOR + Duration::from_secs(1);
        hud.told_at(&frame(2, Screen::Menu, false), later);
        hud.step(UP, later);
        assert_eq!(keys(&hud), ["notice-1", "tile"], "a plate Dossier did not switch off returns");
    }

    #[test]
    fn the_panel_has_no_switch_and_closes_itself_with_its_cross() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        press(&mut hud, Chord { board: true, ..CHORD }, now);
        let now = glide(&mut hud, now);
        assert!(hud.board_open());
        hud.close("board", now);
        assert!(!hud.board_open());
        assert!(hud.take_switches().is_empty(), "nothing is switched off in Dossier for the panel");
    }

    #[test]
    fn a_duel_search_shows_its_time_and_ticks_each_second() {
        let mut hud = connected(Lang::Ru, false);
        let now = Instant::now();
        hud.told_at(&frame(1, Screen::Menu, false), now);
        let mut told = packet();
        told.duel_since_ms = Some(dossier_hud::context::now_ms().saturating_sub(65_000));
        hud.heard(told);
        hud.step(UP, now);
        assert!(keys(&hud).contains(&"duel"));
        let first = hud.shown().duel.unwrap();
        assert!((64..=67).contains(&first), "{first}");
        hud.take_dirty();
        std::thread::sleep(Duration::from_millis(1100));
        hud.step(UP, now + Duration::from_secs(2));
        assert!(hud.take_dirty(), "a new second has to be drawn");
    }
}
