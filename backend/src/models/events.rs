//! Events and their occurrences.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

use crate::{reminders, time};

#[derive(Debug, Clone, FromRow)]
pub struct EventRow {
    pub id: String,
    pub calendar_id: String,
    pub uid: String,
    pub title: String,
    pub description: String,
    pub location: String,
    pub start_at: DateTime<Utc>,
    pub end_at: DateTime<Utc>,
    pub all_day: bool,
    pub timezone: String,
    pub rrule: Option<String>,
    pub exdates: String,
    /// Set for automatically generated birthday events
    pub contact_id: Option<String>,
    pub birth_year: Option<i64>,
    /// JSON list (minutes before the start) or NULL for the calendar's default reminders
    pub reminders: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Comes from a subscribed calendar
    pub subscribed: bool,
    /// Linked contacts as a JSON list of IDs; only present in queries that select it
    /// (see `events::LINKED_CONTACTS`), otherwise `None`
    #[sqlx(default)]
    pub linked_contacts: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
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
    #[schema(required = true)]
    pub rrule: Option<String>,
    pub exdates: Vec<DateTime<Utc>>,
    /// Reminders in minutes before the start; `null` = the calendar's default reminders
    #[schema(required = true)]
    pub reminders: Option<Vec<i32>>,
    /// Contact whose birthday the event was generated from
    #[schema(required = true)]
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
        let exdates = parse_exdates(&r.id, &r.exdates);
        Self {
            id: r.id,
            calendar_id: r.calendar_id,
            uid: r.uid,
            title: r.title,
            description: r.description,
            location: r.location,
            start: r.start_at,
            end: r.end_at,
            all_day: r.all_day,
            timezone: r.timezone,
            rrule: r.rrule,
            exdates,
            reminders: r.reminders.as_deref().map(reminders::from_json),
            read_only: r.contact_id.is_some() || r.subscribed,
            contact_id: r.contact_id,
            contact_ids: r.linked_contacts.as_deref().and_then(|j| serde_json::from_str(j).ok()).unwrap_or_default(),
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

/// The exception dates of the event `id` from their stored JSON list; invalid entries are left out with a warning.
fn parse_exdates(id: &str, json: &str) -> Vec<DateTime<Utc>> {
    let list: Vec<String> = serde_json::from_str(json).unwrap_or_else(|e| {
        tracing::warn!("Event {id}: ignoring invalid list of exception dates ({e})");
        Vec::new()
    });
    list.iter()
        .filter_map(|s| {
            let date = time::from_db(s);
            if date.is_none() {
                tracing::warn!("Event {id}: ignoring invalid exception date {s:?}");
            }
            date
        })
        .collect()
}

#[derive(Debug, Deserialize, ToSchema)]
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
    #[serde(default, deserialize_with = "super::present")]
    #[schema(value_type = Option<Vec<i32>>, nullable)]
    pub reminders: Option<Option<Vec<i32>>>,
    /// Linked contacts. Field missing: existing links are kept (older clients); list: replaces them (empty = none).
    #[serde(default)]
    pub contact_ids: Option<Vec<String>>,
}

/// A concrete occurrence of an event in the requested range.
/// Recurring events produce one entry per recurrence.
#[derive(Debug, Serialize, ToSchema)]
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
    #[schema(required = true)]
    pub rrule: Option<String>,
    #[schema(required = true)]
    pub contact_id: Option<String>,
    /// Contacts linked to the event
    pub contact_ids: Vec<String>,
    pub read_only: bool,
    /// The event's reminders in minutes before the start; `None` = calendar default
    #[schema(required = true)]
    pub reminders: Option<Vec<i32>>,
}
