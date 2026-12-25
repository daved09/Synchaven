//! SQL for accounts: profile, sign-in data, two-factor authentication, session state and the admin overview.

use std::fmt;

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{Access, DbResult, Tx};
use crate::{i18n::Language, models::ViewMode};

#[derive(Clone, FromRow)]
pub struct UserRow {
    pub id: String,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub default_view: ViewMode,
    /// Language of stored texts such as default names and birthday events
    pub language: Language,
    pub created_at: DateTime<Utc>,
    /// May open the admin page (users, settings, backup); initially the first registered account
    pub is_admin: bool,
    /// Disabled: no sign-in, no sync
    pub disabled: bool,
    /// Base32 secret of the authenticator app; `None` = two-factor authentication off
    pub totp_secret: Option<String>,
}

/// Leaves out the secrets (password hash, TOTP secret), e.g. in log output.
impl fmt::Debug for UserRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UserRow")
            .field("id", &self.id)
            .field("email", &self.email)
            .field("name", &self.name)
            .field("password_hash", &"[redacted]")
            .field("default_view", &self.default_view)
            .field("language", &self.language)
            .field("created_at", &self.created_at)
            .field("is_admin", &self.is_admin)
            .field("disabled", &self.disabled)
            .field("totp_secret", &self.totp_secret.as_ref().map(|_| "[redacted]"))
            .finish()
    }
}

/// An account in the admin page, with the number of its entries.
#[derive(FromRow)]
pub struct AdminUserRow {
    pub id: String,
    pub email: String,
    pub name: String,
    pub is_admin: bool,
    pub disabled: bool,
    pub created_at: DateTime<Utc>,
    pub last_login_at: Option<DateTime<Utc>>,
    pub totp_enabled: bool,
    pub calendars: i64,
    pub events: i64,
    pub contacts: i64,
    pub tasks: i64,
    pub devices: i64,
}

const ADMIN_USER_SELECT: &str = "SELECT u.id, u.email, u.name, u.is_admin, u.disabled, u.created_at, u.last_login_at, \
    u.totp_secret IS NOT NULL AS totp_enabled, \
    (SELECT COUNT(*) FROM calendars c WHERE c.user_id = u.id AND c.kind = 'default') AS calendars, \
    (SELECT COUNT(*) FROM events e JOIN calendars c ON c.id = e.calendar_id \
       WHERE c.user_id = u.id AND e.contact_id IS NULL AND e.subscribed = 0) AS events, \
    (SELECT COUNT(*) FROM contacts k JOIN addressbooks a ON a.id = k.addressbook_id WHERE a.user_id = u.id) AS contacts, \
    (SELECT COUNT(*) FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE l.user_id = u.id) AS tasks, \
    (SELECT COUNT(*) FROM push_subscriptions p WHERE p.user_id = u.id) AS devices \
    FROM users u";

/// One account for the admin page; `RowNotFound` if there is none.
pub async fn admin_user(on: impl Into<Access<'_>>, id: &str) -> DbResult<AdminUserRow> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, AdminUserRow>(&format!("{ADMIN_USER_SELECT} WHERE u.id = ?"))
        .bind(id)
        .fetch_one(&mut *c)
        .await?)
}

/// All accounts for the admin page, oldest first.
pub async fn admin_users(on: impl Into<Access<'_>>) -> DbResult<Vec<AdminUserRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, AdminUserRow>(&format!("{ADMIN_USER_SELECT} ORDER BY u.created_at, u.rowid"))
        .fetch_all(&mut *c)
        .await?)
}

