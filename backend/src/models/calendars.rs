//! Calendars.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

use crate::reminders;

#[derive(Debug, Clone, FromRow)]
pub struct CalendarRow {
    pub id: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub visible: bool,
    /// `default`, `birthdays` (see `birthdays.rs`) or `subscription` (see `subscriptions.rs`)
    pub kind: String,
    pub default_reminders: String,
    pub default_all_day_reminders: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Subscriptions: address of the .ics file
    pub source_url: Option<String>,
    pub synced_at: Option<DateTime<Utc>>,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub sync_attempted_at: Option<DateTime<Utc>>,
    pub sync_error: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Calendar {
    pub id: String,
    pub name: String,
    pub color: String,
    pub description: String,
    pub visible: bool,
    #[schema(value_type = CalendarKind)]
    pub kind: String,
    /// Default reminders (minutes before the start) for timed events
    pub default_reminders: Vec<i32>,
    /// Default reminders for all-day events (negative = time on the day itself)
    pub default_all_day_reminders: Vec<i32>,
    /// Subscriptions: address of the .ics file the events are fetched from
    #[schema(required = true)]
    pub source_url: Option<String>,
    /// Subscriptions: last successful refresh
    #[schema(required = true)]
    pub synced_at: Option<DateTime<Utc>>,
    /// Subscriptions: why the last refresh failed; `null` if it succeeded
    #[schema(required = true)]
    pub sync_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Kind of a calendar
// Stored as a string (see `birthdays::KIND`, `subscriptions::KIND`): this type only describes the allowed values in
// the OpenAPI description.
#[expect(dead_code, reason = "only describes the OpenAPI schema")]
#[derive(ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum CalendarKind {
    /// A calendar of the user's own
    Default,
    /// Generated from the contacts' birthdays; its events are read-only
    Birthdays,
    /// Fetched by the server from `source_url`; its events are read-only
    Subscription,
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
            synced_at: r.synced_at,
            sync_error: r.sync_error,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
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
