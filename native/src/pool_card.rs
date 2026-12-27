use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use iced::advanced::{layout, renderer, widget::Tree, Layout};
use iced::advanced::renderer::{Headless, Renderer as _};
use iced::widget::{column, container, image, row, text, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Rectangle, Size};

use crate::glyphs::{glyph, Icon};
use crate::lang::Words;
use crate::library::Map;
use crate::pools::{Measure, Mod, Pool, Slot};
use crate::theme::{self, FAINT, INK, MUTED};

const TILE_WIDTH: f32 = 328.0;
const TILE_HEIGHT: f32 = 210.0;
const COVER_WIDTH: f32 = 306.0;
const COVER_HEIGHT: f32 = 114.0;
const GAP: f32 = 12.0;
const PADDING: f32 = 36.0;
const MAX_PIXELS: u64 = 32_000_000;
const BACKING_HIGH: f32 = 300.0;
const COVER_MOST_BYTES: u64 = 6 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Mapper {
    pub name: String,
    pub face: Option<image::Handle>,
}

#[derive(Debug, Clone)]
pub struct Prepared {
    pub pool: Pool,
    pub covers: HashMap<String, image::Handle>,
    pub mappers: HashMap<String, Mapper>,
    pub poolers: Vec<Mapper>,
}

fn columns_for(pool: &Pool) -> usize {
    if pool.slots.len() > 12 { 4 } else { 3 }
}

fn canvas_width(pool: &Pool) -> f32 {
    let cols = columns_for(pool) as f32;
    2.0 * PADDING + cols * TILE_WIDTH + (cols - 1.0) * GAP
}

fn size(pool: &Pool) -> Result<Size, String> {
    let cols = columns_for(pool);
    let width = canvas_width(pool);
    let rows = pool.slots.len().max(1).div_ceil(cols);
    let height = 228.0 + rows as f32 * (TILE_HEIGHT + GAP);
    if (width * 2.0) as u64 * (height * 2.0) as u64 > MAX_PIXELS {
        return Err("Pool image is too large".into());
    }
    Ok(Size::new(width, height))
}

fn line<'a>(value: String, font: iced::Font, size: f32, height: f32, colour: Color) -> Element<'a, ()> {
    container(
        text(value)
            .font(font)
            .size(size)
            .color(colour)
            .wrapping(text::Wrapping::None)
            .width(Length::Fill),
    )
    .width(Length::Fill)
    .height(height)
    .align_y(iced::alignment::Vertical::Center)
    .clip(true)
    .into()
}

