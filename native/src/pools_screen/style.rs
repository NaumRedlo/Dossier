use iced::widget::canvas::{self, Frame, Geometry, Path};
use iced::widget::{button, container, text_input};
use iced::{mouse, Background, Border, Color, Element, Length, Point, Rectangle, Renderer, Shadow, Size, Theme, Vector};

use crate::glyphs::{glyph, Icon};
use crate::lang::{Lang, Words};
use crate::pools::{self, Mod, Pool, Slot};
use crate::theme;

pub const MAX_CUSTOM_CATEGORIES: usize = 6;

pub const SWATCHES: [[u8; 3]; 8] = [
    [0x4f, 0xd0, 0xe2],
    [0xe0, 0x86, 0x32],
    [0xe6, 0x2c, 0x30],
    [0x86, 0x4a, 0xe6],
    [0xe0, 0x3c, 0x80],
    [0x76, 0xbd, 0x62],
    [0xa0, 0x8c, 0xc5],
    [0xd8, 0xd0, 0xcc],
];

pub fn base_mod_color(mods: Mod) -> Color {
    theme::slot_color(mods.code())
}

pub fn rgb_color(rgb: [u8; 3]) -> Color {
    Color::from_rgb8(rgb[0], rgb[1], rgb[2])
}

pub fn color_of_code(pool: &Pool, code: &str) -> Color {
    if let Some(rgb) = pool.categories.get(code) {
        return rgb_color(*rgb);
    }
    match code {
        "NM" | "HD" | "HR" | "DT" | "FM" | "EZ" | "FL" | "TB" => theme::slot_color(code),
        _ => Color::from_rgb8(0x9a, 0xa0, 0xa6),
    }
}

pub fn slot_category_code(slot: &Slot) -> &str {
    if !slot.category.is_empty() {
        slot.category.as_str()
    } else {
        slot.mods.code()
    }
}

pub fn slot_color(pool: &Pool, slot: &Slot) -> Color {
    if let Some(rgb) = slot.colour {
        return rgb_color(rgb);
    }
    color_of_code(pool, slot_category_code(slot))
}

pub fn all_category_codes(pool: &Pool) -> Vec<String> {
    let mut out: Vec<String> = Mod::ALL.iter().map(|m| m.code().to_owned()).collect();
    for code in &pool.category_order {
        if !out.contains(code) && pool.categories.contains_key(code) {
            out.push(code.clone());
        }
    }
    for code in pool.categories.keys() {
        if !out.contains(code) {
            out.push(code.clone());
        }
    }
    out
}

pub fn custom_category_codes(pool: &Pool) -> Vec<String> {
    let mut out = Vec::new();
    for code in &pool.category_order {
        if !is_base_code(code) && pool.categories.contains_key(code) && !out.contains(code) {
            out.push(code.clone());
        }
    }
    for code in pool.categories.keys() {
        if !is_base_code(code) && !out.contains(code) {
            out.push(code.clone());
        }
    }
    out
}

pub fn is_base_code(code: &str) -> bool {
    matches!(code, "NM" | "HD" | "HR" | "DT" | "FM" | "TB")
}

pub fn sanitize_category(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .take(2)
        .collect()
}

pub fn slot_badge_label(pool: &Pool, index: usize) -> String {
    let Some(slot) = pool.slots.get(index) else {
        return String::new();
    };
    let code = slot_category_code(slot);
    let mut same_count = 0usize;
    let mut number = 0usize;
    for (i, other) in pool.slots.iter().enumerate() {
        if slot_category_code(other) == code {
            same_count += 1;
            if i <= index {
                number = same_count;
            }
        }
    }
    if code == "TB" && same_count == 1 {
        "TB".to_owned()
    } else {
        format!("{code}{number}")
    }
}

pub fn maps_label(words: &Words, count: usize) -> String {
    let key = match words.lang() {
        Lang::Ru => {
            let m10 = count % 10;
            let m100 = count % 100;
            if m10 == 1 && m100 != 11 {
                "pools-maps-one"
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                "pools-maps-few"
            } else {
                "pools-maps-many"
            }
        }
        Lang::En => {
            if count == 1 {
                "pools-maps-one"
            } else {
                "pools-maps-many"
            }
        }
    };
    words.with(key, &[("n", count.to_string())])
}

