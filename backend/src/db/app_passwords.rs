//! SQL for app passwords (only their hashes are stored).

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{Access, DbResult};

#[derive(FromRow)]
pub struct AppPasswordRow {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// The account's app passwords, newest first.
pub async fn list(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<AppPasswordRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT id, name, created_at, last_used_at FROM app_passwords WHERE user_id = ? ORDER BY created_at DESC, rowid DESC",
    )
    .bind(user_id)
    .fetch_all(&mut *c)
    .await?)
}

pub async fn count(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<i64> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM app_passwords WHERE user_id = ?")
        .bind(user_id)
        .fetch_one(&mut *c)
        .await?)
}

pub async fn insert(
    on: impl Into<Access<'_>>,
    id: &str,
    user_id: &str,
    name: &str,
    password_hash: &str,
    created_at: &str,
) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("INSERT INTO app_passwords (id, user_id, name, password_hash, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(id)
        .bind(user_id)
        .bind(name)
        .bind(password_hash)
        .bind(created_at)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// Deletes one app password; `false` if there was none.
pub async fn delete(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("DELETE FROM app_passwords WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(&mut *c)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Deletes all app passwords of an account; returns their number.
pub async fn revoke_all(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<u64> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("DELETE FROM app_passwords WHERE user_id = ?").bind(user_id).execute(&mut *c).await?;
    Ok(res.rows_affected())
}

/// ID of the account's app password with this hash.
pub async fn find_by_hash(on: impl Into<Access<'_>>, user_id: &str, hash: &str) -> DbResult<Option<String>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT id FROM app_passwords WHERE user_id = ? AND password_hash = ?")
        .bind(user_id)
        .bind(hash)
        .fetch_optional(&mut *c)
        .await?)
}

/// Records a use, unless the last one is newer than `not_after`.
pub async fn touch(on: impl Into<Access<'_>>, id: &str, now: &str, not_after: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE app_passwords SET last_used_at = ? WHERE id = ? AND (last_used_at IS NULL OR last_used_at < ?)",
    )
    .bind(now)
    .bind(id)
    .bind(not_after)
    .execute(&mut *c)
    .await?;
    Ok(())
}
