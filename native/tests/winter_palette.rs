use dossier_native::{theme, ui};
use iced::{
    widget::{button, text_input},
    Background, Color,
};

fn cool(colour: Color) {
    assert!(colour.g > colour.r && colour.b > colour.r, "{colour:?}");
}

// The palette is process-wide. Exercise both directions in one isolated test binary.
#[test]
fn switching_seasons_updates_fields_and_selected_controls() {
    let app = theme::theme();
    let search = ui::bare_input(0.6);
    let field = theme::field_faded(0.6);
    let chip = ui::button_faded(theme::filter_chip(true));
    let normal = search(&app, text_input::Status::Active);
    assert_eq!(normal.placeholder, ui::dim(theme::FAINT, 0.6));

    theme::set_winter(true);
    for style in [
        search(&app, text_input::Status::Active),
        field(&app, text_input::Status::Hovered),
    ] {
        cool(style.placeholder);
        cool(style.icon);
        cool(style.value);
        cool(style.selection);
        assert_eq!(style.placeholder.a, 0.6);
    }
    for status in [
        button::Status::Active,
        button::Status::Hovered,
        button::Status::Pressed,
    ] {
        let language = ui::button_faded(theme::choice(true))(&app, status);
        let Some(Background::Color(selected_fill)) = language.background else {
            panic!("missing language fill")
        };
        cool(selected_fill);
        cool(language.border.color);
        let selected = chip(&app, status);
        let Some(Background::Color(fill)) = selected.background else {
            panic!("missing chip fill")
        };
        cool(fill);
        cool(selected.border.color);
    }
    for t in [0.0, 0.5, 1.0] {
        theme::set_winter_t(t);
        assert_eq!(theme::grade_tile_colour("F"), theme::DANGER);
    }
    cool(theme::grade_tile_colour("D"));
    assert_eq!(theme::live(theme::grade_colour("S")), theme::GRADE_S);
    theme::set_winter(false);
    assert_eq!(
        search(&app, text_input::Status::Active).placeholder,
        normal.placeholder
    );
    assert_eq!(
        chip(&app, button::Status::Active).border.color.r,
        theme::ACCENT.r
    );
}