pub fn avg_stars(pool: &Pool) -> Option<f64> {
    let mut sum = 0.0;
    let mut count = 0usize;
    for slot in &pool.slots {
        if let Some(m) = slot.measure {
            sum += m.stars;
            count += 1;
        }
    }
    (count > 0).then(|| sum / count as f64)
}

pub fn avg_star_badge<'a, M: 'a>(pool: &Pool, size: f32) -> Option<Element<'a, M>> {
    avg_stars(pool).map(|avg| crate::dossier::star_pill(format!("{avg:.2}"), avg as f32, size))
}

pub fn avg_star_badge_in<'a, M: 'a>(pool: &Pool, words: &Words, size: f32) -> Option<Element<'a, M>> {
    avg_stars(pool).map(|avg| crate::dossier::star_pill(words.decimal(avg, 2), avg as f32, size))
}

pub fn pool_list_text(pool: &Pool) -> String {
    pool.slots
        .iter()
        .enumerate()
        .filter(|(_, s)| !s.is_empty())
        .map(|(i, s)| {
            format!(
                "{}: {} - {} [{}]",
                slot_badge_label(pool, i),
                s.artist,
                s.title,
                s.version
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn format_duration(ms: i64) -> String {
    pools::clock(ms)
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - (((h / 60.0) % 2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    [
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    ]
}

pub fn rgb_to_hsv(rgb: [u8; 3]) -> (f32, f32, f32) {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= f32::EPSILON {
        0.0
    } else if (max - r).abs() <= f32::EPSILON {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if (max - g).abs() <= f32::EPSILON {
        60.0 * (((b - r) / d) + 2.0)
    } else {
        60.0 * (((r - g) / d) + 4.0)
    };
    let s = if max <= f32::EPSILON { 0.0 } else { d / max };
    (h, s, max)
}

pub fn rgb_to_hex(rgb: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

pub fn parse_hex(raw: &str) -> Option<[u8; 3]> {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .take(6)
        .collect();
    if clean.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&clean[0..2], 16).ok()?;
    let g = u8::from_str_radix(&clean[2..4], 16).ok()?;
    let b = u8::from_str_radix(&clean[4..6], 16).ok()?;
    Some([r, g, b])
}

// Tonal surface colors calibrated for wgpu linear blending (fade k captured before closures)
pub fn card_bg(k: f32) -> Color {
    Color { a: 0.88 * k, ..theme::live(theme::workspace::SURFACE) }
}

pub fn card_solid_rgb() -> Color {
    crate::ui::mix(
        theme::live(theme::workspace::SURFACE),
        theme::live(theme::GROUND),
        0.12,
    )
}

pub fn card_hover_bg(k: f32) -> Color {
    Color {
        a: 0.92 * k,
        ..crate::ui::mix(
            theme::live(theme::workspace::ITEM),
            theme::live(theme::workspace::SURFACE),
            0.55,
        )
    }
}

pub fn well_bg(k: f32) -> Color {
    Color::from_rgba(0.0, 0.0, 0.0, 0.34 * k)
}

pub fn surface_1(k: f32) -> Color {
    Color { a: 0.72 * k, ..theme::live(theme::workspace::SURFACE) }
}

pub fn surface_2(k: f32) -> Color {
    Color { a: 0.78 * k, ..theme::live(theme::workspace::ITEM) }
}

pub fn surface_hover(k: f32) -> Color {
    Color { a: 0.90 * k, ..theme::live(theme::workspace::HOVER) }
}

pub fn more_dots<'a, M: 'a>(k: f32) -> Element<'a, M> {
    let dot_col = Color { a: k, ..theme::live(theme::INK) };
    let dot = move || {
        container(iced::widget::Space::new().width(3.0).height(3.0)).style(move |_| container::Style {
            background: Some(Background::Color(dot_col)),
            border: Border { radius: 999.0.into(), ..Default::default() },
            ..Default::default()
        })
    };
    iced::widget::row![dot(), dot(), dot()]
        .spacing(3.0)
        .align_y(iced::Alignment::Center)
        .into()
}

pub fn page_scroll<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    iced::widget::scrollable(
        container(
            container(content)
                .width(Length::Fill)
                .max_width(1320.0),
        )
        .width(Length::Fill)
        .center_x(Length::Fill)
        .padding(iced::Padding { top: 10.0, right: 40.0, bottom: 32.0, left: 40.0 }),
    )
    .direction(crate::ui::hidden_bar())
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

pub fn popover_action<'a, M: Clone + 'a>(
    icon: Icon,
    title: String,
    trailing: Option<String>,
    danger: bool,
    on_press: M,
    k: f32,
) -> Element<'a, M> {
    let hover_bg = surface_hover(k);
    let fg = if danger {
        Color { a: k, ..theme::DANGER }
    } else {
        Color { a: k, ..theme::live(theme::INK) }
    };
    let icon_col = if danger {
        theme::DANGER
    } else {
        theme::live(theme::MUTED)
    };
    let trail_fg = Color { a: k, ..theme::live(theme::FAINT) };
    let mut row_content = iced::widget::row![
        glyph(icon, 15.0, icon_col),
        iced::widget::text(title)
            .font(theme::SANS_SEMI)
            .size(13.0)
            .color(fg),
    ]
    .spacing(10.0)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill);
    if let Some(tail) = trailing {
        row_content = row_content
            .push(iced::widget::Space::new().width(Length::Fill))
            .push(
                iced::widget::text(tail)
                    .font(theme::MONO_BOLD)
                    .size(11.0)
                    .color(trail_fg),
            );
    }
    crate::button::button(row_content)
        .width(Length::Fill)
        .padding(iced::Padding::from([9, 12]))
        .on_press(on_press)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: hovered.then_some(Background::Color(hover_bg)),
                text_color: fg,
                border: Border { radius: 9.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

pub fn category_label(words: &Words, code: &str) -> String {
    match code {
        "tournament" => words.t("pools-cat-tournament"),
        "practice" => words.t("pools-cat-practice"),
        "pack" => words.t("pools-cat-pack"),
        "other" | "fun" => words.t("pools-cat-other"),
        _ => String::new(),
    }
}

pub fn is_scheduled_future(iso: Option<&str>) -> bool {
    let Some(raw) = iso.filter(|s| !s.is_empty()) else {
        return false;
    };
    let Ok(ts) = raw.parse::<jiff::Timestamp>() else {
        return false;
    };
    ts > jiff::Timestamp::now()
}

pub fn format_schedule_local(iso: &str, words: &Words) -> String {
    let Ok(ts) = iso.parse::<jiff::Timestamp>() else {
        return String::new();
    };
    let zoned = ts.to_zoned(jiff::tz::TimeZone::system());
    let months_ru = ["янв", "фев", "мар", "апр", "мая", "июн", "июл", "авг", "сен", "окт", "ноя", "дек"];
    let months_en = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let m = (zoned.month() as usize).saturating_sub(1).min(11);
    let day = zoned.day();
    let hh = zoned.hour();
    let mm = zoned.minute();
    match words.lang() {
        Lang::Ru => format!("{day} {}, {hh:02}:{mm:02}", months_ru[m]),
        Lang::En => format!("{} {day}, {hh:02}:{mm:02}", months_en[m]),
    }
}

pub fn looks_like_pool_code(raw: &str) -> Option<String> {
    const ALPHABET: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let trimmed = raw.trim().to_ascii_uppercase();
    if trimmed.len() == 8 && trimmed.chars().all(|c| ALPHABET.contains(c)) {
        Some(trimmed)
    } else {
        None
    }
}

pub fn popover_item<'a, M: Clone + 'a>(
    title: String,
    sub: Option<String>,
    danger: bool,
    on_press: M,
    k: f32,
) -> Element<'a, M> {
    let hover_bg = surface_hover(k);
    let fg = if danger {
        Color::from_rgba(0.98, 0.50, 0.54, k)
    } else {
        Color { a: k, ..theme::live(theme::INK) }
    };
    let sub_fg = Color { a: k, ..theme::live(theme::FAINT) };
    let mut body = iced::widget::column![
        iced::widget::text(title)
            .font(theme::SANS_SEMI)
            .size(12.5)
            .color(fg),
    ]
    .spacing(1.5)
    .width(Length::Fill);
    if let Some(s) = sub {
        body = body.push(
            iced::widget::text(s)
                .font(theme::SANS)
                .size(11.5)
                .color(sub_fg),
        );
    }
    crate::button::button(body)
        .width(Length::Fill)
        .padding(iced::Padding::from([8, 12]))
        .on_press(on_press)
        .style(move |_, status| {
            let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
            button::Style {
                background: hovered.then_some(Background::Color(hover_bg)),
                text_color: fg,
                border: Border { radius: 10.0.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

pub fn popover_divider<'a, M: 'a>(k: f32) -> Element<'a, M> {
    let line = surface_2(k);
    container(
        container(iced::widget::Space::new().width(Length::Fill).height(1.0))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(line)),
                ..Default::default()
            }),
    )
    .padding(iced::Padding::from([4, 6]))
    .width(Length::Fill)
    .into()
}

pub fn drawer_bg(k: f32) -> Color {
    Color { a: k, ..theme::palette().drawer }
}

pub fn drawer_inner_bg(k: f32) -> Color {
    Color { a: k, ..theme::palette().drawer_inner }
}

pub fn popover_pane<'a, M: 'a>(items: Vec<Element<'a, M>>, width: f32, _k: f32) -> Element<'a, M> {
    crate::ui::patterns::popover_frame(
        iced::widget::column(items).spacing(2.0).width(Length::Fill),
        width,
        14.0,
    )
}

pub fn card_style(k: f32, radius: f32) -> impl Fn(&Theme) -> container::Style {
    let bg = card_bg(k);
    let border = Border { radius: radius.into(), ..Default::default() };
    let shadow = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.24 * k),
        offset: Vector::new(0.0, 10.0),
        blur_radius: 26.0,
    };
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border,
        shadow,
        ..Default::default()
    }
}

pub fn card_button_style(k: f32, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    let bg = card_bg(k);
    let bg_hover = card_hover_bg(k);
    let shadow = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.24 * k),
        offset: Vector::new(0.0, 10.0),
        blur_radius: 26.0,
    };
    let shadow_hover = Shadow {
        color: Color::from_rgba(0.0, 0.0, 0.0, 0.36 * k),
        offset: Vector::new(0.0, 14.0),
        blur_radius: 32.0,
    };
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered { bg_hover } else { bg })),
            border: Border { radius: radius.into(), ..Default::default() },
            shadow: if hovered { shadow_hover } else { shadow },
            ..Default::default()
        }
    }
}

