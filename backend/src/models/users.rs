//! Accounts.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::db::users::UserRow;
pub use crate::i18n::Language;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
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
