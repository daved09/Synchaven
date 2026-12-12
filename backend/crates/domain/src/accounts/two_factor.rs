//! Two-factor authentication of an account: setting it up, confirming it, new recovery codes, turning it off.
//! The codes themselves are computed and checked in [`synchaven_core::totp`].

use sqlx::SqlitePool;

use super::{load, require_password, require_password_and_code};
use synchaven_core::{
    crypto::SecretBox,
    error::{AppError, AppResult},
    i18n::tr,
    time, totp,
};

/// Is two-factor authentication on, and how many recovery codes are left (0 while it is off)?
pub async fn status(db: &SqlitePool, user_id: &str) -> AppResult<(bool, usize)> {
    let (secret, codes): (Option<String>, String) =
        sqlx::query_as("SELECT totp_secret, totp_recovery_codes FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_one(db)
            .await?;
    let enabled = secret.is_some();
    Ok((enabled, if enabled { totp::recovery_codes_left(&codes) } else { 0 }))
}

/// A new secret waiting for its first code
pub struct Setup {
    /// Base32 secret for entering it by hand
    pub secret: String,
    /// `otpauth://` link for the authenticator app
    pub otpauth_uri: String,
    /// QR code of `otpauth_uri` as SVG
    pub qr_svg: String,
}

/// Starts the setup with a new secret (stored encrypted as pending). Two-factor authentication is only on after
/// [`enable`] confirmed a code of it. Needs the account password.
pub async fn start_setup(
    db: &SqlitePool,
    secrets: &SecretBox,
    user_id: &str,
    password: Option<&str>,
) -> AppResult<Setup> {
    let user = load(db, user_id).await?;
    if user.totp_secret.is_some() {
        return Err(AppError::Conflict(tr!("auth.totp_already_enabled")));
    }
    require_password(&user, password).await?;
    let secret = totp::generate_secret();
    sqlx::query("UPDATE users SET totp_pending_secret = ? WHERE id = ?")
        .bind(secrets.encrypt(&user.id, &secret))
        .bind(&user.id)
        .execute(db)
        .await?;
    let otpauth_uri = totp::otpauth_uri(&secret, &user.email);
    let qr_svg = totp::qr_svg(&otpauth_uri)?;
    Ok(Setup { secret, otpauth_uri, qr_svg })
}

/// Confirms the setup with a code of the app and turns two-factor authentication on. Returns the recovery codes,
/// which are shown only this once.
pub async fn enable(db: &SqlitePool, secrets: &SecretBox, user_id: &str, code: &str) -> AppResult<Vec<String>> {
    let (active, pending): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT totp_secret, totp_pending_secret FROM users WHERE id = ?")
            .bind(user_id)
            .fetch_one(db)
            .await?;
    if active.is_some() {
        return Err(AppError::Conflict(tr!("auth.totp_already_enabled")));
    }
    let Some(stored) = pending else { return Err(AppError::BadRequest(tr!("auth.totp_no_setup"))) };
    let secret = secrets.decrypt(user_id, &stored)?;
    let Some(step) = totp::matching_step(&secret, code, totp::current_step(), None) else {
        return Err(AppError::TotpInvalid(tr!("auth.totp_invalid")));
    };
    let (codes, hashes) = totp::generate_recovery_codes();
    // The condition on the pending secret makes sure a setup started again in between is not enabled by this code
    let res = sqlx::query(
        "UPDATE users SET totp_secret = totp_pending_secret, totp_pending_secret = NULL, totp_last_step = ?, \
         totp_recovery_codes = ?, updated_at = ? WHERE id = ? AND totp_pending_secret = ?",
    )
    .bind(step)
    .bind(&hashes)
    .bind(time::to_db(time::now()))
    .bind(user_id)
    .bind(&stored)
    .execute(db)
    .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::BadRequest(tr!("auth.totp_no_setup")));
    }
    tracing::info!("Account {user_id}: two-factor authentication enabled");
    Ok(codes)
}

/// New recovery codes; the old ones become invalid. Needs the password and a code (or a recovery code).
pub async fn regenerate_recovery_codes(
    db: &SqlitePool,
    secrets: &SecretBox,
    user_id: &str,
    password: Option<&str>,
    code: Option<&str>,
) -> AppResult<Vec<String>> {
    let user = load(db, user_id).await?;
    if user.totp_secret.is_none() {
        return Err(AppError::BadRequest(tr!("auth.totp_not_enabled")));
    }
    require_password_and_code(db, secrets, &user, password, code).await?;
    let (codes, hashes) = totp::generate_recovery_codes();
    sqlx::query("UPDATE users SET totp_recovery_codes = ? WHERE id = ?")
        .bind(&hashes)
        .bind(&user.id)
        .execute(db)
        .await?;
    tracing::info!("Account {}: new recovery codes", user.id);
    Ok(codes)
}

/// Turns two-factor authentication off at the user's request. Needs the password and a code (or a recovery code).
pub async fn disable(
    db: &SqlitePool,
    secrets: &SecretBox,
    user_id: &str,
    password: Option<&str>,
    code: Option<&str>,
) -> AppResult<()> {
    let user = load(db, user_id).await?;
    if user.totp_secret.is_none() {
        return Err(AppError::BadRequest(tr!("auth.totp_not_enabled")));
    }
    require_password_and_code(db, secrets, &user, password, code).await?;
    turn_off(db, &user.id).await?;
    tracing::info!("Account {}: two-factor authentication disabled", user.id);
    Ok(())
}

/// Turns two-factor authentication off without any check (also used by administrators).
pub async fn turn_off(db: &SqlitePool, user_id: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE users SET totp_secret = NULL, totp_pending_secret = NULL, totp_last_step = NULL, \
         totp_recovery_codes = '[]', updated_at = ? WHERE id = ?",
    )
    .bind(time::to_db(time::now()))
    .bind(user_id)
    .execute(db)
    .await?;
    Ok(())
}