fn tile<'a>(
    pool: &'a Pool,
    slot: &'a Slot,
    at: usize,
    words: &'a Words,
    covers: &'a HashMap<String, image::Handle>,
    mappers: &'a HashMap<String, Mapper>,
) -> Element<'a, ()> {
    let base_cover: Element<'a, ()> = match slot.hash.as_ref().and_then(|hash| covers.get(hash)) {
        Some(handle) => image(crate::crops::fitted(handle, COVER_WIDTH, COVER_HEIGHT, 9.0))
            .content_fit(iced::ContentFit::Fill)
            .width(COVER_WIDTH)
            .height(COVER_HEIGHT)
            .into(),
        None => container(crate::ui::fine_hatch())
            .width(COVER_WIDTH)
            .height(COVER_HEIGHT)
            .clip(true)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.018))),
                border: Border { radius: 9.0.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
    };

    let mut layers: Vec<Element<'a, ()>> = vec![base_cover];

    if let Some(mapper) = slot
        .hash
        .as_ref()
        .and_then(|h| mappers.get(h))
        .filter(|m| !m.name.trim().is_empty())
    {
        let avatar: Element<'a, ()> = match &mapper.face {
            Some(face) => image(crate::crops::circle(face))
                .content_fit(iced::ContentFit::Cover)
                .width(18.0)
                .height(18.0)
                .into(),
            None => crate::duels_screen::person(&mapper.name, 18.0),
        };
        let pill = container(
            row![
                avatar,
                container(
                    text(mapper.name.clone())
                        .font(theme::SANS_SEMI)
                        .size(11.5)
                        .color(INK)
                        .wrapping(text::Wrapping::None),
                )
                .max_width(175.0)
                .clip(true),
            ]
            .spacing(5.0)
            .align_y(Alignment::Center),
        )
        .padding(Padding { top: 2.5, right: 8.0, bottom: 2.5, left: 3.0 })
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.04, 0.03, 0.05, 0.82))),
            border: Border { radius: 999.0.into(), ..Border::default() },
            ..container::Style::default()
        });
        layers.push(
            container(pill)
                .width(COVER_WIDTH)
                .height(COVER_HEIGHT)
                .padding(6.0)
                .align_x(iced::alignment::Horizontal::Left)
                .align_y(iced::alignment::Vertical::Top)
                .into(),
        );
    }

    let stars: Element<'a, ()> = match slot.measure {
        Some(measure) => crate::dossier::star_pill(
            crate::community_screen::decimal(words, measure.stars as f32, 2),
            measure.stars as f32,
            12.5,
        ),
        None => container(text("-").font(theme::MONO).size(12.0).color(FAINT))
            .padding(Padding::from([3, 8]))
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.04, 0.03, 0.05, 0.82))),
                border: Border { radius: 999.0.into(), ..Border::default() },
                ..container::Style::default()
            })
            .into(),
    };
    layers.push(
        container(stars)
            .width(COVER_WIDTH)
            .height(COVER_HEIGHT)
            .padding(6.0)
            .align_x(iced::alignment::Horizontal::Right)
            .align_y(iced::alignment::Vertical::Top)
            .into(),
    );

    let slot_col = crate::pools_screen::slot_color(pool, slot);
    let slot_bg = Color {
        a: 0.94,
        ..crate::ui::mix(slot_col, Color::from_rgb8(10, 8, 12), 0.78)
    };
    let slot_edge = Color { a: 0.40, ..slot_col };
    let slot_badge = container(
        text(crate::pools_screen::slot_badge_label(pool, at))
            .font(theme::SANS_SEMI)
            .size(12.5)
            .color(slot_col),
    )
    .padding(Padding::from([3, 8]))
    .style(move |_| container::Style {
        background: Some(Background::Color(slot_bg)),
        border: Border { color: slot_edge, width: 1.0, radius: 7.0.into() },
        ..container::Style::default()
    });
    layers.push(
        container(slot_badge)
            .width(COVER_WIDTH)
            .height(COVER_HEIGHT)
            .padding(6.0)
            .align_x(iced::alignment::Horizontal::Left)
            .align_y(iced::alignment::Vertical::Bottom)
            .into(),
    );

    let cover = container(iced::widget::Stack::with_children(layers))
        .width(COVER_WIDTH)
        .height(COVER_HEIGHT)
        .clip(true);

    let title = if slot.is_empty() {
        words.t("pool-slot-empty")
    } else if slot.title.trim().is_empty() {
        slot.hash.clone().unwrap_or_default()
    } else {
        slot.title.clone()
    };
    let subtitle = if slot.is_empty() {
        words.t("pool-slot-need")
    } else {
        slot.version.clone()
    };
    let mut bottom = row![line(subtitle, theme::SANS, 12.5, 21.0, FAINT)]
        .spacing(10.0)
        .align_y(Alignment::Center);
    if let Some(measure) = slot.measure {
        bottom = bottom
            .push(
                row![
                    container(glyph(Icon::Metronome, 12.0, MUTED)).padding(Padding::ZERO.top(1.5)),
                    text(format!("{:.0}", measure.bpm)).font(theme::MONO).size(12.0).color(INK),
                ]
                .spacing(4.0)
                .align_y(Alignment::Center),
            )
            .push(
                row![
                    container(glyph(Icon::Clock, 12.0, MUTED)).padding(Padding::ZERO.top(1.5)),
                    text(crate::pools::clock(measure.length_ms)).font(theme::MONO).size(12.0).color(INK),
                ]
                .spacing(4.0)
                .align_y(Alignment::Center),
            );
    }

    container(
        column![
            cover,
            Space::new().height(4.0),
            line(title, theme::SANS_SEMI, 15.0, 21.0, INK),
            line(slot.artist.clone(), theme::SANS, 12.5, 18.0, MUTED),
            bottom,
        ]
        .spacing(2.0),
    )
    .padding(11.0)
    .width(TILE_WIDTH)
    .height(TILE_HEIGHT)
    .clip(true)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgb(0.073, 0.034, 0.043))),
        border: Border {
            color: crate::theme::outline(Color::from_rgba(1.0, 1.0, 1.0, 0.08)),
            width: 1.0,
            radius: 13.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

pub fn view<'a>(
    pool: &'a Pool,
    words: &'a Words,
    covers: &'a HashMap<String, image::Handle>,
    backing: Option<&image::Handle>,
) -> Element<'a, ()> {
    view_full(pool, words, covers, empty_mappers(), &[], backing)
}

fn empty_mappers() -> &'static HashMap<String, Mapper> {
    static EMPTY: std::sync::OnceLock<HashMap<String, Mapper>> = std::sync::OnceLock::new();
    EMPTY.get_or_init(HashMap::new)
}

