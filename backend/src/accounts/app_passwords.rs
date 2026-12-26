//! App passwords: long random passwords for sync clients (CardDAV) that work while two-factor authentication is on
//! and can be revoked one by one. Only their SHA-256 is stored ([`totp::hash_code`]).

use chrono::{DateTime, Utc};

use super::{load, require_password};
use crate::{
    AppState,
    db::{self, Access, Db},
    error::{AppError, AppResult},
    i18n::tr,
    time, totp,
};

/// Most app passwords per account
pub const MAX_PER_ACCOUNT: i64 = 50;

/// Longest name of an app password (in characters); longer ones are cut
const MAX_NAME_CHARS: usize = 100;

pub use crate::db::app_passwords::AppPasswordRow;

/// A new app password; `password` is shown only this once.
pub struct NewAppPassword {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub password: String,
}

/// The account's app passwords, newest first.
pub async fn list(db: &Db, user_id: &str) -> AppResult<Vec<AppPasswordRow>> {
    Ok(db::app_passwords::list(db, user_id).await?)
}

/// Creates an app password. Needs the account password.
pub async fn create(state: &AppState, user_id: &str, name: &str, password: Option<&str>) -> AppResult<NewAppPassword> {
    let db = &state.db;
    let user = load(db, user_id).await?;
    let name: String = name.trim().chars().take(MAX_NAME_CHARS).collect();
    if name.is_empty() {
        return Err(AppError::BadRequest(tr!("auth.app_password_name_empty")));
    }
    require_password(state, &user, password).await?;
    let count = db::app_passwords::count(db, &user.id).await?;
    if count >= MAX_PER_ACCOUNT {
        return Err(AppError::BadRequest(tr!("auth.app_password_limit", max = MAX_PER_ACCOUNT)));
    }
    let (password, hash) = totp::generate_app_password();
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::now();
    db::app_passwords::insert(db, &id, &user.id, &name, &hash, &time::to_db(now)).await?;
    tracing::info!("Account {}: app password {id} created", user.id);
    Ok(NewAppPassword { id, name, created_at: now, password })
}

/// Revokes one app password: clients using it can no longer sign in.
pub async fn delete(db: &Db, user_id: &str, id: &str) -> AppResult<()> {
    if !db::app_passwords::delete(db, user_id, id).await? {
        return Err(AppError::NotFound);
    }
    tracing::info!("Account {user_id}: app password {id} revoked");
    Ok(())
}

/// Deletes all app passwords of an account – on a new password, so sync clients signed in with one lose access too.
pub async fn revoke_all(on: impl Into<Access<'_>>, user_id: &str) -> AppResult<u64> {
    Ok(db::app_passwords::revoke_all(on, user_id).await?)
}

/// ID of the account's app password `password`, if it is one; records its use (at most once per hour).
pub async fn check(db: &Db, user_id: &str, password: &str) -> AppResult<Option<String>> {
    let hash = totp::hash_code(password);
    let id = db::app_passwords::find_by_hash(db, user_id, &hash).await?;
    let Some(id) = id else { return Ok(None) };
    let now = time::now();
    db::app_passwords::touch(db, &id, &time::to_db(now), &time::to_db(now - chrono::Duration::hours(1))).await?;
    Ok(Some(id))
}
