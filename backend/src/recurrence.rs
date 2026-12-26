//! Validate and expand recurring events (RFC 5545 RRULE).

use crate::i18n::tr;
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use rrule::{RRule, RRuleSet, Tz as RTz, Unvalidated};
use std::time::Instant;

use crate::{error::AppError, models::Event, time};

/// Why a recurrence rule was rejected. The message is translated when it is displayed.
#[derive(Debug, thiserror::Error)]
pub enum RecurrenceError {
    /// The rule has no parts at all
    #[error("{}", tr!("recurrence.empty"))]
    Empty,
    /// The rule doesn't parse or validate; carries the message of the RRULE parser
    #[error("{}", tr!("recurrence.invalid", error = .0))]
    Invalid(String),
}

impl From<RecurrenceError> for AppError {
    fn from(e: RecurrenceError) -> Self {
        AppError::BadRequest(e.to_string())
    }
}

/// Maximum number of occurrences per event and query.
const MAX_OCCURRENCES: usize = 3000;
/// Occurrences of a series looked at from its start on (a daily rule reaches ~270 years), so that a rule like
/// "every second since 1900" can't keep the server busy.
const MAX_STEPS: usize = 100_000;
/// Time spent on one series; rules that rarely match ("every second, but only at midnight") take long per occurrence.
const MAX_TIME: std::time::Duration = std::time::Duration::from_millis(500);
/// Last second of a day, for UNTIL values given as a plain date.
const END_OF_DAY: NaiveTime = NaiveTime::from_hms_opt(23, 59, 59).expect("valid time of day");

fn dtstart(start: DateTime<Utc>, tz: chrono_tz::Tz, all_day: bool) -> DateTime<RTz> {
    if all_day {
        // All-day events are kept in UTC (midnight).
        start.with_timezone(&RTz::UTC)
    } else {
        start.with_timezone(&RTz::Tz(tz))
    }
}

/// Normalizes an RRULE (without `RRULE:` prefix, upper case, UNTIL always in UTC)
/// and checks it for validity.
pub fn normalize(
    rule: &str,
    start: DateTime<Utc>,
    tz: chrono_tz::Tz,
    all_day: bool,
) -> Result<String, RecurrenceError> {
    let mut s = rule.trim().to_string();
    if s.to_uppercase().starts_with("RRULE:") {
        s = s[6..].to_string();
    }
    let s = s.to_uppercase();

    let parts: Vec<String> = s
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|part| match part.split_once('=') {
            Some(("UNTIL", v)) => format!("UNTIL={}", normalize_until(v, tz, all_day)),
            _ => part.to_string(),
        })
        .collect();
    if parts.is_empty() {
        return Err(RecurrenceError::Empty);
    }
    let normalized = parts.join(";");

    build(&normalized, start, tz, all_day)?;
    Ok(normalized)
}

/// According to RFC 5545, UNTIL must be given in UTC for start times with a time zone.
fn normalize_until(v: &str, tz: chrono_tz::Tz, all_day: bool) -> String {
    let v = v.trim();
    if v.ends_with('Z') {
        return v.to_string();
    }
    let utc = if let Ok(d) = NaiveDate::parse_from_str(v, "%Y%m%d") {
        // A plain date includes the whole day.
        let local = d.and_time(END_OF_DAY);
        if all_day { time::midnight_utc(d) + Duration::seconds(86399) } else { time::local_to_utc(local, tz) }
    } else if let Ok(local) = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S") {
        if all_day {
            time::midnight_utc(local.date()) + Duration::seconds(86399)
        } else {
            time::local_to_utc(local, tz)
        }
    } else {
        return v.to_string(); // rejected during validation
    };
    utc.format("%Y%m%dT%H%M%SZ").to_string()
}

fn build(rule: &str, start: DateTime<Utc>, tz: chrono_tz::Tz, all_day: bool) -> Result<RRuleSet, RecurrenceError> {
    let parsed: RRule<Unvalidated> = rule.parse().map_err(|e| RecurrenceError::Invalid(format!("{e}")))?;
    parsed.build(dtstart(start, tz, all_day)).map_err(|e| RecurrenceError::Invalid(format!("{e}")))
}

/// The occurrences of a series from its start on, with an end even for hostile rules.
/// shortcut: a series ends after `MAX_STEPS` occurrences (hourly: 11 years), skip ahead to the range if that is too few
fn bounded(set: RRuleSet) -> impl Iterator<Item = DateTime<Utc>> {
    let begun = Instant::now();
    // `limit` ends the search for a next occurrence that never comes, e.g. February 30
    set.limit()
        .into_iter()
        .take(MAX_STEPS)
        .take_while(move |_| begun.elapsed() < MAX_TIME)
        .map(|d| d.with_timezone(&Utc))
}

/// Returns the start times of all occurrences that touch the range [from, to).
pub fn occurrences(ev: &Event, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<DateTime<Utc>> {
    let duration = ev.end - ev.start;
    let overlaps = |s: DateTime<Utc>| s < to && (s + duration > from || (duration.is_zero() && s >= from));

    let Some(rule) = ev.rrule.as_deref().filter(|r| !r.trim().is_empty()) else {
        return if overlaps(ev.start) { vec![ev.start] } else { vec![] };
    };
    let tz = time::parse_tz(&ev.timezone).unwrap_or(chrono_tz::UTC);
    let set = match build(rule, ev.start, tz, ev.all_day) {
        Ok(set) => set,
        Err(e) => {
            tracing::warn!("Event {}: {e}", ev.id);
            return if overlaps(ev.start) { vec![ev.start] } else { vec![] };
        }
    };

    bounded(set)
        .take_while(|d| *d < to)
        .filter(|d| overlaps(*d))
        .take(MAX_OCCURRENCES)
        .filter(|d| !ev.exdates.contains(d))
        .collect()
}

/// Next due date of a recurring task that is checked off at `now`, with the rule to keep (COUNT reduced by the
/// occurrences used up, so the series still ends where it did). `None` if the series has ended or the rule is invalid.
///
/// The next due date is the first occurrence after the old due date that is still ahead: after `now` for timed
/// tasks, after today (in `tz`) for all-day ones. A task done early moves one step, an overdue one jumps to the
/// next date to come, keeping the rhythm of the rule.
pub fn next_task_due(
    rule: &str,
    due: DateTime<Utc>,
    tz: chrono_tz::Tz,
    all_day: bool,
    now: DateTime<Utc>,
) -> Option<(DateTime<Utc>, String)> {
    let set = build(rule, due, tz, all_day).ok()?;
    let threshold =
        if all_day { due.max(time::midnight_utc(now.with_timezone(&tz).date_naive())) } else { due.max(now) };
    let (index, next) = bounded(set).enumerate().find(|(_, d)| *d > threshold)?;
    let rule = rule
        .split(';')
        .map(|part| match part.split_once('=') {
            Some((k, v)) if k.eq_ignore_ascii_case("COUNT") => {
                let left = v.trim().parse::<usize>().unwrap_or(1).saturating_sub(index).max(1);
                format!("COUNT={left}")
            }
            _ => part.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";");
    Some((next, rule))
}

#[cfg(test)]
#[path = "../test/recurrence.rs"]
mod tests;
