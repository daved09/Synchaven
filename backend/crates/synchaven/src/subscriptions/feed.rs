//! Reading the events of a fetched file.

use std::collections::HashMap;

use chrono::{DateTime, Utc};

use super::fetch::{Feed, FetchError};
use crate::{events::EventData, models::EventInput};
use synchaven_core::{ical, time};

/// Most events accepted from one file
pub(super) const MAX_EVENTS: usize = 20_000;

/// Name for a new subscription from the file (`X-WR-CALNAME`), at most 100 characters
pub fn feed_name(feed: &Feed) -> Option<String> {
    ical::calendar_property(&feed.text, "X-WR-CALNAME")
        .map(|n| n.chars().take(100).collect::<String>().trim().to_string())
}

/// The events of a file as (UID, data). Modified single occurrences become events of their own and are excluded from
/// their series, as with the .ics import. Events without UID get a stable one from their content.
pub fn events_of(feed: &Feed, calendar_id: &str) -> Result<Vec<(String, EventData)>, FetchError> {
    let default_tz = ical::calendar_property(&feed.text, "X-WR-TIMEZONE")
        .as_deref()
        .and_then(time::parse_tz)
        .unwrap_or(chrono_tz::UTC);
    let parsed = ical::parse(&feed.text, default_tz).map_err(|_| FetchError::NotCalendar)?;
    if parsed.len() > MAX_EVENTS {
        return Err(FetchError::TooManyEvents);
    }

    let uid_of = |e: &ical::ParsedEvent| {
        e.uid.clone().filter(|u| !u.trim().is_empty()).unwrap_or_else(|| {
            use sha2::{Digest, Sha256};
            let hash = Sha256::digest(format!("{}\n{}\n{}", e.title, time::to_db(e.start), time::to_db(e.end)));
            let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
            format!("{hex}@subscription")
        })
    };
    // Occurrences replaced by a modified one, per series
    let mut overridden: HashMap<String, Vec<DateTime<Utc>>> = HashMap::new();
    for e in parsed.iter() {
        if let Some(rid) = e.recurrence_id {
            overridden.entry(uid_of(e)).or_default().push(rid);
        }
    }

    let to_input = |e: &ical::ParsedEvent, rrule: Option<String>, exdates: Vec<DateTime<Utc>>| EventInput {
        calendar_id: calendar_id.to_string(),
        title: e.title.chars().take(500).collect(),
        description: e.description.clone(),
        location: e.location.clone(),
        start: e.start,
        end: e.end,
        all_day: e.all_day,
        timezone: Some(e.timezone.clone()),
        rrule,
        exdates: Some(exdates),
        reminders: Some(None),
        contact_ids: None,
    };

    let mut out: HashMap<String, EventData> = HashMap::new();
    for e in &parsed {
        let uid = uid_of(e);
        let (key, data) = match e.recurrence_id {
            None => {
                let mut exdates = e.exdates.clone();
                exdates.extend(overridden.get(&uid).into_iter().flatten().copied());
                // An invalid RRULE should not discard the whole event.
                let data = EventData::validate(to_input(e, e.rrule.clone(), exdates))
                    .or_else(|_| EventData::validate(to_input(e, None, vec![])));
                (uid, data)
            }
            Some(rid) => (format!("{uid}#{}", rid.timestamp()), EventData::validate(to_input(e, None, vec![]))),
        };
        if let Ok(data) = data {
            out.insert(key, data);
        }
    }
    Ok(out.into_iter().collect())
}
