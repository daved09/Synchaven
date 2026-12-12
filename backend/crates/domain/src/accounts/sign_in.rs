//! Registration and sign-in.

use serde::Deserialize;
use sqlx::SqlitePool;
use utoipa::ToSchema;

use super::{create, load, verify_password};
use crate::{models::UserRow, settings::SettingsStore, setup::Setup};
use synchaven_core::{
    crypto::SecretBox,
    error::{AppError, AppResult},
    i18n::{self, tr},
    throttle::Throttle,
    time, totp,
};

/// May new accounts register themselves (admin setting, otherwise `ALLOW_REGISTRATION`)? Not during the initial
/// setup: the first account – the administrator – needs the setup token (see [crate::setup]).
pub async fn registration_open(db: &SqlitePool, settings: &SettingsStore) -> AppResult<bool> {
    Ok(settings.get().allow_registration && !crate::setup::pending(db).await?)
}

#[derive(Deserialize, ToSchema)]
pub struct Registration {
    email: String,
    password: String,
    #[serde(default)]
    name: String,
    /// Language for the initial data; default: the request's language
    #[schema(value_type = Option<crate::models::Language>)]
    language: Option<String>,
    /// One-time token from the server log – only for the first account (initial setup)
    setup_token: Option<String>,
}

/// Registers an account and signs it in. The first account needs the setup token and becomes administrator;
/// later ones are only accepted while registration is open.
pub async fn register(
    db: &SqlitePool,
    settings: &SettingsStore,
    setup: &Setup,
    input: Registration,
) -> AppResult<UserRow> {
    let initial_setup = crate::setup::pending(db).await?;
    if initial_setup {
        if !setup.check(input.setup_token.as_deref()).await? {
            tracing::warn!("Rejected registration of the first account: missing or wrong setup token");
            return Err(AppError::Forbidden(tr!("auth.setup_token_invalid")));
        }
    } else if !registration_open(db, settings).await? {
        return Err(AppError::Forbidden(tr!("auth.registration_disabled")));
    }
    let lang = i18n::parse_choice(input.language.as_deref())?.unwrap_or_else(i18n::current);
    let id = create(db, &input.email, &input.name, &input.password, None, lang).await?;
    if initial_setup {
        setup.finish().await;
    }
    touch_login(db, &id).await?;
    let user = load(db, &id).await?;
    if user.is_admin {
        tracing::info!("Account {} registered (administrator)", user.id);
    } else {
        tracing::info!("Account {} registered", user.id);
    }
    Ok(user)
}

/// Checks email address, password and – with two-factor authentication on – the code, and returns the account.
/// Failed attempts are throttled per address, unknown addresses included, so the answer doesn't reveal whether an
/// account exists; that an account is disabled is only revealed after the correct password.
pub async fn sign_in(
    db: &SqlitePool,
    throttle: &Throttle,
    secrets: &SecretBox,
    email: &str,
    password: &str,
    code: Option<&str>,
) -> AppResult<UserRow> {
    let email = email.trim().to_lowercase();
    // Before anything else – also for unknown addresses
    if let Err(wait) = throttle.check(&email) {
        tracing::warn!("Sign-in refused: too many failed attempts for this email address");
        return Err(AppError::TooManyRequests(tr!(
            "auth.too_many_attempts",
            minutes = synchaven_core::throttle::minutes(wait)
        )));
    }
    let user =
        sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE email = ?").bind(&email).fetch_optional(db).await?;
    let ok = match &user {
        Some(u) => verify_password(password, &u.password_hash).await,
        None => false,
    };
    if ok {
        throttle.success(&email);
    } else {
        throttle.failure(&email);
    }
    match user {
        Some(u) if ok && u.disabled => {
            tracing::warn!("Rejected sign-in to disabled account {}", u.id);
            Err(AppError::Forbidden(tr!("auth.account_disabled")))
        }
        Some(u) if ok => {
            if let Some(secret) = &u.totp_secret {
                match code.map(str::trim).filter(|c| !c.is_empty()) {
                    None => return Err(AppError::TotpRequired(tr!("auth.totp_required"))),
                    Some(code) => totp::verify_second_factor(db, secrets, &u.id, secret, code).await?,
                }
            }
            touch_login(db, &u.id).await?;
            tracing::info!("Sign-in: account {}", u.id);
            Ok(u)
        }
        Some(u) => {
            tracing::warn!("Failed sign-in for account {}: wrong password", u.id);
            Err(AppError::Unauthorized(tr!("auth.wrong_credentials")))
        }
        None => {
            tracing::warn!("Failed sign-in: unknown email address");
            Err(AppError::Unauthorized(tr!("auth.wrong_credentials")))
        }
    }
}

/// Records the last sign-in (or token refresh) for the user list in the admin page.
pub async fn touch_login(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("UPDATE users SET last_login_at = ? WHERE id = ?")
        .bind(time::to_db(time::now()))
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}
