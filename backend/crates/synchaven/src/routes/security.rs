//! Two-factor authentication (TOTP) and app passwords of the signed-in account. The rules are in
//! [`synchaven_domain::accounts::two_factor`] and [`synchaven_domain::accounts::app_passwords`].

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{routes::extract::AuthUser, AppState};
use synchaven_core::{
    error::{AppResult, ErrorBody},
    time,
};
use synchaven_domain::accounts::{
    app_passwords::{self, AppPasswordRow},
    two_factor,
};

const TAG: &str = "account";

/// Two-factor authentication and app password routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(status))
        .routes(routes!(setup))
        .routes(routes!(enable))
        .routes(routes!(disable))
        .routes(routes!(regenerate_recovery_codes))
        .routes(routes!(list_app_passwords, create_app_password))
        .routes(routes!(delete_app_password))
}

// ---------- TOTP ----------

#[derive(Serialize, ToSchema)]
pub struct TotpStatus {
    enabled: bool,
    /// Unused recovery codes (0 if two-factor authentication is off)
    recovery_codes_left: usize,
}

/// Whether two-factor authentication is on, and how many recovery codes are left.
#[utoipa::path(get, path = "/auth/totp", operation_id = "get_totp_status",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = TotpStatus),
        (status = 401, body = ErrorBody),
    ))]
pub async fn status(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<TotpStatus>> {
    let (enabled, recovery_codes_left) = two_factor::status(&state.db, &auth.id).await?;
    Ok(Json(TotpStatus { enabled, recovery_codes_left }))
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordInput {
    current_password: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct TotpSetup {
    /// Base32 secret for entering it by hand
    secret: String,
    /// `otpauth://` link – on phones it opens the authenticator app directly
    otpauth_uri: String,
    /// QR code of `otpauth_uri` as `data:image/svg+xml;base64,…`
    qr_code: String,
}

/// Starts the setup of two-factor authentication with a new secret. It is only on after
/// `POST /auth/totp/enable` confirmed a code of it.
#[utoipa::path(post, path = "/auth/totp/setup", operation_id = "start_totp_setup",
    tag = TAG, security(("bearer" = [])),
    request_body = PasswordInput,
    responses(
        (status = 200, body = TotpSetup),
        (status = 401, body = ErrorBody, description = "Not signed in, or `current_password` is wrong"),
        (status = 409, body = ErrorBody, description = "Two-factor authentication is already on"),
    ))]
pub async fn setup(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordInput>,
) -> AppResult<Json<TotpSetup>> {
    let s = two_factor::start_setup(&state.db, &state.secrets, &auth.id, input.current_password.as_deref()).await?;
    let qr_code = format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(s.qr_svg));
    Ok(Json(TotpSetup { secret: s.secret, otpauth_uri: s.otpauth_uri, qr_code }))
}

#[derive(Deserialize, ToSchema)]
pub struct EnableInput {
    code: String,
}

#[derive(Serialize, ToSchema)]
pub struct RecoveryCodes {
    /// Shown only this once; each code replaces one code of the authenticator app once
    recovery_codes: Vec<String>,
}

/// Confirms the setup with a code of the authenticator app and turns two-factor authentication on.
#[utoipa::path(post, path = "/auth/totp/enable", operation_id = "enable_totp",
    tag = TAG, security(("bearer" = [])),
    request_body = EnableInput,
    responses(
        (status = 200, body = RecoveryCodes),
        (status = 400, body = ErrorBody, description = "No setup was started"),
        (status = 401, body = ErrorBody, description = "Not signed in, or the code is wrong (`totp_invalid`)"),
        (status = 409, body = ErrorBody, description = "Two-factor authentication is already on"),
    ))]
pub async fn enable(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<EnableInput>,
) -> AppResult<Json<RecoveryCodes>> {
    let recovery_codes = two_factor::enable(&state.db, &state.secrets, &auth.id, &input.code).await?;
    Ok(Json(RecoveryCodes { recovery_codes }))
}

