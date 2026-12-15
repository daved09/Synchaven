//! Accounts.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

pub use crate::i18n::Language;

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

#[derive(Debug, Serialize, ToSchema)]
pub struct User {
    pub id: String,
    pub email: String,
    pub name: String,
    /// The calendar's default view
    pub default_view: ViewMode,
    /// Language of the texts the server stores for the account (default names, birthday events)
    pub language: Language,
    pub created_at: DateTime<Utc>,
    /// May open the admin page (initially the first registered account)
    pub is_admin: bool,
    /// Sign-in needs a code of an authenticator app (TOTP)
    pub totp_enabled: bool,
}

/// Views of the calendar
// Stored in `users.default_view` as its lowercase name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "TEXT", rename_all = "lowercase")]
pub enum ViewMode {
    Month,
    Week,
    Day,
    List,
}

impl ViewMode {
    /// The view with this name (`month`, `week`, `day`, `list`); `None` if there is none.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "month" => Some(Self::Month),
            "week" => Some(Self::Week),
            "day" => Some(Self::Day),
            "list" => Some(Self::List),
            _ => None,
        }
    }
}

impl From<UserRow> for User {
    fn from(r: UserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            default_view: r.default_view,
            language: r.language,
            created_at: r.created_at,
            is_admin: r.is_admin,
            totp_enabled: r.totp_secret.is_some(),
        }
    }
}

#[cfg(test)]
#[path = "../../test/models/users.rs"]
mod tests;
