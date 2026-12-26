//! Reading the VEVENTs of an iCalendar file.

use chrono::{DateTime, Duration, Utc};
use chrono_tz::Tz;

use super::values::{parse_dt_value, parse_duration, parse_trigger};
use crate::{
    content_line::{split_unquoted, unescape},
    error::AppError,
    i18n::tr,
};

/// Why an iCalendar file could not be read. The message is translated when it is displayed.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    /// No `BEGIN:VCALENDAR`
    #[error("{}", tr!("ical.invalid_file"))]
    NotCalendar,
}

impl From<ParseError> for AppError {
    fn from(e: ParseError) -> Self {
        AppError::BadRequest(e.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct ParsedEvent {
    pub uid: Option<String>,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: String,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// Set for modified single occurrences of a series.
    pub recurrence_id: Option<DateTime<Utc>>,
    /// Reminders from VALARM (minutes before the start); `None` if the event contains none
    pub reminders: Option<Vec<i32>>,
}

pub(super) struct Prop {
    pub name: String,
    pub params: Vec<(String, String)>,
    pub value: String,
}

impl Prop {
    pub(super) fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        match lines.last_mut() {
            Some(last) if line.starts_with([' ', '\t']) => last.push_str(&line[1..]),
            _ if !line.is_empty() => lines.push(line.to_string()),
            _ => {}
        }
    }
    lines
}

fn parse_prop(line: &str) -> Option<Prop> {
    let mut in_quotes = false;
    let colon = line.char_indices().find_map(|(i, c)| {
        if c == '"' {
            in_quotes = !in_quotes;
        }
        (c == ':' && !in_quotes).then_some(i)
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut segs = split_unquoted(head, ';').into_iter();
    let name = segs.next()?.trim().to_uppercase();
    let params = segs
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.trim().to_uppercase(), v.trim().trim_matches('"').to_string()))
        .collect();
    Some(Prop { name, params, value: value.to_string() })
}

#[derive(Default)]
struct Builder {
    uid: Option<String>,
    title: String,
    description: String,
    location: String,
    start: Option<(DateTime<Utc>, bool, Tz)>,
    end: Option<(DateTime<Utc>, bool, Tz)>,
    duration: Option<Duration>,
    rrule: Option<String>,
    exdates: Vec<DateTime<Utc>>,
    recurrence_id: Option<DateTime<Utc>>,
    cancelled: bool,
    /// `Some` as soon as a VALARM occurs
    reminders: Option<Vec<i32>>,
    /// TRIGGER of the VALARM currently being read
    alarm: Option<Option<i32>>,
}

impl Builder {
    fn finish(self) -> Option<ParsedEvent> {
        if self.cancelled {
            return None;
        }
        let (start, all_day, tz) = self.start?;
        let end = match (self.end, self.duration) {
            (Some((e, _, _)), _) if e >= start => e,
            (_, Some(d)) => start.checked_add_signed(d)?,
            _ if all_day => start + Duration::days(1),
            _ => start,
        };
        let end = if all_day && end <= start { start + Duration::days(1) } else { end };
        Some(ParsedEvent {
            uid: self.uid,
            title: if self.title.trim().is_empty() { "(Ohne Titel)".into() } else { self.title },
            description: self.description,
            location: self.location,
            start,
            end,
            all_day,
            timezone: tz.name().to_string(),
            rrule: self.rrule,
            exdates: self.exdates,
            recurrence_id: self.recurrence_id,
            reminders: self.reminders,
        })
    }
}

/// A property of the calendar itself (before the first component), e.g. `X-WR-CALNAME`; `None` if missing or empty.
pub fn calendar_property(text: &str, name: &str) -> Option<String> {
    unfold(text)
        .iter()
        .filter_map(|l| parse_prop(l))
        .take_while(|p| p.name != "BEGIN" || p.value.trim().eq_ignore_ascii_case("VCALENDAR"))
        .find(|p| p.name == name)
        .map(|p| unescape(&p.value).trim().to_string())
        .filter(|v| !v.is_empty())
}

pub fn parse(text: &str, default_tz: Tz) -> Result<Vec<ParsedEvent>, ParseError> {
    let lines = unfold(text);
    if !lines.iter().any(|l| l.trim().eq_ignore_ascii_case("BEGIN:VCALENDAR")) {
        return Err(ParseError::NotCalendar);
    }

    let mut events = Vec::new();
    let mut current: Option<Builder> = None;
    let mut nested = 0usize; // e.g. VALARM inside a VEVENT

    for line in &lines {
        let Some(prop) = parse_prop(line) else { continue };
        let value_upper = prop.value.trim().to_uppercase();
        let Some(b) = current.as_mut() else {
            if prop.name == "BEGIN" && value_upper == "VEVENT" {
                current = Some(Builder::default());
                nested = 0;
            }
            continue;
        };
        match prop.name.as_str() {
            "BEGIN" => {
                nested += 1;
                if nested == 1 && value_upper == "VALARM" {
                    b.alarm = Some(None);
                }
            }
            "END" if nested > 0 => {
                nested -= 1;
                if nested == 0
                    && let Some(alarm) = b.alarm.take()
                {
                    b.reminders.get_or_insert_with(Vec::new).extend(alarm);
                }
            }
            "TRIGGER" if nested == 1 => {
                if let Some(alarm) = b.alarm.as_mut() {
                    *alarm = parse_trigger(&prop);
                }
            }
            "END" if value_upper == "VEVENT" => {
                if let Some(ev) = current.take().and_then(Builder::finish) {
                    events.push(ev);
                }
            }
            name if nested == 0 => match name {
                "UID" => b.uid = Some(prop.value.trim().to_string()),
                "SUMMARY" => b.title = unescape(&prop.value),
                "DESCRIPTION" => b.description = unescape(&prop.value),
                "LOCATION" => b.location = unescape(&prop.value),
                "DTSTART" => b.start = parse_dt_value(&prop.value, &prop, default_tz),
                "DTEND" => b.end = parse_dt_value(&prop.value, &prop, default_tz),
                "DURATION" => b.duration = parse_duration(&prop.value),
                "RRULE" => b.rrule = Some(prop.value.trim().to_string()),
                "EXDATE" => {
                    for v in prop.value.split(',') {
                        if let Some((dt, _, _)) = parse_dt_value(v, &prop, default_tz) {
                            b.exdates.push(dt);
                        }
                    }
                }
                "RECURRENCE-ID" => b.recurrence_id = parse_dt_value(&prop.value, &prop, default_tz).map(|(d, _, _)| d),
                "STATUS" => b.cancelled = value_upper == "CANCELLED",
                _ => {}
            },
            _ => {}
        }
    }
    Ok(events)
}
