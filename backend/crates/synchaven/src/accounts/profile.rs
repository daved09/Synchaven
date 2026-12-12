//! Changes to the own account.

use serde::Deserialize;
use sqlx::SqlitePool;
use utoipa::ToSchema;

use super::{
    app_passwords, check_password, email_taken, hash_password, load, normalize_email, remove_push_subscriptions,
    verify_password, MAX_NAME_CHARS,
};
use synchaven_core::{
    auth,
    error::{AppError, AppResult},
    i18n::{self, tr},
    time,
};

/// Views of the calendar a user can choose as default
const VIEW_MODES: [&str; 4] = ["month", "week", "day", "list"];

/// Changes to the own account; missing fields keep their value.
#[derive(Deserialize, ToSchema)]
pub struct ProfileUpdate {
    name: Option<String>,
    /// Needs `current_password`
    email: Option<String>,
    current_password: Option<String>,
    /// Needs `current_password`; ends all other sessions, push subscriptions and app passwords
    new_password: Option<String>,
    #[schema(value_type = Option<crate::models::ViewMode>)]
    default_view: Option<String>,
    #[schema(value_type = Option<crate::models::Language>)]
    language: Option<String>,
}

/// Applies changes to the own account in one transaction. A new email address or password needs the current
/// password. A new password ends all sessions, push subscriptions and app passwords of the account; a new language
/// rewrites the texts of the birthday events. Returns whether the password changed (the caller then issues a new
/// token for the current session).
pub async fn update_profile(db: &SqlitePool, user_id: &str, input: ProfileUpdate) -> AppResult<bool> {
    let user = load(db, user_id).await?;
    let mut name = user.name.clone();
    let mut email = user.email.clone();
    let mut hash = user.password_hash.clone();
    let mut default_view = user.default_view.clone();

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
        if !VIEW_MODES.contains(&v) {
            return Err(AppError::BadRequest(tr!("auth.invalid_default_view")));
        }
        default_view = v.to_string();
    }
    if let Some(pw) = new_password {
        check_password(pw)?;
        hash = hash_password(pw).await?;
    }

    let changed_language = language.filter(|l| l.code() != user.language);
    let mut tx = synchaven_core::db::begin_write(db).await?;
    sqlx::query(
        "UPDATE users SET name = ?, email = ?, password_hash = ?, default_view = ?, language = ?, updated_at = ?, \
         tokens_valid_after = CASE WHEN ? THEN ? ELSE tokens_valid_after END WHERE id = ?",
    )
    .bind(&name)
    .bind(&email)
    .bind(&hash)
    .bind(&default_view)
    .bind(language.map_or(user.language.as_str(), |l| l.code()))
    .bind(time::to_db(time::now()))
    // A new password ends all sessions – e.g. on a device that someone else got hold of
    .bind(new_password.is_some())
    .bind(auth::revoke_tokens_now())
    .bind(&user.id)
    .execute(&mut *tx)
    .await?;
    if new_password.is_some() {
        // The browsers of the ended sessions must not keep receiving reminders; this one re-subscribes itself
        remove_push_subscriptions(&mut *tx, &user.id).await?;
        // Sync clients with an app password lose access as well (e.g. on a lost device)
        app_passwords::revoke_all(&mut *tx, &user.id).await?;
    }
    if let Some(lang) = changed_language {
        // Birthday events carry texts in the user's language ("Born on …")
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT c.id FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id WHERE b.user_id = ?",
        )
        .bind(&user.id)
        .fetch_all(&mut *tx)
        .await?;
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
