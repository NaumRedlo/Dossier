pub mod workspace;

use std::sync::atomic::{AtomicU32, Ordering};

use iced::widget::{button, container, text_input, toggler};
use iced::{color, font, Background, Border, Color, Font, Shadow, Theme};

static WINTER_T: AtomicU32 = AtomicU32::new(0.0_f32.to_bits());

pub fn winter_t() -> f32 {
    f32::from_bits(WINTER_T.load(Ordering::Relaxed)).clamp(0.0, 1.0)
}

pub fn set_winter_t(t: f32) {
    WINTER_T.store(t.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
}

pub fn set_winter(on: bool) {
    set_winter_t(if on { 1.0 } else { 0.0 });
}

pub fn winter() -> bool {
    winter_t() >= 0.5
}

pub fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub const GROUND: Color = color!(0x0d0508);
pub const GROUND_TOP: Color = color!(0x3a1015);
pub const INK: Color = color!(0xece7e2);
pub const MUTED: Color = color!(0xc9aaa6);
pub const FAINT: Color = color!(0xa98689);
pub const ACCENT: Color = color!(0xe93240);
pub const ACCENT_LIGHT: Color = Color::from_rgb(0.941, 0.408, 0.408);
pub const ACCENT_HOT: Color = Color::from_rgb8(255, 112, 122);
pub const ACCENT_TINT: Color = Color::from_rgb8(48, 17, 24);
pub const CONTROL_FILL: Color = color!(0xc62b38);
pub const CONTROL_FILL_HOVER: Color = color!(0xd52f3d);
pub const ON_ACCENT: Color = color!(0xffffff);
pub const DANGER: Color = ACCENT;
pub const NOTICE_SUCCESS: Color = color!(0xa2b485);
pub const NOTICE_INFO: Color = color!(0xa2a0ab);
pub const NOTICE_META: Color = FAINT;

const WINTER_GROUND: Color = color!(0x03070c);
const WINTER_GROUND_TOP: Color = color!(0x10333e);
const WINTER_INK: Color = color!(0xeaf4f6);
const WINTER_MUTED: Color = color!(0xa6c4cc);
const WINTER_FAINT: Color = color!(0x7f9fa8);
const WINTER_ACCENT: Color = color!(0x3cd6d0);
const WINTER_ACCENT_LIGHT: Color = color!(0x7bebe5);
const WINTER_ACCENT_HOT: Color = color!(0x8ef2ec);
pub(crate) const WINTER_ACCENT_TINT: Color = Color::from_rgb8(16, 46, 54);
const WINTER_CONTROL_FILL: Color = color!(0x14828f);
const WINTER_CONTROL_FILL_HOVER: Color = color!(0x1b99a8);

fn same_rgb(a: Color, b: Color) -> bool {
    (a.r - b.r).abs() < 0.002 && (a.g - b.g).abs() < 0.002 && (a.b - b.b).abs() < 0.002
}

pub fn live_at(colour: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0005 {
        return colour;
    }
    let mapped = if same_rgb(colour, ACCENT) {
        WINTER_ACCENT
    } else if same_rgb(colour, CONTROL_FILL) {
        WINTER_CONTROL_FILL
    } else if same_rgb(colour, CONTROL_FILL_HOVER) {
        WINTER_CONTROL_FILL_HOVER
    } else if same_rgb(colour, ACCENT_LIGHT) {
        WINTER_ACCENT_LIGHT
    } else if same_rgb(colour, ACCENT_HOT) {
        WINTER_ACCENT_HOT
    } else if same_rgb(colour, ACCENT_TINT) {
        WINTER_ACCENT_TINT
    } else if same_rgb(colour, MUTED) {
        WINTER_MUTED
    } else if same_rgb(colour, FAINT) {
        WINTER_FAINT
    } else if same_rgb(colour, INK) {
        WINTER_INK
    } else if same_rgb(colour, GROUND) {
        WINTER_GROUND
    } else if same_rgb(colour, GROUND_TOP) {
        WINTER_GROUND_TOP
    } else if same_rgb(colour, GLASS_PICKED) {
        Color::from_rgba(0.058, 0.205, 0.235, colour.a)
    } else if same_rgb(colour, GLASS) {
        Color::from_rgba(0.035, 0.058, 0.068, colour.a)
    } else if same_rgb(colour, GLASS_LIT) {
        Color::from_rgba(0.075, 0.115, 0.130, colour.a)
    } else if same_rgb(colour, GROUND_VEIL) {
        Color::from_rgba(0.024, 0.040, 0.050, colour.a)
    } else if same_rgb(colour, workspace::SURFACE) {
        Color::from_rgba(0.026, 0.045, 0.054, colour.a)
    } else if same_rgb(colour, workspace::ITEM) {
        Color::from_rgba(0.062, 0.098, 0.112, colour.a)
    } else if same_rgb(colour, workspace::HOVER) {
        Color::from_rgba(0.098, 0.150, 0.168, colour.a)
    } else if same_rgb(colour, workspace::PANEL) {
        Color::from_rgba(0.020, 0.036, 0.044, colour.a)
    } else if same_rgb(colour, workspace::TILE_HOVER) {
        Color::from_rgba(0.080, 0.125, 0.142, colour.a)
    } else if same_rgb(colour, Color::from_rgb8(33, 30, 34)) {
        Color::from_rgb8(24, 38, 44)
    } else if same_rgb(colour, Color::from_rgb8(51, 45, 50)) || same_rgb(colour, Color::from_rgb8(48, 43, 50)) {
        Color::from_rgb8(34, 54, 62)
    } else if same_rgb(colour, Color::from_rgb8(188, 168, 169)) {
        Color::from_rgb8(162, 194, 202)
    } else if same_rgb(colour, Color::from_rgb8(13, 9, 14)) {
        Color::from_rgb8(9, 17, 22)
    } else if same_rgb(colour, Color::from_rgb8(28, 22, 28)) {
        Color::from_rgb8(22, 36, 42)
    } else if same_rgb(colour, Color::from_rgb8(205, 201, 202)) {
        Color::from_rgb8(193, 216, 222)
    } else if same_rgb(colour, Color::from_rgb8(22, 19, 25)) {
        Color::from_rgb8(14, 26, 32)
    } else if same_rgb(colour, Color::from_rgb8(75, 27, 37)) {
        Color::from_rgb8(21, 65, 74)
    } else if same_rgb(colour, Color::from_rgb8(55, 20, 29)) {
        Color::from_rgb8(16, 48, 56)
    } else {
        return colour;
    };
    Color { a: colour.a, ..mix_color(colour, mapped, t) }
}

pub fn live(colour: Color) -> Color {
    live_at(colour, winter_t())
}

pub fn live_background(background: Background) -> Background {
    match background {
        Background::Color(colour) => Background::Color(live(colour)),
        other => other,
    }
}

pub fn accent() -> Color {
    mix_color(ACCENT, WINTER_ACCENT, winter_t())
}

pub fn accent_light() -> Color {
    mix_color(ACCENT_LIGHT, WINTER_ACCENT_LIGHT, winter_t())
}

pub fn accent_hot() -> Color {
    mix_color(ACCENT_HOT, WINTER_ACCENT_HOT, winter_t())
}

pub fn accent_tint() -> Color {
    mix_color(ACCENT_TINT, WINTER_ACCENT_TINT, winter_t())
}

pub fn control_fill() -> Color {
    mix_color(CONTROL_FILL, WINTER_CONTROL_FILL, winter_t())
}

pub fn control_fill_hover() -> Color {
    mix_color(CONTROL_FILL_HOVER, WINTER_CONTROL_FILL_HOVER, winter_t())
}

pub fn ground() -> Color {
    mix_color(GROUND, WINTER_GROUND, winter_t())
}

pub fn muted() -> Color {
    mix_color(MUTED, WINTER_MUTED, winter_t())
}

pub fn accent_alpha(a: f32) -> Color {
    Color {
        a,
        ..mix_color(Color::from_rgb(0.886, 0.282, 0.282), Color::from_rgb(0.235, 0.839, 0.816), winter_t())
    }
}

pub fn luminance(colour: Color) -> f32 {
    let linear = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
}

pub fn secondary_on(colour: Color, background: Color) -> Color {
    if colour != MUTED && colour != FAINT && colour != NOTICE_META { return colour; }
    let contrast = |ink: Color| {
        let (a, b) = (luminance(ink), luminance(background));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    if contrast(colour) >= 4.5 { return colour; }
    let light = Color { a: colour.a, ..Color::WHITE };
    let dark = Color { a: colour.a, ..GROUND };
    let target = if contrast(light) >= contrast(dark) { light } else { dark };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..16 {
        let middle = (low + high) * 0.5;
        if contrast(crate::ui::mix(colour, target, middle)) >= 4.5 { high = middle; } else { low = middle; }
    }
    crate::ui::mix(colour, target, high)
}

#[cfg(test)]
mod secondary_contrast {
    use super::*;

    #[test]
    fn secondary_text_remains_readable_across_dark_light_and_coloured_surfaces() {
        for surface in [GROUND, GROUND_TOP, Color::WHITE, color!(0x777777), color!(0x78515b), color!(0x284d7d)] {
            for ink in [MUTED, FAINT, NOTICE_META] {
                let made = secondary_on(ink, surface);
                let (a, b) = (luminance(made), luminance(surface));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.499);
                assert_eq!(made.a, ink.a);
            }
        }
        assert_eq!(secondary_on(ACCENT, Color::WHITE), ACCENT);
        assert_eq!(secondary_on(INK, Color::WHITE), INK);
        assert_eq!(secondary_on(FAINT, GROUND), FAINT);
    }

    #[test]
    fn live_theme_interpolates_between_default_and_winter() {
        assert_eq!(live_at(ACCENT, 0.0), ACCENT);
        assert_eq!(live_at(ACCENT, 1.0), WINTER_ACCENT);
        let mid = live_at(ACCENT, 0.5);
        assert!((mid.r - (ACCENT.r + WINTER_ACCENT.r) * 0.5).abs() < 1e-4);
        assert!((mid.g - (ACCENT.g + WINTER_ACCENT.g) * 0.5).abs() < 1e-4);
        assert!((mid.b - (ACCENT.b + WINTER_ACCENT.b) * 0.5).abs() < 1e-4);
        assert_eq!(live_at(Color::from_rgba(ACCENT.r, ACCENT.g, ACCENT.b, 0.4), 1.0).a, 0.4);
    }
}

pub const RAISED: Color = workspace::PANEL;
pub const SUNK: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.42);
pub const LINE: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.0154);
pub const LINE_HIGH: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.0392);
pub const ACCENT_SOFT: Color = Color::from_rgba(0.886, 0.282, 0.282, 0.0392);
pub const TAG: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.0108);
pub const KNOB_OFF: Color = Color::from_rgba(1.0, 1.0, 1.0, 0.0324);