pub fn pill_soft(k: f32, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    let bg = surface_2(k);
    let bg_hover = surface_hover(k);
    let fg = Color { a: k, ..theme::live(theme::INK) };
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => bg_hover,
            _ => bg,
        })),
        text_color: fg,
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn pill_quiet(k: f32, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    let bg_hover = surface_1(k);
    let fg = Color { a: k, ..theme::live(theme::MUTED) };
    let fg_hover = Color { a: k, ..theme::live(theme::INK) };
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: hovered.then_some(Background::Color(bg_hover)),
            text_color: if hovered { fg_hover } else { fg },
            border: Border { radius: radius.into(), ..Default::default() },
            ..Default::default()
        }
    }
}

pub fn pill_primary(k: f32, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    let base = theme::control_fill();
    let hover = theme::control_fill_hover();
    let bg = Color { a: k, ..base };
    let bg_hover = Color { a: k, ..hover };
    let fg = Color::from_rgba(1.0, 1.0, 1.0, k);
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => bg_hover,
            _ => bg,
        })),
        text_color: fg,
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn toggle_pill_style(
    active: bool,
    k: f32,
    radius: f32,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let (bg, bg_hover, fg) = if active {
        (
            Color { a: k, ..theme::control_fill() },
            Color { a: k, ..theme::control_fill_hover() },
            Color::from_rgba(1.0, 1.0, 1.0, k),
        )
    } else {
        (
            surface_2(k),
            surface_hover(k),
            Color { a: k, ..theme::live(theme::INK) },
        )
    };
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => bg_hover,
            _ => bg,
        })),
        text_color: fg,
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn pill_danger(k: f32, radius: f32) -> impl Fn(&Theme, button::Status) -> button::Style {
    let bg = Color::from_rgba(0.914, 0.196, 0.251, 0.14 * k);
    let bg_hover = Color::from_rgba(0.914, 0.196, 0.251, 0.24 * k);
    let fg = Color::from_rgba(0.98, 0.50, 0.54, k);
    move |_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Hovered | button::Status::Pressed => bg_hover,
            _ => bg,
        })),
        text_color: fg,
        border: Border { radius: radius.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn row_button_style(
    k: f32,
    selected_color: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    let ground = theme::live(theme::workspace::SURFACE);
    let (base, hover) = match selected_color {
        Some(c) => (
            Color { a: 0.94 * k, ..crate::ui::mix(c, ground, 0.86) },
            Color { a: 0.96 * k, ..crate::ui::mix(c, ground, 0.80) },
        ),
        None => (surface_1(k), surface_hover(k)),
    };
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered { hover } else { base })),
            border: Border { radius: 12.0.into(), ..Default::default() },
            ..Default::default()
        }
    }
}

