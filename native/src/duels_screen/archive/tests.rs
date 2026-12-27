use super::state::{Page, Request, BUFFER, CLOSED_COVERS, COVER_CACHE_LIMIT, COVER_RETRY_AFTER};
use super::*;
use std::collections::HashMap;

fn requested_page(state: &mut State, action: Message, expected: ArchiveQuery) -> RequestId {
    let Some(Effect::ArchivePage(id, query)) = state.update(action) else {
        panic!("expected a page request")
    };
    assert_eq!(query, expected);
    assert_eq!(state.request, Request::Fetching(id));
    id
}

fn requested_result(state: &mut State, duel: Running) -> RequestId {
    let expected = duel.id.clone();
    let Some(Effect::ArchiveResult(request, id)) = state.update(Message::Select(duel)) else {
        panic!("expected a result request")
    };
    assert_eq!(id, expected);
    request
}

fn typed(state: &mut State, name: &str) -> RequestId {
    let Some(Effect::ArchiveSearch(id)) = state.update(Message::Type(name.into())) else {
        panic!("expected a search delay")
    };
    assert_eq!(state.request, Request::Debouncing(id));
    id
}

fn scrolled(first: usize) -> Message {
    Message::Scrolled {
        first,
        visible: 9,
        offset: first as f32 * 87.,
    }
}

#[test]
fn filtering_scrolls_once_and_normal_scroll_events_do_not_feed_back() {
    let mut parent = crate::duels_screen::State::default();
    let mut send = |event| parent.update(Parent::Archive(event), 0);
    send(Message::Open);
    assert!(send(scrolled(22)).is_empty());
    assert!(send(scrolled(0)).is_empty());
    assert!(send(scrolled(15)).is_empty());
    assert!(matches!(
        send(Message::Type("name".into())).as_slice(),
        [Effect::ArchiveSearch(_), Effect::ArchiveScroll(0.)]
    ));
    assert!(send(scrolled(0)).is_empty());
    assert!(send(Message::Type("name".into())).is_empty());
}

#[cfg(feature = "gpu-tests")]
#[test]
fn history_widgets_restore_the_same_row_after_opening_a_result_in_both_layouts() {
    use iced::advanced::{
        clipboard,
        layout::Limits,
        renderer::Headless,
        widget::{operation, Tree},
        Layout, Shell,
    };
    use iced::widget::{scrollable::AbsoluteOffset, Id};
    use iced::{mouse, window, Event, Rectangle, Renderer, Size};
    let renderer = iced_test::futures::futures::executor::block_on(<Renderer as Headless>::new(
        theme::SANS,
        iced::Pixels(14.),
        Some("wgpu"),
    ))
    .unwrap();
    let words = Words::new(crate::lang::Lang::En);
    for width in [720., 1200.] {
        let mut tree = Tree::empty();
        let mut redraw = |parent: &crate::duels_screen::State, scroll: Option<f32>| {
            let mut view = parent.archive.view(parent, &words, 1_800_000_000, width).unwrap();
            tree.diff(&view);
            let widget = view.as_widget_mut();
            let size = Size::new(width, 630.);
            let node = widget.layout(&mut tree, &renderer, &Limits::new(Size::ZERO, size));
            let layout = Layout::new(&node);
            if let Some(y) = scroll {
                let mut move_to = operation::scrollable::scroll_to(Id::new(LIST_ID), AbsoluteOffset { x: None, y: Some(y) });
                widget.operate(&mut tree, layout, &renderer, &mut move_to);
            }
            let mut messages = vec![];
            widget.update(
                &mut tree,
                &Event::Window(window::Event::RedrawRequested(std::time::Instant::now())),
                layout,
                mouse::Cursor::Unavailable,
                &renderer,
                &mut clipboard::Null,
                &mut Shell::new(&mut messages),
                &Rectangle::with_size(size),
            );
            messages.into_iter().find_map(|event| match event {
                Parent::Archive(Message::Scrolled { first, visible, offset }) => Some((first, visible, offset)),
                _ => None,
            })
        };
        let mut parent = crate::duels_screen::State::default();
        let query = requested_page(&mut parent.archive, Message::Open, Default::default());
        let duels = (0..100)
            .map(|i| Running {
                id: i.to_string(),
                seconds_ago: Some((i / 5) * 86_400),
                players: vec![Seat::default(), Seat::default()],
                ..Default::default()
            })
            .collect();
        parent.archive.update(Message::Loaded(
            query,
            Ok(ArchivePage {
                duels,
                ..Default::default()
            }),
        ));
        let y = 40. * layout::STRIDE + 8. * layout::DAY + 7.;
        let (first, visible, offset) = redraw(&parent, Some(y)).expect("the list reports its viewport");
        assert_eq!((first, offset), (40, y));
        parent.archive.update(Message::Scrolled { first, visible, offset });
        assert_eq!(redraw(&parent, None), None, "virtual rows must preserve the scroll extent");
        let duel = parent.archive.rows[first].clone();
        parent.archive.update(Message::Select(duel));
        redraw(&parent, None);
        let Some(Effect::ArchiveScroll(restore)) = parent.archive.update(Message::Back) else {
            panic!("no scroll restoration")
        };
        assert_eq!(redraw(&parent, Some(restore)), Some((first, visible, offset)));
    }
}

