use axum::{routing::get, Json, Router};
use serde::Serialize;
use std::sync::Arc;
use utoipa::{
    openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme},
    Modify, OpenApi, ToSchema,
};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::AppState;
use synchaven_core::error::{AppError, AppResult, ErrorBody};

mod admin;
mod auth;
mod calendars;
mod contacts;
mod events;
mod extract;
mod ical;
mod push;
mod security;
mod tasks;

/// Description of the REST API (OpenAPI 3.1) from the routes' `#[utoipa::path]`, served at `/api/openapi.json`.
/// `docs/API.md` adds authentication, errors and sync.
#[derive(OpenApi)]
#[openapi(
    info(title = "Synchaven REST API", description = "See docs/API.md for authentication, errors and sync."),
    servers((url = "/api")),
    modifiers(&BearerAuth),
    tags(
        (name = "general", description = "Server information and the change counter"),
        (name = "account", description = "Registration, sign-in, profile, two-factor authentication and app passwords"),
        (name = "calendars", description = "Calendars, subscriptions and iCalendar import/export"),
        (name = "events", description = "Events and their occurrences"),
        (name = "contacts", description = "Address books, contacts, categories and vCard import/export"),
        (name = "tasks", description = "Task lists and tasks"),
        (name = "push", description = "Web Push subscriptions for reminders"),
        (name = "admin", description = "Administration: overview, settings, log, accounts, export and import"),
    )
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
    let (router, mut spec) = OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(info))
        .routes(routes!(changes))
        .merge(auth::router())
        .merge(security::router())
        .merge(calendars::router())
        .merge(events::router())
        .merge(contacts::router())
        .merge(tasks::router())
        .merge(push::router())
        .merge(admin::router())
        .split_for_parts();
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
        .fallback(|| async { AppError::NotFound })
}

#[derive(Serialize, ToSchema)]
pub struct DataRevision {
    /// Only compare for equality: when it differs from the last value, reload the data
    rev: i64,
}

/// Change counter of the signed-in user's data (see migration 0007): it increases with every change, whichever way
/// it is made. The web UI polls it and reloads its data when it has changed, so changes from other devices show up
/// without reloading the page.
#[utoipa::path(get, path = "/changes", operation_id = "get_changes",
    tag = "general", security(("bearer" = [])),
    responses(
        (status = 200, body = DataRevision),
        (status = 401, body = ErrorBody),
    ))]
async fn changes(
    axum::extract::State(state): axum::extract::State<AppState>,
    user: extract::AuthUser,
) -> AppResult<Json<DataRevision>> {
    let rev: i64 =
        sqlx::query_scalar("SELECT data_rev FROM users WHERE id = ?").bind(&user.id).fetch_one(&state.db).await?;
    Ok(Json(DataRevision { rev }))
}

#[derive(Serialize, ToSchema)]
pub struct ServerInfo {
    /// Always `Synchaven`
    name: &'static str,
    version: &'static str,
    api_version: u32,
    /// New accounts may register themselves (`false` during the initial setup)
    allow_registration: bool,
    /// No account exists yet: the first one (the administrator) needs the setup token from the server log
    setup_required: bool,
}

/// Name and version of the server, and whether accounts can be registered.
#[utoipa::path(get, path = "/info", operation_id = "get_info",
    tag = "general",
    responses((status = 200, body = ServerInfo)))]
async fn info(axum::extract::State(state): axum::extract::State<AppState>) -> AppResult<Json<ServerInfo>> {
    Ok(Json(ServerInfo {
        name: "Synchaven",
        version: env!("SYNCHAVEN_VERSION"),
        api_version: 1,
        allow_registration: synchaven_domain::accounts::registration_open(&state.db, &state.settings).await?,
        setup_required: synchaven_domain::setup::pending(&state.db).await?,
    }))
}

#[cfg(test)]
#[path = "../../test/routes/changes.rs"]
mod tests;
