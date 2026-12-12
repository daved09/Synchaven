//! Accounts: rules for email addresses and passwords, registration and sign-in, the own profile, checking a user's
//! identity again and ending an account's access. Shared by the self-service endpoints (`/auth/...`) and the admin
//! page.
//!
//! - [`sign_in`]: registration and sign-in
//! - [`profile`]: changes to the own account
//! - [`two_factor`]: setting up and turning off two-factor authentication
//! - [`app_passwords`]: passwords for sync clients
//! - [`admin`]: changes to other accounts by an administrator

pub mod admin;
pub mod app_passwords;
mod profile;
mod sign_in;
pub mod two_factor;

pub use profile::{update_profile, ProfileUpdate};
pub use sign_in::{register, registration_open, sign_in, touch_login, Registration};

use sqlx::SqlitePool;

use crate::models::UserRow;
use synchaven_core::{
    auth,
    crypto::SecretBox,
    error::{AppError, AppResult},
    i18n::{tr, tr_in, Lang},
    time, totp,
};

/// Longest display name of an account (in characters)
pub const MAX_NAME_CHARS: usize = 100;

pub fn normalize_email(email: &str) -> AppResult<String> {
    let email = email.trim().to_lowercase();
    let valid = email.len() <= 254
        && email.split_once('@').is_some_and(|(l, d)| !l.is_empty() && d.contains('.') && !d.starts_with('.'));
    if !valid {
        return Err(AppError::BadRequest(tr!("auth.invalid_email")));
    }
    Ok(email)
}

pub fn check_password(pw: &str) -> AppResult<()> {
    if pw.chars().count() < 8 {
        return Err(AppError::BadRequest(tr!("auth.password_too_short")));
    }
    if pw.len() > 1024 {
        return Err(AppError::BadRequest(tr!("auth.password_too_long")));
    }
    Ok(())
}

/// Argon2 hash of a password, computed in the blocking pool: it is deliberately compute-intensive.
pub async fn hash_password(password: &str) -> AppResult<String> {
    let password = password.to_string();
    tokio::task::spawn_blocking(move || auth::hash_password(&password)).await.map_err(anyhow::Error::from)?
}

/// Checks a password against a stored hash in the blocking pool; `false` also if the check could not run.
pub async fn verify_password(password: &str, hash: &str) -> bool {
    let (password, hash) = (password.to_string(), hash.to_string());
    tokio::task::spawn_blocking(move || auth::verify_password(&password, &hash)).await.unwrap_or(false)
}

/// The account; [`AppError::NotFound`] if it doesn't exist.
pub async fn load(db: &SqlitePool, id: &str) -> AppResult<UserRow> {
    Ok(sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE id = ?").bind(id).fetch_one(db).await?)
}

/// Is the (normalized) address used by an account other than `except_id`?
pub async fn email_taken(db: &SqlitePool, email: &str, except_id: &str) -> AppResult<bool> {
    let taken: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE email = ? AND id <> ?")
        .bind(email)
        .bind(except_id)
        .fetch_optional(db)
        .await?;
    Ok(taken.is_some())
}

/// Creates an account with its initial data – a calendar, a task list, an address book and the birthday
/// calendar, named in `lang` – and returns its ID.
/// `is_admin = None`: it only becomes administrator if it is the first account (initial setup).
pub async fn create(
    db: &SqlitePool,
    email: &str,
    name: &str,
    password: &str,
    is_admin: Option<bool>,
    lang: Lang,
) -> AppResult<String> {
    let email = normalize_email(email)?;
    check_password(password)?;
    let name = match name.trim() {
        "" => email.split('@').next().unwrap_or("").to_string(),
        n => n.chars().take(MAX_NAME_CHARS).collect(),
    };
    if email_taken(db, &email, "").await? {
        return Err(AppError::Conflict(tr!("auth.email_taken")));
    }

    let hash = hash_password(password).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    let mut tx = synchaven_core::db::begin_write(db).await?;
    // Initial setup: the first account becomes administrator. The check is part of the INSERT itself,
    // so two concurrent registrations don't both become administrator.
    sqlx::query(
        "INSERT INTO users (id, email, name, password_hash, created_at, updated_at, is_admin, language) \
         VALUES (?, ?, ?, ?, ?, ?, COALESCE(?, NOT EXISTS (SELECT 1 FROM users)), ?)",
    )
    .bind(&id)
    .bind(&email)
    .bind(&name)
    .bind(&hash)
    .bind(&now)
    .bind(&now)
    .bind(is_admin)
    .bind(lang.code())
    .execute(&mut *tx)
    .await?;
    // Every new user gets a default calendar.
    sqlx::query(
        "INSERT INTO calendars (id, user_id, name, color, description, visible, created_at, updated_at) \
         VALUES (?, ?, ?, '#6750A4', '', 1, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&id)
    .bind(tr_in!(lang, "calendar.default_name"))
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;
    crate::tasks::ensure_list(&mut tx, &id).await?;
    crate::birthdays::ensure_calendar(&mut tx, &id, lang).await?;
    tx.commit().await?;
    crate::contacts::ensure_default_book(db, &id).await?;
    Ok(id)
}

// ---------- Confirming the identity ----------

/// Checks the account password again – changes to the sign-in need it, not only the session.
pub async fn require_password(user: &UserRow, password: Option<&str>) -> AppResult<()> {
    if !verify_password(password.unwrap_or(""), &user.password_hash).await {
        tracing::warn!("Account {}: rejected security change with wrong password", user.id);
        return Err(AppError::Unauthorized(tr!("auth.current_password_wrong")));
    }
    Ok(())
}

/// Password and – with two-factor authentication on – a code of the second factor
pub async fn require_password_and_code(
    db: &SqlitePool,
    secrets: &SecretBox,
    user: &UserRow,
    password: Option<&str>,
    code: Option<&str>,
) -> AppResult<()> {
    require_password(user, password).await?;
    if let Some(secret) = &user.totp_secret {
        let code = code.map(str::trim).filter(|c| !c.is_empty());
        let Some(code) = code else { return Err(AppError::TotpRequired(tr!("auth.totp_required"))) };
        totp::verify_second_factor(db, secrets, &user.id, secret, code).await?;
    }
    Ok(())
}

// ---------- Ending access ----------

/// Removes all push subscriptions of an account, so its browsers stop receiving reminders (event and task titles).
/// Called whenever its sessions end – password change, password reset, "sign out everywhere", disabling: a browser
/// that is still signed in subscribes again on its next start (`refreshPush` in the web UI), a revoked one cannot.
pub async fn remove_push_subscriptions<'e, E>(db: E, user_id: &str) -> AppResult<u64>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    let res = sqlx::query("DELETE FROM push_subscriptions WHERE user_id = ?").bind(user_id).execute(db).await?;
    Ok(res.rows_affected())
}