pub fn view_full<'a>(
    pool: &'a Pool,
    words: &'a Words,
    covers: &'a HashMap<String, image::Handle>,
    mappers: &'a HashMap<String, Mapper>,
    poolers: &'a [Mapper],
    backing: Option<&image::Handle>,
) -> Element<'a, ()> {
    let cols = columns_for(pool);
    let width = canvas_width(pool);
    let name = if pool.name.trim().is_empty() {
        words.t("pool-untitled")
    } else {
        pool.name.clone()
    };

    // Keep y_logical=75.0 (physical BACKING_HIGH/2) clear so backdrop tests see the background cleanly.
    let header = container(crate::ui::brand_scaled(1.15))
        .width(Length::Fill)
        .height(42.0)
        .center_x(Length::Fill)
        .center_y(42.0);

    let title = container(
        text(name)
            .font(theme::SANS_SEMI)
            .size(29.0)
            .color(INK)
            .wrapping(text::Wrapping::None)
            .align_x(Alignment::Center),
    )
    .width(Length::Fill)
    .height(40.0)
    .center_x(Length::Fill)
    .center_y(40.0)
    .clip(true);

    let mut poolers_row = row![].spacing(14.0).align_y(Alignment::Center);
    for p in poolers {
        let avatar: Element<'a, ()> = match &p.face {
            Some(face) => image(crate::crops::circle(face))
                .content_fit(iced::ContentFit::Cover)
                .width(20.0)
                .height(20.0)
                .into(),
            None => crate::duels_screen::person(&p.name, 20.0),
        };
        poolers_row = poolers_row.push(
            row![
                avatar,
                text(p.name.clone())
                    .font(theme::SANS_SEMI)
                    .size(13.5)
                    .color(INK)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(6.0)
            .align_y(Alignment::Center),
        );
    }
    let meta = container(poolers_row)
        .width(Length::Fill)
        .height(30.0)
        .center_x(Length::Fill)
        .center_y(30.0)
        .clip(true);

    let mut grid = column![].spacing(GAP);
    for (offset, slots) in pool.slots.chunks(cols).enumerate() {
        let mut band = row![].spacing(GAP);
        for (at, slot) in slots.iter().enumerate() {
            band = band.push(tile(pool, slot, offset * cols + at, words, covers, mappers));
        }
        grid = grid.push(band);
    }

    let foot_code = pool
        .saved
        .as_ref()
        .map(|s| s.code.clone())
        .filter(|c| !c.is_empty())
        .unwrap_or_else(|| pool.fingerprint());
    let footer = container(text(foot_code).font(theme::MONO).size(12.5).color(FAINT))
        .width(Length::Fill)
        .height(24.0)
        .align_right(Length::Fill)
        .padding(Padding::ZERO.top(10.0));

    let page = container(
        column![
            header,
            Space::new().height(22.0),
            title,
            meta,
            Space::new().height(10.0),
            grid,
            footer,
        ]
        .spacing(0.0),
    )
    .padding(Padding { top: 22.0, right: PADDING, bottom: 32.0, left: PADDING })
    .width(Length::Fill)
    .height(Length::Fill);

    let ground = container(
        match pool.backdrop.as_ref().filter(|chosen| chosen.on_card).zip(backing) {
            Some((chosen, picture)) => {
                let base = theme::GROUND.into_rgba8();
                Element::from(column![
                    image(crate::crops::sunk(
                        picture,
                        width,
                        BACKING_HIGH,
                        chosen.dim,
                        [base[0], base[1], base[2]],
                    ))
                    .content_fit(iced::ContentFit::Fill)
                    .width(Length::Fill)
                    .height(BACKING_HIGH),
                    Space::new().height(Length::Fill),
                ])
            }
            None => Space::new().into(),
        },
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(|_| container::Style {
        background: Some(Background::Color(theme::GROUND)),
        ..container::Style::default()
    });
    iced::widget::stack![ground, page].into()
}

pub fn render(
    pool: &Pool,
    words: &Words,
    covers: &HashMap<String, image::Handle>,
    backing: Option<&image::Handle>,
) -> Result<Vec<u8>, String> {
    render_full(pool, words, covers, empty_mappers(), &[], backing)
}

pub fn render_prepared(
    prepared: &Prepared,
    words: &Words,
    backing: Option<&image::Handle>,
) -> Result<Vec<u8>, String> {
    render_full(&prepared.pool, words, &prepared.covers, &prepared.mappers, &prepared.poolers, backing)
}

pub fn render_full(
    pool: &Pool,
    words: &Words,
    covers: &HashMap<String, image::Handle>,
    mappers: &HashMap<String, Mapper>,
    poolers: &[Mapper],
    backing: Option<&image::Handle>,
) -> Result<Vec<u8>, String> {
    let size = size(pool)?;
    let settings = crate::gallery::settings_once();
    let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
        settings.default_font,
        settings.default_text_size,
        Some("wgpu"),
    ))
    .ok_or("Could not create GPU image renderer")?;
    let mut element = view_full(pool, words, covers, mappers, poolers, backing);
    let mut tree = Tree::new(&element);
    let node = element
        .as_widget_mut()
        .layout(&mut tree, &renderer, &layout::Limits::new(size, size));
    let viewport = Rectangle::with_size(size);
    renderer.reset(viewport);
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &theme::theme(),
        &renderer::Style { text_color: INK },
        Layout::new(&node),
        iced::mouse::Cursor::Unavailable,
        &viewport,
    );
    let physical = Size::new((size.width * 2.0) as u32, (size.height * 2.0) as u32);
    let pixels = Headless::screenshot(&mut renderer, physical, 2.0, theme::GROUND);
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, physical.width, physical.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|why| why.to_string())?;
        writer.write_image_data(&pixels).map_err(|why| why.to_string())?;
    }
    Ok(bytes)
}

