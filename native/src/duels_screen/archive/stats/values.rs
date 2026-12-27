//! Derive match and player statistics from recorded rounds. No widget state,
//! canvas or theme is needed to evaluate a historical result.
use super::{accuracy, Played, ResultSheet, StatsMetric, Words};

#[derive(Debug, Default)]
pub(super) struct Picks {
    pub won: usize,
    pub total: usize,
}

#[derive(Debug, Default)]
pub(super) struct PlayerStats {
    pub total: Option<u64>,
    pub average: Option<f64>,
    pub peak: Option<f64>,
    pub combo: Option<i64>,
    pub misses: Option<u64>,
    pub mean: Option<u64>,
    pub best: Option<u64>,
    pub cost: Option<f64>,
    pub wins: u32,
    pub own: Picks,
    pub away: Picks,
}

impl PlayerStats {
    pub(super) fn from_rounds(sheet: &ResultSheet, player: i64, opponent: i64, wins: u32, cost: Option<f64>) -> Self {
        let key = player.to_string();
        let mut stats = Self { wins, ..Self::default() };
        let mut scores = Vec::with_capacity(sheet.rounds.len());
        for recorded in &sheet.rounds {
            let round = &recorded.round;
            if let Some(value) = round.scores.get(&key) {
                scores.push(value);
            }
            if let (Some(picker), Some(winner)) = (round.picked_by, round.winner) {
                let picks = if picker == player {
                    &mut stats.own
                } else if picker == opponent {
                    &mut stats.away
                } else {
                    continue;
                };
                picks.total += 1;
                picks.won += usize::from(winner == player);
            }
        }
        // Partial series still show individual rounds and known picks.
        // Never compare a partial sum or average with a complete series.
        if scores.is_empty() || scores.len() != sheet.rounds.len() {
            return stats;
        }

        stats.total = scores.iter().try_fold(0_u64, |sum, s| sum.checked_add(s.score.max(0) as u64));
        stats.mean = stats.total.and_then(|total| total.checked_div(scores.len() as u64));
        stats.best = scores.iter().map(|s| s.score.max(0) as u64).max();
        stats.misses = series_misses(&scores);
        stats.cost = cost;
        stats.combo = scores.iter().try_fold(0_i64, |peak, s| Some(peak.max(s.combo?)));
        if let Some((sum, peak)) = scores.iter().try_fold((0., 0_f64), |(sum, peak), s| {
            let value = accuracy(s)?;
            Some((sum + value, peak.max(value)))
        }) {
            stats.average = Some(sum / scores.len() as f64);
            stats.peak = Some(peak);
        }
        stats
    }
}

/// Tenths of a percent. Round once so the two displayed shares add up to 100%.
pub(super) fn share(left: Option<u64>, right: Option<u64>) -> Option<u32> {
    let (a, b) = (u128::from(left?), u128::from(right?));
    let total = a + b;
    (total > 0).then(|| ((a * 1000 + total / 2) / total) as u32)
}

#[derive(Default)]
pub(super) struct Highlights<'a> {
    pub closest: Option<(&'a str, i64, Option<i64>)>,
    pub biggest: Option<(&'a str, i64, Option<i64>)>,
    pub top_play: Option<(&'a str, i64, i64)>,
}

pub(super) fn series_highlights(sheet: &ResultSheet, a: i64, b: i64) -> Highlights<'_> {
    let (ka, kb) = (a.to_string(), b.to_string());
    let mut highlights = Highlights::default();
    for r in &sheet.rounds {
        let slot = r.round.slot.as_str();
        let sa = r.round.scores.get(&ka);
        let sb = r.round.scores.get(&kb);
        for (player, played) in [(a, sa), (b, sb)] {
            let Some(played) = played else { continue };
            let value = played.score.max(0);
            if highlights.top_play.is_none_or(|(_, _, best)| value > best) {
                highlights.top_play = Some((slot, player, value));
            }
        }
        if let (Some(pa), Some(pb)) = (sa, sb) {
            let (va, vb) = (pa.score.max(0), pb.score.max(0));
            let diff = (va - vb).abs();
            let who = r.round.winner.or(match va.cmp(&vb) {
                std::cmp::Ordering::Greater => Some(a),
                std::cmp::Ordering::Less => Some(b),
                std::cmp::Ordering::Equal => None,
            });
            if highlights.closest.is_none_or(|(_, gap, _)| diff < gap) {
                highlights.closest = Some((slot, diff, who));
            }
            if highlights.biggest.is_none_or(|(_, gap, _)| diff > gap) {
                highlights.biggest = Some((slot, diff, who));
            }
        }
    }
    highlights
}

#[derive(Debug, Default)]
pub(super) struct ModGroupStats<'a> {
    pub group: &'a str,
    pub wins_a: u32,
    pub wins_b: u32,
    accuracy_a: Average,
    accuracy_b: Average,
    stars: Average,
}

