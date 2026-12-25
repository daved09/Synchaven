//! Event reminders: validation, computation of due reminders and the background service
//! that sends them to the users' browsers via Web Push.
//!
//! A reminder is a number of minutes before the start. For all-day events it refers to
//! midnight in the recipient's time zone; negative values mean a time on the day itself
//! (-540 = 09:00), like `TRIGGER:PT9H` in iCalendar.
//!
//! Like in Google Tasks, open tasks with a due date remind once: at the due time, or for all-day
//! tasks on the due date at [`TASK_ALL_DAY_MINUTE`] in the recipient's time zone.

use crate::i18n::{Language, tr};
use std::{collections::HashMap, sync::Arc, time::Duration as StdDuration};
use tokio::task::JoinSet;

use chrono::{DateTime, Datelike, Duration, NaiveDateTime, Utc};
use chrono_tz::Tz;
use serde_json::json;

use crate::{
    AppState, birthdays,
    db::{self, calendars::CalendarRow},
    error::AppError,
    models::{Event, Task},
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
/// Push messages in flight at the same time, so one hanging push service doesn't delay everyone
const MAX_SENDS: usize = 16;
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
    ev.reminders.clone().unwrap_or_else(|| default_of(cal, ev.all_day))
}

fn default_of(cal: &CalendarRow, all_day: bool) -> Vec<i32> {
    from_json(if all_day { &cal.default_all_day_reminders } else { &cal.default_reminders })
}

/// Has the series ended so long before `from` that it cannot remind any more? Only says yes when sure: an all-day
/// reminder comes up to a day after the start, and time zones shift it too.
fn series_over(rule: &str, start: DateTime<Utc>, from: DateTime<Utc>) -> bool {
    rule.split(';')
        .find_map(|p| p.strip_prefix("UNTIL="))
        .and_then(|v| NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%SZ").ok())
        // A rule that ends before its start still has the start itself
        .is_some_and(|until| until.and_utc().max(start) + Duration::days(2) < from)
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
pub fn payload(d: &Due, lang: Language) -> serde_json::Value {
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
        "lang": lang.code(),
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
pub fn task_payload(d: &TaskDue, lang: Language) -> serde_json::Value {
    json!({
        "type": "task",
        "tag": format!("task_{}_{}", d.task_id, d.due.timestamp()),
        "task_id": d.task_id,
        "list_id": d.list_id,
        "title": d.title,
        "notes": d.notes,
        "due": d.due,
        "all_day": d.all_day,
        "lang": lang.code(),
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
        let saved = db::settings::server_state(&state.db, CHECKPOINT_KEY).await.ok().flatten();
        let mut last = saved.and_then(|v| checkpoint(&v)).filter(|t| *t <= now).unwrap_or(now).max(now - MAX_CATCH_UP);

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
                    if let Err(e) = db::settings::set_server_state(&state.db, CHECKPOINT_KEY, &time::to_db(now)).await {
                        tracing::warn!("Could not save the reminder checkpoint: {e:#}");
                    }
                }
                // The same range is checked again on the next run.
                Err(e) => tracing::warn!("Could not check reminders: {e:#}"),
            }
        }
    });
}