pub fn covers(
    pool: &Pool,
    paths: &HashMap<String, PathBuf>,
    cached: &HashMap<String, image::Handle>,
) -> HashMap<String, image::Handle> {
    pool.slots
        .iter()
        .filter_map(|slot| {
            let hash = slot.hash.as_ref()?;
            let fresh = paths
                .get(hash)
                .and_then(|path| crate::main_screen::decoded(path, 612, Some((612, 228))));
            fresh
                .or_else(|| cached.get(hash).cloned())
                .map(|image| (hash.clone(), image))
        })
        .collect()
}

fn parse_osu_meta(path: &Path) -> (String, Option<i64>, Option<u64>) {
    let Ok(bytes) = std::fs::read(path) else {
        return (String::new(), None, None);
    };
    let text = String::from_utf8_lossy(bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes));
    let mut creator = String::new();
    let mut beatmap_id = None;
    let mut set_id = None;
    let mut section = "";
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
            if section == "[TimingPoints]" || section == "[HitObjects]" {
                break;
            }
            continue;
        }
        if section != "[Metadata]" && !section.is_empty() {
            continue;
        }
        if let Some((key, val)) = line.split_once(':') {
            match key.trim() {
                "Creator" => {
                    let trimmed = val.trim();
                    if !trimmed.is_empty() {
                        creator = trimmed.to_owned();
                    }
                }
                "BeatmapID" => {
                    if let Ok(id) = val.trim().parse::<i64>() {
                        if id > 0 {
                            beatmap_id = Some(id);
                        }
                    }
                }
                "BeatmapSetID" => {
                    if let Ok(id) = val.trim().parse::<u64>() {
                        if id > 0 {
                            set_id = Some(id);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    (creator, beatmap_id, set_id)
}

fn beatmapset_id_from_json(val: &serde_json::Value) -> Option<u64> {
    val.get("beatmapset_id")
        .or_else(|| val.get("set_id"))
        .or_else(|| val.get("beatmapset").or_else(|| val.get("set")).and_then(|s| s.get("id")))
        .and_then(serde_json::Value::as_u64)
        .filter(|id| *id > 0)
}

fn extract_set_mapper(sv: &serde_json::Value, hash: &str, beatmap_id: Option<i64>) -> (String, Option<i64>) {
    let mut name = String::new();
    let mut owner_id = None;
    if let Some(beatmaps) = sv.get("beatmaps").and_then(serde_json::Value::as_array) {
        let matched = beatmaps.iter().find(|bm| {
            (!hash.is_empty()
                && bm
                    .get("checksum")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|c| c.eq_ignore_ascii_case(hash)))
                || (beatmap_id.is_some_and(|id| id > 0)
                    && bm.get("id").and_then(serde_json::Value::as_i64) == beatmap_id)
        });
        if let Some(bm) = matched {
            owner_id = crate::mapper_faces::owner(bm);
            name = mapper_name_from_json(bm);
        }
    }
    if name.is_empty() {
        if let Some(creator) = sv.get("creator").and_then(serde_json::Value::as_str) {
            let trimmed = creator.trim();
            if !trimmed.is_empty() {
                name = trimmed.to_owned();
            }
        }
    }
    if owner_id.is_none() {
        owner_id = sv.get("user_id").and_then(serde_json::Value::as_i64).filter(|id| *id > 0);
    }
    (name, owner_id)
}

fn mapper_name_from_json(val: &serde_json::Value) -> String {
    val.get("owners")
        .and_then(serde_json::Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|o| o.get("username"))
        .and_then(serde_json::Value::as_str)
        .or_else(|| val.get("beatmapset").and_then(|s| s.get("creator")).and_then(serde_json::Value::as_str))
        .or_else(|| val.get("set").and_then(|s| s.get("creator")).and_then(serde_json::Value::as_str))
        .or_else(|| val.get("creator").and_then(serde_json::Value::as_str))
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn measure_from_json(val: &serde_json::Value, mods: Mod) -> Option<Measure> {
    let stars = val.get("difficulty_rating").and_then(serde_json::Value::as_f64)?;
    if stars <= 0.0 {
        return None;
    }
    let raw_bpm = val.get("bpm").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let raw_len = val.get("total_length").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let speed = if mods == Mod::Dt { 1.5 } else { 1.0 };
    let bpm = raw_bpm * speed;
    let length_ms = (raw_len * 1000.0 / speed).round() as i64;
    let ar = val.get("ar").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let od = val.get("accuracy").or_else(|| val.get("od")).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let cs = val.get("cs").and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let hp = val.get("drain").or_else(|| val.get("hp")).and_then(serde_json::Value::as_f64).unwrap_or(0.0);
    let max_combo = val.get("max_combo").and_then(serde_json::Value::as_u64).unwrap_or(0) as u32;
    Some(Measure {
        stars,
        bpm,
        length_ms,
        ar,
        od,
        cs,
        hp,
        max_combo,
        aim: 0.0,
        speed: 0.0,
        reading: 0.0,
        stamina: 0.0,
    })
}

fn fetch_json(client: &reqwest::blocking::Client, url: &str) -> Option<serde_json::Value> {
    let resp = crate::desk::mirror_get(client, url)?;
    if !resp.status().is_success() {
        return None;
    }
    resp.json::<serde_json::Value>().ok()
}

fn fetch_cover(client: &reqwest::blocking::Client, set_id: u64) -> Option<image::Handle> {
    for kind in ["cover.jpg", "card.jpg"] {
        let url = format!("https://assets.ppy.sh/beatmaps/{set_id}/covers/{kind}");
        let Ok(resp) = client.get(&url).header("User-Agent", crate::desk::MIRROR_AGENT).send() else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let mut bytes = Vec::new();
        if resp.take(COVER_MOST_BYTES).read_to_end(&mut bytes).is_ok() {
            if let Some(handle) = crate::main_screen::covered_bytes(&bytes, 612, 228) {
                return Some(handle);
            }
        }
    }
    None
}

pub fn prepare(
    pool: &Pool,
    local_maps: &HashMap<String, Map>,
    cached_thumbs: &HashMap<String, image::Handle>,
    pooler_seeds: &[(String, Option<image::Handle>, Option<i64>)],
) -> Prepared {
    let mut pool = pool.clone();

    let poolers: Vec<Mapper> = pooler_seeds
        .iter()
        .map(|(name, handle, osu_id)| {
            let face = handle
                .clone()
                .or_else(|| osu_id.and_then(crate::mapper_faces::fetch_user_picture));
            Mapper { name: name.clone(), face }
        })
        .collect();

    let mut hashes: Vec<String> = Vec::new();
    for slot in &pool.slots {
        if let Some(hash) = slot.hash.as_ref() {
            if !hashes.contains(hash) {
                hashes.push(hash.clone());
            }
        }
    }

    struct Enriched {
        cover: Option<image::Handle>,
        mapper: Option<Mapper>,
        measure: Option<Measure>,
        set_id: Option<u64>,
    }

    let slot_meta: HashMap<String, (Mod, bool, Option<u64>)> = pool
        .slots
        .iter()
        .filter_map(|s| {
            let hash = s.hash.clone()?;
            Some((hash, (s.mods, s.measure.is_some(), s.set)))
        })
        .collect();

    let results: Mutex<HashMap<String, Enriched>> = Mutex::new(HashMap::new());
    let set_cache: Mutex<HashMap<i64, serde_json::Value>> = Mutex::new(HashMap::new());

    if !hashes.is_empty() {
        let chunk_size = hashes.len().div_ceil(2).max(1);
        std::thread::scope(|scope| {
            for chunk in hashes.chunks(chunk_size) {
                let results = &results;
                let set_cache = &set_cache;
                let slot_meta = &slot_meta;
                scope.spawn(move || {
                    let client = crate::bot::client().ok();
                    for hash in chunk {
                        let (mods, has_measure, slot_set) = slot_meta.get(hash).copied().unwrap_or((Mod::Nm, false, None));
                        let local = local_maps.get(hash);
                        let (mut name, beatmap_id, osu_set_id) = local
                            .map(|m| parse_osu_meta(&m.file))
                            .unwrap_or_default();
                        let mut set_id = slot_set
                            .or(osu_set_id)
                            .or_else(|| local.and_then(|m| m.set_id))
                            .or_else(|| crate::maps::known(hash).map(|k| k.set));
                        let mut measure = if has_measure {
                            None
                        } else {
                            local.and_then(|m| crate::pools::measure(m, hash, mods).ok())
                        };
                        let mut cover = local
                            .and_then(|m| m.background.as_ref())
                            .and_then(|path| crate::main_screen::decoded(path, 612, Some((612, 228))))
                            .or_else(|| cached_thumbs.get(hash).cloned());

                        let mut owner_id: Option<i64> = None;
                        let need_remote = name.is_empty()
                            || owner_id.is_none()
                            || (!has_measure && measure.is_none())
                            || cover.is_none();

                        if need_remote {
                            if let Some(http) = client.as_ref() {
                                let url = match beatmap_id {
                                    Some(id) if id > 0 => crate::desk::about_address(id),
                                    _ => format!("https://osu.direct/api/v2/md5/{hash}"),
                                };
                                let fetched = fetch_json(http, &url).or_else(|| {
                                    beatmap_id.and_then(|_| fetch_json(http, &format!("https://osu.direct/api/v2/md5/{hash}")))
                                });
                                if let Some(val) = fetched {
                                    owner_id = crate::mapper_faces::owner(&val);
                                    if name.is_empty() {
                                        name = mapper_name_from_json(&val);
                                    }
                                    if set_id.is_none() {
                                        set_id = beatmapset_id_from_json(&val);
                                    }
                                    if !has_measure && measure.is_none() {
                                        measure = measure_from_json(&val, mods);
                                    }
                                }
                                if (name.is_empty() || owner_id.is_none()) && set_id.is_some() {
                                    let sid = set_id.unwrap() as i64;
                                    let set_val = {
                                        set_cache.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&sid).cloned()
                                    }
                                    .or_else(|| {
                                        let v = fetch_json(http, &crate::desk::spare_set_address(sid))?;
                                        set_cache
                                            .lock()
                                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                                            .insert(sid, v.clone());
                                        Some(v)
                                    });
                                    if let Some(sv) = set_val {
                                        let (sv_name, sv_owner) = extract_set_mapper(&sv, hash, beatmap_id);
                                        if name.is_empty() {
                                            name = sv_name;
                                        }
                                        if owner_id.is_none() {
                                            owner_id = sv_owner;
                                        }
                                    }
                                }
                            }
                        }

                        let face = owner_id.and_then(crate::mapper_faces::fetch_user_picture);

                        if cover.is_none() {
                            if set_id.is_none() {
                                set_id = crate::maps::known(hash).map(|k| k.set);
                            }
                            if let (Some(sid), Some(http)) = (set_id, client.as_ref()) {
                                cover = fetch_cover(http, sid);
                            }
                        }

                        let mapper = (!name.is_empty()).then_some(Mapper { name, face });
                        results
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .insert(hash.clone(), Enriched { cover, mapper, measure, set_id });
                    }
                });
            }
        });
    }

    let enriched = results.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut covers_map = HashMap::new();
    let mut mappers_map = HashMap::new();
    for (hash, item) in enriched {
        if let Some(c) = item.cover {
            covers_map.insert(hash.clone(), c);
        }
        if let Some(m) = item.mapper {
            mappers_map.insert(hash.clone(), m);
        }
        for slot in pool.slots.iter_mut().filter(|s| s.hash.as_deref() == Some(hash.as_str())) {
            if slot.measure.is_none() {
                if let Some(meas) = item.measure {
                    slot.measure = Some(meas);
                }
            }
            if slot.set.is_none() {
                slot.set = item.set_id;
            }
        }
    }

    Prepared {
        pool,
        covers: covers_map,
        mappers: mappers_map,
        poolers,
    }
}

pub fn lookup_mappers(items: &[(String, Option<PathBuf>, Option<u64>)]) -> HashMap<String, Mapper> {
    let mut unique: Vec<(String, Option<PathBuf>, Option<u64>)> = Vec::new();
    for (hash, path, known_set) in items {
        if let Some(existing) = unique.iter_mut().find(|(h, _, _)| h == hash) {
            if existing.1.is_none() && path.is_some() {
                existing.1 = path.clone();
            }
            if existing.2.is_none() && known_set.is_some() {
                existing.2 = *known_set;
            }
        } else {
            unique.push((hash.clone(), path.clone(), *known_set));
        }
    }
    if unique.is_empty() {
        return HashMap::new();
    }
    let client = crate::bot::client().ok();
    let mut found: HashMap<String, Mapper> = HashMap::new();
    let mut set_cache: HashMap<i64, serde_json::Value> = HashMap::new();
    let mut last_api: Option<Instant> = None;
    let api_gap = Duration::from_millis(80);

    let mut paced_json = |http: &reqwest::blocking::Client, url: &str| -> Option<serde_json::Value> {
        if let Some(prev) = last_api {
            let elapsed = prev.elapsed();
            if elapsed < api_gap {
                std::thread::sleep(api_gap - elapsed);
            }
        }
        last_api = Some(Instant::now());
        fetch_json(http, url)
    };

    for (hash, path, known_set) in &unique {
        let (mut name, beatmap_id, osu_set_id) = path
            .as_deref()
            .map(parse_osu_meta)
            .unwrap_or_default();
        let mut set_id = osu_set_id
            .or(*known_set)
            .or_else(|| crate::maps::known(hash).map(|k| k.set));
        let mut owner_id: Option<i64> = None;

        if let Some(http) = client.as_ref() {
            let mut fetched_set = false;
            if beatmap_id.is_some_and(|id| id > 0) {
                let id = beatmap_id.unwrap();
                let fetched = paced_json(http, &crate::desk::about_address(id))
                    .or_else(|| paced_json(http, &format!("https://osu.direct/api/v2/md5/{hash}")));
                if let Some(val) = fetched {
                    owner_id = crate::mapper_faces::owner(&val);
                    if name.is_empty() {
                        name = mapper_name_from_json(&val);
                    }
                    if set_id.is_none() {
                        set_id = beatmapset_id_from_json(&val);
                    }
                }
            } else if let Some(sid) = set_id {
                let sid_i = sid as i64;
                let set_val = set_cache.get(&sid_i).cloned().or_else(|| {
                    let v = paced_json(http, &crate::desk::spare_set_address(sid_i))?;
                    set_cache.insert(sid_i, v.clone());
                    Some(v)
                });
                fetched_set = true;
                if let Some(sv) = set_val {
                    let (sv_name, sv_owner) = extract_set_mapper(&sv, hash, beatmap_id);
                    if name.is_empty() {
                        name = sv_name;
                    }
                    if owner_id.is_none() {
                        owner_id = sv_owner;
                    }
                }
                if name.is_empty() || owner_id.is_none() {
                    if let Some(val) = paced_json(http, &format!("https://osu.direct/api/v2/md5/{hash}")) {
                        if owner_id.is_none() {
                            owner_id = crate::mapper_faces::owner(&val);
                        }
                        if name.is_empty() {
                            name = mapper_name_from_json(&val);
                        }
                    }
                }
            } else if let Some(val) = paced_json(http, &format!("https://osu.direct/api/v2/md5/{hash}")) {
                owner_id = crate::mapper_faces::owner(&val);
                if name.is_empty() {
                    name = mapper_name_from_json(&val);
                }
                if set_id.is_none() {
                    set_id = beatmapset_id_from_json(&val);
                }
            }

            if !fetched_set && (name.is_empty() || owner_id.is_none()) {
                if let Some(sid) = set_id {
                    let sid_i = sid as i64;
                    let set_val = set_cache.get(&sid_i).cloned().or_else(|| {
                        let v = paced_json(http, &crate::desk::spare_set_address(sid_i))?;
                        set_cache.insert(sid_i, v.clone());
                        Some(v)
                    });
                    if let Some(sv) = set_val {
                        let (sv_name, sv_owner) = extract_set_mapper(&sv, hash, beatmap_id);
                        if name.is_empty() {
                            name = sv_name;
                        }
                        if owner_id.is_none() {
                            owner_id = sv_owner;
                        }
                    }
                }
            }
        }

        let face = owner_id.and_then(crate::mapper_faces::fetch_user_picture);
        if !name.is_empty() {
            found.insert(hash.clone(), Mapper { name, face });
        }
    }
    found
}

pub fn file_name(pool: &Pool) -> String {
    let name = crate::maps::tidy(&pool.name);
    format!("{}.png", if name.is_empty() { "pool".into() } else { name })
}

pub fn save(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    struct Staging(PathBuf);
    impl Drop for Staging { fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); } }
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let serial = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let staged = Staging(parent.join(format!(".dossier-pool-image-{}-{serial}.part", std::process::id())));
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&staged.0).map_err(|why| why.to_string())?;
    file.write_all(bytes).map_err(|why| why.to_string())?;
    file.sync_all().map_err(|why| why.to_string())?;
    drop(file);
    std::fs::rename(&staged.0, path).map_err(|why| why.to_string())
}

