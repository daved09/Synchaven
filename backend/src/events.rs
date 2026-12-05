//! Events: validation of the stored data, shared by the REST API, the iCalendar import and calendar subscriptions.

use chrono::{DateTime, Duration, Utc};
use sqlx::SqlitePool;

use crate::{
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

pub fn new_uid() -> String {
    format!("{}@synchaven", uuid::Uuid::new_v4())
}

/// Exception dates as stored in `events.exdates` (JSON list of database timestamps).
pub fn exdates_json(exdates: &[DateTime<Utc>]) -> String {
    let list: Vec<String> = exdates.iter().map(|d| time::to_db(*d)).collect();
    serde_json::to_string(&list).expect("a list of strings always serializes")
}