async fn run(state: &AppState, from: DateTime<Utc>, to: DateTime<Utc>) -> anyhow::Result<()> {
    // Disabled accounts get no reminders (their subscriptions are removed when disabling; this also covers older data)
    let subs = db::push::of_active_users(&state.db).await?;
    let mut by_user: HashMap<&str, Vec<&db::push::SubRow>> = HashMap::new();
    for s in &subs {
        by_user.entry(&s.user_id).or_default().push(s);
    }

    let mut sent = 0usize;
    let mut sends = JoinSet::new();
    for (user_id, subs) in by_user {
        let calendars: HashMap<String, CalendarRow> =
            db::calendars::all_of_user(&state.db, user_id).await?.into_iter().map(|c| (c.id.clone(), c)).collect();
        // Single events only within the possible time window, series always
        let rows = db::events::for_reminders(
            &state.db,
            user_id,
            &time::to_db(from - Duration::days(2)),
            &time::to_db(to + Duration::minutes(MAX_BEFORE.into()) + Duration::days(2)),
        )
        .await?;

        // Open tasks whose reminder may fall into the time window (all-day: ± 1 day because of the time zone)
        let tasks: Vec<Task> = db::tasks::due_between(
            &state.db,
            user_id,
            &time::to_db(from - Duration::days(2)),
            &time::to_db(to + Duration::days(2)),
        )
        .await?
        .into_iter()
        .map(Task::from)
        .collect();

        let lang = subs[0].language; // a user setting, the same for all of their subscriptions
        let mut tzs: Vec<&str> = subs.iter().map(|s| s.timezone.as_str()).collect();
        tzs.sort_unstable();
        tzs.dedup();
        for tz_name in tzs {
            let tz = time::parse_tz(tz_name).unwrap_or(chrono_tz::UTC);
            let mut dues = Vec::new();
            for row in &rows {
                let Some(cal) = calendars.get(&row.calendar_id) else { continue };
                // Checked before cloning and expanding the event
                if row.rrule.as_deref().is_some_and(|r| series_over(r, row.start_at, from)) {
                    continue;
                }
                let list = row.reminders.as_deref().map_or_else(|| default_of(cal, row.all_day), from_json);
                if !list.is_empty() {
                    let ev: Event = row.clone().into();
                    dues.extend(due(&ev, row.birth_year, &list, tz, from, to));
                }
            }
            for d in &dues {
                let body: Arc<str> = payload(d, lang).to_string().into();
                let ttl = (d.end - to).num_seconds().clamp(60, 86_400).unsigned_abs();
                for sub in subs.iter().filter(|s| s.timezone == tz_name) {
                    send(&mut sends, state, sub, &body, StdDuration::from_secs(ttl)).await;
                }
                sent += 1;
            }
            for d in tasks.iter().filter_map(|t| task_due(t, tz, from, to)) {
                let body: Arc<str> = task_payload(&d, lang).to_string().into();
                // Deliverable until the end of the due date, at least one hour
                let ttl = 86_400 - (to - d.at).num_seconds().clamp(0, 86_400 - 3_600);
                for sub in subs.iter().filter(|s| s.timezone == tz_name) {
                    send(&mut sends, state, sub, &body, StdDuration::from_secs(ttl.unsigned_abs())).await;
                }
                sent += 1;
            }
        }
    }
    // All sends are done before the checkpoint moves on
    while sends.join_next().await.is_some() {}
    if sent > 0 {
        tracing::debug!("Sent {sent} reminder(s) via push");
    }
    Ok(())
}

/// Starts a [`deliver`], waiting first while [`MAX_SENDS`] are under way.
async fn send(sends: &mut JoinSet<()>, state: &AppState, sub: &db::push::SubRow, body: &Arc<str>, ttl: StdDuration) {
    while sends.len() >= MAX_SENDS {
        sends.join_next().await;
    }
    let (state, sub, body) = (state.clone(), sub.clone(), Arc::clone(body));
    sends.spawn(async move { deliver(&state, &sub, body.as_bytes(), ttl).await });
}

async fn deliver(state: &AppState, sub: &db::push::SubRow, body: &[u8], ttl: StdDuration) {
    let target = Subscription { endpoint: &sub.endpoint, p256dh: &sub.p256dh, auth: &sub.auth };
    match state.push.send(&target, body, ttl).await {
        Ok(Outcome::Sent) => {}
        Ok(Outcome::Gone) => {
            tracing::info!("Push subscription {} has expired and is being removed", sub.id);
            let _ = db::push::delete(&state.db, &sub.id).await;
        }
        Err(e) => tracing::warn!("Push to subscription {} failed: {e:#}", sub.id),
    }
}

#[cfg(test)]
#[path = "../test/reminders.rs"]
mod tests;
