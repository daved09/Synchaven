//! SQL for events and the contacts linked to them.

use chrono::{DateTime, Utc};
use sqlx::{FromRow, QueryBuilder, Sqlite};

use super::{Access, Db, DbError, DbResult};
use crate::{events::EventData, time};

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
    /// Linked contacts as a JSON list of IDs; only present in queries that select it (see [`LINKED_CONTACTS`]),
    /// otherwise `None`
    #[sqlx(default)]
    pub linked_contacts: Option<String>,
}

/// Column with the IDs of the linked contacts as a JSON list, for queries over `events e` into `EventRow`
const LINKED_CONTACTS: &str = "(SELECT json_group_array(contact_id ORDER BY position) FROM event_contacts WHERE event_id = e.id) AS linked_contacts";

/// An event of a user (with its linked contacts).
pub async fn owned(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<EventRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, EventRow>(&format!(
        "SELECT e.*, {LINKED_CONTACTS} FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE e.id = ? AND c.user_id = ?"
    ))
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(DbError::not_found)
}

/// Events of a user that may fall into the range (series always), optionally of some calendars and with a
/// `LIKE` pattern in title, description or location.
pub async fn in_range(
    on: impl Into<Access<'_>>,
    user_id: &str,
    from: &str,
    to: &str,
    calendar_ids: &[String],
    pattern: Option<&str>,
) -> DbResult<Vec<EventRow>> {
    let mut c = on.into().acquire().await?;
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(format!(
        "SELECT e.*, {LINKED_CONTACTS} FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE c.user_id = "
    ));
    qb.push_bind(user_id);
    qb.push(" AND e.start_at < ").push_bind(to);
    qb.push(" AND (e.rrule IS NOT NULL OR e.end_at > ").push_bind(from);
    qb.push(" OR e.start_at >= ").push_bind(from).push(")");

    if !calendar_ids.is_empty() {
        qb.push(" AND e.calendar_id IN (");
        let mut sep = qb.separated(", ");
        for id in calendar_ids {
            sep.push_bind(id);
        }
        qb.push(")");
    }
    if let Some(pattern) = pattern {
        qb.push(" AND (e.title LIKE ").push_bind(pattern).push(" ESCAPE '\\'");
        qb.push(" OR e.description LIKE ").push_bind(pattern).push(" ESCAPE '\\'");
        qb.push(" OR e.location LIKE ").push_bind(pattern).push(" ESCAPE '\\')");
    }
    Ok(qb.build_query_as().fetch_all(&mut *c).await?)
}

/// All events of a calendar (with their linked contacts) by start.
pub async fn of_calendar(on: impl Into<Access<'_>>, calendar_id: &str) -> DbResult<Vec<EventRow>> {
    let mut c = on.into().acquire().await?;
    let sql = format!("SELECT e.*, {LINKED_CONTACTS} FROM events e WHERE e.calendar_id = ? ORDER BY e.start_at, e.id");
    Ok(sqlx::query_as(&sql).bind(calendar_id).fetch_all(&mut *c).await?)
}

/// All events of a calendar by start, for the iCalendar export (without linked contacts).
pub async fn of_calendar_for_export(on: impl Into<Access<'_>>, calendar_id: &str) -> DbResult<Vec<EventRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE calendar_id = ? ORDER BY start_at")
        .bind(calendar_id)
        .fetch_all(&mut *c)
        .await?)
}

/// The event of a calendar with this UID.
pub async fn find_by_uid(on: impl Into<Access<'_>>, calendar_id: &str, uid: &str) -> DbResult<Option<EventRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE calendar_id = ? AND uid = ?")
        .bind(calendar_id)
        .bind(uid)
        .fetch_optional(&mut *c)
        .await?)
}

/// Events of a user that may remind in the time window (series always, single events only within the window).
pub async fn for_reminders(on: impl Into<Access<'_>>, user_id: &str, from: &str, to: &str) -> DbResult<Vec<EventRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT e.* FROM events e JOIN calendars c ON c.id = e.calendar_id WHERE c.user_id = ?
             AND (e.rrule IS NOT NULL OR (e.start_at >= ? AND e.start_at <= ?))",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_all(&mut *c)
    .await?)
}

