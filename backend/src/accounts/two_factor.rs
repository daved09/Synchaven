//! Two-factor authentication of an account: setting it up, confirming it, new recovery codes, turning it off.
//! The codes themselves are computed and checked in [`crate::totp`].

use super::{load, require_password, require_password_and_code};
use crate::{
    AppState,
    crypto::SecretBox,
    db::{self, Db},
    error::{AppError, AppResult},
    i18n::tr,
    time, totp,
};

/// Is two-factor authentication on, and how many recovery codes are left (0 while it is off)?
pub async fn status(db: &Db, user_id: &str) -> AppResult<(bool, usize)> {
    let (secret, codes) = db::users::totp_status(db, user_id).await?;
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
pub async fn start_setup(state: &AppState, user_id: &str, password: Option<&str>) -> AppResult<Setup> {
    let user = load(&state.db, user_id).await?;
    if user.totp_secret.is_some() {
        return Err(AppError::Conflict(tr!("auth.totp_already_enabled")));
    }
    require_password(state, &user, password).await?;
    let secret = totp::generate_secret();
    db::users::set_pending_totp_secret(&state.db, &user.id, &state.secrets.encrypt(&user.id, &secret)).await?;
    let otpauth_uri = totp::otpauth_uri(&secret, &user.email);
    let qr_svg = totp::qr_svg(&otpauth_uri)?;
    Ok(Setup { secret, otpauth_uri, qr_svg })
}

/// Confirms the setup with a code of the app and turns two-factor authentication on. Returns the recovery codes,
/// which are shown only this once.
pub async fn enable(db: &Db, secrets: &SecretBox, user_id: &str, code: &str) -> AppResult<Vec<String>> {
    let (active, pending) = db::users::totp_secrets(db, user_id).await?;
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
    let enabled = db::users::enable_totp(db, user_id, &stored, step, &hashes, &time::to_db(time::now())).await?;
    if !enabled {
        return Err(AppError::BadRequest(tr!("auth.totp_no_setup")));
    }
    tracing::info!("Account {user_id}: two-factor authentication enabled");
    Ok(codes)
}

/// New recovery codes; the old ones become invalid. Needs the password and a code (or a recovery code).
pub async fn regenerate_recovery_codes(
    state: &AppState,
    user_id: &str,
    password: Option<&str>,
    code: Option<&str>,
) -> AppResult<Vec<String>> {
    let user = load(&state.db, user_id).await?;
    if user.totp_secret.is_none() {
        return Err(AppError::BadRequest(tr!("auth.totp_not_enabled")));
    }
    require_password_and_code(state, &user, password, code).await?;
    let (codes, hashes) = totp::generate_recovery_codes();
    db::users::set_recovery_codes(&state.db, &user.id, &hashes).await?;
    tracing::info!("Account {}: new recovery codes", user.id);
    Ok(codes)
}

/// Turns two-factor authentication off at the user's request. Needs the password and a code (or a recovery code).
pub async fn disable(state: &AppState, user_id: &str, password: Option<&str>, code: Option<&str>) -> AppResult<()> {
    let user = load(&state.db, user_id).await?;
    if user.totp_secret.is_none() {
        return Err(AppError::BadRequest(tr!("auth.totp_not_enabled")));
    }
    require_password_and_code(state, &user, password, code).await?;
    turn_off(&state.db, &user.id).await?;
    tracing::info!("Account {}: two-factor authentication disabled", user.id);
    Ok(())
}

/// Turns two-factor authentication off without any check (also used by administrators).
pub async fn turn_off(db: &Db, user_id: &str) -> AppResult<()> {
    db::users::turn_off_totp(db, user_id, &time::to_db(time::now())).await?;
    Ok(())
}
