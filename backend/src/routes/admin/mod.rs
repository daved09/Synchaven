//! Administration for administrators: overview, log and settings ([`system`]), accounts ([`users`]) and export
//! and import of the whole database ([`backup`]). Every endpoint checks [`require_admin`] first.

pub mod backup;
pub mod system;
pub mod users;

use axum::extract::DefaultBodyLimit;
use utoipa_axum::{
    router::{OpenApiRouter, UtoipaMethodRouterExt},
    routes,
};

use crate::{
    AppState,
    auth::AuthUser,
    db,
    error::{AppError, AppResult},
    i18n::tr,
};

const TAG: &str = "admin";

/// The admin routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(system::overview))
        .routes(routes!(system::get_settings, system::update_settings))
        .routes(routes!(system::logs, system::clear_logs))
        .routes(routes!(users::list_users, users::create))
        .routes(routes!(users::update, users::delete))
        .routes(routes!(users::logout_everywhere))
        .routes(routes!(backup::export))
        // Exports with many contact photos are considerably larger than the general limit
        .routes(routes!(backup::import).layer(DefaultBodyLimit::max(512 * 1024 * 1024)))
}

async fn require_admin(state: &AppState, auth: &AuthUser) -> AppResult<()> {
    let is_admin = db::users::is_admin(&state.db, &auth.id).await?;
    if !is_admin {
        return Err(AppError::Forbidden(tr!("admin.only_admins")));
    }
    Ok(())
}