pub const CAPTION: f32 = 12.0;
pub const BODY: f32 = 14.0;
pub const LEAD: f32 = 16.0;
pub const TITLE: f32 = 22.0;
pub const CODE: f32 = 28.0;

pub const CARD_RADIUS: f32 = 12.0;
pub const CONTROL_RADIUS: f32 = 8.0;
pub const PROGRESS_WIDTH: f32 = 150.0;
pub const CONTROL_HEIGHT: f32 = 32.0;
pub const HEADER_HEIGHT: f32 = 76.0;
pub const COLUMN: f32 = 560.0;

pub const SANS: Font = Font::with_name("Commissioner");
pub const SANS_SEMI: Font = Font {
    weight: font::Weight::Semibold,
    ..Font::with_name("Commissioner")
};
pub const MONO: Font = SANS;
pub const MONO_BOLD: Font = SANS_SEMI;

// Commissioner has U+00D7. U+2715 triggers cold font fallback on the first miss badge.
pub const CROSS: &str = "×";

pub const STAR_RATING: Font = Font { weight: font::Weight::ExtraBold, ..Font::with_name("Nunito") };

pub const FONTS: [&[u8]; 4] = [
    include_bytes!("../../assets/fonts/Nunito-ExtraBold.ttf"),
    include_bytes!("../../assets/fonts/Commissioner-Regular.ttf"),
    include_bytes!("../../assets/fonts/Commissioner-SemiBold.ttf"),
    include_bytes!("../../assets/fonts/MPLUSRounded1c-Regular.ttf"),
];

