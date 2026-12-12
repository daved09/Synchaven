//! Accounts.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::FromRow;
use utoipa::ToSchema;

use synchaven_core::time::from_db;

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: String,
    pub email: String,
    pub name: String,
    pub password_hash: String,
    pub default_view: String,
    /// Language of stored texts such as default names and birthday events (`de`, `en`)
    pub language: String,
    pub created_at: String,
    /// May open the admin page (users, settings, backup); initially the first registered account
    pub is_admin: bool,
    /// Disabled: no sign-in, no sync
    pub disabled: bool,
    /// Base32 secret of the authenticator app; `None` = two-factor authentication off
    pub totp_secret: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    /// The calendar's default view
    #[schema(value_type = ViewMode)]
    pub default_view: String,
    /// Language of the texts the server stores for the account (default names, birthday events)
    #[schema(value_type = Language)]
    pub language: String,
    pub created_at: DateTime<Utc>,
    /// May open the admin page (initially the first registered account)
    pub is_admin: bool,
    /// Sign-in needs a code of an authenticator app (TOTP)
    pub totp_enabled: bool,
}

/// Views of the calendar
// Only for the OpenAPI description; the routes use strings.
#[allow(dead_code)]
#[derive(ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum ViewMode {
    Month,
    Week,
    Day,
    List,
}

/// Languages of the texts the server stores for an account
// Only for the OpenAPI description; the routes use strings.
#[allow(dead_code)]
#[derive(ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum Language {
    De,
    En,
}

impl From<UserRow> for User {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            default_view: r.default_view,
            language: r.language,
            created_at: from_db(&r.created_at),
            is_admin: r.is_admin,
            totp_enabled: r.totp_secret.is_some(),
        }
    }
}