#[derive(Deserialize, ToSchema)]
pub struct PasswordCodeInput {
    current_password: Option<String>,
    /// Code of the authenticator app or a recovery code
    code: Option<String>,
}

/// Turns two-factor authentication off; needs the password and a code (or a recovery code).
#[utoipa::path(post, path = "/auth/totp/disable", operation_id = "disable_totp",
    tag = TAG, security(("bearer" = [])),
    request_body = PasswordCodeInput,
    responses(
        (status = 204),
        (status = 400, body = ErrorBody, description = "Two-factor authentication is off"),
        (status = 401, body = ErrorBody,
            description = "Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid`"),
        (status = 429, body = ErrorBody, description = "Too many wrong codes"),
    ))]
pub async fn disable(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordCodeInput>,
) -> AppResult<StatusCode> {
    two_factor::disable(&state.db, &state.secrets, &auth.id, input.current_password.as_deref(), input.code.as_deref())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// New recovery codes; the old ones become invalid. Needs the password and a code (or a recovery code).
#[utoipa::path(post, path = "/auth/totp/recovery-codes", operation_id = "regenerate_recovery_codes",
    tag = TAG, security(("bearer" = [])),
    request_body = PasswordCodeInput,
    responses(
        (status = 200, body = RecoveryCodes),
        (status = 400, body = ErrorBody, description = "Two-factor authentication is off"),
        (status = 401, body = ErrorBody,
            description = "Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid`"),
        (status = 429, body = ErrorBody, description = "Too many wrong codes"),
    ))]
pub async fn regenerate_recovery_codes(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordCodeInput>,
) -> AppResult<Json<RecoveryCodes>> {
    let recovery_codes = two_factor::regenerate_recovery_codes(
        &state.db,
        &state.secrets,
        &auth.id,
        input.current_password.as_deref(),
        input.code.as_deref(),
    )
    .await?;
    Ok(Json(RecoveryCodes { recovery_codes }))
}

// ---------- App passwords ----------

/// App password for sync clients (CardDAV)
#[derive(Serialize, ToSchema)]
pub struct AppPassword {
    id: String,
    name: String,
    created_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    /// Only in the response to creating it
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    password: Option<String>,
}

impl From<AppPasswordRow> for AppPassword {
    fn from(r: AppPasswordRow) -> Self {
        Self {
            id: r.id,
            name: r.name,
            created_at: time::from_db(&r.created_at),
            last_used_at: r.last_used_at.as_deref().map(time::from_db),
            password: None,
        }
    }
}

/// The account's app passwords, newest first (without the passwords themselves).
#[utoipa::path(get, path = "/auth/app-passwords", operation_id = "list_app_passwords",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = Vec<AppPassword>),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list_app_passwords(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<AppPassword>>> {
    let rows = app_passwords::list(&state.db, &auth.id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize, ToSchema)]
pub struct CreateAppPasswordInput {
    name: String,
    current_password: Option<String>,
}

/// Creates an app password; the password is in this response only.
#[utoipa::path(post, path = "/auth/app-passwords", operation_id = "create_app_password",
    tag = TAG, security(("bearer" = [])),
    request_body = CreateAppPasswordInput,
    responses(
        (status = 201, body = AppPassword),
        (status = 400, body = ErrorBody, description = "Empty name, or too many app passwords"),
        (status = 401, body = ErrorBody, description = "Not signed in, or `current_password` is wrong"),
    ))]
pub async fn create_app_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CreateAppPasswordInput>,
) -> AppResult<(StatusCode, Json<AppPassword>)> {
    let new = app_passwords::create(&state.db, &auth.id, &input.name, input.current_password.as_deref()).await?;
    Ok((
        StatusCode::CREATED,
        Json(AppPassword {
            id: new.id,
            name: new.name,
            created_at: new.created_at,
            last_used_at: None,
            password: Some(new.password),
        }),
    ))
}

/// Deletes an app password: CardDAV clients using it can no longer sign in.
#[utoipa::path(delete, path = "/auth/app-passwords/{id}", operation_id = "delete_app_password",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "App password")),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete_app_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    app_passwords::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
