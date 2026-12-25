//! SQL for Web Push subscriptions.

use sqlx::FromRow;

use super::{Access, DbResult};
use crate::i18n::Language;

/// A subscription as the reminder service needs it.
#[derive(Clone, FromRow)]
pub struct SubRow {
    pub id: String,
    pub user_id: String,
    pub endpoint: String,
    pub p256dh: String,
    pub auth: String,
    pub timezone: String,
    pub language: Language,
}

/// A browser's subscription.
pub struct NewSubscription<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub endpoint: &'a str,
    pub p256dh: &'a str,
    pub auth: &'a str,
    pub timezone: &'a str,
    pub user_agent: &'a str,
}

/// A browser can switch users: the endpoint always belongs to the one who subscribed last.
pub async fn upsert(on: impl Into<Access<'_>>, s: &NewSubscription<'_>, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO push_subscriptions (id, user_id, endpoint, p256dh, auth, timezone, user_agent, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(endpoint) DO UPDATE SET user_id = excluded.user_id, p256dh = excluded.p256dh,
            auth = excluded.auth, timezone = excluded.timezone, user_agent = excluded.user_agent,
            updated_at = excluded.updated_at",
    )
    .bind(s.id)
    .bind(s.user_id)
    .bind(s.endpoint)
    .bind(s.p256dh)
    .bind(s.auth)
    .bind(s.timezone)
    .bind(s.user_agent)
    .bind(now)
    .bind(now)
    .execute(&mut *c)
    .await?;
    Ok(())
}

pub async fn delete_by_endpoint(on: impl Into<Access<'_>>, user_id: &str, endpoint: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = ? AND user_id = ?")
        .bind(endpoint)
        .bind(user_id)
        .execute(&mut *c)
        .await?;
    Ok(())
}

pub async fn delete(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM push_subscriptions WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Removes all push subscriptions of a user; returns their number.
pub async fn delete_all_of_user(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<u64> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("DELETE FROM push_subscriptions WHERE user_id = ?").bind(user_id).execute(&mut *c).await?;
    Ok(res.rows_affected())
}

/// (ID, endpoint, p256dh, auth) of the user's subscriptions
pub async fn of_user(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<(String, String, String, String)>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT id, endpoint, p256dh, auth FROM push_subscriptions WHERE user_id = ?")
        .bind(user_id)
        .fetch_all(&mut *c)
        .await?)
}

/// Subscriptions of enabled accounts. Disabled accounts get no reminders (their subscriptions are removed when
/// disabling; this also covers older data).
pub async fn of_active_users(on: impl Into<Access<'_>>) -> DbResult<Vec<SubRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT s.id, s.user_id, s.endpoint, s.p256dh, s.auth, s.timezone, u.language FROM push_subscriptions s \
         JOIN users u ON u.id = s.user_id WHERE u.disabled = 0",
    )
    .fetch_all(&mut *c)
    .await?)
}