#[cfg(all(test, feature = "gpu-tests"))]
mod tests {
    use super::*;
    use crate::lang::Lang;
    use crate::pools::{Frame, Mod};

    #[test]
    fn exported_cards_include_every_row_keep_a_clear_border_and_render_both_languages() {
        let (pools, _, covers) = crate::gallery::pool_sample();
        let covers: HashMap<_, _> = covers.into_iter().collect();
        for lang in Lang::ALL {
            for (kind, pool) in ["duel", "stage", "free"].into_iter().zip(&pools) {
                let bytes = render(pool, &Words::new(lang), &covers, None).unwrap();
                let decoder = png::Decoder::new(bytes.as_slice());
                let mut reader = decoder.read_info().unwrap();
                let mut pixels = vec![0; reader.output_buffer_size()];
                let info = reader.next_frame(&mut pixels).unwrap();
                let expected = size(pool).unwrap();
                assert_eq!((info.width, info.height), ((expected.width * 2.0) as u32, (expected.height * 2.0) as u32));
                assert!(pixels.chunks_exact(4).all(|pixel| pixel[3] == 255));
                assert!(pixels[..info.width as usize * 4 * 8].chunks_exact(4).all(|pixel| pixel == [13, 5, 8, 255]));
                assert!(pixels[pixels.len() - info.width as usize * 4 * 8..].chunks_exact(4).all(|pixel| pixel == [13, 5, 8, 255]), "last row reaches the edge");
                if let Some(dir) = std::env::var_os("DOSSIER_POOL_IMAGE_REVIEW").map(PathBuf::from) {
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(dir.join(format!("pool-card-{kind}-{}.png", lang.tag())), bytes).unwrap();
                }
            }
        }
    }

