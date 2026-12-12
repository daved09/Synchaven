//! Changes to other accounts by an administrator.

use serde::Deserialize;
use sqlx::SqlitePool;

use super::{
    app_passwords, check_password, email_taken, hash_password, load, normalize_email, remove_push_subscriptions,
    two_factor, MAX_NAME_CHARS,
};
use synchaven_core::{
    auth,
    error::{AppError, AppResult},
    i18n::tr,
    time,
};

/// Ends all sessions of the account (tokens issued until now). `false` if the account doesn't exist.
pub async fn sign_out_everywhere(db: &SqlitePool, user_id: &str) -> AppResult<bool> {
    let res = sqlx::query("UPDATE users SET tokens_valid_after = ? WHERE id = ?")
        .bind(auth::revoke_tokens_now())
        .bind(user_id)
        .execute(db)
        .await?;
    Ok(res.rows_affected() > 0)
}

/// Changes to another account in the admin page; missing fields keep their value.
#[derive(Deserialize, utoipa::ToSchema)]
#[schema(as = AdminUserInput)]
pub struct AdminUpdate {
    name: Option<String>,
    email: Option<String>,
    /// New password; signs the account out on all devices
    password: Option<String>,
    is_admin: Option<bool>,
    disabled: Option<bool>,
    /// `true`: turn two-factor authentication off (e.g. the phone with the authenticator app is lost)
    #[serde(default)]
    reset_totp: bool,
}

/// Applies an administrator's changes to the account `id`. An administrator cannot demote or disable themselves
/// (that might lock everyone out). A new password also ends the account's other sessions, push subscriptions
/// and app passwords; disabling ends its push subscriptions.
pub async fn update_by_admin(db: &SqlitePool, admin_id: &str, id: &str, input: AdminUpdate) -> AppResult<()> {
    let user = load(db, id).await?;
    let own = id == admin_id;
    if own && input.is_admin == Some(false) {
        return Err(AppError::BadRequest(tr!("admin.cannot_demote_self")));
    }
    if own && input.disabled == Some(true) {
        return Err(AppError::BadRequest(tr!("admin.cannot_disable_self")));
    }

    let name = match input.name.as_deref().map(str::trim) {
        Some("") => return Err(AppError::BadRequest(tr!("admin.name_empty"))),
        Some(n) => n.chars().take(MAX_NAME_CHARS).collect(),
        None => user.name.clone(),
    };
    let email = match input.email.as_deref() {
        Some(e) => {
            let email = normalize_email(e)?;
            if email_taken(db, &email, id).await? {
                return Err(AppError::Conflict(tr!("auth.email_taken")));
            }
            email
        }
        None => user.email.clone(),
    };
    let new_hash = match input.password.as_deref().filter(|p| !p.is_empty()) {
        Some(pw) => {
            check_password(pw)?;
            Some(hash_password(pw).await?)
        }
        None => None,
    };
    // New password: other devices must sign in again – your own stays signed in.
    let revoke = new_hash.is_some() && !own;

    sqlx::query(
        "UPDATE users SET name = ?, email = ?, password_hash = COALESCE(?, password_hash), is_admin = ?, disabled = ?, \
         tokens_valid_after = CASE WHEN ? THEN ? ELSE tokens_valid_after END, updated_at = ? WHERE id = ?",
    )
    .bind(&name)
    .bind(&email)
    .bind(&new_hash)
    .bind(input.is_admin.unwrap_or(user.is_admin))
    .bind(input.disabled.unwrap_or(user.disabled))
    .bind(revoke)
    .bind(auth::revoke_tokens_now())
    .bind(time::to_db(time::now()))
    .bind(id)
    .execute(db)
    .await?;
    // Ended sessions and disabled accounts: their browsers must not keep receiving reminders
    let disabling = input.disabled == Some(true) && !user.disabled;
    if revoke || disabling {
        remove_push_subscriptions(db, id).await?;
    }
    // A new password also ends the app passwords (CardDAV clients) – the reset is for a compromised account
    if new_hash.is_some() {
        let n = app_passwords::revoke_all(db, id).await?;
        if n > 0 {
            tracing::info!("Account {id}: {n} app password(s) revoked with the new password");
        }
    }
    if input.reset_totp && user.totp_secret.is_some() {
        two_factor::turn_off(db, id).await?;
        tracing::info!("Account {id}: two-factor authentication turned off by administrator {admin_id}");
    }
    Ok(())
}
