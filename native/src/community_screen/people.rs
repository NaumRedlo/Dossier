//! People is a projection of the current catalogue. Only visible rows
//! build cards and record artwork requests. Selection uses the original
//! catalogue index even when search, sort or filters change the order.
use super::*;
use iced::widget::column;
use std::cmp::Reverse;

const PEOPLE_GAP: f32 = 12.0;
const PEOPLE_RED: Color = theme::ACCENT_LIGHT;

const PERSON_FACE: f32 = 58.0;
const PERSON_PLACE: f32 = 28.0;
const PERSON_HIGH: f32 = 108.0;
const PEOPLE_HEAD_SPACE: f32 = 72.0;
const SUPPORTER: Color = Color::from_rgb(1.0, 0.4, 0.671);

fn people_window(total_rows: usize, offset: f32, view_high: f32) -> (usize, usize) {
    if total_rows == 0 {
        return (0, 0);
    }
    let stride = PERSON_HIGH + PEOPLE_GAP;
    let view = view_high.max(400.0);
    // Resizing from one column to two or dropping people during a refresh
    // reduces the scroll range before the widget emits its next offset.
    let last_page = (PEOPLE_HEAD_SPACE + total_rows as f32 * stride + 28.0 - view).max(0.0);
    let offset = offset.min(last_page).max(0.0);
    let first = ((offset - PEOPLE_HEAD_SPACE) / stride).floor() as usize;
    let last = ((offset - PEOPLE_HEAD_SPACE + view) / stride).ceil() as usize;
    let range = collection::window(total_rows, first, last.saturating_sub(first), 3);
    (range.start, range.end)
}

enum Someone<'a> {
    Member(usize, &'a Person),
    Friend(&'a Friend),
}

impl Someone<'_> {
    fn cover(&self) -> &str {
        match self {
            Someone::Member(_, person) => &person.cover,
            Someone::Friend(friend) => &friend.cover,
        }
    }

    fn name(&self) -> &str {
        match self {
            Someone::Member(_, person) => &person.name,
            Someone::Friend(friend) => &friend.name,
        }
    }

    fn pp(&self) -> u32 {
        match self {
            Someone::Member(_, person) => person.pp,
            Someone::Friend(friend) => friend.pp,
        }
    }

    fn rank(&self) -> u32 {
        match self {
            Someone::Member(_, person) => person.rank,
            Someone::Friend(friend) => friend.rank,
        }
    }

    fn online(&self) -> bool {
        match self {
            Someone::Member(_, person) => person.online,
            Someone::Friend(friend) => friend.online,
        }
    }
}

struct Listed<'a> {
    person: Someone<'a>,
    place: Option<usize>,
    friend: bool,
}

/// Join the two sources once. Looking up every friend by scanning the
/// whole catalogue used to dominate the cost of rebuilding this screen.
fn listing<'a>(catalog: &'a Catalog, filter: PeopleFilter, query: &str, order: PeopleOrder) -> Vec<Listed<'a>> {
    let query = collection::Query::new(query);
    let mut friends: HashMap<_, _> = catalog
        .friends
        .iter()
        .map(|friend| (friend.name.trim().to_lowercase(), false))
        .collect();
    let mut rows = Vec::with_capacity(catalog.people.len() + catalog.friends.len());
    let mut ranking = Vec::with_capacity(catalog.people.len());

    for (index, person) in catalog.people.iter().enumerate() {
        let name = if friends.is_empty() && query.is_empty() {
            String::new()
        } else {
            person.name.trim().to_lowercase()
        };
        let friend = if let Some(listed) = friends.get_mut(&name) {
            *listed = true;
            true
        } else {
            false
        };
        // Rank is within the whole group, regardless of filter or order.
        if !person.outside {
            ranking.push(index);
        }
        if filter.takes(person, friend) && query.matches_lowercase(&name) {
            rows.push(Listed {
                person: Someone::Member(index, person),
                place: None,
                friend,
            });
        }
    }

    for friend in &catalog.friends {
        if !filter.takes_friend(friend) {
            continue;
        }
        let name = friend.name.trim().to_lowercase();
        if friends.remove(&name) == Some(false) && query.matches_lowercase(&name) {
            rows.push(Listed {
                person: Someone::Friend(friend),
                place: None,
                friend: true,
            });
        }
    }

    ranking.sort_unstable_by_key(|&index| (Reverse(catalog.people[index].pp), index));
    let mut places = vec![0; catalog.people.len()];
    for (position, index) in ranking.into_iter().enumerate() {
        places[index] = position + 1;
    }
    for row in &mut rows {
        if let Someone::Member(index, person) = row.person {
            if !person.outside {
                row.place = Some(places[index]);
            }
        }
    }

    match order {
        PeopleOrder::Pp => rows.sort_by_key(|one| Reverse(one.person.pp())),
        PeopleOrder::Name => rows.sort_by_cached_key(|one| one.person.name().to_lowercase()),
        PeopleOrder::Online => rows.sort_by_key(|one| Reverse((one.person.online(), one.person.pp()))),
    }
    rows
}