pub fn theme() -> Theme {
    Theme::custom(
        "Dossier",
        iced::theme::Palette {
            background: live(GROUND),
            text: live(INK),
            primary: accent(),
            success: accent(),
            warning: live(MUTED),
            danger: accent(),
        },
    )
}

fn border(color: Color, radius: f32) -> Border {
    let color = outline(color);
    Border {
        color,
        width: if color.a > 0.0 { 1.0 } else { 0.0 },
        radius: radius.into(),
    }
}

pub fn outline(color: Color) -> Color {
    if color.r == color.g && color.g == color.b { Color::TRANSPARENT } else { color }
}

pub fn edge(color: Color, width: f32, radius: impl Into<iced::border::Radius>) -> Border {
    let color = outline(color);
    Border { color, width: if color.a > 0.0 { width } else { 0.0 }, radius: radius.into() }
}

pub fn card(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(RAISED)),
        border: border(LINE, CARD_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn sheet(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(SLAB_SOLID)),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.05), CARD_RADIUS),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.55), offset: iced::Vector::new(0.0, 12.0), blur_radius: 40.0 },
        snap: true,
    }
}

pub fn well(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(SUNK)),
        border: border(LINE, CONTROL_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn tile(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(SUNK)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: CONTROL_RADIUS.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn option(on: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: None,
        background: Some(Background::Color(if on { accent_alpha(ACCENT_SOFT.a) } else { SUNK })),
        border: border(if on { accent() } else { LINE }, CARD_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn tag(_: &Theme) -> container::Style {
    container::Style {
        text_color: Some(MUTED),
        background: Some(Background::Color(TAG)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 4.0.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn rule(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.004))),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn rule_high(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.008))),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn qr_paper(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::WHITE)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: CONTROL_RADIUS.into(),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

fn plain(background: Option<Color>, text_color: Color, edge: Color) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: border(edge, CONTROL_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn primary(_: &Theme, status: button::Status) -> button::Style {
    let t = winter_t();
    let active = mix_color(ACCENT, WINTER_CONTROL_FILL, t);
    let hover = mix_color(color!(0xf34250), WINTER_CONTROL_FILL_HOVER, t);
    let pressed = mix_color(CONTROL_FILL, color!(0x0f6b76), t);
    match status {
        button::Status::Hovered => plain(Some(hover), ON_ACCENT, Color::TRANSPARENT),
        button::Status::Pressed => plain(Some(pressed), ON_ACCENT, Color::TRANSPARENT),
        button::Status::Disabled => plain(Some(accent_alpha(0.0392)), live(FAINT), Color::TRANSPARENT),
        button::Status::Active => plain(Some(active), ON_ACCENT, Color::TRANSPARENT),
    }
}

pub fn quiet(_: &Theme, status: button::Status) -> button::Style {
    match status {
        button::Status::Hovered => plain(Some(workspace::HOVER), INK, Color::TRANSPARENT),
        button::Status::Pressed => plain(Some(workspace::PANEL), INK, Color::TRANSPARENT),
        button::Status::Disabled => plain(Some(workspace::PANEL), FAINT, Color::TRANSPARENT),
        button::Status::Active => plain(Some(workspace::ITEM), INK, Color::TRANSPARENT),
    }
}

pub fn choice(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let edge = match (on, status) {
            (true, _) => accent(),
            (false, button::Status::Hovered) => LINE_HIGH,
            _ => LINE,
        };
        let fill = if on {
            accent_alpha(ACCENT_SOFT.a)
        } else if lit {
            live(workspace::HOVER)
        } else {
            live(workspace::ITEM)
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: INK,
            border: border(edge, CARD_RADIUS),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn link(_: &Theme, status: button::Status) -> button::Style {
    let text_color = match status {
        button::Status::Hovered | button::Status::Pressed => INK,
        _ => MUTED,
    };
    plain(None, text_color, Color::TRANSPARENT)
}

pub fn field(_: &Theme, status: text_input::Status) -> text_input::Style {
    let edge = match status {
        text_input::Status::Focused { .. } => ACCENT,
        text_input::Status::Hovered => LINE_HIGH,
        _ => LINE,
    };
    text_input::Style {
        background: Background::Color(SUNK),
        border: border(live(edge), CONTROL_RADIUS),
        icon: live(MUTED),
        placeholder: live(FAINT),
        value: live(INK),
        selection: accent_alpha(ACCENT_SOFT.a),
    }
}

pub fn switch(_: &Theme, status: toggler::Status) -> toggler::Style {
    let on = match status {
        toggler::Status::Active { is_toggled } => is_toggled,
        toggler::Status::Hovered { is_toggled } => is_toggled,
        toggler::Status::Disabled { is_toggled } => is_toggled,
    };
    toggler::Style {
        background: Background::Color(if on { accent() } else { live(KNOB_OFF) }),
        background_border_width: 0.0,
        background_border_color: Color::TRANSPARENT,
        foreground: Background::Color(live(if on { GROUND } else { INK })),
        foreground_border_width: 0.0,
        foreground_border_color: Color::TRANSPARENT,
        text_color: None,
        border_radius: Some(9.0.into()),
        padding_ratio: 0.12,
    }
}

pub const GRADE_SS: Color = color!(0xf7e08a);
pub const GRADE_S: Color = color!(0xf0c040);
pub const GRADE_A: Color = color!(0x8cd04a);
pub const GRADE_B: Color = color!(0x58aefc);
pub const GRADE_C: Color = color!(0xb06ce8);
pub const GRADE_D: Color = ACCENT;
pub const GRADE_S_SILVER: Color = color!(0xd4d8e6);
pub const GRADE_SS_SILVER: Color = color!(0xf0f2fa);

pub fn grade_colour(letter: &str) -> Color {
    match letter {
        "XH" | "SSH" => GRADE_SS_SILVER,
        "SH" => GRADE_S_SILVER,
        "X" | "SS" => GRADE_SS,
        "S" => GRADE_S,
        "A" => GRADE_A,
        "B" => GRADE_B,
        "C" => GRADE_C,
        _ => GRADE_D,
    }
}

pub fn grade_tile_colour(letter: &str) -> Color {
    // A failed play stays red even when the seasonal accent changes.
    if letter == "F" { DANGER } else { live(grade_colour(letter)) }
}

pub fn grade_shown(letter: &str) -> &str {
    match letter {
        "XH" | "SSH" | "X" => "SS",
        "SH" => "S",
        other => other,
    }
}
pub const HIT_300: Color = GRADE_B;
pub const SHARED: Color = color!(0x7fb6f2);
pub const HIT_100: Color = GRADE_A;
pub const HIT_50: Color = GRADE_S;

pub const MOD_HARD: Color = color!(0xd64e48);
pub const MOD_EASY: Color = color!(0x7ac65c);
pub const MOD_AUTO: Color = color!(0x5694d6);
pub const MOD_OTHER: Color = color!(0x9668ce);

pub const SCRIM: Color = Color::from_rgba(0.02, 0.017, 0.019, 0.72);
pub const ROOM_GROUND: Color = Color::from_rgb(0.048, 0.042, 0.045);
pub const ROOM_PICKED: Color = Color::from_rgb(0.131, 0.046, 0.053);
pub const CINEMA_SCRIM: Color = Color::from_rgba(0.012, 0.010, 0.011, 1.0);
pub const DEEP_SCRIM: Color = Color::from_rgba(0.016, 0.014, 0.015, 0.92);
pub const CHIP: Color = Color::from_rgba(0.028, 0.024, 0.026, 0.72);

pub const FRAME_W: f32 = 108.0;
pub const FRAME_H: f32 = 61.0;
pub const FRAME_RADIUS: f32 = 6.0;

pub fn scrim(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(SCRIM)),
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn chip(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(CHIP)),
        border: border(Color::TRANSPARENT, 3.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn badge(colour: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(ON_ACCENT),
        background: Some(Background::Color(colour)),
        border: border(Color::TRANSPARENT, 4.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn hatched(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.012))),
        border: border(LINE, FRAME_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn frame(chosen: bool, lit: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = lit || matches!(status, button::Status::Hovered);
        let edge = if chosen {
            Border { color: ACCENT, width: 2.0, radius: FRAME_RADIUS.into() }
        } else {
            Border { radius: FRAME_RADIUS.into(), ..Border::default() }
        };
        button::Style {
            background: Some(Background::Color(if lit { workspace::TILE_HOVER } else { workspace::PANEL })),
            text_color: INK,
            border: edge,
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn word(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let text_color = match (on, status) {
            (true, _) => INK,
            (false, button::Status::Hovered | button::Status::Pressed) => INK,
            _ => MUTED,
        };
        plain(None, text_color, Color::TRANSPARENT)
    }
}

pub fn field_faded(alpha: f32) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let mut style = field(theme, status);
        let dim = |c: Color| Color { a: c.a * alpha, ..c };
        style.background = match style.background {
            Background::Color(c) => Background::Color(dim(c)),
            other => other,
        };
        style.border.color = dim(style.border.color);
        style.icon = dim(style.icon);
        style.placeholder = dim(style.placeholder);
        style.value = dim(style.value);
        style
    }
}

pub fn progressing(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => accent_alpha(0.07),
        _ => accent_alpha(0.0392),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: live(INK),
        border: border(accent_alpha(0.18), CONTROL_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn bar(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(accent())),
        border: border(Color::TRANSPARENT, 1.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn pressed() -> Color {
    accent_alpha(0.06)
}

pub fn row(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match (chosen, status) {
            (true, _) => Some(accent_alpha(0.08)),
            (false, button::Status::Hovered) => Some(RAISED),
            (false, button::Status::Pressed) => Some(pressed()),
            _ => None,
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: INK,
            border: border(Color::TRANSPARENT, CONTROL_RADIUS),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn slot_choice(chosen: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match (chosen, status) {
            (true, _) => Some(accent_alpha(0.1)),
            (false, button::Status::Hovered) => Some(RAISED),
            (false, button::Status::Pressed) => Some(pressed()),
            _ => None,
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: INK,
            border: border(if chosen { ACCENT } else { Color::TRANSPARENT }, 14.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn bare(_: &Theme, _: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: INK,
        border: border(Color::TRANSPARENT, 14.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn tab(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let colour = match (on, status) {
            (true, _) => INK,
            (false, button::Status::Hovered) => MUTED,
            _ => FAINT,
        };
        button::Style {
            background: None,
            text_color: colour,
            border: border(Color::TRANSPARENT, 0.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn tile_bad(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(mix_color(
            Color::from_rgba(0.18, 0.05, 0.06, 0.97),
            Color::from_rgba(0.05, 0.16, 0.19, 0.97),
            winter_t(),
        ))),
        border: border(accent_alpha(0.22), 10.0),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.45), offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
        snap: true,
    }
}

pub fn small(theme: &Theme, status: button::Status) -> button::Style {
    workspace::choice(false)(theme, status)
}

pub fn glyph(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered => workspace::HOVER,
        button::Status::Pressed => workspace::ITEM,
        _ => Color::TRANSPARENT,
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: INK,
        border: border(Color::TRANSPARENT, 999.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn danger_words(_: &Theme, status: button::Status) -> button::Style {
    let colour = match status {
        button::Status::Hovered | button::Status::Pressed => Color::from_rgb(1.0, 0.45, 0.45),
        _ => ACCENT,
    };
    button::Style {
        background: None,
        text_color: colour,
        border: border(Color::TRANSPARENT, 0.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn ghost(_: &Theme, status: button::Status) -> button::Style {
    let colour = match status {
        button::Status::Hovered | button::Status::Pressed => INK,
        _ => FAINT,
    };
    button::Style {
        background: None,
        text_color: colour,
        border: border(Color::TRANSPARENT, 6.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub const SLAB_SOLID: Color = Color::from_rgb(0.055, 0.048, 0.052);
pub const GLASS: Color = Color::from_rgba(0.055, 0.048, 0.052, 0.66);
pub const GLASS_LIT: Color = Color::from_rgba(0.11, 0.098, 0.103, 0.78);
pub const GLASS_EDGE: Color = Color::TRANSPARENT;
pub const GLASS_EDGE_LIT: Color = Color::TRANSPARENT;
pub const GLASS_PICKED: Color = Color::from_rgba(0.231, 0.071, 0.086, 0.82);
pub const GROUND_VEIL: Color = Color::from_rgba(0.035, 0.030, 0.033, 0.86);

pub fn slab(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(workspace::PANEL)),
        border: border(Color::TRANSPARENT, CARD_RADIUS),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn switch_row() -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if lit { workspace::TILE_HOVER } else { workspace::PANEL })),
            text_color: INK,
            border: border(if lit { GLASS_EDGE_LIT } else { GLASS_EDGE }, 12.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn pill(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let background = match (on, lit) {
            (true, true) => accent_alpha(0.26),
            (true, false) => accent_alpha(0.18),
            (false, true) => workspace::HOVER,
            (false, false) => workspace::ITEM,
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: INK,
            border: border(Color::TRANSPARENT, 12.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn side(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let t = winter_t();
        let (background, edge) = match (on, lit) {
            (true, true) => (
                Some(mix_color(color!(0x4a1c20), color!(0x143e48), t)),
                mix_color(color!(0x8f3234), color!(0x2b8f94), t),
            ),
            (true, false) => (
                Some(mix_color(color!(0x3b171a), color!(0x10313a), t)),
                mix_color(color!(0x6e2a2d), color!(0x226e73), t),
            ),
            (false, true) => (Some(live(workspace::HOVER)), Color::TRANSPARENT),
            (false, false) => (None, Color::TRANSPARENT),
        };
        button::Style {
            background: background.map(Background::Color),
            text_color: INK,
            border: border(edge, 12.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn filter_chip(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    workspace::choice(on)
}

pub fn small_hot(_: &Theme, status: button::Status) -> button::Style {
    let background = match status {
        button::Status::Hovered | button::Status::Pressed => accent_alpha(0.26),
        _ => accent_alpha(0.16),
    };
    button::Style {
        background: Some(Background::Color(background)),
        text_color: accent(),
        border: border(Color::TRANSPARENT, 7.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn corner(bad: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let t = winter_t();
        let edge = if bad { accent_alpha(0.22) } else { Color::from_rgba(1.0, 1.0, 1.0, 0.06) };
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let fill = if bad {
            if lit {
                mix_color(Color::from_rgba(0.24, 0.09, 0.10, 0.96), Color::from_rgba(0.08, 0.22, 0.25, 0.96), t)
            } else {
                mix_color(Color::from_rgba(0.18, 0.05, 0.06, 0.96), Color::from_rgba(0.05, 0.16, 0.19, 0.96), t)
            }
        } else if lit {
            live(workspace::HOVER)
        } else {
            live(workspace::ITEM)
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: INK,
            border: border(edge, 8.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn notification(hovered: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let mut style = bubble(theme);
        style.background = Some(Background::Color(mix_color(
            if hovered { color!(0x282328) } else { color!(0x19161a) },
            if hovered { color!(0x1c333b) } else { color!(0x102127) },
            winter_t(),
        )));
        style.border = border(Color::from_rgba(1.0, 1.0, 1.0, if hovered { 0.18 } else { 0.1 }), CARD_RADIUS);
        style.shadow = Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.28), offset: iced::Vector::new(0.0, 5.0), blur_radius: 16.0 };
        style
    }
}

pub fn notice_action(primary: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let lit = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if lit { workspace::HOVER } else { Color::TRANSPARENT })),
            text_color: if primary || lit { INK } else { MUTED },
            border: border(Color::TRANSPARENT, 6.0),
            ..button::Style::default()
        }
    }
}

pub fn segment_pill(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(accent_alpha(0.22))),
        border: border(Color::TRANSPARENT, 8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn segment(on: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let colour = match (on, status) {
            (true, _) => INK,
            (false, button::Status::Hovered | button::Status::Pressed) => INK,
            _ => MUTED,
        };
        button::Style {
            background: None,
            text_color: colour,
            border: border(Color::TRANSPARENT, 8.0),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn badge_of(colour: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: None,
        background: Some(Background::Color(colour)),
        border: border(Color::from_rgba(0.047, 0.02, 0.027, 1.0), 8.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn asking(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(0.055, 0.048, 0.052, 0.94))),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.06), CARD_RADIUS),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.55), offset: iced::Vector::new(0.0, 24.0), blur_radius: 60.0 },
        snap: true,
    }
}

pub fn under_picture(k: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let shade = |a: f32| Color::from_rgba(0.02, 0.01, 0.015, a * k.clamp(0.0, 1.0));
        let wash = iced::gradient::Linear::new(0.0)
            .add_stop(0.0, shade(0.8))
            .add_stop(0.3, shade(0.64))
            .add_stop(0.62, shade(0.3))
            .add_stop(0.86, shade(0.08))
            .add_stop(1.0, shade(0.0));
        container::Style {
            text_color: None,
            background: Some(Background::Gradient(wash.into())),
            border: iced::Border::default(),
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn screen(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(color!(0x050203))),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.045), 10.0),
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn screen_bare(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(color!(0x050203))),
        border: Border { radius: 10.0.into(), ..Border::default() },
        shadow: Shadow::default(),
        snap: true,
    }
}

pub fn stage(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(0.042, 0.037, 0.040, 0.94))),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.05), CARD_RADIUS),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.6), offset: iced::Vector::new(0.0, 30.0), blur_radius: 80.0 },
        snap: true,
    }
}

pub fn bubble(_: &Theme) -> container::Style {
    container::Style {
        text_color: None,
        background: Some(Background::Color(Color::from_rgba(0.045, 0.040, 0.043, 0.92))),
        border: border(Color::from_rgba(1.0, 1.0, 1.0, 0.06), 10.0),
        shadow: Shadow { color: Color::from_rgba(0.0, 0.0, 0.0, 0.45), offset: iced::Vector::new(0.0, 8.0), blur_radius: 24.0 },
        snap: true,
    }
}

pub fn bubble_faded(alpha: f32) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let mut style = bubble(theme);
        if let Some(Background::Color(c)) = style.background {
            style.background = Some(Background::Color(Color { a: c.a * alpha, ..c }));
        }
        style.border.color = Color { a: style.border.color.a * alpha, ..style.border.color };
        style.shadow.color = Color { a: style.shadow.color.a * alpha, ..style.shadow.color };
        style
    }
}
