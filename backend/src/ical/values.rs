//! Values of iCalendar properties: date-times with time zones (incl. Windows names), durations and alarm triggers.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;

use super::import::Prop;
use crate::time;

/// Map common Windows time zone names (Outlook/Exchange) to IANA.
pub(super) fn resolve_tzid(tzid: &str) -> Option<Tz> {
    let tzid = tzid.trim().trim_matches('"');
    if let Some(tz) = time::parse_tz(tzid) {
        return Some(tz);
    }
    // e.g. "/mozilla.org/20050126_1/Europe/Berlin"
    let segs: Vec<&str> = tzid.split('/').filter(|s| !s.is_empty()).collect();
    for n in [3, 2] {
        if segs.len() >= n
            && let Some(tz) = time::parse_tz(&segs[segs.len() - n..].join("/"))
        {
            return Some(tz);
        }
    }
    let iana = match tzid {
        "W. Europe Standard Time" => "Europe/Berlin",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Central European Standard Time" => "Europe/Warsaw",
        "Romance Standard Time" => "Europe/Paris",
        "GMT Standard Time" => "Europe/London",
        "E. Europe Standard Time" => "Europe/Bucharest",
        "FLE Standard Time" => "Europe/Helsinki",
        "Eastern Standard Time" => "America/New_York",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "Pacific Standard Time" => "America/Los_Angeles",
        "UTC" | "Coordinated Universal Time" | "GMT" => "UTC",
        _ => return None,
    };
    time::parse_tz(iana)
}

/// Result: (point in time in UTC, all-day, time zone of the value)
pub(super) fn parse_dt_value(value: &str, prop: &Prop, default_tz: Tz) -> Option<(DateTime<Utc>, bool, Tz)> {
    let value = value.trim();
    let is_date = prop.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE")) || value.len() == 8;
    if is_date {
        let d = NaiveDate::parse_from_str(value.get(..8)?, "%Y%m%d").ok()?;
        return Some((time::midnight_utc(d), true, default_tz));
    }
    if let Some(v) = value.strip_suffix('Z') {
        let n = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
        return Some((n.and_utc(), false, chrono_tz::UTC));
    }
    let n = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok()?;
    let tz = prop.param("TZID").and_then(resolve_tzid).unwrap_or(default_tz);
    Some((time::local_to_utc(n, tz), false, tz))
}

/// Relative TRIGGER of a VALARM in minutes before the start (`-PT15M` → 15, `PT9H` → -540).
/// Absolute times and reminders relative to the end are not taken over.
pub(super) fn parse_trigger(prop: &Prop) -> Option<i32> {
    if prop.param("VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE-TIME"))
        || prop.param("RELATED").is_some_and(|v| v.eq_ignore_ascii_case("END"))
    {
        return None;
    }
    let v = prop.value.trim();
    let minutes = i32::try_from(parse_duration(v)?.num_minutes()).ok()?;
    Some(if v.starts_with('-') { minutes } else { -minutes })
}

/// ISO 8601 duration such as `P1D`, `PT1H30M`, `P2W`.
pub(super) fn parse_duration(s: &str) -> Option<Duration> {
    let s = s.trim().trim_start_matches(['+', '-']);
    let s = s.strip_prefix('P')?;
    let (date, time) = s.split_once('T').unwrap_or((s, ""));
    let mut total = Duration::zero();
    let mut num = String::new();
    for c in date.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else {
            let n: i64 = num.parse().ok()?;
            num.clear();
            total = total.checked_add(&match c {
                'W' => Duration::try_weeks(n)?,
                'D' => Duration::try_days(n)?,
                _ => return None,
            })?;
        }
    }
    for c in time.chars() {
        if c.is_ascii_digit() {
            num.push(c);
        } else {
            let n: i64 = num.parse().ok()?;
            num.clear();
            total = total.checked_add(&match c {
                'H' => Duration::try_hours(n)?,
                'M' => Duration::try_minutes(n)?,
                'S' => Duration::try_seconds(n)?,
                _ => return None,
            })?;
        }
    }
    Some(total)
}
