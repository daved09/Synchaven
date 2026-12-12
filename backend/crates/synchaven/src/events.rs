//! Events: validation of the stored data, shared by the REST API, the iCalendar import and calendar subscriptions.

use chrono::{DateTime, Duration, Utc};
use sqlx::{QueryBuilder, Sqlite, SqlitePool};

use crate::{models::EventInput, recurrence, reminders};
use synchaven_core::{
    error::{AppError, AppResult},
    i18n::tr,
    time,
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

/// Column with the IDs of the linked contacts as a JSON list, for queries over `events e` into `EventRow`
pub const LINKED_CONTACTS: &str =
    "(SELECT json_group_array(contact_id ORDER BY position) FROM event_contacts WHERE event_id = e.id) AS linked_contacts";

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

        let rrule = match input.rrule.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
            Some(r) => Some(recurrence::normalize(r, start, tz, input.all_day).map_err(AppError::BadRequest)?),
            None => None,
        };
        let mut exdates = if rrule.is_some() { input.exdates.unwrap_or_default() } else { vec![] };
        exdates.sort();
        exdates.dedup();
        let reminders = match input.reminders {
            Some(Some(list)) => Some(Some(reminders::validate(list, input.all_day).map_err(AppError::BadRequest)?)),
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

/// Inserts an event or updates it by (calendar_id, uid).
pub async fn upsert(db: &SqlitePool, uid: &str, data: &EventData) -> AppResult<String> {
    let now = time::to_db(time::now());
    let (set_reminders, reminders) = data.reminders_db();
    let (id,): (String,) = sqlx::query_as(
        "INSERT INTO events (id, calendar_id, uid, title, description, location, start_at, end_at, all_day, timezone, rrule, exdates, reminders, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(calendar_id, uid) DO UPDATE SET
            title = excluded.title, description = excluded.description, location = excluded.location,
            start_at = excluded.start_at, end_at = excluded.end_at, all_day = excluded.all_day,
            timezone = excluded.timezone, rrule = excluded.rrule, exdates = excluded.exdates,
            reminders = CASE WHEN ? THEN excluded.reminders ELSE events.reminders END,
            updated_at = excluded.updated_at
         RETURNING id",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&data.calendar_id)
    .bind(uid)
    .bind(&data.title)
    .bind(&data.description)
    .bind(&data.location)
    .bind(time::to_db(data.start))
    .bind(time::to_db(data.end))
    .bind(data.all_day)
    .bind(&data.timezone)
    .bind(&data.rrule)
    .bind(data.exdates_json())
    .bind(reminders)
    .bind(&now)
    .bind(&now)
    .bind(set_reminders)
    .fetch_one(db)
    .await?;
    Ok(id)
}

/// Fails unless every contact belongs to one of the user's address books.
pub async fn check_contacts(db: &SqlitePool, user_id: &str, ids: &[String]) -> AppResult<()> {
    if ids.is_empty() {
        return Ok(());
    }
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT COUNT(*) FROM contacts c JOIN addressbooks a ON a.id = c.addressbook_id WHERE a.user_id = ",
    );
    qb.push_bind(user_id).push(" AND c.id IN (");
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(id);
    }
    qb.push(")");
    let (found,): (i64,) = qb.build_query_as().fetch_one(db).await?;
    if found as usize != ids.len() {
        return Err(AppError::BadRequest(tr!("event.unknown_contact")));
    }
    Ok(())
}

/// Replaces the contacts linked to an event (checked with `check_contacts` beforehand).
pub async fn set_contacts(db: &SqlitePool, event_id: &str, ids: &[String]) -> AppResult<()> {
    let mut tx = synchaven_core::db::begin_write(db).await?;
    sqlx::query("DELETE FROM event_contacts WHERE event_id = ?").bind(event_id).execute(&mut *tx).await?;
    for (position, contact_id) in ids.iter().enumerate() {
        sqlx::query("INSERT INTO event_contacts (event_id, contact_id, position) VALUES (?, ?, ?)")
            .bind(event_id)
            .bind(contact_id)
            .bind(position as i64)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub fn new_uid() -> String {
    format!("{}@synchaven", uuid::Uuid::new_v4())
}

/// Adds an exception date to a series' sorted list; `false` if it was already there.
pub fn add_exdate(exdates: &mut Vec<DateTime<Utc>>, at: DateTime<Utc>) -> bool {
    if exdates.contains(&at) {
        return false;
    }
    exdates.push(at);
    exdates.sort();
    true
}

/// Exception dates as stored in `events.exdates` (JSON list of database timestamps).
pub fn exdates_json(exdates: &[DateTime<Utc>]) -> String {
    let list: Vec<String> = exdates.iter().map(|d| time::to_db(*d)).collect();
    serde_json::to_string(&list).expect("a list of strings always serializes")
}

#[cfg(test)]
#[path = "../test/events.rs"]
mod tests;
