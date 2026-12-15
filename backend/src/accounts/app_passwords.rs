//! App passwords: long random passwords for sync clients (CardDAV) that work while two-factor authentication is on
//! and can be revoked one by one. Only their SHA-256 is stored ([`totp::hash_code`]).

use chrono::{DateTime, Utc};
use sqlx::SqlitePool;

use super::{load, require_password};
use crate::{
    error::{AppError, AppResult},
    i18n::tr,
    time, totp,
};

/// Most app passwords per account
pub const MAX_PER_ACCOUNT: i64 = 50;

/// Longest name of an app password (in characters); longer ones are cut
const MAX_NAME_CHARS: usize = 100;

#[derive(sqlx::FromRow)]
pub struct AppPasswordRow {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
}

/// A new app password; `password` is shown only this once.
pub struct NewAppPassword {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub password: String,
}

/// The account's app passwords, newest first.
pub async fn list(db: &SqlitePool, user_id: &str) -> AppResult<Vec<AppPasswordRow>> {
    Ok(sqlx::query_as(
        "SELECT id, name, created_at, last_used_at FROM app_passwords WHERE user_id = ? ORDER BY created_at DESC, rowid DESC",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?)
}

/// Creates an app password. Needs the account password.
pub async fn create(db: &SqlitePool, user_id: &str, name: &str, password: Option<&str>) -> AppResult<NewAppPassword> {
    let user = load(db, user_id).await?;
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err(AppError::BadRequest(tr!("auth.app_password_name_empty")));
    }
    require_password(&user, password).await?;
    let count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM app_passwords WHERE user_id = ?").bind(&user.id).fetch_one(db).await?;
    if count >= MAX_PER_ACCOUNT {
        return Err(AppError::BadRequest(tr!("auth.app_password_limit", max = MAX_PER_ACCOUNT)));
    }
    let (password, hash) = totp::generate_app_password();
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::now();
    sqlx::query("INSERT INTO app_passwords (id, user_id, name, password_hash, created_at) VALUES (?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(&user.id)
        .bind(&name)
        .bind(&hash)
        .bind(time::to_db(now))
        .execute(db)
        .await?;
    tracing::info!("Account {}: app password {id} created", user.id);
    Ok(NewAppPassword { id, name, created_at: now, password })
}

/// Revokes one app password: clients using it can no longer sign in.
pub async fn delete(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM app_passwords WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .execute(db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    tracing::info!("Account {user_id}: app password {id} revoked");
    Ok(())
}

/// Deletes all app passwords of an account – on a new password, so sync clients signed in with one lose access too.
pub async fn revoke_all<'e, E>(db: E, user_id: &str) -> AppResult<u64>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let res = sqlx::query("DELETE FROM app_passwords WHERE user_id = ?").bind(user_id).execute(db).await?;
    Ok(res.rows_affected())
}

/// ID of the account's app password `password`, if it is one; records its use (at most once per hour).
pub async fn check(db: &SqlitePool, user_id: &str, password: &str) -> AppResult<Option<String>> {
    let hash = totp::hash_code(password);
    let id: Option<String> = sqlx::query_scalar("SELECT id FROM app_passwords WHERE user_id = ? AND password_hash = ?")
        .bind(user_id)
        .bind(&hash)
        .fetch_optional(db)
        .await?;
    let Some(id) = id else { return Ok(None) };
    let now = time::now();
    sqlx::query(
        "UPDATE app_passwords SET last_used_at = ? WHERE id = ? AND (last_used_at IS NULL OR last_used_at < ?)",
    )
    .bind(time::to_db(now))
    .bind(&id)
    .bind(time::to_db(now - chrono::Duration::hours(1)))
    .execute(db)
    .await?;
    Ok(Some(id))
}