/// Number of entries for the admin overview: (accounts, disabled accounts, calendars, events, address books,
/// contacts, tasks, push subscriptions).
pub async fn counts(on: impl Into<Access<'_>>) -> DbResult<(i64, i64, i64, i64, i64, i64, i64, i64)> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT \
           (SELECT COUNT(*) FROM users), \
           (SELECT COUNT(*) FROM users WHERE disabled = 1), \
           (SELECT COUNT(*) FROM calendars WHERE kind = 'default'), \
           (SELECT COUNT(*) FROM events WHERE contact_id IS NULL AND subscribed = 0), \
           (SELECT COUNT(*) FROM addressbooks), \
           (SELECT COUNT(*) FROM contacts), \
           (SELECT COUNT(*) FROM tasks), \
           (SELECT COUNT(*) FROM push_subscriptions)",
    )
    .fetch_one(&mut *c)
    .await?)
}

/// Language saved for a user (for texts that are stored in the database); the default if there is no such user.
pub async fn language(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Language> {
    let mut c = on.into().acquire().await?;
    let lang: Option<Language> =
        sqlx::query_scalar("SELECT language FROM users WHERE id = ?").bind(user_id).fetch_optional(&mut *c).await?;
    Ok(lang.unwrap_or_default())
}

/// The account; `RowNotFound` if it doesn't exist.
pub async fn load(on: impl Into<Access<'_>>, id: &str) -> DbResult<UserRow> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE id = ?").bind(id).fetch_one(&mut *c).await?)
}

pub async fn by_email(on: impl Into<Access<'_>>, email: &str) -> DbResult<Option<UserRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE email = ?").bind(email).fetch_optional(&mut *c).await?)
}

/// Is the (normalized) address used by an account other than `except_id`?
pub async fn email_taken(on: impl Into<Access<'_>>, email: &str, except_id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let taken: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE email = ? AND id <> ?")
        .bind(email)
        .bind(except_id)
        .fetch_optional(&mut *c)
        .await?;
    Ok(taken.is_some())
}

/// Is there any account?
pub async fn any_exists(on: impl Into<Access<'_>>) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let any: Option<(i64,)> = sqlx::query_as("SELECT 1 FROM users LIMIT 1").fetch_optional(&mut *c).await?;
    Ok(any.is_some())
}

/// Is the account an administrator? `RowNotFound` if it doesn't exist.
pub async fn is_admin(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT is_admin FROM users WHERE id = ?").bind(id).fetch_one(&mut *c).await?)
}

/// (disabled, `tokens_valid_after`) of an account; `None` if it doesn't exist.
pub async fn session_state(on: impl Into<Access<'_>>, id: &str) -> DbResult<Option<(bool, Option<i64>)>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT disabled, tokens_valid_after FROM users WHERE id = ?")
        .bind(id)
        .fetch_optional(&mut *c)
        .await?)
}

/// The change counter of the user's data (see the `data_rev` triggers).
pub async fn data_rev(on: impl Into<Access<'_>>, id: &str) -> DbResult<i64> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT data_rev FROM users WHERE id = ?").bind(id).fetch_one(&mut *c).await?)
}

/// The highest change counter of all accounts, 0 without accounts.
pub async fn max_data_rev(tx: &mut Tx) -> DbResult<i64> {
    Ok(sqlx::query_scalar("SELECT COALESCE(MAX(data_rev), 0) FROM users").fetch_one(tx.conn()).await?)
}

/// Raises the change counter of every account by `by`.
pub async fn raise_data_revs(tx: &mut Tx, by: i64) -> DbResult<()> {
    sqlx::query("UPDATE users SET data_rev = data_rev + ?").bind(by).execute(tx.conn()).await?;
    Ok(())
}

/// A new account.
pub struct NewUser<'a> {
    pub id: &'a str,
    pub email: &'a str,
    pub name: &'a str,
    pub password_hash: &'a str,
    /// `None`: administrator only if it is the first account
    pub is_admin: Option<bool>,
    pub language: Language,
}

/// Initial setup: the first account becomes administrator. The check is part of the INSERT itself, so two
/// concurrent registrations don't both become administrator.
pub async fn insert(tx: &mut Tx, user: &NewUser<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO users (id, email, name, password_hash, created_at, updated_at, is_admin, language) \
         VALUES (?, ?, ?, ?, ?, ?, COALESCE(?, NOT EXISTS (SELECT 1 FROM users)), ?)",
    )
    .bind(user.id)
    .bind(user.email)
    .bind(user.name)
    .bind(user.password_hash)
    .bind(now)
    .bind(now)
    .bind(user.is_admin)
    .bind(user.language)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Records the last sign-in.
