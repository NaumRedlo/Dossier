use jiff::tz::TimeZone;
use jiff::{civil, Timestamp};

pub fn now() -> i64 {
    Timestamp::now().as_second()
}

pub fn parse_rfc3339_seconds(text: &str) -> Option<i64> {
    text.trim().parse::<Timestamp>().ok().map(|at| at.as_second())
}

pub fn parse_rfc3339_millis(text: &str) -> Option<i64> {
    text.trim().parse::<Timestamp>().ok().map(|at| at.as_millisecond())
}

pub fn parse_http_date_millis(text: &str) -> Option<i64> {
    jiff::fmt::rfc2822::parse(text.trim()).ok().map(|at| at.timestamp().as_millisecond())
}

pub fn now_millis() -> i64 {
    Timestamp::now().as_millisecond()
}

pub fn parse_iso_or_naive_utc(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    if let Some(seconds) = parse_rfc3339_seconds(trimmed) {
        return Some(seconds);
    }
    let bare = trimmed.trim_end_matches('Z').split('+').next().unwrap_or_default();
    let naive: civil::DateTime = bare.parse().ok()?;
    naive.to_zoned(TimeZone::UTC).ok().map(|at| at.timestamp().as_second())
}

pub fn format_rfc3339(unix: i64) -> Option<String> {
    Timestamp::from_second(unix).ok().map(|at| at.to_string())
}

pub fn format_utc(unix: i64, fmt: &str) -> String {
    Timestamp::from_second(unix)
        .ok()
        .map_or_else(String::new, |at| at.strftime(fmt).to_string())
}

pub fn format_local(unix: i64, fmt: &str) -> String {
    let Ok(at) = Timestamp::from_second(unix) else {
        return String::new();
    };
    let zone = TimeZone::try_system().unwrap_or(TimeZone::UTC);
    at.to_zoned(zone).strftime(fmt).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc3339_with_offsets_and_fractional_seconds() {
        let expected = parse_rfc3339_seconds("2026-10-01T12:00:00Z").unwrap();
        assert_eq!(parse_rfc3339_seconds("2026-10-01T15:00:00+03:00"), Some(expected));
        assert_eq!(parse_rfc3339_seconds("2026-10-01T07:00:00-05:00"), Some(expected));
        assert_eq!(parse_rfc3339_seconds("2026-10-01T12:00:00.500Z"), Some(expected));
        assert_eq!(parse_rfc3339_millis("2026-10-01T12:00:00.250Z"), Some(expected * 1000 + 250));
        assert_eq!(parse_http_date_millis("Thu, 01 Oct 2026 12:00:00 GMT"), Some(expected * 1000));
        assert_eq!(parse_http_date_millis("not-a-date"), None);
        assert_eq!(parse_rfc3339_seconds("not-a-date"), None);
    }

    #[test]
    fn parses_naive_iso_as_utc() {
        let expected = parse_rfc3339_seconds("2026-10-01T12:00:00Z").unwrap();
        assert_eq!(parse_iso_or_naive_utc("2026-10-01T12:00:00"), Some(expected));
        assert_eq!(parse_iso_or_naive_utc("2026-10-01T12:00:00.123456"), Some(expected));
        assert_eq!(parse_iso_or_naive_utc("2026-10-01T15:00:00+03:00"), Some(expected));
        assert_eq!(parse_iso_or_naive_utc(""), None);
    }

    #[test]
    fn formats_rfc3339_and_utc_dates() {
        let unix = parse_rfc3339_seconds("2026-10-23T12:34:56Z").unwrap();
        let encoded = format_rfc3339(unix).unwrap();
        assert_eq!(encoded, "2026-10-23T12:34:56Z");
        assert_eq!(parse_rfc3339_seconds(&encoded), Some(unix));
        assert_eq!(format_utc(unix, "%d.%m.%Y"), "23.10.2026");
        assert_eq!(format_utc(unix, "%d.%m"), "23.10");
        assert_eq!(format_local(unix, "%d.%m.%Y").len(), 10);
    }
}
