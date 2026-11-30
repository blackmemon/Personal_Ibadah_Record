//! Timestamps travel as RFC 3339 strings in UTC.

use chrono::{DateTime, SecondsFormat, Utc};

pub fn to_rfc3339(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Secs, true)
}

pub fn parse_rfc3339(text: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(text).ok().map(|d| d.with_timezone(&Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let t = parse_rfc3339("2026-11-28T14:05:09Z").unwrap();
        assert_eq!(to_rfc3339(t), "2026-11-28T14:05:09Z");
        assert!(parse_rfc3339("nope").is_none());
    }
}
