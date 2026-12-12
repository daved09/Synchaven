//! Server overview, recent log output and the settings of the admin page.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::{require_admin, TAG};
use crate::{logs::LogEntry, routes::extract::AuthUser, AppState};
use synchaven_core::{
    error::{AppError, AppResult, ErrorBody},
    i18n::tr,
};
use synchaven_domain::settings::{Settings, TOKEN_TTL_RANGE};

// ---------- Overview ----------

#[derive(Serialize, ToSchema)]
pub struct AdminOverview {
    version: &'static str,
    /// When the server was started
    started_at: DateTime<Utc>,
    /// Database size in bytes (including the write-ahead log)
    database_size: u64,
    counts: AdminCounts,
    config: AdminConfig,
}

/// Number of entries on the server
#[derive(Serialize, ToSchema)]
pub struct AdminCounts {
    users: i64,
    disabled_users: i64,
    /// Own calendars (without birthday calendars and subscriptions)
    calendars: i64,
    /// Events without birthdays and subscribed events
    events: i64,
    addressbooks: i64,
    contacts: i64,
    tasks: i64,
    /// Browsers with notifications enabled
    push_subscriptions: i64,
}

/// Server configuration from the environment variables
#[derive(Serialize, ToSchema)]
pub struct AdminConfig {
    bind: String,
    data_dir: String,
    cors_origins: Vec<String>,
    vapid_subject: String,
}

/// Version, uptime, database size, number of entries and server configuration.
#[utoipa::path(get, path = "/admin/overview", operation_id = "get_admin_overview",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = AdminOverview),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn overview(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<AdminOverview>> {
    require_admin(&state, &auth).await?;
    let counts: (i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT \
           (SELECT COUNT(*) FROM users), \
           (SELECT COUNT(*) FROM users WHERE disabled = 1), \
           (SELECT COUNT(*) FROM calendars WHERE kind = 'default'), \
           (SELECT COUNT(*) FROM events WHERE contact_id IS NULL AND subscribed = 0), \
           (SELECT COUNT(*) FROM addressbooks), \
           (SELECT COUNT(*) FROM contacts), \
           (SELECT COUNT(*) FROM tasks), \
           (SELECT COUNT(*) FROM push_subscriptions)",
    )
    .fetch_one(&state.db)
    .await?;
    let config = &state.config;
    // Database including the write-ahead log
    let db_path = config.db_path();
    let db_size: u64 = ["", "-wal"]
        .iter()
        .filter_map(|suffix| std::fs::metadata(format!("{}{suffix}", db_path.display())).ok())
        .map(|m| m.len())
        .sum();
    Ok(Json(AdminOverview {
        version: env!("SYNCHAVEN_VERSION"),
        started_at: state.started_at,
        database_size: db_size,
        counts: AdminCounts {
            users: counts.0,
            disabled_users: counts.1,
            calendars: counts.2,
            events: counts.3,
            addressbooks: counts.4,
            contacts: counts.5,
            tasks: counts.6,
            push_subscriptions: counts.7,
        },
        config: AdminConfig {
            bind: config.bind.to_string(),
            data_dir: config.data_dir.display().to_string(),
            cors_origins: config.cors_origins.clone(),
            vapid_subject: config.vapid_subject.clone(),
        },
    }))
}

// ---------- Log ----------

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LogsQuery {
    /// Only entries with a greater `id` (for polling)
    #[serde(default)]
    after: u64,
}

#[derive(Serialize, ToSchema)]
pub struct AdminLogs {
    /// Oldest first
    entries: Vec<LogEntry>,
    /// Changes with a restart; the ids then start again at 1
    started_at: DateTime<Utc>,
    /// Most entries kept; older ones are dropped
    capacity: usize,
}

/// Recent log output since the server start, oldest first.
#[utoipa::path(get, path = "/admin/logs", operation_id = "get_admin_logs",
    tag = TAG, security(("bearer" = [])),
    params(LogsQuery),
    responses(
        (status = 200, body = AdminLogs),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn logs(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<LogsQuery>,
) -> AppResult<Json<AdminLogs>> {
    require_admin(&state, &auth).await?;
    Ok(Json(AdminLogs {
        entries: state.logs.since(q.after),
        started_at: state.started_at,
        capacity: crate::logs::CAPACITY,
    }))
}

/// Empties the log buffer (the console output is unaffected).
#[utoipa::path(delete, path = "/admin/logs", operation_id = "clear_admin_logs",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn clear_logs(State(state): State<AppState>, auth: AuthUser) -> AppResult<StatusCode> {
    require_admin(&state, &auth).await?;
    state.logs.clear();
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Settings ----------

#[derive(Serialize, ToSchema)]
#[schema(as = AdminSettings)]
pub struct SettingsResponse {
    #[serde(flatten)]
    current: Settings,
    /// Values from the environment variables that apply as long as nothing is stored
    defaults: Settings,
}

fn settings_response(state: &AppState) -> Json<SettingsResponse> {
    Json(SettingsResponse { current: state.settings.get(), defaults: state.settings.defaults().clone() })
}

/// The settings of the admin page, and the values from the environment variables.
#[utoipa::path(get, path = "/admin/settings", operation_id = "get_admin_settings",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = SettingsResponse),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn get_settings(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<SettingsResponse>> {
    require_admin(&state, &auth).await?;
    Ok(settings_response(&state))
}

#[derive(Deserialize, ToSchema)]
#[schema(as = AdminSettingsInput)]
pub struct SettingsInput {
    allow_registration: Option<bool>,
    /// 1 to 3650
    token_ttl_days: Option<i64>,
}

/// Changes the settings; missing fields keep their value.
#[utoipa::path(put, path = "/admin/settings", operation_id = "update_admin_settings",
    tag = TAG, security(("bearer" = [])),
    request_body = SettingsInput,
    responses(
        (status = 200, body = SettingsResponse),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn update_settings(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<SettingsInput>,
) -> AppResult<Json<SettingsResponse>> {
    require_admin(&state, &auth).await?;
    if input.token_ttl_days.is_some_and(|d| !TOKEN_TTL_RANGE.contains(&d)) {
        return Err(AppError::BadRequest(tr!(
            "admin.token_ttl_range",
            min = TOKEN_TTL_RANGE.start(),
            max = TOKEN_TTL_RANGE.end()
        )));
    }
    state.settings.update(&state.db, input.allow_registration, input.token_ttl_days).await?;
    tracing::info!("Settings changed: {:?}", state.settings.get());
    Ok(settings_response(&state))
}
