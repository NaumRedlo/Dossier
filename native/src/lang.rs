use fluent_bundle::{concurrent::FluentBundle, FluentArgs, FluentResource, FluentValue};
use unic_langid::{langid, LanguageIdentifier};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Ru];

    pub fn from_system() -> Lang {
        let said = sys_locale::get_locale().unwrap_or_default().to_lowercase();
        if said.starts_with("ru") {
            Lang::Ru
        } else {
            Lang::En
        }
    }

    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en-US",
            Lang::Ru => "ru-RU",
        }
    }

    pub fn own_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
        }
    }

    fn id(self) -> LanguageIdentifier {
        match self {
            Lang::En => langid!("en-US"),
            Lang::Ru => langid!("ru-RU"),
        }
    }

    fn source(self) -> &'static str {
        match self {
            Lang::En => include_str!("../lang/en-US.ftl"),
            Lang::Ru => include_str!("../lang/ru-RU.ftl"),
        }
    }

    pub fn group(self, n: u64) -> String {
        let digits = n.to_string();
        let separator = match self {
            Lang::En => ",",
            Lang::Ru => "\u{a0}",
        };
        let mut out = String::new();
        for (i, ch) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                out.push_str(separator);
            }
            out.push(ch);
        }
        out
    }
}

pub struct Words {
    lang: Lang,
    bundle: &'static FluentBundle<FluentResource>,
    before: Option<(&'static FluentBundle<FluentResource>, f32)>,
    zone: Option<jiff::tz::Offset>,
}

impl Clone for Words {
    fn clone(&self) -> Words {
        Words { zone: self.zone, ..Words::new(self.lang) }
    }
}

// Resources are embedded in the binary. Share parsed messages across screens,
// while keeping the transition progress and time zone local to each view.
fn bundle_for(lang: Lang) -> &'static FluentBundle<FluentResource> {
    use std::sync::LazyLock;
    static EN: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| parse_bundle(Lang::En));
    static RU: LazyLock<FluentBundle<FluentResource>> = LazyLock::new(|| parse_bundle(Lang::Ru));
    match lang {
        Lang::En => &EN,
        Lang::Ru => &RU,
    }
}

fn parse_bundle(lang: Lang) -> FluentBundle<FluentResource> {
    let resource = FluentResource::try_new(lang.source().to_owned())
        .unwrap_or_else(|(resource, _)| resource);
    let mut bundle = FluentBundle::new_concurrent(vec![lang.id()]);
    bundle.set_use_isolating(false);
    let _ = bundle.add_resource(resource);
    bundle
}

pub const ERASING: f32 = 0.4;

pub fn typed(from: &str, to: &str, k: f32) -> String {
    let k = k.clamp(0.0, 1.0);
    if k < ERASING {
        let left = 1.0 - k / ERASING;
        let kept = (from.chars().count() as f32 * left).round() as usize;
        from.chars().take(kept).collect()
    } else {
        let done = (k - ERASING) / (1.0 - ERASING);
        let shown = (to.chars().count() as f32 * done).round() as usize;
        to.chars().take(shown).collect()
    }
}

impl Words {
    pub fn new(lang: Lang) -> Words {
        Words { lang, bundle: bundle_for(lang), before: None, zone: None }
    }

    pub fn in_zone(mut self, seconds_east: i32) -> Words {
        self.zone = jiff::tz::Offset::from_seconds(seconds_east).ok();
        self
    }

    fn local(&self, unix: i64) -> Option<jiff::Zoned> {
        let at = jiff::Timestamp::from_second(unix).ok()?;
        let zone = match self.zone {
            Some(offset) => jiff::tz::TimeZone::fixed(offset),
            None => jiff::tz::TimeZone::system(),
        };
        Some(at.to_zoned(zone))
    }

    pub fn retyping_into(self, lang: Lang) -> Words {
        let before = match self.before {
            Some((old, _)) if self.lang == lang => old,
            _ => self.bundle,
        };
        Words { lang, bundle: bundle_for(lang), before: Some((before, 0.0)), zone: self.zone }
    }

    pub fn typed_up_to(&mut self, k: f32) {
        if let Some((_, progress)) = &mut self.before {
            *progress = k.clamp(0.0, 1.0);
        }
    }