/// Inserts an event (with the given ID, else a new one) or updates it by (`calendar_id`, uid).
pub async fn upsert(on: impl Into<Access<'_>>, id: Option<&str>, uid: &str, data: &EventData) -> DbResult<String> {
    let mut c = on.into().acquire().await?;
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
    .bind(id.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_string))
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
    .fetch_one(&mut *c)
    .await?;
    Ok(id)
}

/// Changes an event. Moving it to a calendar that has an event with the same UID violates a unique constraint
/// (see [`DbError::is_unique_violation`]).
pub async fn update(on: impl Into<Access<'_>>, id: &str, data: &EventData) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    let (set_reminders, reminders) = data.reminders_db();
    sqlx::query(
        "UPDATE events SET calendar_id = ?, title = ?, description = ?, location = ?, start_at = ?, end_at = ?,
         all_day = ?, timezone = ?, rrule = ?, exdates = ?, reminders = CASE WHEN ? THEN ? ELSE reminders END,
         updated_at = ? WHERE id = ?",
    )
    .bind(&data.calendar_id)
    .bind(&data.title)
    .bind(&data.description)
    .bind(&data.location)
    .bind(time::to_db(data.start))
    .bind(time::to_db(data.end))
    .bind(data.all_day)
    .bind(&data.timezone)
    .bind(&data.rrule)
    .bind(data.exdates_json())
    .bind(set_reminders)
    .bind(reminders)
    .bind(time::to_db(time::now()))
    .bind(id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

pub async fn delete(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM events WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

/// New exception dates (JSON) of an event, marked as changed.
pub async fn set_exdates(on: impl Into<Access<'_>>, id: &str, exdates: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE events SET exdates = ?, updated_at = ? WHERE id = ?")
        .bind(exdates)
        .bind(time::to_db(time::now()))
        .bind(id)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// New exception dates (JSON) of a series for a modified occurrence from an import; the series keeps its
/// `updated_at`.
pub async fn set_exdates_untouched(on: impl Into<Access<'_>>, id: &str, exdates: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE events SET exdates = ? WHERE id = ?").bind(exdates).bind(id).execute(&mut *c).await?;
    Ok(())
}

/// How many of the contacts belong to one of the user's address books?
pub async fn count_own_contacts(on: impl Into<Access<'_>>, user_id: &str, ids: &[String]) -> DbResult<i64> {
    let mut c = on.into().acquire().await?;
    let mut qb: QueryBuilder<Sqlite> = QueryBuilder::new(
        "SELECT COUNT(*) FROM contacts c JOIN addressbooks a ON a.id = c.addressbook_id WHERE a.user_id = ",
    );
    qb.push_bind(user_id).push(" AND c.id IN (");
    let mut sep = qb.separated(", ");
    for id in ids {
        sep.push_bind(id);
    }
    qb.push(")");
    let (found,): (i64,) = qb.build_query_as().fetch_one(&mut *c).await?;
    Ok(found)
}

/// Replaces the contacts linked to an event, in one transaction.
pub async fn set_contacts(db: &Db, event_id: &str, ids: &[String]) -> DbResult<()> {
    let mut tx = db.begin_write().await?;
    sqlx::query("DELETE FROM event_contacts WHERE event_id = ?").bind(event_id).execute(tx.conn()).await?;
    for (position, contact_id) in (0_i64..).zip(ids) {
        sqlx::query("INSERT INTO event_contacts (event_id, contact_id, position) VALUES (?, ?, ?)")
            .bind(event_id)
            .bind(contact_id)
            .bind(position)
            .execute(tx.conn())
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Does a row with this ID exist (of any user)?
pub async fn exists(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE id = ?").bind(id).fetch_one(&mut *c).await?;
    Ok(n > 0)
}
