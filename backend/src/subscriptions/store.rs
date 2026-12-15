//! SQL for subscribed calendars: their events and their sync status.

use std::collections::HashMap;

use sqlx::{SqliteConnection, SqlitePool};

use super::{KIND, REFRESH_EVERY, RETRY_AFTER};
use crate::{error::AppResult, events::EventData, i18n::Language, models::EventRow, time};

/// Replaces the calendar's events with those of the file; unchanged events are not touched.
/// Returns (added or changed, removed).
pub async fn apply(
    conn: &mut SqliteConnection,
    calendar_id: &str,
    events: &[(String, EventData)],
) -> AppResult<(usize, usize)> {
    let existing: Vec<EventRow> =
        sqlx::query_as("SELECT * FROM events WHERE calendar_id = ?").bind(calendar_id).fetch_all(&mut *conn).await?;
    let mut by_uid: HashMap<&str, &EventRow> = existing.iter().map(|e| (e.uid.as_str(), e)).collect();
    let now = time::to_db(time::now());
    let mut changed = 0;
    for (uid, d) in events {
        let exdates = d.exdates_json();
        let (start, end) = (time::to_db(d.start), time::to_db(d.end));
        match by_uid.remove(uid.as_str()) {
            Some(ev)
                if ev.title == d.title
                    && ev.description == d.description
                    && ev.location == d.location
                    && time::to_db(ev.start_at) == start
                    && time::to_db(ev.end_at) == end
                    && ev.all_day == d.all_day
                    && ev.timezone == d.timezone
                    && ev.rrule == d.rrule
                    && ev.exdates == exdates
                    && ev.subscribed => {}
            Some(ev) => {
                sqlx::query(
                    "UPDATE events SET title = ?, description = ?, location = ?, start_at = ?, end_at = ?, all_day = ?,
                     timezone = ?, rrule = ?, exdates = ?, reminders = NULL, subscribed = 1, updated_at = ? WHERE id = ?",
                )
                .bind(&d.title)
                .bind(&d.description)
                .bind(&d.location)
                .bind(&start)
                .bind(&end)
                .bind(d.all_day)
                .bind(&d.timezone)
                .bind(&d.rrule)
                .bind(&exdates)
                .bind(&now)
                .bind(&ev.id)
                .execute(&mut *conn)
                .await?;
                changed += 1;
            }
            None => {
                sqlx::query(
                    "INSERT INTO events (id, calendar_id, uid, title, description, location, start_at, end_at, all_day,
                     timezone, rrule, exdates, subscribed, created_at, updated_at)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?)",
                )
                .bind(uuid::Uuid::new_v4().to_string())
                .bind(calendar_id)
                .bind(uid)
                .bind(&d.title)
                .bind(&d.description)
                .bind(&d.location)
                .bind(&start)
                .bind(&end)
                .bind(d.all_day)
                .bind(&d.timezone)
                .bind(&d.rrule)
                .bind(&exdates)
                .bind(&now)
                .bind(&now)
                .execute(&mut *conn)
                .await?;
                changed += 1;
            }
        }
    }
    let removed = by_uid.len();
    for ev in by_uid.into_values() {
        sqlx::query("DELETE FROM events WHERE id = ?").bind(&ev.id).execute(&mut *conn).await?;
    }
    Ok((changed, removed))
}

/// The address of a subscribed calendar; `None` if the calendar is gone or not a subscription.
pub(super) async fn source_url(db: &SqlitePool, calendar_id: &str) -> AppResult<Option<String>> {
    let row: Option<Option<String>> = sqlx::query_scalar("SELECT source_url FROM calendars WHERE id = ? AND kind = ?")
        .bind(calendar_id)
        .bind(KIND)
        .fetch_optional(db)
        .await?;
    Ok(row.flatten())
}

pub(super) async fn mark_synced(conn: &mut SqliteConnection, calendar_id: &str, now: &str) -> AppResult<()> {
    sqlx::query("UPDATE calendars SET synced_at = ?, sync_attempted_at = ?, sync_error = NULL WHERE id = ?")
        .bind(now)
        .bind(now)
        .bind(calendar_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Records a failed attempt; the calendar keeps its previous events.
pub(super) async fn mark_failed(
    conn: &mut SqliteConnection,
    calendar_id: &str,
    now: &str,
    error: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE calendars SET sync_attempted_at = ?, sync_error = ? WHERE id = ?")
        .bind(now)
        .bind(error)
        .bind(calendar_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Subscriptions of active accounts that are due for a refresh, longest waiting first, with their owner's language.
pub(super) async fn due(db: &SqlitePool) -> AppResult<Vec<(String, Language)>> {
    let now = time::now();
    Ok(sqlx::query_as(
        "SELECT c.id, u.language FROM calendars c JOIN users u ON u.id = c.user_id
         WHERE c.kind = ? AND u.disabled = 0 AND (c.sync_attempted_at IS NULL
            OR (c.sync_error IS NULL AND c.sync_attempted_at <= ?)
            OR (c.sync_error IS NOT NULL AND c.sync_attempted_at <= ?))
         ORDER BY c.sync_attempted_at",
    )
    .bind(KIND)
    .bind(time::to_db(now - REFRESH_EVERY))
    .bind(time::to_db(now - RETRY_AFTER))
    .fetch_all(db)
    .await?)
}
