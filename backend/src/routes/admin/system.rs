//! Server overview, recent log output and the settings of the admin page.

use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::require_admin;
use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    i18n::tr,
    settings::{Settings, TOKEN_TTL_RANGE},
    AppState,
};

// ---------- Overview ----------

/// `GET /api/admin/overview` – version, uptime, database size, number of entries and server configuration
pub async fn overview(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Value>> {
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
    Ok(Json(json!({
        "version": env!("SYNCHAVEN_VERSION"),
        "started_at": state.started_at,
        "database_size": db_size,
        "counts": {
            "users": counts.0,
            "disabled_users": counts.1,
            "calendars": counts.2,
            "events": counts.3,
            "addressbooks": counts.4,
            "contacts": counts.5,
            "tasks": counts.6,
            "push_subscriptions": counts.7,
        },
        "config": {
            "bind": config.bind.to_string(),
            "data_dir": config.data_dir.display().to_string(),
            "cors_origins": config.cors_origins,
            "vapid_subject": config.vapid_subject,
        },
    })))
}

#[derive(Deserialize)]
pub struct LogsQuery {
    /// Only entries with a greater `id` (for polling)
    #[serde(default)]
    after: u64,
}

/// `GET /api/admin/logs?after=<id>` – recent log output since the server start, oldest first
pub async fn logs(State(state): State<AppState>, auth: AuthUser, Query(q): Query<LogsQuery>) -> AppResult<Json<Value>> {
    require_admin(&state, &auth).await?;
    Ok(Json(json!({
        "entries": state.logs.since(q.after),
        // Changes with a restart; ids then start again at 1
        "started_at": state.started_at,
        "capacity": crate::logs::CAPACITY,
    })))
}

/// `DELETE /api/admin/logs` – empty the log buffer (the console output is unaffected)
pub async fn clear_logs(State(state): State<AppState>, auth: AuthUser) -> AppResult<StatusCode> {
    require_admin(&state, &auth).await?;
    state.logs.clear();
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub struct SettingsResponse {
    #[serde(flatten)]
    current: Settings,
    /// Values from the environment variables that apply as long as nothing is stored
    defaults: Settings,
}

fn settings_response(state: &AppState) -> Json<SettingsResponse> {
    Json(SettingsResponse { current: state.settings.get(), defaults: state.settings.defaults().clone() })
}

/// `GET /api/admin/settings`
pub async fn get_settings(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<SettingsResponse>> {
    require_admin(&state, &auth).await?;
    Ok(settings_response(&state))
}

#[derive(Deserialize)]
pub struct SettingsInput {
    allow_registration: Option<bool>,
    token_ttl_days: Option<i64>,
}

/// `PUT /api/admin/settings` – only the given fields are changed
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
