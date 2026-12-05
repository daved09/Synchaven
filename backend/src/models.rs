//! Database rows and API data types.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{reminders, time::from_db};

// ---------- Users ----------

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: String,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub default_view: String,
    /// Language of stored texts such as default names and birthday events (`de`, `en`)
    pub language: String,
    pub created_at: String,
    /// May open the admin page (users, settings, backup); initially the first registered account
    pub is_admin: bool,
    /// Disabled: no sign-in, no sync
    pub disabled: bool,
    /// Base32 secret of the authenticator app; `None` = two-factor authentication off
    pub totp_secret: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    /// The calendar's default view: `month`, `week`, `day` or `list`
    pub default_view: String,
    /// Language of the texts the server stores for the account (`de`, `en`)
    pub language: String,
    pub created_at: DateTime<Utc>,
    /// May open the admin page (initially the first registered account)
    pub is_admin: bool,
    /// Sign-in needs a code of an authenticator app (TOTP)
    pub totp_enabled: bool,
}

impl From<UserRow> for User {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            default_view: r.default_view,
            language: r.language,
            created_at: from_db(&r.created_at),
            is_admin: r.is_admin,
            totp_enabled: r.totp_secret.is_some(),
        }
    }
}

// ---------- Calendars ----------

#[derive(Debug, Clone, FromRow)]
pub struct CalendarRow {
    pub id: String,
    #[allow(dead_code)]
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub visible: bool,
    /// `default`, `birthdays` (see `birthdays.rs`) or `subscription` (see `subscriptions.rs`)
    pub kind: String,
    pub default_reminders: String,
    pub default_all_day_reminders: String,
    pub created_at: String,
    pub updated_at: String,
    /// Subscriptions: address of the .ics file
    pub source_url: Option<String>,
    pub synced_at: Option<String>,
    #[allow(dead_code)]
    pub sync_attempted_at: Option<String>,
    pub sync_error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub visible: bool,
    pub kind: String,
    /// Default reminders (minutes before the start) for timed events
    pub default_reminders: Vec<i32>,
    /// Default reminders for all-day events (negative = time on the day itself)
    pub default_all_day_reminders: Vec<i32>,
    /// Subscriptions: address of the .ics file the events are fetched from
    pub source_url: Option<String>,
    /// Subscriptions: last successful refresh
    pub synced_at: Option<DateTime<Utc>>,
    /// Subscriptions: why the last refresh failed; `null` if it succeeded
    pub sync_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CalendarRow> for Calendar {
    fn from(r: CalendarRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            color: r.color,
            description: r.description,
            visible: r.visible,
            kind: r.kind,
            default_reminders: reminders::from_json(&r.default_reminders),
            default_all_day_reminders: reminders::from_json(&r.default_all_day_reminders),
            source_url: r.source_url,
            synced_at: r.synced_at.as_deref().map(from_db),
            sync_error: r.sync_error,
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CalendarInput {
    pub name: String,
    pub color: Option<String>,
    #[serde(default)]
    pub description: String,
    pub visible: Option<bool>,
    /// If the field is missing, the existing default reminders are kept.
    pub default_reminders: Option<Vec<i32>>,
    pub default_all_day_reminders: Option<Vec<i32>>,
    /// Creating: subscribe to the .ics file at this address (`http`, `https` or `webcal`); the name may then be
    /// empty and is taken from the file. Updating a subscription: a new address; missing = unchanged.
    pub source_url: Option<String>,
}

// ---------- Events ----------

#[derive(Debug, Clone, FromRow)]
pub struct EventRow {
    pub id: String,
    pub calendar_id: String,
    pub uid: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start_at: String,
    pub end_at: String,
    pub all_day: bool,
    pub timezone: String,
    pub rrule: Option<String>,
    pub exdates: String,
    /// Set for automatically generated birthday events
    pub contact_id: Option<String>,
    pub birth_year: Option<i64>,
    /// JSON list (minutes before the start) or NULL for the calendar's default reminders
    pub reminders: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    /// Comes from a subscribed calendar
    pub subscribed: bool,
    /// Linked contacts as a JSON list of IDs; only present in queries that select it
    /// (see `routes::events::LINKED_CONTACTS`), otherwise `None`
    #[sqlx(default)]
    pub linked_contacts: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub id: String,
    pub calendar_id: String,
    pub uid: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: String,
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// Reminders in minutes before the start; `null` = the calendar's default reminders
    pub reminders: Option<Vec<i32>>,
    /// Contact whose birthday the event was generated from
    pub contact_id: Option<String>,
    /// Contacts linked to the event (e.g. the people you meet), in the order they were added
    pub contact_ids: Vec<String>,
    /// Automatically generated events cannot be edited.
    pub read_only: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<EventRow> for Event {
    fn from(r: EventRow) -> Self {
        let exdates: Vec<String> = serde_json::from_str(&r.exdates).unwrap_or_default();
        Self {
            id: r.id,
            calendar_id: r.calendar_id,
            uid: r.uid,
            title: r.title,
            description: r.description,
            location: r.location,
            start: from_db(&r.start_at),
            end: from_db(&r.end_at),
            all_day: r.all_day,
            timezone: r.timezone,
            rrule: r.rrule,
            exdates: exdates.iter().map(|s| from_db(s)).collect(),
            reminders: r.reminders.as_deref().map(reminders::from_json),
            read_only: r.contact_id.is_some() || r.subscribed,
            contact_id: r.contact_id,
            contact_ids: r.linked_contacts.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default(),
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct EventInput {
    pub calendar_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    #[serde(default)]
    pub all_day: bool,
    pub timezone: Option<String>,
    pub rrule: Option<String>,
    pub exdates: Option<Vec<DateTime<Utc>>>,
    /// Field missing: existing reminders are kept; `null`: calendar default;
    /// list: own reminders (empty = none).
    #[serde(default, deserialize_with = "present")]
    pub reminders: Option<Option<Vec<i32>>>,
    /// Linked contacts. Field missing: existing links are kept (older clients); list: replaces them (empty = none).
    #[serde(default)]
    pub contact_ids: Option<Vec<String>>,
}

/// Distinguishes between "missing" (`None`) and `null` (`Some(None)`) for optional fields.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// A concrete occurrence of an event in the requested range.
/// Recurring events produce one entry per recurrence.
#[derive(Debug, Serialize)]
pub struct Occurrence {
    /// Unique ID of the occurrence: `<event_id>` or `<event_id>_<start time>`
    pub id: String,
    pub event_id: String,
    pub calendar_id: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: String,
    pub recurring: bool,
    pub rrule: Option<String>,
    pub contact_id: Option<String>,
    /// Contacts linked to the event
    pub contact_ids: Vec<String>,
    pub read_only: bool,
    /// The event's reminders in minutes before the start; `None` = calendar default
    pub reminders: Option<Vec<i32>>,
}

// ---------- Tasks ----------

#[derive(Debug, Clone, FromRow)]
pub struct TaskListRow {
    pub id: String,
    #[allow(dead_code)]
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub visible: bool,
    pub sort_by: String,
    pub position: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct TaskList {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Show this list's tasks in the calendar
    pub visible: bool,
    /// Order of the open tasks: `manual` (own order, see `Task::position`) or `due` (by due date)
    pub sort_by: String,
    /// Own order among the user's lists (smaller first)
    pub position: i64,
    /// Number of open tasks
    pub open_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl TaskList {
    pub fn from_row(r: TaskListRow, open_count: i64) -> Self {
        Self {
            id: r.id,
            name: r.name,
            color: r.color,
            visible: r.visible,
            sort_by: r.sort_by,
            position: r.position,
            open_count,
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct TaskListInput {
    pub name: String,
    pub color: Option<String>,
    pub visible: Option<bool>,
    /// `manual` or `due`; if the field is missing, it is kept (new lists: `manual`)
    pub sort_by: Option<String>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TaskRow {
    pub id: String,
    pub list_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: String,
    pub due_at: Option<String>,
    pub all_day: bool,
    pub completed_at: Option<String>,
    pub position: i64,
    pub rrule: Option<String>,
    pub timezone: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize)]
pub struct Task {
    pub id: String,
    pub list_id: String,
    /// Parent task if this is a subtask
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: String,
    /// Due date; all-day as midnight UTC. `null` = without date
    pub due: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    /// Manual order among the tasks with the same list and parent task (smaller first)
    pub position: i64,
    /// Recurrence (RFC 5545 RRULE without `RRULE:`); `null` = one-off. Checking off moves the due date to the next
    /// occurrence instead of completing the task.
    pub rrule: Option<String>,
    /// Time zone the recurrence is computed in
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<TaskRow> for Task {
    fn from(r: TaskRow) -> Self {
        Self {
            id: r.id,
            list_id: r.list_id,
            parent_id: r.parent_id,
            title: r.title,
            notes: r.notes,
            due: r.due_at.as_deref().map(from_db),
            all_day: r.all_day,
            completed: r.completed_at.is_some(),
            completed_at: r.completed_at.as_deref().map(from_db),
            position: r.position,
            rrule: r.rrule,
            timezone: r.timezone,
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct TaskInput {
    pub list_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub due: Option<DateTime<Utc>>,
    #[serde(default = "default_true")]
    pub all_day: bool,
    /// If the field is missing, the status is kept (new tasks: open).
    pub completed: Option<bool>,
    /// Parent task. If the field is missing, the assignment is kept (new tasks: top-level task);
    /// `null` turns a subtask into a top-level task.
    #[serde(default, deserialize_with = "present")]
    pub parent_id: Option<Option<String>>,
    /// Recurrence (needs a due date, not for subtasks). If the field is missing, it is kept (new tasks: one-off);
    /// `null` or `""` ends the recurrence.
    #[serde(default, deserialize_with = "present")]
    pub rrule: Option<Option<String>>,
    /// IANA time zone for the recurrence; if missing, it is kept (new tasks: UTC)
    pub timezone: Option<String>,
}

fn default_true() -> bool {
    true
}
