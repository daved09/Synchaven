use axum::{
    extract::DefaultBodyLimit,
    routing::{get, post, put},
    Json, Router,
};
use serde_json::{json, Value};
use std::sync::Arc;
use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi,
};
use utoipa_axum::router::OpenApiRouter;

use crate::{error::AppError, AppState};

mod admin;
mod auth;
mod calendars;
mod contacts;
mod events;
mod ical;
mod push;
mod security;
mod tasks;

/// Description of the REST API (OpenAPI 3.1) for the routes that carry one (`#[utoipa::path]`), served at
/// `/api/openapi.json`. So far only the task routes do; the others are described in `docs/API.md`.
#[derive(OpenApi)]
#[openapi(
    info(title = "Synchaven REST API", description = "See docs/API.md for authentication, errors and sync."),
    servers((url = "/api")),
    modifiers(&BearerAuth),
    tags((name = "tasks", description = "Task lists and tasks"))
)]
struct ApiDoc;

struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let scheme = HttpBuilder::new().scheme(HttpAuthScheme::Bearer).bearer_format("JWT").build();
        openapi
            .components
            .get_or_insert_with(Default::default)
            .add_security_scheme("bearer", SecurityScheme::Http(scheme));
    }
}

/// The documented routes and their OpenAPI description.
fn documented() -> (Router<AppState>, utoipa::openapi::OpenApi) {
    let (router, mut spec) = OpenApiRouter::with_openapi(ApiDoc::openapi()).merge(tasks::router()).split_for_parts();
    spec.info.version = env!("SYNCHAVEN_VERSION").into();
    (router, spec)
}

/// The OpenAPI description of the REST API (also used by tests and to generate client types).
pub fn openapi() -> utoipa::openapi::OpenApi {
    documented().1
}

pub fn api_router() -> Router<AppState> {
    let (documented, spec) = documented();
    let spec = Arc::new(spec);
    documented
        .route("/openapi.json", get(move || async move { Json(spec.as_ref().clone()) }))
        .route("/info", get(info))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/me", get(auth::me).put(auth::update_me))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/totp", get(security::status))
        .route("/auth/totp/setup", post(security::setup))
        .route("/auth/totp/enable", post(security::enable))
        .route("/auth/totp/disable", post(security::disable))
        .route("/auth/totp/recovery-codes", post(security::regenerate_recovery_codes))
        .route("/auth/app-passwords", get(security::list_app_passwords).post(security::create_app_password))
        .route("/auth/app-passwords/{id}", axum::routing::delete(security::delete_app_password))
        .route("/changes", get(changes))
        .route("/calendars", get(calendars::list).post(calendars::create))
        .route("/calendars/{id}", get(calendars::get).put(calendars::update).delete(calendars::delete))
        .route("/calendars/{id}/refresh", post(calendars::refresh))
        .route("/calendars/{id}/events", get(events::list_series))
        .route("/calendars/{id}/export", get(ical::export))
        .route("/calendars/{id}/import", post(ical::import))
        .route("/events", get(events::list).post(events::create))
        .route("/events/{id}", get(events::get).put(events::update).delete(events::delete))
        .route("/events/{id}/exdates", post(events::add_exdate))
        .route("/addressbooks", get(contacts::list_books).post(contacts::create_book))
        .route("/addressbooks/{id}", put(contacts::update_book).delete(contacts::delete_book))
        .route("/addressbooks/{id}/export", get(contacts::export_book))
        .route("/addressbooks/{id}/import", post(contacts::import_book))
        .route("/contacts", get(contacts::list).post(contacts::create))
        .route("/contacts/{id}", get(contacts::get).put(contacts::update).delete(contacts::delete))
        .route("/contact-categories/rename", post(contacts::rename_category))
        .route("/contact-categories/delete", post(contacts::delete_category))
        .route("/push/public-key", get(push::public_key))
        .route("/push/subscriptions", post(push::subscribe).delete(push::unsubscribe))
        .route("/push/test", post(push::test))
        .route("/admin/overview", get(admin::system::overview))
        .route("/admin/settings", get(admin::system::get_settings).put(admin::system::update_settings))
        .route("/admin/users", get(admin::users::list_users).post(admin::users::create))
        .route("/admin/users/{id}", put(admin::users::update).delete(admin::users::delete))
        .route("/admin/users/{id}/logout", post(admin::users::logout_everywhere))
        .route("/admin/logs", get(admin::system::logs).delete(admin::system::clear_logs))
        .route("/admin/export", post(admin::backup::export))
        // Exports with many contact photos are considerably larger than the general limit
        .route("/admin/import", post(admin::backup::import).layer(DefaultBodyLimit::max(512 * 1024 * 1024)))
        .fallback(|| async { AppError::NotFound })
}

/// Change counter of the signed-in user's data (see migration 0007): the web UI polls it and reloads its data
/// when it has changed, so changes from other devices show up without reloading the page.
async fn changes(
    axum::extract::State(state): axum::extract::State<AppState>,
    user: crate::auth::AuthUser,
) -> Result<Json<Value>, AppError> {
    let rev: i64 =
        sqlx::query_scalar("SELECT data_rev FROM users WHERE id = ?").bind(&user.id).fetch_one(&state.db).await?;
    Ok(Json(json!({ "rev": rev })))
}

async fn info(axum::extract::State(state): axum::extract::State<AppState>) -> Result<Json<Value>, AppError> {
    Ok(Json(json!({
        "name": "Synchaven",
        "version": env!("SYNCHAVEN_VERSION"),
        "api_version": 1,
        "allow_registration": crate::accounts::registration_open(&state).await?,
        // No account yet: the first one is created with the setup token from the server log
        "setup_required": crate::setup::pending(&state.db).await?,
    })))
}

#[cfg(test)]
#[path = "../../test/routes/changes.rs"]
mod tests;
