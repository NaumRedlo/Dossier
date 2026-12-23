const NAME_YARDSTICK: &str = "-legusshhka-";

pub(super) fn name_size(name: &str, font: &crate::text::Font, size: f32) -> f32 {
    let room = font.width(NAME_YARDSTICK, size);
    let measured = font.width(name, size);
    if room <= 0.0 || measured <= room {
        return size;
    }
    size * room / measured
}

pub(super) fn grouped(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod names {
    use super::{name_size, NAME_YARDSTICK};

    fn font() -> crate::text::Font {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/VarelaRound-Regular.ttf"
        );
        let bytes = std::fs::read(path).expect("the repo ships this font");
        crate::text::Font::from_bytes(&bytes).expect("and it parses")
    }

    #[test]
    fn a_name_that_fits_is_left_alone() {
        let font = font();
        assert_eq!(name_size(NAME_YARDSTICK, &font, 20.0), 20.0);
        assert_eq!(name_size("sw1t", &font, 20.0), 20.0);
    }

    #[test]
    fn a_long_name_is_set_smaller_until_it_fits() {
        let font = font();
        let room = font.width(NAME_YARDSTICK, 20.0);
        for name in [
            "WWWWWWWWWWWWWWW",
            "Sakiko Togawa the second",
            "entxrth3vxid_2026",
        ] {
            let size = name_size(name, &font, 20.0);
            assert!(size < 20.0, "{name:?} was not shrunk");
            assert!(
                font.width(name, size) <= room + 1e-3,
                "{name:?} at {size} is still wider than the yardstick"
            );
        }
    }

    #[test]
    fn width_is_not_a_count_of_characters() {
        let font = font();
        let narrow = "iiiiiiiiiiiiiii";
        let wide = "WWWWWWWWWWWWWWW";
        assert_eq!(narrow.chars().count(), wide.chars().count());
        assert_eq!(name_size(narrow, &font, 20.0), 20.0);
        assert!(name_size(wide, &font, 20.0) < 20.0);
    }

    #[test]
    fn a_real_long_name_barely_shrinks() {
        let font = font();
        for name in ["Sakiko Togawa t", "entxrth3vxid_20"] {
            let factor = name_size(name, &font, 20.0) / 20.0;
            assert!(
                factor > 0.7,
                "{name:?} came out at {factor:.2} of the size — too small to sit in a list"
            );
        }
    }
}

#[cfg(test)]
mod grouping {
    use super::grouped;

    #[test]
    fn digits_group_in_threes_from_the_right() {
        assert_eq!(grouped(0), "0");
        assert_eq!(grouped(999), "999");
        assert_eq!(grouped(1_000), "1 000");
        assert_eq!(grouped(317_279_960), "317 279 960");

        assert_eq!(grouped(12_345), "12 345");
    }
}