pub fn slot_badge_style(color: Color, k: f32) -> impl Fn(&Theme) -> container::Style {
    let bg = Color { a: k, ..crate::ui::mix(color, theme::live(theme::GROUND), 0.78) };
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border { radius: 8.0.into(), ..Default::default() },
        ..Default::default()
    }
}

pub fn title_input(k: f32) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let well = well_bg(k);
    let ink = Color { a: k, ..theme::live(theme::INK) };
    let faint = Color { a: 0.85 * k, ..theme::live(theme::FAINT) };
    let hover_border = Color::from_rgba(1.0, 1.0, 1.0, 0.02 * k);
    let accent = Color { a: 0.36 * k, ..theme::accent() };
    let sel = Color { a: 0.35 * k, ..theme::accent() };
    move |_, status| match status {
        text_input::Status::Focused { .. } => text_input::Style {
            background: Background::Color(well),
            border: Border {
                color: accent,
                width: 1.0,
                radius: 10.0.into(),
            },
            icon: faint,
            placeholder: faint,
            value: ink,
            selection: sel,
        },
        text_input::Status::Hovered => text_input::Style {
            background: Background::Color(well),
            border: Border {
                color: hover_border,
                width: 1.0,
                radius: 10.0.into(),
            },
            icon: faint,
            placeholder: faint,
            value: ink,
            selection: sel,
        },
        _ => text_input::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border { radius: 10.0.into(), ..Default::default() },
            icon: faint,
            placeholder: faint,
            value: ink,
            selection: sel,
        },
    }
}