pub(super) fn view<'a>(ground: &Ground<'a>) -> Element<'a, Message> {
    let w = ground.words;
    let catalog = ground.catalog;
    let tabs = collection::tabs(PeopleFilter::ALL.map(|filter| {
        (
            w.t(filter.key()),
            ground.people_filter == filter,
            Message::PeopleFilter(filter),
        )
    }));
    let search = collection::search(
        w,
        "community-people-search",
        "people-search",
        ground.people_query,
        Message::PeopleSearch,
    );
    let order = collection::order(
        w.t("people-order"),
        w.t(ground.people_order.key()),
        PeopleOrder::ALL
            .into_iter()
            .map(|order| (w.t(order.key()), ground.people_order == order, Message::PeopleOrder(order))),
        ground.people_orders_open,
        Message::PeopleOrders,
    );
    let stacked = ground.width < 1000.;
    let search_width = if stacked {
        220.
    } else {
        (ground.width - 780.).clamp(170., 300.)
    };
    let tools = row![container(search).width(search_width), order]
        .spacing(12)
        .align_y(iced::Center)
        .wrap();
    let head = collection::toolbar(tabs, tools.into(), stacked);

    let shown = listing(catalog, ground.people_filter, ground.people_query, ground.people_order);
    let body: Element<'a, Message> = if catalog.people.is_empty() && catalog.friends.is_empty() {
        match friends_said(ground) {
            Some(said) => container(said).height(160.0).width(Length::Fill).into(),
            None => container(empty(w.t("community-no-group")))
                .height(160.0)
                .width(Length::Fill)
                .into(),
        }
    } else if shown.is_empty() {
        let action = if ground.people_query.is_empty() {
            ui::states::action(w.t("feed-filter-action"), Message::PeopleFilter(PeopleFilter::All))
        } else {
            ui::states::action(w.t("feed-search-action"), Message::PeopleSearch(String::new()))
        };
        collection::Notice::Empty(Icon::Search).view(w.t("people-no-results"), None, Some(action))
    } else {
        let across = columns_for(ground, 520.0).clamp(1, 2);
        let body_wide = (ground.width - 80.0).max(320.0);
        let card_wide = (body_wide - across.saturating_sub(1) as f32 * PEOPLE_GAP) / across as f32;
        let total_rows = shown.len().div_ceil(across);
        let (first_row, last_row) = people_window(total_rows, ground.people_offset, ground.feed_view);
        let start = (first_row * across).min(shown.len());
        let end = (last_row * across).min(shown.len());
        let cards = shown[start..end]
            .iter()
            .map(|one| someone_card(ground, &one.person, one.place, one.friend, card_wide))
            .collect::<Vec<_>>();
        if first_row == 0 && last_row == total_rows {
            grid(cards, across, PEOPLE_GAP)
        } else {
            let stride = PERSON_HIGH + PEOPLE_GAP;
            let mut band = column![].spacing(0);
            if first_row > 0 {
                band = band.push(Space::new().width(Length::Fill).height(first_row as f32 * stride));
            }
            if !cards.is_empty() {
                band = band.push(grid(cards, across, PEOPLE_GAP));
            }
            if last_row < total_rows {
                band = band.push(
                    Space::new()
                        .width(Length::Fill)
                        .height((total_rows - last_row) as f32 * stride),
                );
            }
            band.into()
        }
    };
    let page = scrollable(
        container(column![head, body].spacing(20))
            .width(Length::Fill)
            .padding(Padding {
                top: 6.0,
                right: 40.0,
                bottom: 28.0,
                left: 40.0,
            }),
    )
    .id(iced::widget::Id::new("community-people"))
    .on_scroll(|viewport| Message::PeopleScrolled(viewport.absolute_offset().y))
    .style(ui::thin_scroll())
    .direction(ui::hidden_bar())
    .width(Length::Fill)
    .height(Length::Fill);
    page.into()
}

