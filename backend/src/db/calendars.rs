//! SQL for calendars.

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{Access, DbError, DbResult};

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

/// A calendar of a user, `None` if it is not theirs.
pub async fn owned(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<CalendarRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, CalendarRow>("SELECT * FROM calendars WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or_else(DbError::not_found)
}

pub async fn of_user(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<CalendarRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, CalendarRow>("SELECT * FROM calendars WHERE user_id = ? ORDER BY created_at, name")
        .bind(user_id)
        .fetch_all(&mut *c)
        .await?)
}

/// The user's calendars in no particular order (for the reminder service).
pub async fn all_of_user(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<CalendarRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, CalendarRow>("SELECT * FROM calendars WHERE user_id = ?")
        .bind(user_id)
        .fetch_all(&mut *c)
        .await?)
}

/// A new calendar (kind `default`) with all values decided.
pub struct NewCalendar<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub name: &'a str,
    pub color: &'a str,
    pub description: &'a str,
    pub visible: bool,
    pub default_reminders: &'a str,
    pub default_all_day_reminders: &'a str,
}

pub async fn insert(on: impl Into<Access<'_>>, c: &NewCalendar<'_>, now: &str) -> DbResult<()> {
    let mut conn = on.into().acquire().await?;
    sqlx::query("INSERT INTO calendars (id, user_id, name, color, description, visible, default_reminders, default_all_day_reminders, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(c.id)
        .bind(c.user_id)
        .bind(c.name)
        .bind(c.color)
        .bind(c.description)
        .bind(c.visible)
        .bind(c.default_reminders)
        .bind(c.default_all_day_reminders)
        .bind(now)
        .bind(now)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// A new subscribed calendar (kind `subscription`), synced just now.
pub struct NewSubscription<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub name: &'a str,
    pub color: &'a str,
    pub description: &'a str,
    pub visible: bool,
    pub kind: &'a str,
    pub default_reminders: &'a str,
    pub default_all_day_reminders: &'a str,
    pub source_url: &'a str,
}

pub async fn insert_subscription(on: impl Into<Access<'_>>, c: &NewSubscription<'_>, now: &str) -> DbResult<()> {
    let mut conn = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO calendars (id, user_id, name, color, description, visible, kind, default_reminders,
         default_all_day_reminders, source_url, synced_at, sync_attempted_at, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(c.id)
    .bind(c.user_id)
    .bind(c.name)
    .bind(c.color)
    .bind(c.description)
    .bind(c.visible)
    .bind(c.kind)
    .bind(c.default_reminders)
    .bind(c.default_all_day_reminders)
    .bind(c.source_url)
    .bind(now)
    .bind(now)
    .bind(now)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Changes the settings of a calendar.
pub async fn update(on: impl Into<Access<'_>>, row: &CalendarRow, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE calendars SET name = ?, color = ?, description = ?, visible = ?, default_reminders = ?,
         default_all_day_reminders = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&row.name)
    .bind(&row.color)
    .bind(&row.description)
    .bind(row.visible)
    .bind(&row.default_reminders)
    .bind(&row.default_all_day_reminders)
    .bind(now)
    .bind(&row.id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// A subscription's new address, freshly synced.
pub async fn set_source(on: impl Into<Access<'_>>, id: &str, url: &str, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE calendars SET source_url = ?, synced_at = ?, sync_attempted_at = ?, sync_error = NULL WHERE id = ?",
    )
    .bind(url)
    .bind(now)
    .bind(now)
    .bind(id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Events are deleted along with it via ON DELETE CASCADE.
pub async fn delete(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM calendars WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Every new user gets a default calendar.
pub async fn insert_default(on: impl Into<Access<'_>>, id: &str, user_id: &str, name: &str, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO calendars (id, user_id, name, color, description, visible, created_at, updated_at) \
         VALUES (?, ?, ?, '#6750A4', '', 1, ?, ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(now)
    .bind(now)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Returns the ID of the user's calendar of this `kind` and creates it if needed (`ON CONFLICT DO NOTHING`: at
/// most one calendar per kind of automatic calendar).
pub async fn ensure_automatic(
    on: impl Into<Access<'_>>,
    user_id: &str,
    kind: &str,
    name: &str,
    color: &str,
    description: &str,
) -> DbResult<String> {
    let mut c = on.into().acquire().await?;
    let now = crate::time::to_db(crate::time::now());
    sqlx::query(
        "INSERT INTO calendars (id, user_id, name, color, description, visible, kind, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 1, ?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(name)
    .bind(color)
    .bind(description)
    .bind(kind)
    .bind(&now)
    .bind(&now)
    .execute(&mut *c)
    .await?;
    let (id,): (String,) = sqlx::query_as("SELECT id FROM calendars WHERE user_id = ? AND kind = ?")
        .bind(user_id)
        .bind(kind)
        .fetch_one(&mut *c)
        .await?;
    Ok(id)
}
