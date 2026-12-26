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

pub use profile::{ProfileUpdate, update_profile};
pub use sign_in::{Registration, register, registration_open, sign_in, touch_login};

use std::sync::LazyLock;

use tokio::sync::Semaphore;

use crate::{
    AppState, auth,
    db::{
        self, Access, Db,
        users::{NewUser, UserRow},
    },
    error::{AppError, AppResult},
    i18n::{Language, tr, tr_in},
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

/// Limits parallel Argon2 runs (~19 MiB each): without it, floods of sign-ins exhaust memory.
static ARGON2_SLOTS: LazyLock<Semaphore> =
    LazyLock::new(|| Semaphore::new(std::thread::available_parallelism().map_or(4, usize::from)));

/// Hash that is checked when an account doesn't exist, so the answer takes as long as for a known one.
/// Of a random password per process, so no fixed value can ever match it.
static DUMMY_HASH: LazyLock<String> =
    LazyLock::new(|| auth::hash_password(&uuid::Uuid::new_v4().to_string()).expect("hashing a random string works"));

/// Argon2 hash of a password, computed in the blocking pool: it is deliberately compute-intensive.
pub async fn hash_password(password: &str) -> AppResult<String> {
    let password = password.to_string();
    let _slot = ARGON2_SLOTS.acquire().await.map_err(anyhow::Error::from)?;
    tokio::task::spawn_blocking(move || auth::hash_password(&password)).await.map_err(anyhow::Error::from)?
}

/// Checks a password against a stored hash in the blocking pool; `false` also if the check could not run.
pub async fn verify_password(password: &str, hash: &str) -> bool {
    let (password, hash) = (password.to_string(), hash.to_string());
    let Ok(_slot) = ARGON2_SLOTS.acquire().await else { return false };
    tokio::task::spawn_blocking(move || auth::verify_password(&password, &hash)).await.unwrap_or(false)
}

/// Spends the time of a password check for an account that doesn't exist (always `false`).
pub async fn verify_unknown_account(password: &str) {
    verify_password(password, &DUMMY_HASH).await;
}

/// The account; [`AppError::NotFound`] if it doesn't exist.
pub async fn load(db: &Db, id: &str) -> AppResult<UserRow> {
    Ok(db::users::load(db, id).await?)
}

/// Is the (normalized) address used by an account other than `except_id`?
pub async fn email_taken(db: &Db, email: &str, except_id: &str) -> AppResult<bool> {
    Ok(db::users::email_taken(db, email, except_id).await?)
}

/// Creates an account with its initial data – a calendar, a task list, an address book and the birthday
/// calendar, named in `lang` – and returns its ID.
/// `is_admin = None`: it only becomes administrator if it is the first account (initial setup).
pub async fn create(
    db: &Db,
    email: &str,
    name: &str,
    password: &str,
    is_admin: Option<bool>,
    lang: Language,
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
    let mut tx = db.begin_write().await?;
    let user = NewUser { id: &id, email: &email, name: &name, password_hash: &hash, is_admin, language: lang };
    db::users::insert(&mut tx, &user, &now).await?;
    // Every new user gets a default calendar.
    db::calendars::insert_default(
        &mut tx,
        &uuid::Uuid::new_v4().to_string(),
        &id,
        &tr_in!(lang, "calendar.default_name"),
        &now,
    )
    .await?;
    crate::tasks::ensure_list(&mut tx, &id).await?;
    crate::birthdays::ensure_calendar(&mut tx, &id, lang).await?;
    tx.commit().await?;
    crate::contacts::ensure_default_book(db, &id).await?;
    Ok(id)
}

// ---------- Confirming the identity ----------

/// Checks the account password again – changes to the sign-in need it, not only the session. Throttled, so a stolen
/// session can't be used to guess the password.
pub async fn require_password(state: &AppState, user: &UserRow, password: Option<&str>) -> AppResult<()> {
    if let Err(wait) = state.login_throttle.try_attempt(&user.id) {
        tracing::warn!("Account {}: security change refused, too many wrong passwords", user.id);
        return Err(AppError::TooManyRequests(tr!("auth.too_many_attempts", minutes = crate::throttle::minutes(wait))));
    }
    if !verify_password(password.unwrap_or(""), &user.password_hash).await {
        tracing::warn!("Account {}: rejected security change with wrong password", user.id);
        return Err(AppError::Unauthorized(tr!("auth.current_password_wrong")));
    }
    state.login_throttle.success(&user.id);
    Ok(())
}

/// Password and – with two-factor authentication on – a code of the second factor
pub async fn require_password_and_code(
    state: &AppState,
    user: &UserRow,
    password: Option<&str>,
    code: Option<&str>,
) -> AppResult<()> {
    require_password(state, user, password).await?;
    if let Some(secret) = &user.totp_secret {
        let code = code.map(str::trim).filter(|c| !c.is_empty());
        let Some(code) = code else { return Err(AppError::TotpRequired(tr!("auth.totp_required"))) };
        totp::verify_second_factor(state, &user.id, secret, code).await?;
    }
    Ok(())
}

// ---------- Ending access ----------

/// Removes all push subscriptions of an account, so its browsers stop receiving reminders (event and task titles).
/// Called whenever its sessions end – password change, password reset, "sign out everywhere", disabling: a browser
/// that is still signed in subscribes again on its next start (`refreshPush` in the web UI), a revoked one cannot.
pub async fn remove_push_subscriptions(on: impl Into<Access<'_>>, user_id: &str) -> AppResult<u64> {
    Ok(db::push::delete_all_of_user(on, user_id).await?)
}