    pub fn settle(&mut self) {
        self.before = None;
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    pub fn t(&self, key: &str) -> String {
        self.say(key, None)
    }

    pub fn n(&self, key: &str, n: u64) -> String {
        let mut args = FluentArgs::new();
        args.set("n", FluentValue::from(n));
        self.say(key, Some(&args))
    }

    pub fn of(&self, n: u64, total: u64) -> String {
        let mut args = FluentArgs::new();
        args.set("n", FluentValue::from(n));
        args.set("total", FluentValue::from(total));
        self.say("n-of", Some(&args))
    }

    pub fn n_of(&self, key: &str, n: u64, total: u64) -> String {
        let mut args = FluentArgs::new();
        args.set("n", FluentValue::from(n));
        args.set("total", FluentValue::from(total));
        self.say(key, Some(&args))
    }

    pub fn who(&self, key: &str, who: &str) -> String {
        let mut args = FluentArgs::new();
        args.set("who", FluentValue::from(who));
        self.say(key, Some(&args))
    }

    pub fn with(&self, key: &str, pairs: &[(&str, String)]) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in pairs {
            args.set(*name, FluentValue::from(value.clone()));
        }
        self.say(key, Some(&args))
    }

    pub fn week_span(&self, began: i64) -> String {
        let (Ok(start_ts), Ok(end_ts)) = (
            jiff::Timestamp::from_second(began + 3 * 3600),
            jiff::Timestamp::from_second(began + 3 * 3600 + 6 * 86_400),
        ) else {
            return String::new();
        };
        let start = start_ts.to_zoned(jiff::tz::TimeZone::UTC);
        let end = end_ts.to_zoned(jiff::tz::TimeZone::UTC);
        let month = |m: i8| self.t(&format!("month-{m}"));
        match (self.lang, start.month() == end.month()) {
            (Lang::Ru, true) => format!("{}–{} {}", start.day(), end.day(), month(end.month())),
            (Lang::Ru, false) => format!("{} {} – {} {}", start.day(), month(start.month()), end.day(), month(end.month())),
            (Lang::En, true) => format!("{} {}–{}", month(end.month()), start.day(), end.day()),
            (Lang::En, false) => format!("{} {} – {} {}", month(start.month()), start.day(), month(end.month()), end.day()),
        }
    }

    pub fn count(&self, key: &str, n: u64) -> String {
        format!("{} {}", self.lang.group(n), self.n(key, n))
    }

    fn mb_number(&self, bytes: u64) -> String {
        let text = format!("{:.1}", bytes as f64 / (1024.0 * 1024.0));
        match self.lang {
            Lang::En => text,
            Lang::Ru => text.replace('.', ","),
        }
    }

    pub fn mb(&self, bytes: u64) -> String {
        format!("{} {}", self.mb_number(bytes), self.t("mb"))
    }

    pub fn mb_of(&self, done: u64, total: u64) -> String {
        format!("{} / {} {}", self.mb_number(done), self.mb_number(total), self.t("mb"))
    }

    pub fn day(&self, unix: i64, now: i64) -> String {
        let (Some(when), Some(today)) = (self.local(unix), self.local(now)) else {
            return String::new();
        };
        if when.date() == today.date() {
            return self.t("today");
        }
        let month = self.t(&format!("month-{}", when.month()));
        let same_year = when.year() == today.year();
        match (self.lang, same_year) {
            (Lang::En, true) => format!("{month} {}", when.day()),
            (Lang::En, false) => format!("{month} {}, {}", when.day(), when.year()),
            (Lang::Ru, true) => format!("{} {month}", when.day()),
            (Lang::Ru, false) => format!("{} {month} {}", when.day(), when.year()),
        }
    }

    pub fn span_days(&self, days: u64) -> String {
        match days {
            0..60 => self.n("days-long", days.max(1)),
            60..365 => self.n("months", (days + 15) / 30),
            _ => {
                let (years, months) = (days / 365, (days % 365) / 30);
                match months {
                    0 => self.n("years", years),
                    _ => format!("{} {}", self.n("years", years), self.n("months", months)),
                }
            }
        }
    }

    pub fn days_back(&self, unix: i64, now: i64) -> i64 {
        match (self.local(unix), self.local(now)) {
            (Some(when), Some(today)) => today
                .date()
                .since(when.date())
                .map_or_else(|_| (now - unix).div_euclid(86_400).max(0), |span| i64::from(span.get_days()).max(0)),
            _ => (now - unix).div_euclid(86_400).max(0),
        }
    }