#[derive(Debug, Default)]
struct Average {
    sum: f64,
    count: usize,
}

impl Average {
    fn add(&mut self, value: Option<f64>) {
        if let Some(value) = value {
            self.sum += value;
            self.count += 1;
        }
    }

    fn value(&self) -> Option<f64> {
        (self.count != 0).then(|| self.sum / self.count as f64)
    }
}

impl ModGroupStats<'_> {
    pub(super) fn accuracy(&self) -> [Option<f64>; 2] {
        [self.accuracy_a.value(), self.accuracy_b.value()]
    }

    pub(super) fn stars(&self) -> Option<f64> {
        self.stars.value()
    }
}

fn slot_mod_group(slot: &str) -> &str {
    slot.get(..2).filter(|prefix| prefix.is_ascii()).unwrap_or(slot)
}

pub(super) fn mod_breakdown(sheet: &ResultSheet, a: i64, b: i64) -> Vec<ModGroupStats<'_>> {
    let (ka, kb) = (a.to_string(), b.to_string());
    // At most six standard groups. Keep custom groups in first-played order.
    let mut groups: Vec<ModGroupStats<'_>> = Vec::with_capacity(sheet.rounds.len().min(6));
    for r in &sheet.rounds {
        let group = slot_mod_group(&r.round.slot);
        let index = groups.iter().position(|g| g.group == group).unwrap_or_else(|| {
            groups.push(ModGroupStats {
                group,
                ..Default::default()
            });
            groups.len() - 1
        });
        let item = &mut groups[index];
        if r.round.winner == Some(a) {
            item.wins_a += 1;
        } else if r.round.winner == Some(b) {
            item.wins_b += 1;
        }
        item.accuracy_a.add(r.round.scores.get(&ka).and_then(accuracy));
        item.accuracy_b.add(r.round.scores.get(&kb).and_then(accuracy));
        let stars = sheet
            .pool
            .iter()
            .find(|e| e.slot == r.round.slot)
            .and_then(|e| e.stars)
            .filter(|v| *v > 0.);
        item.stars.add(stars.map(f64::from));
    }
    groups.sort_by_key(|g| match g.group {
        "NM" => 0,
        "HD" => 1,
        "HR" => 2,
        "DT" => 3,
        "FM" => 4,
        "TB" => 5,
        _ => 6,
    });
    groups
}

pub(super) fn metric_advantage(key: &str, lv: f64, rv: f64, lower_better: bool) -> Option<(usize, f32)> {
    if lv < 0. || rv < 0. {
        return None;
    }
    let diff = (lv - rv).abs();
    if diff < 1e-9 {
        return None;
    }
    let leader = usize::from((lv < rv) != lower_better);
    let strength = match key {
        "archive-accuracy" | "archive-peak" => (diff / 12.0).clamp(0.14, 1.0) as f32,
        "duels-match-cost" => (diff / 0.8).clamp(0.14, 1.0) as f32,
        "archive-own" | "archive-away" => diff.clamp(0.14, 1.0) as f32,
        _ => (diff / lv.max(rv).max(1e-6)).clamp(0.14, 1.0) as f32,
    };
    Some((leader, strength))
}

pub(super) fn metric_delta(w: &Words, key: &str, lv: f64, rv: f64) -> Option<String> {
    let diff = (lv - rv).abs();
    if diff < 1e-9 {
        return None;
    }
    match key {
        "archive-accuracy" | "archive-peak" => Some(format!("+{}%", w.decimal(diff, 2))),
        "archive-combo" => Some(format!("+{}x", w.lang().group(diff.round() as u64))),
        "archive-misses" => Some(format!("−{}", w.lang().group(diff.round() as u64))),
        "archive-average" | "archive-best" => Some(format!("+{}", compact_score(diff.round() as i64))),
        "duels-match-cost" => Some(format!("+{}", w.decimal(diff, 2))),
        _ => None,
    }
}

