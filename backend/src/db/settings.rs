//! SQL for the admin settings (`settings`) and the server's own state (`server_state`).

use super::{Access, Db, DbResult};

/// All stored settings as (key, value).
pub async fn all(on: impl Into<Access<'_>>) -> DbResult<Vec<(String, String)>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT key, value FROM settings").fetch_all(&mut *c).await?)
}

/// Stores the given (key, value) pairs in one transaction.
pub async fn store(db: &Db, values: &[(&str, String)]) -> DbResult<()> {
    let mut tx = db.begin_write().await?;
    let upsert =
        "INSERT INTO settings (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value";
    for (key, value) in values {
        sqlx::query(upsert).bind(key).bind(value).execute(tx.conn()).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// A value of the server's own state.
pub async fn server_state(on: impl Into<Access<'_>>, key: &str) -> DbResult<Option<String>> {
    let mut c = on.into().acquire().await?;
    let saved: Option<(String,)> =
        sqlx::query_as("SELECT value FROM server_state WHERE key = ?").bind(key).fetch_optional(&mut *c).await?;
    Ok(saved.map(|(v,)| v))
}

pub async fn set_server_state(on: impl Into<Access<'_>>, key: &str, value: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO server_state (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(&mut *c)
    .await?;
    Ok(())
}