pub async fn touch_login(on: impl Into<Access<'_>>, id: &str, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE users SET last_login_at = ? WHERE id = ?").bind(now).bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Ends all sessions of the account (tokens issued before `valid_after`, in milliseconds). `false` if the account
/// doesn't exist.
pub async fn sign_out_everywhere(on: impl Into<Access<'_>>, id: &str, valid_after: i64) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("UPDATE users SET tokens_valid_after = ? WHERE id = ?")
        .bind(valid_after)
        .bind(id)
        .execute(&mut *c)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// An administrator's changes to an account.
pub struct AdminChange<'a> {
    pub name: &'a str,
    pub email: &'a str,
    /// `None` keeps the password
    pub password_hash: Option<&'a str>,
    pub is_admin: bool,
    pub disabled: bool,
    /// End the account's sessions (tokens issued before `now_ms`)?
    pub revoke: bool,
    pub now_ms: i64,
}

pub async fn update_by_admin(on: impl Into<Access<'_>>, id: &str, change: &AdminChange<'_>, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE users SET name = ?, email = ?, password_hash = COALESCE(?, password_hash), is_admin = ?, disabled = ?, \
         tokens_valid_after = CASE WHEN ? THEN ? ELSE tokens_valid_after END, updated_at = ? WHERE id = ?",
    )
    .bind(change.name)
    .bind(change.email)
    .bind(change.password_hash)
    .bind(change.is_admin)
    .bind(change.disabled)
    .bind(change.revoke)
    .bind(change.now_ms)
    .bind(now)
    .bind(id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Changes to the own account.
pub struct ProfileChange<'a> {
    pub name: &'a str,
    pub email: &'a str,
    pub password_hash: &'a str,
    pub default_view: ViewMode,
    pub language: Language,
    /// A new password ends all sessions (tokens issued before `now_ms`)
    pub revoke: bool,
    pub now_ms: i64,
}

pub async fn update_profile(tx: &mut Tx, id: &str, change: &ProfileChange<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE users SET name = ?, email = ?, password_hash = ?, default_view = ?, language = ?, updated_at = ?, \
         tokens_valid_after = CASE WHEN ? THEN ? ELSE tokens_valid_after END WHERE id = ?",
    )
    .bind(change.name)
    .bind(change.email)
    .bind(change.password_hash)
    .bind(change.default_view)
    .bind(change.language)
    .bind(now)
    .bind(change.revoke)
    .bind(change.now_ms)
    .bind(id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Deletes an account with all its data (via `ON DELETE CASCADE`); `false` if there was none.
pub async fn delete(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("DELETE FROM users WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(res.rows_affected() > 0)
}

// ---------- Two-factor authentication ----------

/// (`totp_secret`, `totp_recovery_codes`); `RowNotFound` if there is no such account.
pub async fn totp_status(on: impl Into<Access<'_>>, id: &str) -> DbResult<(Option<String>, String)> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT totp_secret, totp_recovery_codes FROM users WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *c)
        .await?)
}

/// (`totp_secret`, `totp_pending_secret`); `RowNotFound` if there is no such account.
pub async fn totp_secrets(on: impl Into<Access<'_>>, id: &str) -> DbResult<(Option<String>, Option<String>)> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT totp_secret, totp_pending_secret FROM users WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *c)
        .await?)
}

pub async fn set_pending_totp_secret(on: impl Into<Access<'_>>, id: &str, stored: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE users SET totp_pending_secret = ? WHERE id = ?").bind(stored).bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Turns two-factor authentication on with the pending secret `pending` (as stored). `false` if the pending
/// secret is another one by now, i.e. a setup started again in between.
pub async fn enable_totp(
    on: impl Into<Access<'_>>,
    id: &str,
    pending: &str,
    step: i64,
    recovery_hashes: &str,
    now: &str,
) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query(
        "UPDATE users SET totp_secret = totp_pending_secret, totp_pending_secret = NULL, totp_last_step = ?, \
         totp_recovery_codes = ?, updated_at = ? WHERE id = ? AND totp_pending_secret = ?",
    )
    .bind(step)
    .bind(recovery_hashes)
    .bind(now)
    .bind(id)
    .bind(pending)
    .execute(&mut *c)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn set_recovery_codes(on: impl Into<Access<'_>>, id: &str, hashes: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE users SET totp_recovery_codes = ? WHERE id = ?").bind(hashes).bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Turns two-factor authentication off without any check.
pub async fn turn_off_totp(on: impl Into<Access<'_>>, id: &str, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE users SET totp_secret = NULL, totp_pending_secret = NULL, totp_last_step = NULL, \
         totp_recovery_codes = '[]', updated_at = ? WHERE id = ?",
    )
    .bind(now)
    .bind(id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// The last time step used for a code; `None` if there was none or no such account.
pub async fn totp_last_step(on: impl Into<Access<'_>>, id: &str) -> DbResult<Option<i64>> {
    let mut c = on.into().acquire().await?;
    let last: Option<(Option<i64>,)> =
        sqlx::query_as("SELECT totp_last_step FROM users WHERE id = ?").bind(id).fetch_optional(&mut *c).await?;
    Ok(last.and_then(|(l,)| l))
}

/// Remembers `step` as used; `false` if a step at least as new was already used (two simultaneous requests can't
/// use the same code).
pub async fn use_totp_step(on: impl Into<Access<'_>>, id: &str, step: i64) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query(
        "UPDATE users SET totp_last_step = ? WHERE id = ? AND (totp_last_step IS NULL OR totp_last_step < ?)",
    )
    .bind(step)
    .bind(id)
    .bind(step)
    .execute(&mut *c)
    .await?;
    Ok(res.rows_affected() == 1)
}

/// The stored recovery codes (JSON); `RowNotFound` if there is no such account.
pub async fn recovery_codes(on: impl Into<Access<'_>>, id: &str) -> DbResult<String> {
    let mut c = on.into().acquire().await?;
    let (stored,): (String,) =
        sqlx::query_as("SELECT totp_recovery_codes FROM users WHERE id = ?").bind(id).fetch_one(&mut *c).await?;
    Ok(stored)
}

/// Replaces the stored recovery codes `old` with `new`; `false` if somebody else changed them in the meantime.
pub async fn replace_recovery_codes(on: impl Into<Access<'_>>, id: &str, old: &str, new: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("UPDATE users SET totp_recovery_codes = ? WHERE id = ? AND totp_recovery_codes = ?")
        .bind(new)
        .bind(id)
        .bind(old)
        .execute(&mut *c)
        .await?;
    Ok(res.rows_affected() == 1)
}

/// (ID, secret, pending secret) of accounts with two-factor secrets that are not encrypted yet.
pub async fn plaintext_totp_secrets(
    on: impl Into<Access<'_>>,
) -> DbResult<Vec<(String, Option<String>, Option<String>)>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT id, totp_secret, totp_pending_secret FROM users \
         WHERE (totp_secret IS NOT NULL AND totp_secret NOT LIKE 'v1:%') \
            OR (totp_pending_secret IS NOT NULL AND totp_pending_secret NOT LIKE 'v1:%')",
    )
    .fetch_all(&mut *c)
    .await?)
}

pub async fn set_totp_secrets(
    on: impl Into<Access<'_>>,
    id: &str,
    secret: Option<&str>,
    pending: Option<&str>,
) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE users SET totp_secret = ?, totp_pending_secret = ? WHERE id = ?")
        .bind(secret)
        .bind(pending)
        .bind(id)
        .execute(&mut *c)
        .await?;
    Ok(())
}