#[cfg(feature = "gpu-tests")]
#[test]
fn a_partial_history_entry_shows_progress_and_a_working_retry_before_empty_rounds() {
    let mut parent = crate::duels_screen::State::default();
    let words = Words::new(crate::lang::Lang::En);
    let first = requested_result(&mut parent.archive, listed("aba", "A", "rated"));
    let make = |parent: &crate::duels_screen::State| {
        let page = parent.archive.view(parent, &words, 1_800_000_000, 790.).unwrap();
        iced_test::Simulator::with_size(crate::gallery::settings_once(), iced::Size::new(790., 520.), page)
    };
    let mut loading = make(&parent);
    assert!(loading.find(words.t("archive-result-loading")).is_ok());
    assert!(loading.find(words.t("duels-history-no-rounds")).is_err());
    parent.update(Parent::Archive(Message::Result(first, Err("offline".into()))), 0);
    let mut failed = make(&parent);
    failed.click(words.t("once-more")).expect("retry");
    let retry = failed.into_messages().next().unwrap();
    let effects = parent.update(retry, 0);
    let [Effect::ArchiveResult(request, id)] = effects.as_slice() else {
        panic!("expected retry")
    };
    assert_eq!(id, "aba");
    assert_ne!(*request, first);
    parent.update(Parent::Archive(Message::Result(*request, Ok(ResultSheet::default()))), 0);
    assert!(make(&parent).find(words.t("duels-history-no-rounds")).is_ok());
}