fn someone_card<'a>(
    ground: &Ground<'a>,
    one: &Someone<'a>,
    place: Option<usize>,
    friend: bool,
    card_wide: f32,
) -> Element<'a, Message> {
    let w = ground.words;
    let side = PERSON_FACE;
    let ring = online_ring(one.online());
    let face: Element<'a, Message> = match one {
        Someone::Member(_, person) => ringed(ground, person, side, ring),
        Someone::Friend(friend) => ring_around(friend_face(ground, friend, side), side, ring),
    };
    let country = match one {
        Someone::Member(_, person) => person.country.clone(),
        Someone::Friend(friend) => friend.country.clone(),
    };
    let face: Element<'a, Message> = stack![
        face,
        container(flag(ground, &country, 13.0))
            .width(side + 6.0)
            .height(side + 2.0)
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Bottom),
    ]
    .into();
    let place_text = place.map(|place| place.to_string()).unwrap_or_default();
    let place_size = if place_text.len() <= 2 {
        20.0
    } else {
        ui::fit_size(&place_text, theme::SANS_SEMI, 20.0, 9.0, PERSON_PLACE)
    };
    let number = container(
        text(place_text)
            .font(theme::SANS_SEMI)
            .size(place_size)
            .wrapping(text::Wrapping::None)
            .line_height(1.0)
            .color(ui::faded(place.and_then(medal).unwrap_or(FAINT))),
    )
    .width(PERSON_PLACE)
    .height(side)
    .center_x(PERSON_PLACE)
    .center_y(side);
    let status = match one {
        Someone::Friend(friend) if !friend.online => friend
            .seen
            .map(|_| ago(w, friend.minutes_away(ground.now_unix)))
            .unwrap_or_default(),
        _ => String::new(),
    };
    let (supporter, level, osu_id) = match one {
        Someone::Member(_, person) => (person.supporter, person.support_level, person.osu_id),
        Someone::Friend(friend) => (friend.supporter, friend.support_level, friend.osu_id),
    };
    let ink = match one {
        Someone::Member(_, person) => name_colour(ground, person, INK),
        Someone::Friend(_) if crate::community::creator(osu_id) => crate::badge::name_colour(Some(CREATOR_TIER), CREATOR_STAGE),
        Someone::Friend(_) => INK,
    };
    let main = w.lang().group(u64::from(one.pp()));
    let side_fact = rank_of(w, one.rank());
    let numbers_w = ui::text_width(&main, theme::SANS_SEMI, 26.0)
        .max(ui::text_width(&side_fact, theme::SANS, 13.0))
        .ceil();
    let mark_w = match one {
        Someone::Member(_, person) if mark_of(ground, person).is_some() => 17.0 + 5.0,
        Someone::Friend(_) if crate::community::creator(osu_id) => 18.0 + 5.0,
        _ => 0.0,
    };
    let hearts_w = if supporter {
        let count = level.clamp(1, 3) as f32;
        7.0 + 12.0 + count * 13.0 + (count - 1.0) * 2.0
    } else {
        0.0
    };
    let name_max = (card_wide - 44.0 - PERSON_PLACE - (side + 6.0) - 48.0 - numbers_w - mark_w - hearts_w - 4.0).max(60.0);
    // Shrink to the name so badges stay next to the last letter, while long names scroll inside name_max.
    let said = container(ui::marquee(vec![ui::piece(one.name().to_owned(), theme::SANS_SEMI, 19.0, ink)]).width(Length::Shrink))
        .max_width(name_max);
    let mut name = row![match one {
        Someone::Member(_, person) => with_mark(ground, person, said, 17.0),
        Someone::Friend(_) if crate::community::creator(osu_id) =>
            row![said, crate::badge::mark(Some(CREATOR_TIER), CREATOR_STAGE, 18.0)]
                .spacing(5)
                .align_y(iced::Center)
                .into(),
        Someone::Friend(_) => said.into(),
    }]
    .spacing(7)
    .align_y(iced::Center);
    if supporter {
        let k = ui::fade();
        let hearts = row((0..level.clamp(1, 3)).map(|_| glyph(Icon::Heart, 13.0, Color::WHITE)))
            .spacing(2)
            .align_y(iced::Center);
        name = name.push(container(hearts).padding([2, 6]).style(move |_| container::Style {
            background: Some(Background::Color(Color { a: k, ..SUPPORTER })),
            border: Border {
                radius: 9.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }));
    }
    let mut has_under = false;
    let mut under = row![].spacing(10).align_y(iced::Center);
    if let Someone::Member(_, person) = one {
        under = under.push(title_line(ground, person, 13.5));
        has_under = true;
    }
    if !status.is_empty() {
        under = under.push(
            text(status)
                .font(theme::SANS)
                .size(13.0)
                .line_height(1.15)
                .wrapping(text::Wrapping::None)
                .color(ui::faded(FAINT)),
        );
        has_under = true;
    }
    let mut marks = row![].spacing(6).align_y(iced::Center);
    let mut has_marks = false;
    if let Someone::Member(_, person) = one {
        if !person.outside {
            marks = marks.push(ui::tag(w.t("people-mark-chat")));
            has_marks = true;
        }
    }
    if friend {
        marks = marks.push(ui::tag(w.t("people-mark-friend")));
        has_marks = true;
    }
    if let Someone::Member(_, person) = one {
        if person.app {
            marks = marks.push(ui::tag(w.t("people-mark-app")));
            has_marks = true;
        }
    }
    let head: Element<'a, Message> = if has_under {
        column![name, container(under).width(Length::Fill).clip(true)]
            .spacing(3)
            .width(Length::Fill)
            .into()
    } else {
        name.into()
    };
    let mut words = column![head].spacing(7).width(Length::Fill);
    if has_marks {
        words = words.push(marks);
    }
    let main_colour = PEOPLE_RED;
    let numbers = column![
        text(main)
            .font(theme::SANS_SEMI)
            .size(26.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(main_colour)),
        text(side_fact)
            .font(theme::SANS)
            .size(13.0)
            .wrapping(text::Wrapping::None)
            .color(ui::faded(MUTED)),
    ]
    .spacing(2)
    .align_x(iced::alignment::Horizontal::Right);
    let inside = row![number, face, container(words).width(Length::Fill).clip(true), numbers]
        .spacing(16)
        .align_y(iced::Center);
    let press = match one {
        Someone::Member(at, _) => Message::Person(Some(*at)),
        Someone::Friend(friend) => Message::Open(format!("https://osu.ppy.sh/users/{}", friend.name)),
    };
    let k = ui::fade();
    let cover = one.cover();
    let back = {
        let shown = ground.picture_shown(cover);
        ui::fading(shown.max(0.001), || {
            backdrop_under(
                ground.pictures.get(cover),
                PERSON_HIGH,
                18.0,
                avatar_colour(one.name()),
                true,
                (0.93, 0.88, 0.95),
            )
        })
    };
    let card = button(stack![
        back,
        container(inside).padding([14, 22]).height(PERSON_HIGH).center_y(PERSON_HIGH)
    ])
    .padding(0)
    .width(Length::Fill)
    .style(move |_: &Theme, status: button::Status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color({
                let glass = if lit {
                    theme::workspace::TILE_HOVER
                } else {
                    theme::workspace::PANEL
                };
                Color { a: glass.a * k, ..glass }
            })),
            text_color: INK,
            border: crate::theme::edge(
                {
                    let edge = if lit { theme::GLASS_EDGE_LIT } else { theme::GLASS_EDGE };
                    Color { a: edge.a * k, ..edge }
                },
                1.0,
                18.0,
            ),
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .on_press(press)
    .prepare_with(Message::prepare_profile);
    card.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people_window_builds_only_visible_rows_and_preserves_total_height() {
        assert_eq!(people_window(0, 0.0, 800.0), (0, 0));
        assert_eq!(people_window(8, 0.0, 800.0), (0, 8), "small communities draw every row");
        assert_eq!(
            people_window(8, 16_000.0, 800.0),
            (0, 8),
            "a shorter list never becomes an empty spacer"
        );
        let (first, last) = people_window(80, 16_000.0, 800.0);
        assert!(first < 74 && last == 80, "the resized last page must contain visible players");

        let total = 250usize;
        let stride = PERSON_HIGH + PEOPLE_GAP;
        let expected_height = total as f32 * PERSON_HIGH + (total - 1) as f32 * PEOPLE_GAP;
        for offset in [0.0f32, 6000.0, 15000.0, 29000.0] {
            let (first, last) = people_window(total, offset, 800.0);
            assert!(first <= last && last <= total);
            assert!(
                last - first <= 25,
                "only viewport + overscan rows are built at offset {offset}: {first}..{last}"
            );
            let vis = last - first;
            let top = first as f32 * stride;
            let mid = if vis > 0 {
                vis as f32 * PERSON_HIGH + (vis - 1) as f32 * PEOPLE_GAP
            } else {
                0.0
            };
            let bottom = (total - last) as f32 * stride;
            if vis > 0 {
                assert!(
                    (top + mid + bottom - expected_height).abs() < 0.01,
                    "total height must stay exact at offset {offset}"
                );
            }
        }
        assert!(
            people_window(total, 6000.0, 800.0).0 > 30,
            "rows far above the viewport are skipped"
        );
        assert!(
            people_window(total, 0.0, 800.0).1 < 20,
            "rows far below the viewport are skipped"
        );
    }

    #[test]
    fn friends_are_joined_once_and_filtering_preserves_the_original_profile_and_place() {
        let mut catalog = Catalog::staged(Vec::new(), "Tester", 1_800_000_000);
        catalog.people.truncate(3);
        for (person, (name, pp)) in catalog.people.iter_mut().zip([("Zulu", 100), ("Álice", 50), ("Guest", 200)]) {
            person.name = name.into();
            person.pp = pp;
            person.outside = name == "Guest";
        }
        let template = catalog.friends[0].clone();
        catalog.friends = ["  áLICE", "Bob", "bob "]
            .map(|name| Friend {
                name: name.into(),
                ..template.clone()
            })
            .to_vec();
        let friends = listing(&catalog, PeopleFilter::Friends, "", PeopleOrder::Name);
        assert_eq!(friends.len(), 2);
        assert!(friends.iter().all(|row| row.friend));
        assert!(matches!(friends[0].person, Someone::Friend(_)));
        assert_eq!(friends[0].place, None);
        let matches = listing(&catalog, PeopleFilter::All, "  Áli ", PeopleOrder::Pp);
        assert_eq!(matches.len(), 1);
        assert!(matches!(matches[0].person, Someone::Member(1, _)));
        assert_eq!(matches[0].place, Some(2));
        let members = listing(&catalog, PeopleFilter::Chat, "", PeopleOrder::Pp);
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].person.name(), "Zulu");
        assert_eq!(members[1].place, Some(2));
    }

    #[test]
    fn equal_scores_keep_their_group_order_and_online_sort_preserves_ranks() {
        let mut catalog = Catalog::staged(Vec::new(), "Tester", 1_800_000_000);
        catalog.people.truncate(3);
        catalog.friends.clear();
        for (index, person) in catalog.people.iter_mut().enumerate() {
            person.pp = 100;
            person.outside = false;
            person.online = index == 2;
        }
        let shown = listing(&catalog, PeopleFilter::All, "", PeopleOrder::Online);
        assert_eq!(
            shown.iter().map(|one| one.place).collect::<Vec<_>>(),
            [Some(3), Some(1), Some(2)]
        );
    }
}