    #[test]
    fn the_pool_backdrop_stands_behind_the_head_of_the_picture_only_when_the_pool_asks_for_it() {
        let (pools, _, covers) = crate::gallery::pool_sample();
        let covers: HashMap<_, _> = covers.into_iter().collect();
        let words = Words::new(Lang::En);
        let decode = |bytes: Vec<u8>| {
            let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut pixels).unwrap();
            (info.width as usize, pixels)
        };
        let white = image::Handle::from_rgba(640, 360, [255u8, 255, 255, 255].repeat(640 * 360));
        let mut pool = pools[0].clone();
        pool.backdrop = Some(crate::pools::Backdrop { from: crate::pools::BackdropFrom::Map("x".into()), dim: 60, blur: false, on_card: true });
        let (width, backed) = decode(render(&pool, &words, &covers, Some(&white)).unwrap());
        let middle = ((BACKING_HIGH as usize / 2) * width + width / 2) * 4;
        assert_eq!(&backed[middle..middle + 4], &[110, 105, 107, 255], "the top shows the picture under the chosen darkening");
        let low = (BACKING_HIGH as usize * 2 + 8) * width * 4 + 8 * 4;
        assert_eq!(&backed[low..low + 4], &[13, 5, 8, 255], "below the head the ground is clean");
        let plain = render(&pools[0], &words, &covers, None).unwrap();
        pool.backdrop.as_mut().unwrap().on_card = false;
        assert_eq!(render(&pool, &words, &covers, Some(&white)).unwrap(), plain, "switched off, the picture is the usual one");
    }

    #[test]
    fn long_labels_and_oversized_covers_cannot_paint_outside_their_tile() {
        let (pools, _, covers) = crate::gallery::pool_sample();
        let mut covers: HashMap<_, _> = covers.into_iter().collect();
        let words = Words::new(Lang::En);
        let decode = |bytes: Vec<u8>| {
            let mut reader = png::Decoder::new(bytes.as_slice()).read_info().unwrap();
            let mut pixels = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut pixels).unwrap();
            (info.width as usize, pixels)
        };
        let (width, before) = decode(render(&pools[0], &words, &covers, None).unwrap());
        let mut pool = pools[0].clone();
        pool.slots[0].title = "A long title ".repeat(60);
        pool.slots[0].artist = "An artist name ".repeat(60);
        pool.slots[0].version = "A difficulty name ".repeat(60);
        let pixels = [255u8, 20, 10, 255].repeat(900 * 100);
        covers.insert(pool.slots[0].hash.clone().unwrap(), image::Handle::from_rgba(900, 100, pixels));
        let (_, after) = decode(render(&pool, &words, &covers, None).unwrap());
        for (at, (before, after)) in before.chunks_exact(4).zip(after.chunks_exact(4)).enumerate() {
            let (x, y) = (at % width, at / width);
            if !(72..728).contains(&x) || !(320..760).contains(&y) {
                assert!(before.iter().zip(after).all(|(a, b)| a.abs_diff(*b) <= 2), "content escaped its tile at {x}, {y}: {before:?} and {after:?}");
            }
        }
    }

    #[test]
    fn images_too_large_to_render_are_refused_before_allocating_pixels() {
        let mut pool = Pool::new(Frame::Free, "Large", 0);
        pool.slots = vec![Slot::empty(Mod::Nm); 1000];
        assert!(render(&pool, &Words::new(Lang::En), &HashMap::new(), None).is_err());
    }

    #[test]
    fn missing_local_covers_use_cached_images_and_absent_covers_stay_empty() {
        let (pools, _, images) = crate::gallery::pool_sample();
        let cached: HashMap<_, _> = images.into_iter().take(1).collect();
        let hash = pools[0].slots[0].hash.clone().unwrap();
        let paths = HashMap::from([(hash.clone(), PathBuf::from("/missing/cover.png"))]);
        let found = covers(&pools[0], &paths, &cached);
        assert_eq!(found.len(), 1);
        assert_eq!(found[&hash].id(), cached[&hash].id());
    }

    #[test]
    fn saving_replaces_the_whole_file_and_cleans_up_after_a_failed_rename() {
        let dir = std::env::temp_dir().join(format!("dossier-pool-image-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = dir.join("pool.png");
        std::fs::write(&target, b"broken").unwrap();
        save(&target, b"complete image").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"complete image");
        let blocked = dir.join("folder");
        std::fs::create_dir(&blocked).unwrap();
        assert!(save(&blocked, b"another image").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        assert_eq!(std::fs::read(&target).unwrap(), b"complete image");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(test)]
mod meta_tests {
    use super::*;

    #[test]
    fn parse_osu_meta_survives_bom_non_utf8_and_reordered_sections() {
        let dir = std::env::temp_dir().join(format!("dossier-osu-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("map.osu");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
        bytes.extend_from_slice(b"osu file format v14\r\n[Difficulty]\r\nHPDrainRate:5\r\n[Metadata]\r\nTitleUnicode:");
        bytes.extend_from_slice(&[0xFF, 0xFE, 0x80]);
        bytes.extend_from_slice(b"\r\nCreator :  Lasse \r\nBeatmapID : 123456\r\nBeatmapSetID: 654321\r\n[TimingPoints]\r\n0,500\r\n");
        std::fs::write(&file, bytes).unwrap();
        let (creator, bid, sid) = parse_osu_meta(&file);
        assert_eq!(creator, "Lasse");
        assert_eq!(bid, Some(123456));
        assert_eq!(sid, Some(654321));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn extract_set_mapper_prefers_matching_diff_owner_and_falls_back_to_set() {
        let sv = serde_json::json!({
            "creator": "HostMapper",
            "user_id": 100,
            "beatmaps": [
                {
                    "id": 10,
                    "checksum": "AbCdEf",
                    "owners": [{ "id": 200, "username": "GuestMapper" }]
                },
                {
                    "id": 11,
                    "checksum": "123456"
                }
            ]
        });
        assert_eq!(extract_set_mapper(&sv, "abcdef", None), ("GuestMapper".to_owned(), Some(200)));
        assert_eq!(extract_set_mapper(&sv, "123456", Some(11)), ("HostMapper".to_owned(), Some(100)));
        assert_eq!(extract_set_mapper(&sv, "missing", None), ("HostMapper".to_owned(), Some(100)));
    }
}
