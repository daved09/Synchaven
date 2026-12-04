//! Administration for administrators: overview, log and settings ([`system`]), accounts ([`users`]) and export
//! and import of the whole database ([`backup`]). Every endpoint checks [`require_admin`] first.

pub mod backup;
pub mod system;
pub mod users;

use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    i18n::tr,
    AppState,
};

async fn require_admin(state: &AppState, auth: &AuthUser) -> AppResult<()> {
    let is_admin: bool =
        sqlx::query_scalar("SELECT is_admin FROM users WHERE id = ?").bind(&auth.id).fetch_one(&state.db).await?;
    if !is_admin {
        return Err(AppError::Forbidden(tr!("admin.only_admins")));
    }
    Ok(())
}