pub fn tonal_input(k: f32, radius: f32) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    let bg = well_bg(k);
    let ink = Color { a: k, ..theme::live(theme::INK) };
    let faint = Color { a: 0.85 * k, ..theme::live(theme::FAINT) };
    let hover_border = Color::from_rgba(1.0, 1.0, 1.0, 0.02 * k);
    let accent = Color { a: 0.32 * k, ..theme::accent() };
    let sel = Color { a: 0.35 * k, ..theme::accent() };
    move |_, status| {
        let border = match status {
            text_input::Status::Focused { .. } => Border {
                color: accent,
                width: 1.0,
                radius: radius.into(),
            },
            text_input::Status::Hovered => Border {
                color: hover_border,
                width: 1.0,
                radius: radius.into(),
            },
            _ => Border { radius: radius.into(), ..Default::default() },
        };
        text_input::Style {
            background: Background::Color(bg),
            border,
            icon: faint,
            placeholder: faint,
            value: ink,
            selection: sel,
        }
    }
}

pub fn rainbow_chip<'a, M: 'a>(
    size: f32,
    active_rgb: [u8; 3],
    ring: bool,
    show_dot: bool,
    k: f32,
) -> Element<'a, M> {
    canvas::Canvas::new(RainbowChip {
        active: rgb_color(active_rgb),
        ring,
        show_dot,
        k,
    })
    .width(size)
    .height(size)
    .into()
}

