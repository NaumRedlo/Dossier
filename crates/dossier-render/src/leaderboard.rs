const MOVE_MS: f64 = 340.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub score: u64,

    pub stable: Option<u64>,

    pub standard: Option<u64>,

    pub accuracy: Option<f64>,

    pub mods: String,

    pub avatar: Option<std::path::PathBuf>,

    pub cover: Option<std::path::PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Leaderboard {
    pub rivals: Vec<Entry>,

    pub player: String,

    pub avatar: Option<std::path::PathBuf>,
    pub cover: Option<std::path::PathBuf>,

    pub pace: Vec<(f64, f32)>,
    pub strains: Vec<f32>,
    pub span_ms: (f64, f64),
}

impl Leaderboard {
    pub fn parse(text: &str, player: &str) -> Self {
        let mut rivals = Vec::new();
        for line in text.lines() {
            let line = line.trim_end_matches(['\r', '\n']);
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let (Some(name), Some(score)) = (fields.next(), fields.next()) else {
                continue;
            };
            let Ok(score) = score.trim().parse::<u64>() else {
                continue;
            };

            let name = name.trim();
            if name.is_empty() || name.eq_ignore_ascii_case(player.trim()) {
                continue;
            }
            let accuracy = fields.next().and_then(|a| a.trim().parse().ok());
            let mods = fields.next().unwrap_or_default().trim().to_owned();
            let picture = |field: Option<&str>| {
                field
                    .map(str::trim)
                    .filter(|path| !path.is_empty())
                    .map(std::path::PathBuf::from)
            };
            rivals.push(Entry {
                name: name.to_owned(),
                score,
                stable: None,
                standard: None,
                accuracy,
                mods,
                avatar: picture(fields.next()),
                cover: picture(fields.next()),
            });
        }
        Self {
            rivals,
            player: player.to_owned(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_own_pictures(
        mut self,
        avatar: Option<std::path::PathBuf>,
        cover: Option<std::path::PathBuf>,
    ) -> Self {
        self.avatar = avatar;
        self.cover = cover;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.rivals.is_empty()
    }

    // Keep the best score per player after converting it to the replay's scale.
    // The local API, farm and TSV reader can all supply the player's own score.
    pub(crate) fn prepare(&mut self) {
        let mut names = std::collections::HashSet::new();
        names.insert(self.player.trim().to_ascii_lowercase());
        self.rivals.sort_by_key(|r| std::cmp::Reverse(r.score));
        self.rivals.retain_mut(|r| {
            r.name = r.name.trim().to_owned();
            !r.name.is_empty() && names.insert(r.name.to_ascii_lowercase())
        });
    }

    pub fn standings(&self, player_score: u64, limit: usize) -> Vec<Row> {
        self.moving(|_| player_score, 0.0, limit)
    }

    pub fn moving(&self, score_at: impl Fn(f64) -> u64, time_ms: f64, limit: usize) -> Vec<Row> {
        // Scenes are prepared once. Also support callers constructing a board by hand.
        let mut rivals = std::borrow::Cow::Borrowed(self.rivals.as_slice());
        if !rivals.is_sorted_by(|a, b| a.score >= b.score) {
            rivals.to_mut().sort_by_key(|r| std::cmp::Reverse(r.score));
        }
        let place = |score| rivals.partition_point(|r| r.score >= score);
        let score = score_at(time_ms);
        let here = place(score);
        let shown = eased_place(time_ms, here, |at| place(score_at(at)))
            .clamp(0.0, rivals.len() as f64);

        // Only positions move. Give even the rows fading out their *current*
        // rank so that the player and a passed rival never share a number.
        let slots = limit.saturating_sub(1).min(rivals.len());
        let offset = (shown - slots as f64).max(0.0);
        let end = if slots == 0 { 0 } else { (offset.ceil() as usize + slots).min(rivals.len()) };
        let mut rows = Vec::with_capacity(slots + 2);
        for index in (offset.floor() as usize..end).rev() {
            let at = index as f64 - offset;
            let presence = (at + 1.0).min(slots as f64 - at).clamp(0.0, 1.0);
            // Once the top of the list is visible, make space for the player.
            let drop = if index < slots {
                (index as f64 + 1.0 - shown).clamp(0.0, 1.0)
            } else {
                0.0
            };
            rows.push(Row {
                entry: rivals[index].clone(),
                is_player: false,
                place: index + usize::from(index >= here),
                slot: (slots as f64 - at - drop) as f32,
                presence: presence as f32,
            });
        }
        let player = Row {
            entry: Entry {
                name: self.player.clone(),
                score,
                stable: None,
                standard: None,
                accuracy: None,
                mods: String::new(),
                avatar: self.avatar.clone(),
                cover: self.cover.clone(),
            },
            is_player: true,
            place: here,
            slot: (slots as f64 - shown).max(0.0) as f32,
            presence: 1.0,
        };
        if shown == here as f64 {
            rows.insert(slots.saturating_sub(here), player);
        } else {
            rows.push(player); // Paint the moving player over the other cards.
        }
        rows
    }

    pub fn pp_at(&self, time_ms: f64) -> Option<f32> {
        if self.pace.is_empty() {
            return None;
        }
        let after = self.pace.partition_point(|(at, _)| *at <= time_ms);
        Some(match after {
            0 => 0.0,
            _ if after == self.pace.len() => self.pace[after - 1].1,
            _ => {
                let (from, to) = (self.pace[after - 1], self.pace[after]);
                let share = ((time_ms - from.0) / (to.0 - from.0).max(1.0)) as f32;
                from.1 + (to.1 - from.1) * share.clamp(0.0, 1.0)
            }
        })
    }

}

// Integrate the recent ranks with cubic ease-out weights on a fixed time
// grid. A second pass continues from the position already on screen, even
// when frames are rendered out of order or the score drops after a miss.
fn eased_place(time_ms: f64, here: usize, place_at: impl Fn(f64) -> usize) -> f64 {
    const SAMPLES: usize = 34;
    const STEP: f64 = MOVE_MS / SAMPLES as f64;
    let latest = (time_ms / STEP).floor() * STEP;
    let mut position = here as f64;
    let mut remaining = 1.0;
    for i in 0..=SAMPLES {
        let at = latest - i as f64 * STEP;
        let next = (1.0 - (time_ms - at) / MOVE_MS).max(0.0).powi(3);
        position += (place_at(at) as f64 - here as f64) * (remaining - next);
        remaining = next;
    }
    position
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub entry: Entry,
    pub is_player: bool,
    pub place: usize,
    pub slot: f32,
    pub presence: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(text: &str) -> Leaderboard {
        Leaderboard::parse(text, "me")
    }

    fn drawn(board: &Leaderboard, score: u64, limit: usize) -> Vec<String> {
        board
            .standings(score, limit)
            .into_iter()
            .map(|row| row.entry.name)
            .collect()
    }

    #[test]
    fn a_row_is_a_name_a_score_and_maybe_an_accuracy() {
        let b = board("mrekk\t12345678\t99.21\tHDDT\nsw1t\t900\n");
        assert_eq!(b.rivals.len(), 2);
        assert_eq!(b.rivals[0].name, "mrekk");
        assert_eq!(b.rivals[0].accuracy, Some(99.21));
        assert_eq!(b.rivals[0].mods, "HDDT");
        assert_eq!(b.rivals[1].accuracy, None, "an unknown accuracy is fine");
        assert_eq!(b.rivals[1].mods, "", "and so are unknown mods");
    }

    #[test]
    fn a_row_can_carry_an_avatar_and_a_cover() {
        let b = board("mrekk\t900\t99.00\tHD\t/tmp/a.png\t/tmp/c.png\n");
        assert_eq!(
            b.rivals[0].avatar.as_deref(),
            Some(std::path::Path::new("/tmp/a.png"))
        );
        assert_eq!(
            b.rivals[0].cover.as_deref(),
            Some(std::path::Path::new("/tmp/c.png"))
        );

        let bare = board("sw1t\t900\t99.00\tHD\t\t\n");
        assert!(bare.rivals[0].avatar.is_none());
    }

    #[test]
    fn a_name_with_spaces_survives() {
        assert_eq!(board("Uika Misumi\t500\n").rivals[0].name, "Uika Misumi");
    }

    #[test]
    fn a_bad_row_is_dropped_and_the_rest_still_draw() {
        let b = board("good\t10\nnonsense\nbad\tnotanumber\nalso good\t20\n");
        assert_eq!(b.rivals.len(), 2);
    }

    #[test]
    fn the_players_own_row_is_never_taken_from_the_file() {
        let b = board("Me\t999999\nsomebody\t10\n");
        assert_eq!(b.rivals.len(), 1);
        assert_eq!(b.rivals[0].name, "somebody");
    }

    #[test]
    fn the_board_is_read_upwards() {
        let b = board("a\t300\nb\t200\nc\t100\n");

        assert_eq!(drawn(&b, 0, 5), ["me", "c", "b", "a"]);

        assert_eq!(drawn(&b, 1000, 5), ["c", "b", "a", "me"]);
    }

    #[test]
    fn the_board_moves_one_place_at_a_time_with_the_player_at_its_foot() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        let b = board(&field);
        let places = |score: u64| b.standings(score, 5).iter().map(|row| row.place).collect::<Vec<_>>();

        assert_eq!(places(1), [40, 39, 38, 37, 36]);
        assert!(b.standings(1, 5)[0].is_player);
        assert_eq!(places(1_500), [39, 38, 37, 36, 35], "one pass, one place");
        assert_eq!(places(2_500), [38, 37, 36, 35, 34]);

        let near_top = b.standings(38_500, 5);
        let mine = near_top.iter().find(|row| row.is_player).expect("drawn");
        assert_eq!(mine.slot, 2.0, "at the top of the field the player rises up the rows");
        assert_eq!(places(99_999), [4, 3, 2, 1, 0]);
    }

    #[test]
    fn passing_somebody_swaps_the_two_rows() {
        let b = board("a\t9000\nb\t8000\nc\t100\n");
        let slot_of = |rows: &[Row], name: &str| rows.iter().find(|row| row.entry.name == name).map(|row| row.slot);
        let before = b.standings(50, 5);
        let after = b.standings(200, 5);
        assert_eq!(slot_of(&before, "me"), Some(0.0));
        assert_eq!(slot_of(&before, "c"), Some(1.0));
        assert_eq!(slot_of(&after, "me"), Some(1.0), "the player rose");
        assert_eq!(slot_of(&after, "c"), Some(0.0), "and the passed row took their place");
    }

    #[test]
    fn a_pass_slides_the_rows_instead_of_swapping_them_at_once() {
        let b = board("a\t9000\nb\t8000\nc\t100\n");
        let score = |at: f64| if at < 1000.0 { 50 } else { 200 };
        let slot = |rows: &[Row], name: &str| rows.iter().find(|row| row.entry.name == name).map(|row| row.slot).unwrap();
        let still = b.moving(score, 900.0, 5);
        assert_eq!(slot(&still, "me"), 0.0);
        let midway = b.moving(score, 1000.0 + MOVE_MS / 3.0, 5);
        assert!(slot(&midway, "me") > 0.0 && slot(&midway, "me") < 1.0, "{midway:?}");
        assert!(slot(&midway, "c") > 0.0 && slot(&midway, "c") < 1.0);
        assert!(midway.last().unwrap().is_player, "the player's row passes over the others");
        let settled = b.moving(score, 1000.0 + MOVE_MS + 5.0, 5);
        assert_eq!(settled, b.standings(200, 5), "and the board comes to rest as it stands");
    }

    #[test]
    fn a_row_leaving_the_window_fades_while_a_new_one_comes_in() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        let b = board(&field);
        let score = |at: f64| if at < 1000.0 { 1_500 } else { 2_500 };
        let rows = b.moving(score, 1000.0 + MOVE_MS / 3.0, 5);
        assert_eq!(rows.len(), 6);
        let fading: Vec<&Row> = rows.iter().filter(|row| row.presence < 1.0).collect();
        assert_eq!(fading.len(), 2, "{rows:?}");
        assert!(fading.iter().all(|row| row.presence > 0.0));
    }

    #[test]
    fn overlapping_passes_do_not_jump_or_duplicate_live_places() {
        let b = board("A\t400\nB\t300\nC\t200\nD\t100");
        let score = |at: f64| match at {
            t if t < 1000.0 => 0,
            t if t < 1050.0 => 150,
            t if t < 1115.0 => 250,
            _ => 120, // a miss in a normalised scoring mode
        };
        let slot = |at| b.moving(score, at, 5).into_iter().find(|row| row.is_player).unwrap().slot;
        for at in [1000.0, 1050.0, 1115.0] {
            assert!((slot(at) - slot(at - 0.01)).abs() < 0.001, "jump at {at}");
        }
        assert!(slot(1050.0) > 0.0 && slot(1050.0) < 0.5);
        for ms in 950..1500 {
            let rows = b.moving(score, f64::from(ms), 5);
            let mut ranks = rows.iter().map(|row| row.place).collect::<Vec<_>>();
            ranks.sort_unstable();
            assert_eq!(ranks, [0, 1, 2, 3, 4], "{ms}: {rows:?}");
            let me = rows.iter().find(|row| row.is_player).unwrap();
            assert_eq!(me.entry.score, score(f64::from(ms)));
        }
        assert_eq!(b.moving(score, 1500.0, 5), b.standings(120, 5));
    }

    #[test]
    fn window_motion_is_bounded_and_independent_of_frame_order() {
        let b = board(&(1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect::<String>());
        let score = |at: f64| if (100.0..220.0).contains(&at) { 40_001 } else { 0 };
        for ms in (0..600).rev() {
            let t = f64::from(ms);
            let rows = b.moving(score, t, 5);
            assert!(rows.len() <= 6);
            let mut ranks = std::collections::HashSet::new();
            for row in &rows {
                assert!(ranks.insert(row.place), "{ms}: {rows:?}");
                assert!((0.0..=1.0).contains(&row.presence));
                assert!((0.0..=5.0).contains(&row.slot));
            }
            assert_eq!(rows.iter().filter(|row| row.is_player).count(), 1);
            assert_eq!(rows, b.moving(score, t, 5));
            assert_eq!(b.moving(score, t, 1).len(), 1);
        }
    }

    #[test]
    fn a_farm_board_keeps_only_the_best_attempt_and_no_copy_of_the_player() {
        let mut b = board("Chris\t20\n chris \t50\nME\t40\n \t70\nAlex\t30");
        b.player = "  cHrIs  ".into();
        b.prepare();
        assert_eq!(b.rivals.len(), 1);
        assert_eq!(b.rivals[0].name, "Alex");
        let mut b = board("Chris\t20\nchris\t50\nAlex\t30");
        b.prepare();
        assert_eq!(b.rivals.len(), 2);
        assert_eq!(b.rivals[0].score, 50);
    }

    #[test]
    fn the_pp_counter_follows_the_play_between_its_samples() {
        let mut b = board("a\t100\n");
        assert_eq!(b.pp_at(10.0), None);
        b.pace = vec![(100.0, 10.0), (200.0, 30.0)];
        assert_eq!(b.pp_at(50.0), Some(0.0));
        assert_eq!(b.pp_at(150.0), Some(20.0));
        assert_eq!(b.pp_at(900.0), Some(30.0));
    }

    #[test]
    fn a_place_is_out_of_everybody_not_out_of_the_five_drawn() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        let rows = board(&field).standings(1, 5);
        assert_eq!(
            rows[0].place, 40,
            "thirty-ninth reads as thirty-nine, not five"
        );
    }

    #[test]
    fn the_player_is_always_on_the_board() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        let b = board(&field);
        for score in [0, 5_000, 20_000, 39_500, 99_999] {
            assert!(
                b.standings(score, 5).iter().any(|row| row.is_player),
                "at {score}"
            );
        }
    }

    #[test]
    fn slots_are_positions_in_the_window_not_places_in_the_field() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        let rows = board(&field).standings(1, 5);
        let slots: Vec<f32> = rows.iter().map(|row| row.slot).collect();
        assert_eq!(slots, [0.0, 1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn a_tie_leaves_the_player_behind() {
        let b = board("a\t200\n");
        let rows = b.standings(200, 5);
        assert!(
            rows[0].is_player,
            "the player is drawn first, meaning last place"
        );
        assert_eq!(rows[1].entry.name, "a");
    }

    #[test]
    fn the_board_is_never_longer_than_it_is_allowed_to_be() {
        let field: String = (1..=40).map(|i| format!("p{i}\t{}\n", i * 1000)).collect();
        assert_eq!(board(&field).standings(1, 5).len(), 5);
    }
}
