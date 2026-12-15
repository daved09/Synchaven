//! Event reminders: validation, computation of due reminders and the background service
//! that sends them to the users' browsers via Web Push.
//!
//! A reminder is a number of minutes before the start. For all-day events it refers to
//! midnight in the recipient's time zone; negative values mean a time on the day itself
//! (-540 = 09:00), like `TRIGGER:PT9H` in iCalendar.
//!
//! Like in Google Tasks, open tasks with a due date remind once: at the due time, or for all-day
//! tasks on the due date at [`TASK_ALL_DAY_MINUTE`] in the recipient's time zone.

use crate::i18n::tr;
use std::{collections::HashMap, time::Duration as StdDuration};

use chrono::{DateTime, Datelike, Duration, Utc};
use chrono_tz::Tz;
use serde_json::json;

use crate::{
    AppState, birthdays,
    error::AppError,
    models::{CalendarRow, Event, EventRow, Task, TaskRow},
    push::{Outcome, Subscription},
    recurrence, time,
};

pub const MAX_COUNT: usize = 5;
/// At most four weeks in advance
pub const MAX_BEFORE: i32 = 4 * 7 * 24 * 60;
/// All-day: at the latest 23:59 on the day itself
const MIN_ALL_DAY: i32 = -(24 * 60 - 1);

/// Why a list of reminders was rejected. The message is translated when it is displayed.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReminderError {
    /// More than [`MAX_COUNT`] reminders
    #[error("{}", tr!("reminders.too_many", max = MAX_COUNT))]
    TooMany,
    /// A reminder of a timed event after its start or more than [`MAX_BEFORE`] minutes before
    #[error("{}", tr!("reminders.range"))]
    OutOfRange,
    /// A reminder of an all-day event after the end of its day or more than [`MAX_BEFORE`] minutes before
    #[error("{}", tr!("reminders.range_all_day"))]
    OutOfRangeAllDay,
}

impl From<ReminderError> for AppError {
    fn from(e: ReminderError) -> Self {
        AppError::BadRequest(e.to_string())
    }
}

/// Preset for new calendars: 15 minutes before
pub const DEFAULT_TIMED: &[i32] = &[15];
/// Preset for new calendars for all-day events: on the day itself at 09:00
pub const DEFAULT_ALL_DAY: &[i32] = &[-540];

/// Reminder for all-day tasks: on the due date at 09:00 (minutes after midnight)
pub const TASK_ALL_DAY_MINUTE: i64 = 9 * 60;

/// Check interval of the background service
const INTERVAL: StdDuration = StdDuration::from_secs(30);
/// After a restart, missed reminders are sent retroactively at most this far back.
const MAX_CATCH_UP: Duration = Duration::minutes(15);
const CHECKPOINT_KEY: &str = "reminders_checked_at";

pub fn from_json(s: &str) -> Vec<i32> {
    serde_json::from_str(s).unwrap_or_default()
}

pub fn to_json(list: &[i32]) -> String {
    serde_json::to_string(list).expect("a list of integers always serializes")
}

/// Sorts, removes duplicates and checks the limits.
pub fn validate(mut list: Vec<i32>, all_day: bool) -> Result<Vec<i32>, ReminderError> {
    list.sort_unstable();
    list.dedup();
    if list.len() > MAX_COUNT {
        return Err(ReminderError::TooMany);
    }
    let min = if all_day { MIN_ALL_DAY } else { 0 };
    if list.iter().any(|m| *m < min || *m > MAX_BEFORE) {
        return Err(if all_day { ReminderError::OutOfRangeAllDay } else { ReminderError::OutOfRange });
    }
    Ok(list)
}

/// An event's reminders – its own or the default reminders of its calendar.
pub fn effective(ev: &Event, cal: &CalendarRow) -> Vec<i32> {
    match &ev.reminders {
        Some(list) => list.clone(),
        None if ev.all_day => from_json(&cal.default_all_day_reminders),
        None => from_json(&cal.default_reminders),
    }
}

/// A due reminder for an occurrence.
#[derive(Debug, PartialEq)]
pub struct Due {
    pub event_id: String,
    pub title: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub minutes: i32,
    /// Time of the reminder
    pub at: DateTime<Utc>,
}