struct RainbowChip {
    active: Color,
    ring: bool,
    show_dot: bool,
    k: f32,
}

impl<M> canvas::Program<M> for RainbowChip {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let center = Point::new(bounds.width / 2.0, bounds.height / 2.0);
        let radius = bounds.width.min(bounds.height) / 2.0 - if self.ring { 2.5 } else { 0.5 };
        let steps = 36;
        for i in 0..steps {
            let a0 = (i as f32 / steps as f32) * std::f32::consts::TAU;
            let a1 = ((i + 1) as f32 / steps as f32) * std::f32::consts::TAU + 0.04;
            let rgb = hsv_to_rgb(i as f32 / steps as f32 * 360.0, 0.72, 0.96);
            let seg = Path::new(|b| {
                b.move_to(center);
                b.line_to(Point::new(center.x + a0.cos() * radius, center.y + a0.sin() * radius));
                b.line_to(Point::new(center.x + a1.cos() * radius, center.y + a1.sin() * radius));
                b.close();
            });
            frame.fill(&seg, Color { a: self.k, ..rgb_color(rgb) });
        }
        if self.show_dot {
            frame.fill(
                &Path::circle(center, radius * 0.42),
                Color::from_rgba(0.0, 0.0, 0.0, 0.55 * self.k),
            );
            frame.fill(
                &Path::circle(center, radius * 0.34),
                Color { a: self.k, ..self.active },
            );
        }
        if self.ring {
            frame.stroke(
                &Path::circle(center, radius + 1.8),
                canvas::Stroke::default()
                    .with_color(Color { a: self.k, ..self.active })
                    .with_width(1.6),
            );
        }
        vec![frame.into_geometry()]
    }
}

pub fn color_field<'a, M: 'static>(
    hue: f32,
    sat: f32,
    val: f32,
    k: f32,
    on_pick: impl Fn(f32, f32) -> M + 'a,
) -> Element<'a, M> {
    let border_col = Color::from_rgba(1.0, 1.0, 1.0, 0.04 * k);
    container(
        canvas::Canvas::new(ColorField {
            hue,
            sat,
            val,
            k,
            on_pick: Box::new(on_pick),
        })
        .width(Length::Fill)
        .height(104.0),
    )
    .width(Length::Fill)
    .height(104.0)
    .clip(true)
    .style(move |_| container::Style {
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    })
    .into()
}

struct ColorField<'a, M> {
    hue: f32,
    sat: f32,
    val: f32,
    k: f32,
    on_pick: Box<dyn Fn(f32, f32) -> M + 'a>,
}

