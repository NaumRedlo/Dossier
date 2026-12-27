use iced::widget::svg;
use iced::{Color, Element};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    Chevron,
    Target,
    Keys,
    Chain,
    Play,
    Star,
    Clock,
    Heart,
    Trophy,
    Chart,
    News,
    Send,
    Gear,
    Calendar,
    Flame,
    Swords,
    External,
    Compare,
    Up,
    Down,
    Search,
    Film,
    Flag,
    Metronome,
    Person,
    Mapper,
    Chat,
    Circle,
    Refresh,
    Check,
    Warn,
    Left,
    Right,
    Plus,
    Close,
    Pool,
    Copy,
    File,
    Shapes,
    Medal,
    Bell,
    Undo,
    Redo,
    Link,
    Sliders,
    People,
    Globe,
    Ban,
    Eye,
    Scale,
    Volume,
    Download,
    Help,
    Gamepad,
    Brush,
    Trash,
    Lock,
}

fn drawn(icon: Icon) -> &'static [u8] {
    match icon {
        Icon::Chevron => include_bytes!("../assets/icons/chevron-down.svg"),
        Icon::Target => include_bytes!("../assets/icons/target.svg"),
        Icon::Keys => include_bytes!("../assets/icons/keyboard.svg"),
        Icon::Chain => include_bytes!("../assets/icons/link-2.svg"),
        Icon::Play => include_bytes!("../assets/icons/play.svg"),
        Icon::Star => include_bytes!("../assets/icons/star-filled.svg"),
        Icon::Clock => include_bytes!("../assets/icons/clock.svg"),
        Icon::Heart => include_bytes!("../assets/icons/heart-filled.svg"),
        Icon::Trophy => include_bytes!("../assets/icons/trophy.svg"),
        Icon::Chart => include_bytes!("../assets/icons/chart-line.svg"),
        Icon::News => include_bytes!("../assets/icons/newspaper.svg"),
        Icon::Send => include_bytes!("../assets/icons/send.svg"),
        Icon::Gear => include_bytes!("../assets/icons/settings.svg"),
        Icon::Calendar => include_bytes!("../assets/icons/calendar.svg"),
        Icon::Flame => include_bytes!("../assets/icons/flame.svg"),
        Icon::Swords => include_bytes!("../assets/icons/swords.svg"),
        Icon::External => include_bytes!("../assets/icons/external-link.svg"),
        Icon::Compare => include_bytes!("../assets/icons/arrow-up-down.svg"),
        Icon::Up => include_bytes!("../assets/icons/arrow-up.svg"),
        Icon::Down => include_bytes!("../assets/icons/arrow-down.svg"),
        Icon::Search => include_bytes!("../assets/icons/search.svg"),
        Icon::Film => include_bytes!("../assets/icons/film.svg"),
        Icon::Flag => include_bytes!("../assets/icons/flag.svg"),
        Icon::Metronome => include_bytes!("../assets/icons/metronome.svg"),
        Icon::Person => include_bytes!("../assets/icons/user.svg"),
        Icon::Mapper => include_bytes!("../assets/icons/user-pen.svg"),
        Icon::Chat => include_bytes!("../assets/icons/message-square.svg"),
        Icon::Circle => include_bytes!("../assets/icons/circle-dot.svg"),
        Icon::Refresh => include_bytes!("../assets/icons/refresh-cw.svg"),
        Icon::Check => include_bytes!("../assets/icons/check.svg"),
        Icon::Warn => include_bytes!("../assets/icons/triangle-alert.svg"),
        Icon::Left => include_bytes!("../assets/icons/chevron-left.svg"),
        Icon::Right => include_bytes!("../assets/icons/chevron-right.svg"),
        Icon::Plus => include_bytes!("../assets/icons/plus.svg"),
        Icon::Close => include_bytes!("../assets/icons/x.svg"),
        Icon::Pool => include_bytes!("../assets/icons/layers.svg"),
        Icon::Copy => include_bytes!("../assets/icons/copy.svg"),
        Icon::File => include_bytes!("../assets/icons/file.svg"),
        Icon::Shapes => include_bytes!("../assets/icons/shapes.svg"),
        Icon::Medal => include_bytes!("../assets/icons/medal.svg"),
        Icon::Bell => include_bytes!("../assets/icons/bell.svg"),
        Icon::Undo => include_bytes!("../assets/icons/undo-2.svg"),
        Icon::Redo => include_bytes!("../assets/icons/redo-2.svg"),
        Icon::Link => include_bytes!("../assets/icons/link.svg"),
        Icon::Sliders => include_bytes!("../assets/icons/sliders-horizontal.svg"),
        Icon::People => include_bytes!("../assets/icons/users.svg"),
        Icon::Globe => include_bytes!("../assets/icons/globe.svg"),
        Icon::Ban => include_bytes!("../assets/icons/ban.svg"),
        Icon::Eye => include_bytes!("../assets/icons/eye.svg"),
        Icon::Scale => include_bytes!("../assets/icons/scale.svg"),
        Icon::Volume => include_bytes!("../assets/icons/volume-2.svg"),
        Icon::Download => include_bytes!("../assets/icons/download.svg"),
        Icon::Help => include_bytes!("../assets/icons/circle-question-mark.svg"),
        Icon::Gamepad => include_bytes!("../assets/icons/gamepad-2.svg"),
        Icon::Brush => include_bytes!("../assets/icons/paintbrush.svg"),
        Icon::Trash => include_bytes!("../assets/icons/trash-2.svg"),
        Icon::Lock => include_bytes!("../assets/icons/lock.svg"),
    }
}

