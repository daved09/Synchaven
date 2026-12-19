//! Changes to the own account.

use serde::Deserialize;
use utoipa::ToSchema;

use super::{
    MAX_NAME_CHARS, app_passwords, check_password, email_taken, hash_password, load, normalize_email,
    remove_push_subscriptions, verify_password,
};
use crate::{
    auth,
    db::{self, Db, users::ProfileChange},
    error::{AppError, AppResult},
    i18n::{self, tr},
    models::ViewMode,
    time,
};

/// Changes to the own account; missing fields keep their value.
#[derive(Deserialize, ToSchema)]
pub struct ProfileUpdate {
    name: Option<String>,
    /// Needs `current_password`
    email: Option<String>,
    current_password: Option<String>,
    /// Needs `current_password`; ends all other sessions, push subscriptions and app passwords
    new_password: Option<String>,
    // Strings rather than `ViewMode`/`Language`: an unknown value is answered with 400 and a translated message
    // instead of the JSON extractor's 422.
    #[schema(value_type = Option<ViewMode>)]
    default_view: Option<String>,
    #[schema(value_type = Option<crate::models::Language>)]
    language: Option<String>,
}

/// Applies changes to the own account in one transaction. A new email address or password needs the current
/// password. A new password ends all sessions, push subscriptions and app passwords of the account; a new language
/// rewrites the texts of the birthday events. Returns whether the password changed (the caller then issues a new
/// token for the current session).
pub async fn update_profile(db: &Db, user_id: &str, input: ProfileUpdate) -> AppResult<bool> {
    let user = load(db, user_id).await?;
    let mut name = user.name.clone();
    let mut email = user.email.clone();
    let mut hash = user.password_hash.clone();
    let mut default_view = user.default_view;

    if let Some(n) = input.name.as_deref().map(str::trim).filter(|n| !n.is_empty()) {
        name = n.chars().take(MAX_NAME_CHARS).collect();
    }

    let new_email = input.email.as_deref().filter(|e| e.trim().to_lowercase() != user.email);
    let new_password = input.new_password.as_deref().filter(|p| !p.is_empty());
    if new_email.is_some() || new_password.is_some() {
        let current = input.current_password.as_deref().unwrap_or("");
        if !verify_password(current, &user.password_hash).await {
            tracing::warn!("Account {}: rejected email/password change with wrong password", user.id);
            return Err(AppError::Unauthorized(tr!("auth.current_password_wrong")));
        }
    }
    if let Some(e) = new_email {
        email = normalize_email(e)?;
        if email_taken(db, &email, &user.id).await? {
            return Err(AppError::Conflict(tr!("auth.email_taken")));
        }
    }
    let language = i18n::parse_choice(input.language.as_deref())?;
    if let Some(v) = input.default_view.as_deref() {
        default_view = ViewMode::parse(v).ok_or_else(|| AppError::BadRequest(tr!("auth.invalid_default_view")))?;
    }
    if let Some(pw) = new_password {
        check_password(pw)?;
        hash = hash_password(pw).await?;
    }

    let changed_language = language.filter(|l| *l != user.language);
    let mut tx = db.begin_write().await?;
    let change = ProfileChange {
        name: &name,
        email: &email,
        password_hash: &hash,
        default_view,
        language: language.unwrap_or(user.language),
        // A new password ends all sessions – e.g. on a device that someone else got hold of
        revoke: new_password.is_some(),
        now_ms: auth::revoke_tokens_now(),
    };
    db::users::update_profile(&mut tx, &user.id, &change, &time::to_db(time::now())).await?;
    if new_password.is_some() {
        // The browsers of the ended sessions must not keep receiving reminders; this one re-subscribes itself
        remove_push_subscriptions(&mut tx, &user.id).await?;
        // Sync clients with an app password lose access as well (e.g. on a lost device)
        app_passwords::revoke_all(&mut tx, &user.id).await?;
    }
    if let Some(lang) = changed_language {
        // Birthday events carry texts in the user's language ("Born on …")
        let ids = db::contacts::ids_of_user(&mut tx, &user.id).await?;
        for id in &ids {
            crate::birthdays::sync_contact(&mut tx, id).await?;
        }
        tracing::info!("Account {}: language changed to {}", user.id, lang.code());
    }
    tx.commit().await?;
    if new_email.is_some() {
        tracing::info!("Account {}: email address changed", user.id);
    }
    if new_password.is_some() {
        tracing::info!("Account {}: password changed, all other sessions and app passwords ended", user.id);
    }
    Ok(new_password.is_some())
}