impl<M> canvas::Program<M> for ColorField<'_, M> {
    type State = bool;

    fn update(
        &self,
        dragging: &mut bool,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    *dragging = true;
                    let s = (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    let v = (1.0 - pos.y / bounds.height.max(1.0)).clamp(0.0, 1.0);
                    return Some(canvas::Action::publish((self.on_pick)(s, v)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if *dragging => {
                if let Some(pos) = cursor.position() {
                    let s = ((pos.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    let v = (1.0 - (pos.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0);
                    return Some(canvas::Action::publish((self.on_pick)(s, v)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *dragging = false;
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        _: &bool,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let cols = 44;
        let rows = 22;
        let cw = bounds.width / cols as f32;
        let ch = bounds.height / rows as f32;
        for row in 0..rows {
            let v = 1.0 - (row as f32 + 0.5) / rows as f32;
            for col in 0..cols {
                let s = (col as f32 + 0.5) / cols as f32;
                let rgb = hsv_to_rgb(self.hue, s, v);
                frame.fill_rectangle(
                    Point::new(col as f32 * cw, row as f32 * ch),
                    Size::new(cw + 0.6, ch + 0.6),
                    Color { a: self.k, ..rgb_color(rgb) },
                );
            }
        }
        let px = self.sat.clamp(0.0, 1.0) * bounds.width;
        let py = (1.0 - self.val.clamp(0.0, 1.0)) * bounds.height;
        let picked = rgb_color(hsv_to_rgb(self.hue, self.sat, self.val));
        frame.fill(
            &Path::circle(Point::new(px, py), 6.0),
            Color { a: self.k, ..picked },
        );
        frame.stroke(
            &Path::circle(Point::new(px, py), 6.5),
            canvas::Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, self.k))
                .with_width(1.8),
        );
        vec![frame.into_geometry()]
    }
}

pub fn hue_strip<'a, M: 'static>(
    hue: f32,
    k: f32,
    on_pick: impl Fn(f32) -> M + 'a,
) -> Element<'a, M> {
    container(
        canvas::Canvas::new(HueStrip {
            hue,
            k,
            on_pick: Box::new(on_pick),
        })
        .width(Length::Fill)
        .height(14.0),
    )
    .width(Length::Fill)
    .height(14.0)
    .clip(true)
    .style(|_| container::Style {
        border: Border { radius: 7.0.into(), ..Default::default() },
        ..Default::default()
    })
    .into()
}

struct HueStrip<'a, M> {
    hue: f32,
    k: f32,
    on_pick: Box<dyn Fn(f32) -> M + 'a>,
}

pub fn slot_emblem<'a, M: 'a>(label: String, col: Color, k: f32) -> Element<'a, M> {
    let fill = Color { a: k, ..crate::ui::mix(col, theme::live(theme::GROUND), 0.74) };
    let fg = Color { a: k, ..crate::ui::mix(col, Color::WHITE, 0.45) };
    container(
        iced::widget::text(label)
            .font(theme::SANS_SEMI)
            .size(12.5)
            .color(fg)
            .wrapping(iced::widget::text::Wrapping::None),
    )
    .width(48.0)
    .height(32.0)
    .center_x(48.0)
    .center_y(32.0)
    .style(move |_| container::Style {
        background: Some(Background::Color(fill)),
        border: Border { radius: 7.0.into(), ..Default::default() },
        ..Default::default()
    })
    .into()
}

pub fn download_progress_box<'a, M: 'a>(
    progress: f32,
    alpha: f32,
    done: bool,
    pulse: f32,
    elapsed: f32,
    k: f32,
) -> Element<'a, M> {
    let a = (alpha * k).clamp(0.0, 1.0);
    let meter = canvas::Canvas::new(DownloadMeter {
        progress: progress.clamp(0.0, 1.0),
        alpha: a,
        done,
        pulse: pulse.clamp(0.0, 1.0),
        elapsed,
    })
    .width(32.0)
    .height(32.0);
    if done {
        let overlay = container(crate::glyphs::glyph(
            crate::glyphs::Icon::Check,
            14.0,
            Color::from_rgba(1.0, 1.0, 1.0, a),
        ))
        .width(32.0)
        .height(32.0)
        .center_x(32.0)
        .center_y(32.0);
        container(iced::widget::stack![meter, overlay])
            .width(32.0)
            .height(32.0)
            .into()
    } else {
        meter.into()
    }
}

struct DownloadMeter {
    progress: f32,
    alpha: f32,
    done: bool,
    pulse: f32,
    elapsed: f32,
}

impl<M> canvas::Program<M> for DownloadMeter {
    type State = ();

    fn draw(
        &self,
        _: &(),
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if self.alpha <= 0.001 {
            return vec![frame.into_geometry()];
        }
        let radius = 8.0_f32;
        let track_col = Color {
            a: self.alpha,
            ..crate::ui::mix(theme::control_fill(), theme::live(theme::GROUND), 0.72)
        };
        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, bounds.size(), radius.into()),
            track_col,
        );
        let fill_w = (bounds.width * self.progress).clamp(0.0, bounds.width);
        if fill_w > 0.5 {
            let r = radius.min(fill_w * 0.5);
            let right_r = if fill_w >= bounds.width - 1.5 { radius } else { r.min(4.0) };
            let fill_path = Path::rounded_rectangle(
                Point::ORIGIN,
                Size::new(fill_w, bounds.height),
                iced::border::Radius {
                    top_left: r,
                    top_right: right_r,
                    bottom_right: right_r,
                    bottom_left: r,
                },
            );
            let left_col = Color { a: 0.92 * self.alpha, ..theme::control_fill() };
            let hot_col = Color { a: self.alpha, ..theme::accent_hot() };
            let mut grad = canvas::gradient::Linear::new(Point::ORIGIN, Point::new(fill_w, 0.0))
                .add_stop(0.0, left_col)
                .add_stop(if self.done { 1.0 } else { 0.85 }, hot_col);
            if !self.done {
                let edge_col = Color {
                    a: self.alpha * (0.78 + 0.22 * self.pulse),
                    ..theme::accent_light()
                };
                grad = grad.add_stop(1.0, edge_col);
            }
            frame.fill(&fill_path, grad);
        }
        if !self.done {
            let raw_t = ((self.progress - 0.22) / 0.42).clamp(0.0, 1.0);
            let smooth_t = raw_t * raw_t * (3.0 - 2.0 * raw_t);
            let spin_col = theme::mix_color(theme::accent_light(), Color::WHITE, smooth_t);
            let centre = Point::new(bounds.width * 0.5, bounds.height * 0.5);
            let radius = 6.5_f32;
            let stroke_w = 2.0_f32;
            let tau = std::f32::consts::TAU;
            let turn = self.elapsed * tau * 0.85;
            let sweep = tau * (0.22 + 0.42 * (0.5 - 0.5 * (self.elapsed * std::f32::consts::PI * 0.9).cos()));
            let trail = 28usize;
            for piece in 0..trail {
                let from = piece as f32 / trail as f32;
                let to = (piece + 1) as f32 / trail as f32;
                let start = turn - sweep * (1.0 - from);
                let end = turn - sweep * (1.0 - to);
                let path = Path::new(|path| {
                    path.arc(canvas::path::Arc {
                        center: centre,
                        radius,
                        start_angle: iced::Radians(start),
                        end_angle: iced::Radians(end),
                    });
                });
                let shade = to.powf(1.6);
                let cap = if piece + 1 == trail {
                    canvas::LineCap::Round
                } else {
                    canvas::LineCap::Butt
                };
                frame.stroke(
                    &path,
                    canvas::Stroke::default()
                        .with_width(stroke_w)
                        .with_line_cap(cap)
                        .with_color(Color { a: shade * self.alpha, ..spin_col }),
                );
            }
        }
        vec![frame.into_geometry()]
    }
}

impl<M> canvas::Program<M> for HueStrip<'_, M> {
    type State = bool;

    fn update(
        &self,
        dragging: &mut bool,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    *dragging = true;
                    let h = (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0) * 359.0;
                    return Some(canvas::Action::publish((self.on_pick)(h)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if *dragging => {
                if let Some(pos) = cursor.position() {
                    let h = ((pos.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0) * 359.0;
                    return Some(canvas::Action::publish((self.on_pick)(h)).and_capture());
                }
            }
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                *dragging = false;
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        _: &bool,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let steps = 60;
        let sw = bounds.width / steps as f32;
        for i in 0..steps {
            let h = i as f32 / steps as f32 * 360.0;
            let rgb = hsv_to_rgb(h, 0.85, 0.96);
            frame.fill_rectangle(
                Point::new(i as f32 * sw, 2.0),
                Size::new(sw + 0.6, (bounds.height - 4.0).max(4.0)),
                Color { a: self.k, ..rgb_color(rgb) },
            );
        }
        let tx = (self.hue / 359.0).clamp(0.0, 1.0) * bounds.width;
        let thumb_color = rgb_color(hsv_to_rgb(self.hue, 0.9, 0.98));
        frame.fill(
            &Path::circle(Point::new(tx, bounds.height / 2.0), 6.0),
            Color { a: self.k, ..thumb_color },
        );
        frame.stroke(
            &Path::circle(Point::new(tx, bounds.height / 2.0), 6.2),
            canvas::Stroke::default()
                .with_color(Color::from_rgba(1.0, 1.0, 1.0, self.k))
                .with_width(1.6),
        );
        vec![frame.into_geometry()]
    }
}