fn handle(icon: Icon) -> svg::Handle {
    static HELD: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<Icon, svg::Handle>>> = std::sync::OnceLock::new();
    let held = HELD.get_or_init(Default::default);
    let mut held = held.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    held.entry(icon).or_insert_with(|| svg::Handle::from_memory(drawn(icon))).clone()
}

pub fn glyph<'a, Message: 'a>(icon: Icon, side: f32, colour: Color) -> Element<'a, Message> {
    let alpha = crate::ui::fade();
    let colour = crate::theme::live(colour);
    svg(handle(icon))
        .width(side)
        .height(side)
        .opacity(colour.a * alpha)
        .style(move |_, _| svg::Style { color: Some(Color { a: 1.0, ..colour }) })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "gpu-tests")]
    #[test]
    fn a_small_icon_keeps_its_shape_at_every_interface_scale() {
        let dir = std::env::temp_dir().join(format!("dossier-icon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        for percent in (80..=160).step_by(3).chain([95, 100, 119, 125, 133]) {
            let factor = percent as f32 / 100.0;
            let side = 96.0;
            let icon: iced::Element<'_, ()> = iced::widget::container(glyph(Icon::Close, 17.0, Color::WHITE)).center(iced::Length::Fill).into();
            let mut ui = iced_test::Simulator::with_size(crate::gallery::settings_once(), iced::Size::new(side, side), crate::ui::scaled(icon, factor));
            let stem = dir.join(format!("close-{percent}"));
            ui.snapshot(&crate::theme::theme()).expect("a frame").matches_image(&stem).expect("written");
            let path = crate::gallery::written_as(&stem);
            let picture = ::image::open(&path).expect("a picture").to_luma8();
            let _ = std::fs::remove_file(path);
            let lit: Vec<(u32, u32)> = picture.enumerate_pixels().filter(|(_, _, ink)| ink.0[0] > 96).map(|(x, y, _)| (x, y)).collect();
            assert!(!lit.is_empty(), "{percent}%: nothing was drawn");
            let (left, right) = (lit.iter().map(|at| at.0).min().unwrap_or(0), lit.iter().map(|at| at.0).max().unwrap_or(0));
            let (top, bottom) = (lit.iter().map(|at| at.1).min().unwrap_or(0), lit.iter().map(|at| at.1).max().unwrap_or(0));
            let mut off = 0;
            for y in top..=bottom {
                for x in left..=right {
                    let (here, mirrored) = (picture.get_pixel(x, y).0[0], picture.get_pixel(left + right - x, y).0[0]);
                    off += u32::from(here.abs_diff(mirrored) > 96);
                }
            }
            assert!(off <= lit.len() as u32 / 12, "{percent}%: the cross lost its shape, {off} pixels of {} differ from their mirror image", lit.len());
        }
    }

    #[test]
    fn every_icon_is_a_stroked_svg_from_the_set() {
        for icon in [Icon::Chevron, Icon::Target, Icon::Keys, Icon::Chain, Icon::Play, Icon::Star, Icon::Clock, Icon::Heart, Icon::Trophy, Icon::Chart, Icon::News, Icon::Send, Icon::Gear, Icon::Calendar, Icon::Flame, Icon::Swords, Icon::External, Icon::Compare, Icon::Up, Icon::Down, Icon::Search, Icon::Film, Icon::Flag, Icon::Metronome, Icon::Person, Icon::Mapper, Icon::Chat, Icon::Circle, Icon::Refresh, Icon::Check, Icon::Warn, Icon::Left, Icon::Right, Icon::Plus, Icon::Close, Icon::Pool, Icon::Copy, Icon::File, Icon::Shapes, Icon::Medal, Icon::Bell, Icon::Undo, Icon::Redo, Icon::Link, Icon::Sliders, Icon::People, Icon::Globe, Icon::Ban, Icon::Eye, Icon::Scale, Icon::Volume, Icon::Download, Icon::Help, Icon::Gamepad, Icon::Brush] {
            let said = std::str::from_utf8(drawn(icon)).unwrap();
            assert!(said.contains("<svg") && said.contains("stroke=\"currentColor\""), "{icon:?}");
        }
    }
}