    pub fn clock(&self, unix: i64) -> String {
        match self.local(unix) {
            Some(when) => format!("{:02}:{:02}", when.hour(), when.minute()),
            None => String::new(),
        }
    }

    pub fn compact_date(&self, unix: i64, now: i64) -> String {
        let (Some(when), Some(today)) = (self.local(unix), self.local(now)) else {
            return String::new();
        };
        if when.date() == today.date() {
            return format!("{} {}", self.t("today"), when.strftime("%H:%M"));
        }
        let format = if when.year() == today.year() { "%d.%m %H:%M" } else { "%d.%m.%y %H:%M" };
        when.strftime(format).to_string()
    }

    pub fn decimal(&self, value: f64, places: usize) -> String {
        let text = format!("{value:.places$}");
        match self.lang {
            Lang::En => text,
            Lang::Ru => text.replace('.', ","),
        }
    }

    pub fn percent(&self, value: f64) -> String {
        let text = format!("{value:.2}%");
        match self.lang {
            Lang::En => text,
            Lang::Ru => text.replace('.', ","),
        }
    }

    pub fn of_max(&self, max: u32) -> String {
        let mut args = FluentArgs::new();
        args.set("max", max);
        self.say("of-max", Some(&args))
    }

    pub fn rate(&self, rate: f32) -> String {
        let text = if (rate - rate.round()).abs() < 0.01 { format!("{}", rate.round() as i32) } else { format!("{rate:.2}").trim_end_matches('0').to_owned() };
        match self.lang {
            Lang::En => text,
            Lang::Ru => text.replace('.', ","),
        }
    }

    pub fn length(&self, ms: i64) -> String {
        let seconds = (ms.max(0) / 1000) as u64;
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }

    pub fn length_said(&self, ms: i64) -> String {
        let seconds = (ms.max(0) / 1000) as u64;
        let (hours, minutes, rest) = (seconds / 3600, seconds % 3600 / 60, seconds % 60);
        let (hour, minute, second) = (self.t("unit-hour"), self.t("unit-minute"), self.t("unit-second"));
        match (hours, minutes) {
            (0, 0) => format!("{rest} {second}"),
            (0, _) if rest == 0 => format!("{minutes} {minute}"),
            (0, _) => format!("{minutes} {minute} {rest} {second}"),
            (_, 0) => format!("{hours} {hour}"),
            _ => format!("{hours} {hour} {minutes} {minute}"),
        }
    }

    fn say(&self, key: &str, args: Option<&FluentArgs>) -> String {
        let now = said_by(self.bundle, key, args);
        match &self.before {
            Some((old, k)) if *k < 1.0 => typed(&said_by(old, key, args), &now, *k),
            _ => now,
        }
    }
}

