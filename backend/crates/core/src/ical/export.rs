//! Writing events as an iCalendar file (VEVENT with VALARM).

use chrono::{DateTime, Utc};

use crate::{
    content_line::{escape, fold},
    time,
};

/// What the export needs of an event (the server's `Event` model provides it).
#[derive(Debug, Clone)]
pub struct ExportEvent<'a> {
    pub uid: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub location: &'a str,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: &'a str,
    pub rrule: Option<&'a str>,
    pub exdates: &'a [DateTime<Utc>],
    /// Reminders to write as VALARMs (minutes before the start; negative = after the start)
    pub reminders: Vec<i32>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn fmt_utc(dt: DateTime<Utc>) -> String {
    dt.format("%Y%m%dT%H%M%SZ").to_string()
}

fn dt_prop(name: &str, dt: DateTime<Utc>, ev: &ExportEvent) -> String {
    if ev.all_day {
        return format!("{name};VALUE=DATE:{}", dt.format("%Y%m%d"));
    }
    match time::parse_tz(ev.timezone) {
        Some(tz) if tz != chrono_tz::UTC => {
            format!("{name};TZID={}:{}", tz.name(), dt.with_timezone(&tz).format("%Y%m%dT%H%M%S"))
        }
        _ => format!("{name}:{}", fmt_utc(dt)),
    }
}

/// For all-day events, UNTIL must be a plain date.
fn export_rrule(rule: &str, all_day: bool) -> String {
    if !all_day {
        return rule.to_string();
    }
    rule.split(';')
        .map(|p| match p.split_once('=') {
            Some(("UNTIL", v)) if v.len() >= 8 => format!("UNTIL={}", &v[..8]),
            _ => p.to_string(),
        })
        .collect::<Vec<_>>()
        .join(";")
}

/// TRIGGER of a reminder (minutes before the start; negative = after the start)
fn trigger(minutes: i32) -> String {
    match minutes {
        0 => "PT0S".into(),
        m if m > 0 && m % 1440 == 0 => format!("-P{}D", m / 1440),
        m if m > 0 => format!("-PT{m}M"),
        m => format!("PT{}M", -m),
    }
}

pub fn export(calendar_name: &str, events: &[ExportEvent]) -> String {
    let mut out = String::new();
    for line in
        ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//Synchaven//Synchaven//DE", "CALSCALE:GREGORIAN", "METHOD:PUBLISH"]
    {
        fold(line, &mut out);
    }
    fold(&format!("X-WR-CALNAME:{}", escape(calendar_name)), &mut out);

    for ev in events {
        fold("BEGIN:VEVENT", &mut out);
        fold(&format!("UID:{}", escape(ev.uid)), &mut out);
        fold(&format!("DTSTAMP:{}", fmt_utc(ev.updated_at)), &mut out);
        fold(&format!("CREATED:{}", fmt_utc(ev.created_at)), &mut out);
        fold(&format!("LAST-MODIFIED:{}", fmt_utc(ev.updated_at)), &mut out);
        fold(&dt_prop("DTSTART", ev.start, ev), &mut out);
        fold(&dt_prop("DTEND", ev.end, ev), &mut out);
        fold(&format!("SUMMARY:{}", escape(ev.title)), &mut out);
        if !ev.description.is_empty() {
            fold(&format!("DESCRIPTION:{}", escape(ev.description)), &mut out);
        }
        if !ev.location.is_empty() {
            fold(&format!("LOCATION:{}", escape(ev.location)), &mut out);
        }
        if let Some(rule) = ev.rrule.filter(|r| !r.is_empty()) {
            fold(&format!("RRULE:{}", export_rrule(rule, ev.all_day)), &mut out);
            for ex in ev.exdates {
                fold(&dt_prop("EXDATE", *ex, ev), &mut out);
            }
        }
        for &m in &ev.reminders {
            fold("BEGIN:VALARM", &mut out);
            fold("ACTION:DISPLAY", &mut out);
            fold(&format!("DESCRIPTION:{}", escape(ev.title)), &mut out);
            fold(&format!("TRIGGER:{}", trigger(m)), &mut out);
            fold("END:VALARM", &mut out);
        }
        fold("END:VEVENT", &mut out);
    }
    fold("END:VCALENDAR", &mut out);
    out
}