/// All reminders of the event whose time lies in (from, to].
/// `tz` determines when an all-day event begins.
pub fn due(
    ev: &Event,
    birth_year: Option<i64>,
    reminders: &[i32],
    tz: Tz,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<Due> {
    let duration = ev.end - ev.start;
    let mut out = Vec::new();
    for &m in reminders {
        let before = Duration::minutes(m.into());
        // Depending on the time zone, all-day events begin up to 14 hours earlier or later.
        let slack = if ev.all_day { Duration::days(1) } else { Duration::zero() };
        let starts = recurrence::occurrences(ev, from + before - slack, to + before + slack + Duration::seconds(1));
        for start in starts {
            let begins = if ev.all_day { time::local_to_utc(start.naive_utc(), tz) } else { start };
            let at = begins - before;
            if at <= from || at > to {
                continue;
            }
            out.push(Due {
                event_id: ev.id.clone(),
                title: if ev.contact_id.is_some() {
                    birthdays::occurrence_title(&ev.title, birth_year, start.year())
                } else {
                    ev.title.clone()
                },
                location: ev.location.clone(),
                start,
                end: start + duration,
                all_day: ev.all_day,
                minutes: m,
                at,
            });
        }
    }
    out
}

/// Payload of the push message; the service worker formats time and text itself.
pub fn payload(d: &Due) -> serde_json::Value {
    json!({
        "type": "reminder",
        "tag": format!("{}_{}_{}", d.event_id, d.start.timestamp(), d.minutes),
        "event_id": d.event_id,
        "title": d.title,
        "location": d.location,
        "start": d.start,
        "end": d.end,
        "all_day": d.all_day,
        "minutes": d.minutes,
    })
}

/// A due reminder for a task.
#[derive(Debug, PartialEq)]
pub struct TaskDue {
    pub task_id: String,
    pub list_id: String,
    pub title: String,
    pub notes: String,
    /// Due date (all-day: midnight UTC of the day)
    pub due: DateTime<Utc>,
    pub all_day: bool,
    /// Time of the reminder
    pub at: DateTime<Utc>,
}

/// Time of the reminder for a task; `None` for completed tasks and tasks without a date.
pub fn task_reminder_at(task: &Task, tz: Tz) -> Option<DateTime<Utc>> {
    if task.completed {
        return None;
    }
    let due = task.due?;
    Some(if task.all_day {
        time::local_to_utc(due.naive_utc() + Duration::minutes(TASK_ALL_DAY_MINUTE), tz)
    } else {
        due
    })
}

/// Reminder for the task if its time lies in (from, to].
pub fn task_due(task: &Task, tz: Tz, from: DateTime<Utc>, to: DateTime<Utc>) -> Option<TaskDue> {
    let at = task_reminder_at(task, tz).filter(|at| *at > from && *at <= to)?;
    Some(TaskDue {
        task_id: task.id.clone(),
        list_id: task.list_id.clone(),
        title: task.title.clone(),
        notes: task.notes.clone(),
        due: task.due?,
        all_day: task.all_day,
        at,
    })
}

/// Payload of the push message for a task.
pub fn task_payload(d: &TaskDue) -> serde_json::Value {
    json!({
        "type": "task",
        "tag": format!("task_{}_{}", d.task_id, d.due.timestamp()),
        "task_id": d.task_id,
        "list_id": d.list_id,
        "title": d.title,
        "notes": d.notes,
        "due": d.due,
        "all_day": d.all_day,
    })
}

/// Time of the saved checkpoint of the reminder service; `None` (with a warning) if the saved value is invalid.
fn checkpoint(value: &str) -> Option<DateTime<Utc>> {
    let time = time::from_db(value);
    if time.is_none() {
        tracing::warn!("Ignoring invalid reminder checkpoint {value:?}");
    }
    time
}

/// Starts the background service.
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let now = time::now();
        let saved: Option<(String,)> = sqlx::query_as("SELECT value FROM server_state WHERE key = ?")
            .bind(CHECKPOINT_KEY)
            .fetch_optional(&state.db)
            .await
            .ok()
            .flatten();
        let mut last =
            saved.and_then(|(v,)| checkpoint(&v)).filter(|t| *t <= now).unwrap_or(now).max(now - MAX_CATCH_UP);

        tracing::info!("Reminder service started (checking from {})", time::to_db(last));
        let mut ticker = tokio::time::interval(INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            let now = time::now();
            if now <= last {
                continue;
            }
            match run(&state, last, now).await {
                Ok(()) => {
                    last = now;
                    if let Err(e) = sqlx::query(
                        "INSERT INTO server_state (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    )
                    .bind(CHECKPOINT_KEY)
                    .bind(time::to_db(now))
                    .execute(&state.db)
                    .await
                    {
                        tracing::warn!("Could not save the reminder checkpoint: {e:#}");
                    }
                }
                // The same range is checked again on the next run.
                Err(e) => tracing::warn!("Could not check reminders: {e:#}"),
            }
        }
    });
}

#[derive(sqlx::FromRow)]
struct SubRow {
    id: String,
    user_id: String,
    endpoint: String,
    p256dh: String,
    auth: String,
    timezone: String,
}