fn said_by(bundle: &FluentBundle<FluentResource>, key: &str, args: Option<&FluentArgs>) -> String {
    let Some(message) = bundle.get_message(key) else {
        return format!("[{key}]");
    };
    let Some(pattern) = message.value() else {
        return format!("[{key}]");
    };
    let mut errors = Vec::new();
    bundle.format_pattern(pattern, args, &mut errors).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(lang: Lang) -> Vec<String> {
        let mut names: Vec<String> = lang
            .source()
            .lines()
            .filter(|line| line.contains(" = ") && !line.starts_with(' '))
            .map(|line| line.split(" = ").next().unwrap_or("").to_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn translation_resources_have_no_syntax_errors() {
        for lang in Lang::ALL {
            if let Err((_, errors)) = FluentResource::try_new(lang.source().to_owned()) {
                panic!("{} has invalid Fluent syntax: {errors:?}", lang.tag());
            }
        }
    }

    #[test]
    fn every_translation_formats_without_missing_messages_or_arguments() {
        for lang in Lang::ALL {
            let bundle = bundle_for(lang);
            for n in [0_u64, 1, 2, 5, 11, 21, 101, 1000] {
                let mut args = FluentArgs::new();
                for part in lang.source().split('$').skip(1) {
                    let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                    if name == "n" { args.set(name, FluentValue::from(n)); }
                    else { args.set(name, "sample"); }
                }
                for key in keys(lang) {
                    let message = bundle.get_message(&key).unwrap_or_else(|| panic!("{} cannot resolve {key}", lang.tag()));
                    let pattern = message.value().unwrap_or_else(|| panic!("{} has no value for {key}", lang.tag()));
                    let mut errors = Vec::new();
                    let value = bundle.format_pattern(pattern, Some(&args), &mut errors);
                    assert!(errors.is_empty(), "{} {key} ({n}): {errors:?}", lang.tag());
                    assert!(!value.trim().is_empty(), "{} {key} has an empty translation", lang.tag());
                }
            }
        }
    }

    #[test]
    fn translation_arguments_match_between_languages() {
        let contracts = |lang: Lang| {
            let mut out = std::collections::BTreeMap::<String, std::collections::BTreeSet<String>>::new();
            let mut key = None;
            for line in lang.source().lines() {
                if !line.starts_with(char::is_whitespace) {
                    key = line.split_once(" = ").map(|(name, _)| name.to_owned());
                }
                if let Some(key) = &key {
                    let names = out.entry(key.clone()).or_default();
                    for part in line.split('$').skip(1) {
                        names.insert(part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect());
                    }
                }
            }
            out
        };
        assert_eq!(contracts(Lang::En), contracts(Lang::Ru));
    }

    #[test]
    fn recent_activity_times_contain_only_the_formatted_time() {
        for n in [1, 2, 5, 59] {
            assert_eq!(Words::new(Lang::Ru).n("minutes-ago", n), format!("{n} мин назад"));
            assert_eq!(Words::new(Lang::En).n("minutes-ago", n), format!("{n} min ago"));
        }
    }

    #[test]
    fn a_week_is_told_by_its_moscow_days() {
        let monday = 1_789_938_000;
        assert_eq!(Words::new(Lang::Ru).week_span(monday), "21–27 сентября");
        assert_eq!(Words::new(Lang::En).week_span(monday), "September 21–27");
        let across = monday + 7 * 86_400;
        assert_eq!(Words::new(Lang::Ru).week_span(across), "28 сентября – 4 октября");
    }

    #[test]
    fn no_key_is_defined_twice() {
        for lang in [Lang::En, Lang::Ru] {
            let names = keys(lang);
            let twice: Vec<&String> = names.windows(2).filter(|pair| pair[0] == pair[1]).map(|pair| &pair[0]).collect();
            assert!(twice.is_empty(), "{} defines {twice:?} more than once, and only the first is ever shown", lang.tag());
        }
    }

    #[test]
    fn every_key_in_one_language_is_in_the_other() {
        assert_eq!(keys(Lang::En), keys(Lang::Ru));
        assert!(keys(Lang::En).len() > 40);
    }

    #[test]
    fn russian_counts_decline() {
        let ru = Words::new(Lang::Ru);
        assert_eq!(ru.count("maps-label", 1), "1 карта");
        assert_eq!(ru.count("maps-label", 3), "3 карты");
        assert_eq!(ru.count("maps-label", 1342), "1\u{a0}342 карты");
        assert_eq!(ru.count("maps-label", 5), "5 карт");
        assert_eq!(ru.count("maps-label", 21), "21 карта");
    }

    #[test]
    fn a_climb_names_how_many_places_in_either_language() {
        let ru = Words::new(Lang::Ru);
        assert_eq!(ru.n("event-climb-n", 1), "поднялся на 1 место в рейтинге:");
        assert_eq!(ru.n("event-climb-n", 2), "поднялся на 2 места в рейтинге:");
        assert_eq!(ru.n("event-climb-n", 5), "поднялся на 5 мест в рейтинге:");
        let en = Words::new(Lang::En);
        assert_eq!(en.n("event-climb-n", 1), "climbed 1 place in the ranking:");
        assert_eq!(en.n("event-climb-n", 3), "climbed 3 places in the ranking:");
    }

    #[test]
    fn english_counts_group_thousands() {
        let en = Words::new(Lang::En);
        assert_eq!(en.count("maps-label", 1), "1 map");
        assert_eq!(en.count("replays-label", 1342), "1,342 replays");
    }

    #[test]
    fn a_change_of_language_erases_the_old_words_and_types_the_new() {
        assert_eq!(typed("Setting up", "Настройка", 0.0), "Setting up");
        assert_eq!(typed("Setting up", "Настройка", 1.0), "Настройка");
        assert_eq!(typed("Setting up", "Настройка", 0.2), "Setti");
        assert_eq!(typed("Setting up", "Настройка", 0.4), "");
        assert_eq!(typed("Setting up", "Настройка", 0.7), "Наст");
        assert_eq!(typed("Setting up", "Настройка", 0.88), "Настрой");
        let mut words = Words::new(Lang::En).retyping_into(Lang::Ru);
        words.typed_up_to(0.0);
        assert_eq!(words.t("setting-up"), "Setting up");
        words.typed_up_to(1.0);
        assert_eq!(words.t("setting-up"), "Настройка");
        words.settle();
        assert_eq!(words.t("continue"), "Продолжить");
    }

    #[test]
    fn sizes_read_in_megabytes_with_the_language_s_decimal_mark() {
        assert_eq!(Words::new(Lang::En).mb_of(12_950_000, 28_832_991), "12.4 / 27.5 MB");
        assert_eq!(Words::new(Lang::Ru).mb(28_832_991), "27,5 МБ");
    }

    #[test]
    fn a_day_is_named_the_way_its_language_says_it() {
        let local = |y, m, d, h, min| {
            jiff::civil::date(y, m, d)
                .at(h, min, 0, 0)
                .to_zoned(jiff::tz::TimeZone::system())
                .unwrap()
                .timestamp()
                .as_second()
        };
        let now = local(2026, 9, 16, 12, 0);
        let same_day = local(2026, 9, 16, 9, 30);
        let august = local(2026, 8, 14, 21, 34);
        let last_year = local(2025, 5, 10, 8, 0);
        let en = Words::new(Lang::En);
        let ru = Words::new(Lang::Ru);
        assert_eq!(en.day(same_day, now), "today");
        assert_eq!(ru.day(same_day, now), "сегодня");
        assert_eq!(en.day(august, now), "August 14");
        assert_eq!(ru.day(august, now), "14 августа");
        assert_eq!(en.day(last_year, now), "May 10, 2025");
        assert_eq!(ru.day(last_year, now), "10 мая 2025");
        assert_eq!(en.clock(august), "21:34");
        assert_eq!(en.percent(98.7123), "98.71%");
        assert_eq!(ru.percent(98.7123), "98,71%");
        assert_eq!(en.length(231_400), "3:51");
    }

    #[test]
    fn a_day_in_the_feed_turns_at_local_midnight() {
        let utc = |d, h, min| {
            jiff::civil::date(2026, 10, d)
                .at(h, min, 0, 0)
                .to_zoned(jiff::tz::TimeZone::UTC)
                .unwrap()
                .timestamp()
                .as_second()
        };
        let moscow = Words::new(Lang::Ru).in_zone(3 * 3600);
        let now = utc(1, 22, 30);
        assert_eq!(moscow.days_back(utc(1, 21, 10), now), 0);
        assert_eq!(moscow.days_back(utc(1, 20, 50), now), 1);
        assert_eq!(moscow.days_back(utc(1, 0, 30), now), 1);
        assert_eq!(moscow.days_back(utc(1, 22, 40), now), 0);
        let london = Words::new(Lang::En).in_zone(0);
        assert_eq!(london.days_back(utc(1, 0, 30), now), 0);
    }

    #[test]
    fn compact_video_dates_use_the_local_day_and_keep_the_year_when_needed() {
        let utc = |y, m, d, h, min| {
            jiff::civil::date(y, m, d)
                .at(h, min, 0, 0)
                .to_zoned(jiff::tz::TimeZone::UTC)
                .unwrap()
                .timestamp()
                .as_second()
        };
        let ru = Words::new(Lang::Ru).in_zone(3 * 3600);
        let now = utc(2026, 9, 27, 0, 0);
        assert_eq!(ru.compact_date(utc(2026, 9, 26, 22, 15), now), "сегодня 01:15");
        assert_eq!(ru.compact_date(utc(2026, 9, 25, 18, 5), now), "25.09 21:05");
        assert_eq!(ru.compact_date(utc(2025, 12, 1, 9, 0), now), "01.12.25 12:00");
    }

    #[test]
    fn a_long_gap_is_told_in_months_and_years() {
        let w = Words::new(Lang::Ru);
        assert_eq!(w.span_days(3), "3 дня");
        assert_eq!(w.span_days(102), "3 месяца");
        assert_eq!(w.span_days(400), "1 год 1 месяц");
        assert_eq!(w.span_days(730), "2 года");
    }

    #[test]
    fn a_missing_key_shows_itself_rather_than_nothing() {
        assert_eq!(Words::new(Lang::En).t("no-such-key"), "[no-such-key]");
    }
}
