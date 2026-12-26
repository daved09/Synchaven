//! Helper functions for timestamps and time zones.

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime, SubsecRound, TimeZone, Utc};
use chrono_tz::Tz;

/// Storage format for timestamps in the database (lexicographically sortable).
pub fn to_db(dt: DateTime<Utc>) -> String {
    dt.format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// Parses a timestamp in the storage format (any RFC 3339 timestamp is accepted); `None` if it is invalid.
/// Row structs decode their timestamp columns directly as `DateTime<Utc>`; this is for timestamps stored inside
/// other values (e.g. the JSON list of exception dates).
pub fn from_db(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s).map(|d| d.with_timezone(&Utc)).ok()
}

/// Can the storage format hold this timestamp? Other years are written with a sign, sort wrongly and can't be read back.
pub fn storable(dt: DateTime<Utc>) -> bool {
    (1..=9999).contains(&dt.year())
}

pub fn now() -> DateTime<Utc> {
    // Second precision, so values stay identical after saving.
    Utc::now().trunc_subsecs(0)
}

pub fn parse_tz(name: &str) -> Option<Tz> {
    name.trim().trim_matches('"').parse::<Tz>().ok()
}

/// Midnight (UTC) of the date – representation of all-day events.
pub fn midnight_utc(date: NaiveDate) -> DateTime<Utc> {
    Utc.from_utc_datetime(&date.and_time(NaiveTime::MIN))
}

/// Convert local time of a time zone to UTC (DST gaps are skipped).
pub fn local_to_utc(local: NaiveDateTime, tz: Tz) -> DateTime<Utc> {
    match tz.from_local_datetime(&local) {
        chrono::LocalResult::Single(d) | chrono::LocalResult::Ambiguous(d, _) => d.with_timezone(&Utc),
        // Also returned at the very end of chrono's range, where the hour can't be added
        chrono::LocalResult::None => local
            .checked_add_signed(Duration::hours(1))
            .and_then(|l| tz.from_local_datetime(&l).earliest())
            .map_or_else(|| Utc.from_utc_datetime(&local), |d| d.with_timezone(&Utc)),
    }
}

#[cfg(test)]
#[path = "../test/time.rs"]
mod tests;
