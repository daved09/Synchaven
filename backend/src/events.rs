//! Events: validation of the stored data, shared by the REST API, the iCalendar import and calendar subscriptions.

use chrono::{DateTime, Duration, Utc};

use crate::{
    db::{self, Access, Tx},
    error::{AppError, AppResult},
    i18n::tr,
    models::EventInput,
    recurrence, reminders, time,
};

/// Validated event data ready to be stored.
pub struct EventData {
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: String,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// `None`: leave unchanged; `Some(None)`: calendar default; `Some(Some(..))`: own reminders
    pub reminders: Option<Option<Vec<i32>>>,
    /// Linked contacts without duplicates; `None`: leave unchanged
    pub contact_ids: Option<Vec<String>>,
}

/// More contacts per event are rejected (protects the query in `check_contacts`).
pub const MAX_CONTACTS: usize = 100;

/// Trims the IDs and drops empty ones and duplicates, keeping the order.
pub fn clean_contact_ids(ids: Vec<String>) -> AppResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for id in ids.into_iter().map(|id| id.trim().to_string()).filter(|id| !id.is_empty()) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    if out.len() > MAX_CONTACTS {
        return Err(AppError::BadRequest(tr!("event.too_many_contacts", max = MAX_CONTACTS)));
    }
    Ok(out)
}

impl EventData {
    pub fn validate(input: EventInput) -> AppResult<Self> {
        let title = input.title.trim().to_string();
        if title.is_empty() || title.chars().count() > 500 {
            return Err(AppError::BadRequest(tr!("validation.title_length")));
        }
        let tz_name = input.timezone.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or("UTC");
        let tz = time::parse_tz(tz_name)
            .ok_or_else(|| AppError::BadRequest(tr!("event.unknown_time_zone", tz = tz_name)))?;

        let out_of_range = || AppError::BadRequest(tr!("validation.date_range"));
        if !time::storable(input.start) || !time::storable(input.end) {
            return Err(out_of_range());
        }
        let (start, end) = if input.all_day {
            // All-day: midnight UTC, end exclusive
            let s = time::midnight_utc(input.start.date_naive());
            let e = time::midnight_utc(input.end.date_naive());
            (s, if e <= s { s + Duration::days(1) } else { e })
        } else {
            if input.end < input.start {
                return Err(AppError::BadRequest(tr!("event.end_before_start")));
            }
            (input.start, input.end)
        };
        // An all-day event on the last possible day ends a day later
        if !time::storable(end) {
            return Err(out_of_range());
        }

        let rrule = match input.rrule.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            Some(r) => Some(recurrence::normalize(r, start, tz, input.all_day)?),
            None => None,
        };
        let mut exdates = if rrule.is_some() { input.exdates.unwrap_or_default() } else { vec![] };
        exdates.sort();
        exdates.dedup();
        let reminders = match input.reminders {
            Some(Some(list)) => Some(Some(reminders::validate(list, input.all_day)?)),
            other => other,
        };
        let contact_ids = input.contact_ids.map(clean_contact_ids).transpose()?;

        Ok(Self {
            calendar_id: input.calendar_id,
            title,
            description: input.description.trim_end().to_string(),
            location: input.location.trim().to_string(),
            start,
            end,
            all_day: input.all_day,
            timezone: tz.name().to_string(),
            rrule,
            exdates,
            reminders,
            contact_ids,
        })
    }

    pub fn exdates_json(&self) -> String {
        exdates_json(&self.exdates)
    }

    /// (take over reminders?, JSON or NULL)
    pub fn reminders_db(&self) -> (bool, Option<String>) {
        match &self.reminders {
            None => (false, None),
            Some(list) => (true, list.as_deref().map(reminders::to_json)),
        }
    }
}

/// Fails unless every contact belongs to one of the user's address books.
pub async fn check_contacts(on: impl Into<Access<'_>>, user_id: &str, ids: &[String]) -> AppResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let found = db::events::count_own_contacts(on, user_id, ids).await?;
    if usize::try_from(found) != Ok(ids.len()) {
        return Err(AppError::BadRequest(tr!("event.unknown_contact")));
    }
    Ok(())
}

/// Replaces the contacts linked to an event (checked with `check_contacts` beforehand).
pub async fn set_contacts(tx: &mut Tx, event_id: &str, ids: &[String]) -> AppResult<()> {
    Ok(db::events::set_contacts(tx, event_id, ids).await?)
}

pub fn new_uid() -> String {
    format!("{}@synchaven", uuid::Uuid::new_v4())
}

/// Exception dates as stored in `events.exdates` (JSON list of database timestamps).
pub fn exdates_json(exdates: &[DateTime<Utc>]) -> String {
    let list: Vec<String> = exdates.iter().map(|d| time::to_db(*d)).collect();
    serde_json::to_string(&list).expect("a list of strings always serializes")
}

#[cfg(test)]
#[path = "../test/events.rs"]
mod tests;