async fn run(state: &AppState, from: DateTime<Utc>, to: DateTime<Utc>) -> anyhow::Result<()> {
    // Disabled accounts get no reminders (their subscriptions are removed when disabling; this also covers older data)
    let subs: Vec<SubRow> = sqlx::query_as(
        "SELECT s.id, s.user_id, s.endpoint, s.p256dh, s.auth, s.timezone FROM push_subscriptions s \
         JOIN users u ON u.id = s.user_id WHERE u.disabled = 0",
    )
    .fetch_all(&state.db)
    .await?;
    let mut by_user: HashMap<&str, Vec<&SubRow>> = HashMap::new();
    for s in &subs {
        by_user.entry(&s.user_id).or_default().push(s);
    }

    let mut sent = 0usize;
    for (user_id, subs) in by_user {
        let calendars: HashMap<String, CalendarRow> =
            sqlx::query_as::<_, CalendarRow>("SELECT * FROM calendars WHERE user_id = ?")
                .bind(user_id)
                .fetch_all(&state.db)
                .await?
                .into_iter()
                .map(|c| (c.id.clone(), c))
                .collect();
        // Single events only within the possible time window, series always
        let rows: Vec<EventRow> = sqlx::query_as(
            "SELECT e.* FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE c.user_id = ?
             AND (e.rrule IS NOT NULL OR (e.start_at >= ? AND e.start_at <= ?))",
        )
        .bind(user_id)
        .bind(time::to_db(from - Duration::days(2)))
        .bind(time::to_db(to + Duration::minutes(MAX_BEFORE.into()) + Duration::days(2)))
        .fetch_all(&state.db)
        .await?;

        // Open tasks whose reminder may fall into the time window (all-day: ± 1 day because of the time zone)
        let tasks: Vec<Task> = sqlx::query_as::<_, TaskRow>(
            "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE l.user_id = ?
             AND t.completed_at IS NULL AND t.due_at IS NOT NULL AND t.due_at >= ? AND t.due_at <= ?",
        )
        .bind(user_id)
        .bind(time::to_db(from - Duration::days(2)))
        .bind(time::to_db(to + Duration::days(2)))
        .fetch_all(&state.db)
        .await?
        .into_iter()
        .map(Task::from)
        .collect();

        let mut tzs: Vec<&str> = subs.iter().map(|s| s.timezone.as_str()).collect();
        tzs.sort_unstable();
        tzs.dedup();
        for tz_name in tzs {
            let tz = time::parse_tz(tz_name).unwrap_or(chrono_tz::UTC);
            let mut dues = Vec::new();
            for row in &rows {
                let Some(cal) = calendars.get(&row.calendar_id) else { continue };
                let birth_year = row.birth_year;
                let ev: Event = row.clone().into();
                let list = effective(&ev, cal);
                if !list.is_empty() {
                    dues.extend(due(&ev, birth_year, &list, tz, from, to));
                }
            }
            for d in &dues {
                let body = payload(d).to_string();
                let ttl = (d.end - to).num_seconds().clamp(60, 86_400).unsigned_abs();
                for sub in subs.iter().filter(|s| s.timezone == tz_name) {
                    deliver(state, sub, body.as_bytes(), StdDuration::from_secs(ttl)).await;
                }
                sent += 1;
            }
            for d in tasks.iter().filter_map(|t| task_due(t, tz, from, to)) {
                let body = task_payload(&d).to_string();
                // Deliverable until the end of the due date, at least one hour
                let ttl = 86_400 - (to - d.at).num_seconds().clamp(0, 86_400 - 3_600);
                for sub in subs.iter().filter(|s| s.timezone == tz_name) {
                    deliver(state, sub, body.as_bytes(), StdDuration::from_secs(ttl.unsigned_abs())).await;
                }
                sent += 1;
            }
        }
    }
    if sent > 0 {
        tracing::debug!("Sent {sent} reminder(s) via push");
    }
    Ok(())
}

async fn deliver(state: &AppState, sub: &SubRow, body: &[u8], ttl: StdDuration) {
    let target = Subscription { endpoint: &sub.endpoint, p256dh: &sub.p256dh, auth: &sub.auth };
    match state.push.send(&target, body, ttl).await {
        Ok(Outcome::Sent) => {}
        Ok(Outcome::Gone) => {
            tracing::info!("Push subscription {} has expired and is being removed", sub.id);
            let _ = sqlx::query("DELETE FROM push_subscriptions WHERE id = ?").bind(&sub.id).execute(&state.db).await;
        }
        Err(e) => tracing::warn!("Push to subscription {} failed: {e:#}", sub.id),
    }
}

#[cfg(test)]
#[path = "../test/reminders.rs"]
mod tests;
