//! Two-factor authentication (TOTP) and app passwords of the signed-in account. The rules are in
//! [`crate::accounts::two_factor`] and [`crate::accounts::app_passwords`].

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use base64::Engine;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    accounts::{
        app_passwords::{self, AppPasswordRow},
        two_factor,
    },
    auth::AuthUser,
    error::AppResult,
    time, AppState,
};

// ---------- TOTP ----------

#[derive(Serialize)]
pub struct TotpStatus {
    enabled: bool,
    /// Unused recovery codes (0 if two-factor authentication is off)
    recovery_codes_left: usize,
}

/// `GET /api/auth/totp`
pub async fn status(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<TotpStatus>> {
    let (enabled, recovery_codes_left) = two_factor::status(&state.db, &auth.id).await?;
    Ok(Json(TotpStatus { enabled, recovery_codes_left }))
}

#[derive(Deserialize)]
pub struct PasswordInput {
    current_password: Option<String>,
}

#[derive(Serialize)]
pub struct TotpSetup {
    /// Base32 secret for entering it by hand
    secret: String,
    /// `otpauth://` link – on phones it opens the authenticator app directly
    otpauth_uri: String,
    /// QR code of `otpauth_uri` as `data:image/svg+xml;base64,…`
    qr_code: String,
}

/// `POST /api/auth/totp/setup` – starts the setup with a new secret. Two-factor authentication is only
/// on after `enable` confirmed a code of it.
pub async fn setup(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordInput>,
) -> AppResult<Json<TotpSetup>> {
    let s = two_factor::start_setup(&state.db, &state.secrets, &auth.id, input.current_password.as_deref()).await?;
    let qr_code = format!("data:image/svg+xml;base64,{}", base64::engine::general_purpose::STANDARD.encode(s.qr_svg));
    Ok(Json(TotpSetup { secret: s.secret, otpauth_uri: s.otpauth_uri, qr_code }))
}

#[derive(Deserialize)]
pub struct EnableInput {
    code: String,
}

#[derive(Serialize)]
pub struct RecoveryCodes {
    /// Shown only this once; each code replaces one code of the authenticator app once
    recovery_codes: Vec<String>,
}

/// `POST /api/auth/totp/enable` – confirms the setup with a code of the app
pub async fn enable(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<EnableInput>,
) -> AppResult<Json<RecoveryCodes>> {
    let recovery_codes = two_factor::enable(&state.db, &state.secrets, &auth.id, &input.code).await?;
    Ok(Json(RecoveryCodes { recovery_codes }))
}

#[derive(Deserialize)]
pub struct PasswordCodeInput {
    current_password: Option<String>,
    code: Option<String>,
}

/// `POST /api/auth/totp/disable` – needs the password and a code (or a recovery code)
pub async fn disable(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordCodeInput>,
) -> AppResult<StatusCode> {
    two_factor::disable(&state, &auth.id, input.current_password.as_deref(), input.code.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/auth/totp/recovery-codes` – new recovery codes; the old ones become invalid
pub async fn regenerate_recovery_codes(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<PasswordCodeInput>,
) -> AppResult<Json<RecoveryCodes>> {
    let recovery_codes = two_factor::regenerate_recovery_codes(
        &state,
        &auth.id,
        input.current_password.as_deref(),
        input.code.as_deref(),
    )
    .await?;
    Ok(Json(RecoveryCodes { recovery_codes }))
}

// ---------- App passwords ----------

#[derive(Serialize)]
pub struct AppPassword {
    id: String,
    name: String,
    created_at: DateTime<Utc>,
    last_used_at: Option<DateTime<Utc>>,
    /// Only in the response to creating it
    #[serde(skip_serializing_if = "Option::is_none")]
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

/// `GET /api/auth/app-passwords` – newest first
pub async fn list_app_passwords(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<AppPassword>>> {
    let rows = app_passwords::list(&state.db, &auth.id).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize)]
pub struct CreateAppPasswordInput {
    name: String,
    current_password: Option<String>,
}

/// `POST /api/auth/app-passwords` – the password is in the response only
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

/// `DELETE /api/auth/app-passwords/{id}` – CardDAV clients using it can no longer sign in
pub async fn delete_app_password(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    app_passwords::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