pub(super) fn round_metric_series(sheet: &ResultSheet, ids: [i64; 2], metric: StatsMetric) -> Vec<[Option<f64>; 2]> {
    let keys = ids.map(|id| id.to_string());
    sheet
        .rounds
        .iter()
        .map(|r| {
            std::array::from_fn(|i| {
                let s = r.round.scores.get(&keys[i])?;
                match metric {
                    StatsMetric::Score => Some(s.score.max(0) as f64),
                    StatsMetric::Accuracy => accuracy(s),
                    StatsMetric::Combo => s.combo.map(|c| c.max(0) as f64),
                    StatsMetric::Misses => s.misses.map(|m| m as f64),
                }
            })
        })
        .collect()
}

pub(super) fn format_metric_value(metric: StatsMetric, v: f64) -> String {
    match metric {
        StatsMetric::Score => compact_score(v.round() as i64),
        StatsMetric::Accuracy => format!("{v:.1}%"),
        StatsMetric::Combo => format!("{}x", v.round() as i64),
        StatsMetric::Misses => format!("{}", v.round() as i64),
    }
}

fn series_misses(scores: &[&Played]) -> Option<u64> {
    scores
        .iter()
        .any(|s| s.misses.is_some())
        .then(|| scores.iter().map(|s| u64::from(s.misses.unwrap_or(0))).sum())
}

