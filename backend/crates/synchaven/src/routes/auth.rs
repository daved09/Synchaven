//! Registration, sign-in and the own profile. The rules are in [`synchaven_domain::accounts`].

use axum::{extract::State, http::StatusCode, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{routes::extract::AuthUser, AppState};
use synchaven_core::error::{AppResult, ErrorBody};
use synchaven_domain::{
    accounts::{self, ProfileUpdate, Registration},
    models::{User, UserRow},
};

const TAG: &str = "account";

/// Registration, sign-in and profile routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(register))
        .routes(routes!(login))
        .routes(routes!(me, update_me))
        .routes(routes!(refresh))
}

#[derive(Deserialize, ToSchema)]
pub struct LoginInput {
    email: String,
    password: String,
    /// Code of the authenticator app or a recovery code – only for accounts with two-factor authentication.
    /// Without it, such an account gets the error `totp_required` after a correct password.
    code: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct AuthResponse {
    /// Send as `Authorization: Bearer <token>`
    token: String,
    #[schema(value_type = TokenType)]
    token_type: &'static str,
    expires_at: DateTime<Utc>,
    user: User,
}

/// Response of `PUT /auth/me`. After a password change all other sessions end; the client continues with the
/// new token included here.
#[derive(Serialize, ToSchema)]
pub struct UpdateMeResponse {
    #[serde(flatten)]
    user: User,
    /// Only after a password change: the new token of this session
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    token: Option<String>,
    /// Only after a password change: when the new token expires
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    expires_at: Option<DateTime<Utc>>,
}

/// Type of the token
// Only for the OpenAPI description; it is always `Bearer`.
#[allow(dead_code)]
#[derive(ToSchema)]
pub enum TokenType {
    Bearer,
}

/// A new session token for the account, valid as long as the admin setting says.
fn issue(state: &AppState, user_id: &str) -> AppResult<(String, DateTime<Utc>)> {
    state.jwt.issue(user_id, state.settings.get().token_ttl_days)
}

fn respond(state: &AppState, user: UserRow) -> AppResult<Json<AuthResponse>> {
    let (token, expires_at) = issue(state, &user.id)?;
    Ok(Json(AuthResponse { token, token_type: "Bearer", expires_at, user: user.into() }))
}

/// New token for the signed-in session – so clients such as the Android sync stay signed in
/// without storing the password.
#[utoipa::path(post, path = "/auth/refresh", operation_id = "refresh_token",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = AuthResponse),
        (status = 401, body = ErrorBody),
    ))]
pub async fn refresh(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<AuthResponse>> {
    accounts::touch_login(&state.db, &auth.id).await?;
    respond(&state, accounts::load(&state.db, &auth.id).await?)
}

/// Registers an account and signs it in. The first account needs `setup_token` and becomes administrator; later
/// ones only while registration is open (`allow_registration` in `/info`).
#[utoipa::path(post, path = "/auth/register", operation_id = "register",
    tag = TAG,
    request_body = Registration,
    responses(
        (status = 201, body = AuthResponse),
        (status = 400, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Registration is closed, or the setup token is missing or wrong"),
        (status = 409, body = ErrorBody, description = "Email already registered"),
    ))]
pub async fn register(
    State(state): State<AppState>,
    Json(input): Json<Registration>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let user = accounts::register(&state.db, &state.settings, &state.setup, input).await?;
    Ok((StatusCode::CREATED, respond(&state, user)?))
}

/// Signs in with email and password (and the second factor, if the account has one).
#[utoipa::path(post, path = "/auth/login", operation_id = "login",
    tag = TAG,
    request_body = LoginInput,
    responses(
        (status = 200, body = AuthResponse),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody,
            description = "`unauthorized` (wrong email or password), `totp_required` (send `code`) or `totp_invalid`"),
        (status = 403, body = ErrorBody, description = "Account disabled"),
        (status = 429, body = ErrorBody, description = "Too many failed attempts"),
    ))]
pub async fn login(State(state): State<AppState>, Json(input): Json<LoginInput>) -> AppResult<Json<AuthResponse>> {
    let user = accounts::sign_in(
        &state.db,
        &state.login_throttle,
        &state.secrets,
        &input.email,
        &input.password,
        input.code.as_deref(),
    )
    .await?;
    respond(&state, user)
}

/// The signed-in account.
#[utoipa::path(get, path = "/auth/me", operation_id = "get_me",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = User),
        (status = 401, body = ErrorBody),
    ))]
pub async fn me(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<User>> {
    Ok(Json(accounts::load(&state.db, &auth.id).await?.into()))
}

/// Changes the own account; missing fields keep their value.
#[utoipa::path(put, path = "/auth/me", operation_id = "update_me",
    tag = TAG, security(("bearer" = [])),
    request_body = ProfileUpdate,
    responses(
        (status = 200, body = UpdateMeResponse),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody, description = "Not signed in, or `current_password` is wrong"),
        (status = 409, body = ErrorBody, description = "Email already registered"),
    ))]
pub async fn update_me(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ProfileUpdate>,
) -> AppResult<Json<UpdateMeResponse>> {
    let password_changed = accounts::update_profile(&state.db, &auth.id, input).await?;
    let user = accounts::load(&state.db, &auth.id).await?;
    let (token, expires_at) = if password_changed {
        let (token, exp) = issue(&state, &user.id)?;
        (Some(token), Some(exp))
    } else {
        (None, None)
    };
    Ok(Json(UpdateMeResponse { user: user.into(), token, expires_at }))
}