fn listed(id: &str, name: &str, mode: &str) -> Running {
    Running {
        id: id.into(),
        mode: mode.into(),
        players: vec![Seat {
            name: Some(name.into()),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn filtering_keeps_matching_games_until_the_first_page_replaces_them() {
    let mut state = State::default();
    let first = requested_page(&mut state, Message::Open, Default::default());
    state.update(Message::Loaded(
        first,
        Ok(ArchivePage {
            duels: vec![listed("a", "One", "direct"), listed("b", "Two", "rated")],
            next: Some("older".into()),
            ..Default::default()
        }),
    ));
    state.update(scrolled(1));
    let delay = typed(&mut state, "tW");
    assert_eq!(state.count(), 1);
    assert_eq!(state.row(0).id, "b");
    assert!(state.next.is_none());
    assert_eq!(state.scroll_y(), 0.);
    assert_eq!(state.update(Message::More), None);
    let request = ArchiveQuery {
        name: "tW".into(),
        mode: Some("rated"),
        ..Default::default()
    };
    let filter = requested_page(&mut state, Message::Filter(Some("rated")), request.clone());
    assert_eq!(
        state.update(Message::Search(delay)),
        None,
        "the delayed input must not duplicate the filter request"
    );
    state.update(Message::Loaded(filter, Err("offline".into())));
    assert!(matches!(state.request, Request::Failed(_)));
    assert_eq!(state.count(), 1);
    let retry = requested_page(&mut state, Message::More, request);
    state.update(Message::Loaded(
        retry,
        Ok(ArchivePage {
            duels: vec![listed("c", "Two", "rated")],
            ..Default::default()
        }),
    ));
    assert_eq!(state.request, Request::Idle);
    assert_eq!(state.rows.len(), 1);
    assert_eq!(state.rows[0].id, "c");
    requested_page(&mut state, Message::Reset, Default::default());
    assert_eq!(state.query, ArchiveQuery::default());
}

#[test]
fn backspacing_restores_local_rows_and_only_requests_art_for_the_visible_search() {
    let mut state = State::default();
    let id = requested_page(&mut state, Message::Open, Default::default());
    let mut red = listed("1", "Red", "rated");
    red.cover_set = Some(41);
    let mut blue = listed("2", "Blue", "direct");
    blue.cover_set = Some(42);
    state.update(Message::Loaded(
        id,
        Ok(ArchivePage {
            duels: vec![red, blue],
            ..Default::default()
        }),
    ));
    typed(&mut state, "blux");
    assert_eq!(state.count(), 0);
    typed(&mut state, "blu");
    assert_eq!(state.count(), 1);
    assert_eq!(state.row(0).id, "2");
    let mut effects = Vec::new();
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert_eq!(effects, [Effect::ArchiveCover(42)]);
    let cleared = requested_page(&mut state, Message::Type(String::new()), Default::default());
    assert_eq!(state.count(), 2);
    assert_eq!(state.row(0).id, "1");
    state.update(Message::Loaded(cleared, Ok(Default::default())));
    assert_eq!(state.count(), 0);
}

#[test]
fn returning_to_history_restores_the_scroll_position_and_drops_detail_only_state() {
    let mut state = State::default();
    state.update(Message::Open);
    state.update(scrolled(42));
    let first = requested_result(&mut state, listed("a", "A", "rated"));
    state.update(Message::Tab(Tab::Stats));
    state.update(Message::StatsMetric(StatsMetric::Misses));
    state.update(scrolled(0));
    assert_eq!(state.update(Message::Back), Some(Effect::ArchiveScroll(42. * 87.)));
    state.update(Message::Select(listed("b", "B", "rated")));
    state.update(Message::Result(first, Err("old response".into())));
    let selected = state.selected().unwrap();
    assert!(selected.sheet.is_none());
    assert_eq!(selected.tab, Tab::Rounds);
    assert_eq!(selected.metric, StatsMetric::Score);
}

#[test]
fn repeated_visits_do_not_accept_the_old_page_or_the_old_result_even_for_the_same_game() {
    let mut state = State::default();
    let old = requested_page(&mut state, Message::Open, Default::default());
    state.update(Message::Back);
    let current = requested_page(&mut state, Message::Open, Default::default());
    state.update(Message::Loaded(old, Err("offline".into())));
    assert_eq!(state.request, Request::Fetching(current));

    let duel = listed("1", "same", "rated");
    let previous = requested_result(&mut state, duel.clone());
    state.update(Message::Back);
    let latest = requested_result(&mut state, duel.clone());
    state.update(Message::Result(previous, Err("late".into())));
    assert!(state.selected().unwrap().sheet.is_none());
    state.update(Message::Loaded(
        current,
        Ok(ArchivePage {
            duels: vec![duel],
            ..Default::default()
        }),
    ));
    assert_eq!(state.rows.len(), 1);
    state.update(Message::Result(latest, Ok(Default::default())));
    assert!(matches!(state.selected().unwrap().sheet, Some(Ok(_))));
}

#[test]
fn retyping_a_name_ignores_the_first_delay_and_a_superseded_request() {
    let mut state = State::default();
    state.update(Message::Open);
    let first = typed(&mut state, "a");
    typed(&mut state, "ab");
    let second = typed(&mut state, "a");
    assert_eq!(state.update(Message::Search(first)), None);
    let query = ArchiveQuery {
        name: "a".into(),
        ..Default::default()
    };
    let old = requested_page(&mut state, Message::Search(second), query.clone());
    typed(&mut state, "ab");
    let third = typed(&mut state, "a");
    let new = requested_page(&mut state, Message::Search(third), query);
    state.update(Message::Loaded(old, Ok(Default::default())));
    assert_eq!(state.request, Request::Fetching(new));
}

#[test]
fn closed_history_rejects_late_pages_searches_and_artwork() {
    let mut state = State::default();
    let query = requested_page(&mut state, Message::Open, Default::default());
    let delay = typed(&mut state, "x");
    state.update(Message::Back);
    for late in [
        Message::Search(delay),
        Message::Loaded(
            query,
            Ok(ArchivePage {
                duels: vec![listed("x", "x", "rated")],
                ..Default::default()
            }),
        ),
        Message::Cover(3, Some(image::Handle::from_rgba(1, 1, vec![1; 4]))),
        Message::More,
    ] {
        assert_eq!(state.update(late), None);
    }
    assert!(!state.is_browsing());
    assert!(state.rows.is_empty() && state.covers.is_empty());
}

#[test]
fn archive_loads_only_nearby_covers_and_keeps_a_small_cache_when_closed() {
    let mut state = State::default();
    state.update(Message::Open);
    state.rows = (1..=250)
        .map(|id| Running {
            cover_set: Some(id),
            ..Default::default()
        })
        .collect();
    let art = image::Handle::from_rgba(1, 1, vec![255; 4]);
    let existing = HashMap::new();
    for first in [0, 100, 145, 75, 0] {
        state.update(scrolled(first));
        let mut loaded = 0;
        loop {
            let mut effects = vec![];
            state.fetch_covers(&existing, &mut effects);
            assert!(state.covers.len() <= COVER_CACHE_LIMIT);
            assert!(effects.len() <= 4);
            if effects.is_empty() {
                break;
            }
            for effect in effects {
                let Effect::ArchiveCover(id) = effect else {
                    panic!("unexpected effect")
                };
                assert!((first.saturating_sub(BUFFER) + 1..=first + state.ahead()).contains(&(id as usize)));
                state.update(Message::Cover(id, Some(art.clone())));
                loaded += 1;
                assert!(loaded <= COVER_CACHE_LIMIT, "a visible row was evicted and requested again");
            }
        }
        assert!(state.covers.contains_key(&(first as i64 + 1)));
    }
    state.update(Message::Back);
    assert_eq!(state.covers.len(), CLOSED_COVERS);
    state.update(Message::Cover(999, Some(art)));
    assert!(!state.covers.contains_key(&999));
    assert_eq!(state.covers.len(), state.cover_order.len());
}

#[test]
fn covers_follow_the_viewport_across_pages_and_back() {
    let mut state = State::default();
    state.update(Message::Open);
    state.rows = (1..=90)
        .map(|id| Running {
            cover_set: Some(id),
            ..Default::default()
        })
        .collect();
    let mut effects = vec![];
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert!(effects.contains(&Effect::ArchiveCover(1)));
    assert_eq!(effects.len(), 4);
    state.fetching.clear();
    effects.clear();
    state.update(scrolled(70));
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert!(effects.contains(&Effect::ArchiveCover(71)));
    state.fetching.clear();
    effects.clear();
    state.update(scrolled(0));
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert!(effects.contains(&Effect::ArchiveCover(1)));
}

#[test]
fn selecting_a_recent_duel_opens_a_browsable_history() {
    let mut state = State::default();
    let row = Running {
        id: "recent".into(),
        ..Running::default()
    };
    let first = requested_result(&mut state, row);
    assert!(state.is_browsing() && state.selected().is_some());
    state.update(Message::Result(first, Err("offline".into())));
    let retry = state.selected().unwrap().duel.clone();
    assert_ne!(requested_result(&mut state, retry), first);
    state.update(Message::Back);
    assert!(!state.is_browsing() && state.selected().is_none());
}

#[test]
fn closing_a_result_ignores_late_reads_and_keeps_older_pages() {
    let mut state = State::default();
    let first = requested_page(&mut state, Message::Open, Default::default());
    let row = Running {
        id: "a".into(),
        ..Running::default()
    };
    state.update(Message::Loaded(
        first,
        Ok(ArchivePage {
            duels: vec![row.clone()],
            next: Some(row.id.clone()),
            ..Default::default()
        }),
    ));
    let next = requested_page(
        &mut state,
        Message::More,
        ArchiveQuery {
            before: Some(row.id.clone()),
            ..Default::default()
        },
    );
    assert_eq!(state.update(Message::More), None);
    let result = requested_result(&mut state, row);
    state.update(Message::Back);
    state.update(Message::Result(result, Ok(Default::default())));
    state.update(Message::Loaded(next, Ok(ArchivePage::default())));
    assert!(state.selected().is_none() && state.is_browsing() && state.next.is_none());
    assert_eq!(state.rows.len(), 1);
}

#[test]
fn search_ignores_outdated_pages_and_filters_legacy_results() {
    let mut state = State::default();
    let first = requested_page(&mut state, Message::Open, Default::default());
    let delay = typed(&mut state, "mosh");
    let request = requested_page(
        &mut state,
        Message::Filter(Some("rated")),
        ArchiveQuery {
            name: "mosh".into(),
            mode: Some("rated"),
            ..Default::default()
        },
    );
    state.update(Message::Loaded(first, Ok(Default::default())));
    assert_eq!(state.request, Request::Fetching(request));
    assert_eq!(state.update(Message::Search(delay)), None);
    let mut row = Running {
        mode: "rated".into(),
        players: vec![Seat {
            name: Some("hMosha".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut page = ArchivePage::default();
    page.duels.push(row.clone());
    row.mode = "direct".into();
    page.duels.push(row);
    state.update(Message::Loaded(request, Ok(page)));
    assert_eq!(state.rows.len(), 1);
    assert_eq!(state.rows[0].mode, "rated");
}

#[test]
fn archived_colours_follow_the_recorded_side_even_when_the_viewer_moves_left() {
    let duel = Running {
        players: vec![
            Seat {
                player: 1,
                side: Some("A".into()),
                ..Default::default()
            },
            Seat {
                player: 2,
                side: Some("B".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let (left, right, _, _) = ordered(&duel, Some(2)).unwrap();
    assert_eq!(player_colour(left), super::super::SIDE_B);
    assert_eq!(player_colour(right), super::super::SIDE_A);
    assert_eq!(player_colour(&Seat::default()), INK);
}

#[test]
fn viewer_on_side_b_keeps_their_own_score() {
    let duel = Running {
        players: vec![
            Seat {
                player: 1,
                ..Default::default()
            },
            Seat {
                player: 2,
                ..Default::default()
            },
        ],
        wins: crate::duels::Wins { a: 0, b: 3 },
        ..Default::default()
    };
    let (left, right, x, y) = ordered(&duel, Some(2)).unwrap();
    assert_eq!((left.player, right.player, x, y), (2, 1, 3, 0));
    assert_eq!(ordered(&duel, Some(3)).unwrap().0.player, 1);
}

#[test]
fn legacy_rounds_work_without_pool_data() {
    let sheet: ResultSheet =
        serde_json::from_str(r#"{"rounds":[{"ordinal":1,"slot":"NM1","scores":{"1":{"score":300}}}]}"#).unwrap();
    assert!(sheet.pool.is_empty() && sheet.duel.is_none());
    assert_eq!(sheet.rounds[0].round.scores["1"].misses, None);
    let mut state = State::default();
    state.update(Message::Tab(Tab::Stats));
    state.update(Message::Select(Default::default()));
    assert_eq!(state.selected().unwrap().tab, Tab::Rounds);
}

#[test]
fn covers_stay_cached_while_scrolling_returning_and_retrying() {
    let mut state = State::default();
    state.page = Page::History;
    state.rows = (1..=90)
        .map(|id| Running {
            id: format!("d-{id}"),
            cover_set: Some(id),
            ..Default::default()
        })
        .collect();
    let dummy = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 255]);
    state.fetching.insert(1);
    state.update(Message::Cover(1, Some(dummy.clone())));
    assert!(state.covers.contains_key(&1));

    // Even if fetching no longer lists an id, arriving covers are kept.
    state.update(Message::Cover(2, Some(dummy)));
    assert!(state.covers.contains_key(&2));

    let mut effects = vec![];
    state.update(scrolled(65));
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert!(
        state.covers.contains_key(&1),
        "scrolling must keep previously loaded covers warm"
    );

    state.update(Message::Select(state.rows[65].clone()));
    state.update(Message::Back);
    assert_eq!(
        state.first_visible, 65,
        "returning from detail must preserve scroll offset and covers"
    );
    assert!(state.covers.contains_key(&1));

    // Exiting history and reopening preserves warm covers.
    state.update(Message::Back);
    assert!(!state.is_browsing());
    assert!(state.covers.contains_key(&1));
    state.update(Message::Open);
    assert!(state.is_browsing());
    assert!(state.covers.contains_key(&1));

    // Expired cover failures retry cleanly.
    state.rows = vec![Running {
        id: "d-99".into(),
        cover_set: Some(99),
        ..Default::default()
    }];
    state.failed.insert(
        99,
        std::time::Instant::now() - COVER_RETRY_AFTER - std::time::Duration::from_secs(1),
    );
    effects.clear();
    state.fetch_covers(&HashMap::new(), &mut effects);
    assert!(effects.contains(&Effect::ArchiveCover(99)));
}