pub(super) fn series_match_cost(sheet: &ResultSheet, a: i64, b: i64) -> Option<(f64, f64)> {
    let (a_id, b_id) = (a.to_string(), b.to_string());
    let mut sum_a = 0.0;
    let mut sum_b = 0.0;
    let mut n = 0usize;
    for r in &sheet.rounds {
        let (Some(pa), Some(pb)) = (r.round.scores.get(&a_id), r.round.scores.get(&b_id)) else {
            continue;
        };
        let (sa, sb) = (pa.score.max(0) as f64, pb.score.max(0) as f64);
        let avg = (sa + sb) / 2.0;
        if avg <= 0.0 {
            continue;
        }
        sum_a += sa / avg;
        sum_b += sb / avg;
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let factor = (2.0 / (n as f64 + 2.0)) * 1.2;
    Some((sum_a * factor, sum_b * factor))
}

pub(super) fn compact_score(v: i64) -> String {
    if v >= 1_000_000 {
        format!("{:.2}M", v as f64 / 1_000_000.)
    } else if v >= 100_000 {
        format!("{}k", (v + 500) / 1_000)
    } else if v >= 10_000 {
        format!("{:.1}k", v as f64 / 1_000.)
    } else {
        v.to_string()
    }
}

#[cfg(test)]
fn round_scores(sheet: &ResultSheet, ids: [i64; 2]) -> Vec<[Option<i64>; 2]> {
    let keys = ids.map(|id| id.to_string());
    sheet
        .rounds
        .iter()
        .map(|r| std::array::from_fn(|i| r.round.scores.get(&keys[i]).map(|s| s.score.max(0))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_share_distinguishes_zero_from_missing_results() {
        assert_eq!(share(None, Some(99)), None);
        assert_eq!(share(Some(99), None), None);
        assert_eq!(share(Some(0), Some(0)), None);
        assert_eq!(share(Some(0), Some(99)), Some(0));
        assert_eq!(share(Some(99), Some(0)), Some(1000));
        assert_eq!(share(Some(u64::MAX), Some(u64::MAX)), Some(500));
    }

    #[test]
    fn short_and_non_ascii_slots_are_safe_to_group() {
        for name in ["", "T", "AЖ", "曲目", "тб", "TB"] {
            assert_eq!(slot_mod_group(name), name);
        }
        assert_eq!(slot_mod_group("NM3"), "NM");
    }

    #[test]
    fn incomplete_results_keep_known_wins_but_do_not_invent_full_series_totals() {
        use crate::duels::RecordedRound;
        let mut first = RecordedRound {
            round: Default::default(),
            title: None,
        };
        first.round.scores.insert(
            "7".into(),
            Played {
                score: 15,
                accuracy: Some(0.75),
                combo: Some(3),
                ..Default::default()
            },
        );
        first.round.picked_by = Some(7);
        first.round.winner = Some(7);
        let mut second = RecordedRound {
            round: Default::default(),
            title: None,
        };
        second.round.picked_by = Some(8);
        second.round.winner = Some(8);
        let mut sheet = ResultSheet {
            rounds: vec![first, second],
            ..Default::default()
        };
        let stats = PlayerStats::from_rounds(&sheet, 7, 8, 1, Some(1.));
        assert_eq!(
            (stats.own.won, stats.own.total, stats.away.won, stats.away.total),
            (1, 1, 0, 1)
        );
        assert_eq!(
            (stats.total, stats.average, stats.cost, stats.combo),
            (None, None, None, None)
        );
        sheet.rounds[1].round.scores.insert(
            "7".into(),
            Played {
                score: 25,
                accuracy: Some(95.),
                ..Default::default()
            },
        );
        let stats = PlayerStats::from_rounds(&sheet, 7, 8, 1, Some(1.));
        assert_eq!((stats.total, stats.average, stats.combo), (Some(40), Some(85.), None));
        assert_eq!(
            (stats.mean, stats.peak, stats.cost, stats.best),
            (Some(20), Some(95.), Some(1.), Some(25))
        );
    }

    #[test]
    fn chart_preserves_missing_scores_and_the_viewers_side() {
        use crate::duels::RecordedRound;
        let mut first = RecordedRound {
            round: Default::default(),
            title: None,
        };
        first.round.scores.insert(
            "7".into(),
            Played {
                score: 0,
                ..Default::default()
            },
        );
        let mut second = RecordedRound {
            round: Default::default(),
            title: None,
        };
        second.round.scores.insert(
            "8".into(),
            Played {
                score: 42,
                ..Default::default()
            },
        );
        second.round.scores.insert(
            "7".into(),
            Played {
                score: 36,
                ..Default::default()
            },
        );
        let sheet = ResultSheet {
            rounds: vec![first, second],
            ..Default::default()
        };
        assert_eq!(round_scores(&sheet, [8, 7]), [[None, Some(0)], [Some(42), Some(36)]]);
    }

    #[test]
    fn misses_and_match_cost_handle_partial_zero_miss_and_round_weights() {
        let zero_omitted = Played {
            score: 982_490,
            misses: None,
            ..Default::default()
        };
        let with_misses = Played {
            score: 43_991,
            misses: Some(170),
            ..Default::default()
        };
        assert_eq!(series_misses(&[&zero_omitted, &with_misses]), Some(170));
        assert_eq!(series_misses(&[&zero_omitted]), None);

        assert_eq!(compact_score(1_033_205), "1.03M");
        assert_eq!(compact_score(982_490), "982k");
        assert_eq!(compact_score(78_473), "78.5k");
        assert_eq!(compact_score(62), "62");

        use crate::duels::RecordedRound;
        let mut r = RecordedRound {
            round: Default::default(),
            title: None,
        };
        r.round.scores.insert(
            "1".into(),
            Played {
                score: 600_000,
                ..Default::default()
            },
        );
        r.round.scores.insert(
            "2".into(),
            Played {
                score: 200_000,
                ..Default::default()
            },
        );
        let sheet = ResultSheet {
            rounds: vec![r],
            ..Default::default()
        };
        let (mc_a, mc_b) = series_match_cost(&sheet, 1, 2).unwrap();
        assert!((mc_a - 1.2).abs() < 1e-6);
        assert!((mc_b - 0.4).abs() < 1e-6);
    }

    #[test]
    fn stats_highlights_margins_and_mod_breakdown_compute_from_rounds() {
        use crate::duels::{Entry, RecordedRound};
        let mut r1 = RecordedRound {
            round: Default::default(),
            title: None,
        };
        r1.round.ordinal = 1;
        r1.round.slot = "NM1".into();
        r1.round.picked_by = Some(1);
        r1.round.winner = Some(1);
        r1.round.scores.insert(
            "1".into(),
            Played {
                score: 900_000,
                accuracy: Some(98.5),
                combo: Some(500),
                misses: Some(1),
                mods: vec![],
            },
        );
        r1.round.scores.insert(
            "2".into(),
            Played {
                score: 850_000,
                accuracy: Some(97.0),
                combo: Some(420),
                misses: Some(3),
                mods: vec![],
            },
        );

        let mut r2 = RecordedRound {
            round: Default::default(),
            title: None,
        };
        r2.round.ordinal = 2;
        r2.round.slot = "DT2".into();
        r2.round.picked_by = Some(1);
        r2.round.winner = Some(2);
        r2.round.scores.insert(
            "1".into(),
            Played {
                score: 400_000,
                accuracy: Some(91.0),
                combo: Some(200),
                misses: Some(12),
                mods: vec![],
            },
        );
        r2.round.scores.insert(
            "2".into(),
            Played {
                score: 700_000,
                accuracy: Some(95.0),
                combo: Some(380),
                misses: Some(2),
                mods: vec![],
            },
        );

        let sheet = ResultSheet {
            duel: None,
            rounds: vec![r1, r2],
            pool: vec![
                Entry {
                    slot: "NM1".into(),
                    stars: Some(6.2),
                    ..Default::default()
                },
                Entry {
                    slot: "DT2".into(),
                    stars: Some(6.8),
                    ..Default::default()
                },
            ],
        };
        let hi = series_highlights(&sheet, 1, 2);
        assert_eq!(hi.closest, Some(("NM1", 50_000, Some(1))));
        assert_eq!(hi.biggest, Some(("DT2", 300_000, Some(2))));
        assert_eq!(hi.top_play, Some(("NM1", 1, 900_000)));
        let a = PlayerStats::from_rounds(&sheet, 1, 2, 1, None);
        let b = PlayerStats::from_rounds(&sheet, 2, 1, 1, None);
        assert_eq!((a.total, b.total), (Some(1_300_000), Some(1_550_000)));
        assert_eq!(share(a.total, b.total), Some(456));

        let acc_series = round_metric_series(&sheet, [1, 2], StatsMetric::Accuracy);
        assert_eq!(acc_series, vec![[Some(98.5), Some(97.0)], [Some(91.0), Some(95.0)]]);
        let miss_series = round_metric_series(&sheet, [1, 2], StatsMetric::Misses);
        assert_eq!(miss_series, vec![[Some(1.0), Some(3.0)], [Some(12.0), Some(2.0)]]);

        let mods = mod_breakdown(&sheet, 1, 2);
        assert_eq!(mods.len(), 2);
        assert_eq!((mods[0].group, mods[0].wins_a, mods[0].wins_b), ("NM", 1, 0));
        assert_eq!((mods[1].group, mods[1].wins_a, mods[1].wins_b), ("DT", 0, 1));
        assert_eq!(mods[0].accuracy(), [Some(98.5), Some(97.)]);
        let mut again = sheet.rounds[1].clone();
        again.round.slot = "NM2".into();
        again.round.scores.remove("2");
        let mut longer = sheet;
        longer.rounds.push(again);
        let groups = mod_breakdown(&longer, 1, 2);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].accuracy(), [Some(94.75), Some(97.)]);
        assert_eq!(groups[0].stars(), longer.pool[0].stars.map(f64::from));
    }

    #[test]
    fn metric_advantage_and_delta_scale_by_metric_type() {
        let w = Words::new(crate::lang::Lang::En);
        assert_eq!(metric_advantage("archive-accuracy", 95.0, 95.0, false), None);
        assert_eq!(
            metric_advantage("archive-misses", 4.0, 12.0, true),
            Some((0, (8.0f64 / 12.0) as f32))
        );
        let (acc_lead, acc_str) = metric_advantage("archive-accuracy", 91.0, 97.0, false).unwrap();
        assert_eq!(acc_lead, 1);
        assert!((acc_str - 0.5).abs() < 1e-6);
        assert_eq!(metric_delta(&w, "archive-accuracy", 91.0, 97.0), Some("+6.00%".into()));
        assert_eq!(metric_delta(&w, "archive-misses", 4.0, 12.0), Some("−8".into()));
        assert_eq!(
            metric_delta(&w, "archive-average", 240_000.0, 360_000.0),
            Some("+120k".into())
        );
        assert_eq!(metric_delta(&w, "duels-won", 3.0, 2.0), None);
    }
}
