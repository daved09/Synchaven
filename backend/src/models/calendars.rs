//! Calendars.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

use crate::{reminders, time::from_db};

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
