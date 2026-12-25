//! Optional, read-only workload for the two UI benchmarks. Never fetch missing images.
use dossier_native::{community::{wire, Catalog, Person}, main_screen::{decoded, Main}, news};

fn belongs_to(card: &wire::Card, player: &Person) -> bool {
    match player.osu_id {
        Some(id) if id > 0 && card.osu_id > 0.0 => id as f64 == card.osu_id,
        _ => !player.name.is_empty() && player.name.eq_ignore_ascii_case(&card.username),
    }
}

// Gallery construction redirects all subsequent app storage to a temporary directory.
pub fn scenes(local: bool, target: &str) -> (Vec<(String, Main)>, usize) {
    use dossier_native::{gallery, lang::Lang};
    if !local { return (gallery::main_states(Lang::Ru), 1); }
    let settings = dossier_native::settings::Settings::load();
    let files = dossier_native::dossier_cache::CommunityFiles::new(
        &dossier_native::sources::own_root(),
        &settings,
        settings.chat_id.filter(|id| *id < 0),
    );
    let saved = files.feed().expect("No readable community cache");
    let when = saved.at;
    let catalog = Catalog::from_wire(saved);
    let at = catalog.people.iter().position(|person| person.you)
        .expect("No local player in the community cache");
    let news = news::News::load();
    let card = files.card().filter(|card| belongs_to(card, &catalog.people[at]))
        .or_else(|| catalog.card_of());
    let mut cards = std::collections::HashMap::new();
    let mut images = std::collections::HashMap::new();
    let mut pictures = catalog.pictures_with(40);
    if let Some(card) = &card {
        pictures.extend(card.pictures());
    }
    // Read a bounded sample of public osu! cards already on disk. No login or
    // requests for missing profiles. Keep the same order on every run.
    if std::env::args().any(|a| a == "--details") {
        for person in catalog.people.iter().filter(|p| !p.you).take(64) {
            if cards.len() >= 16 { break; }
            if let Some(saved) = dossier_native::osu_profile::load_player(&person.name)
                .filter(|card| belongs_to(card, person))
            {
                pictures.extend(saved.pictures().into_iter().take(16));
                cards.insert(person.name.to_lowercase(), saved);
            }
        }
        eprintln!("Additional cached profiles: {}", cards.len());
    }
    for (url, width) in pictures {
        if images.contains_key(&url) { continue; }
        if let Some(image) = decoded(&news::picture_path(&url), width, None) {
            images.insert(url, image);
        }
    }
    eprintln!("Local cache: {} players, {} plays, {} titles, {} images",
        catalog.people.len(), catalog.live.len(), catalog.titles.len(), images.len());
    let mut scenes = gallery::main_states(Lang::Ru);
    let (_, scene) = scenes.iter_mut().find(|(name, _)| name == target).expect("missing benchmark scene");
    scene.now_unix = when.unwrap_or(scene.now_unix);
    scene.news = news;
    scene.osu_card = None;
    scene.community_card = card;
    scene.remerge();
    scene.people_cards = cards;
    scene.people_dossiers.clear();
    scene.thumbs.clear();
    scene.news_pictures = images;
    scene.live_shown = catalog.live.len();
    if scene.community_person.is_some() { scene.community_person = Some(at); }
    scene.community = Some(catalog);
    (scenes, at)
}

/// Optionally exercise cold profiles instead of opening the same one each time.
pub fn players(scene: &Main, first: usize) -> Vec<usize> {
    let holders = std::env::args().any(|a| a == "--holders");
    let cycle = std::env::args().any(|a| a == "--cycle");
    if !holders && !cycle { return vec![first]; }
    let catalog = scene.community.as_ref().expect("community");
    let mut players = Vec::new();
    for (at, person) in catalog.people.iter().enumerate() {
        if holders && !person.titles.iter().any(|code| catalog.title_of(code).is_some()) {
            continue;
        }
        if at == first || scene.news_pictures.contains_key(&person.cover) {
            players.push(at);
        }
    }
    assert!(!players.is_empty(), "No eligible profiles available for this scenario");
    players.sort_by_key(|&at| (at != first, !scene.people_cards.contains_key(&catalog.people[at].name.to_lowercase())));
    if !cycle { players.truncate(1); }
    eprintln!("Profiles in rotation: {}", players.len());
    players
}
