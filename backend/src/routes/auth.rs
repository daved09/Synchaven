//! Registration, sign-in and the own profile. The rules are in [`crate::accounts`].

use axum::{extract::State, http::StatusCode, Json};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::{
    accounts::{self, ProfileUpdate, Registration},
    auth::AuthUser,
    error::AppResult,
    models::{User, UserRow},
    AppState,
};

#[derive(Deserialize)]
pub struct LoginInput {
    email: String,
    password: String,
    /// Code of the authenticator app or a recovery code – only for accounts with two-factor authentication.
    /// Without it, such an account gets the error `totp_required` after a correct password.
    code: Option<String>,
}

#[derive(Serialize)]
pub struct AuthResponse {
    token: String,
    token_type: &'static str,
    expires_at: DateTime<Utc>,
    user: User,
}

/// Response of `PUT /auth/me`. After a password change all other sessions end; the client continues with the
/// new token included here.
#[derive(Serialize)]
pub struct UpdateMeResponse {
    #[serde(flatten)]
    user: User,
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    expires_at: Option<DateTime<Utc>>,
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
pub async fn refresh(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<AuthResponse>> {
    accounts::touch_login(&state.db, &auth.id).await?;
    respond(&state, accounts::load(&state.db, &auth.id).await?)
}

pub async fn register(
    State(state): State<AppState>,
    Json(input): Json<Registration>,
) -> AppResult<(StatusCode, Json<AuthResponse>)> {
    let user = accounts::register(&state, input).await?;
    Ok((StatusCode::CREATED, respond(&state, user)?))
}

pub async fn login(State(state): State<AppState>, Json(input): Json<LoginInput>) -> AppResult<Json<AuthResponse>> {
    let user = accounts::sign_in(&state, &input.email, &input.password, input.code.as_deref()).await?;
    respond(&state, user)
}

pub async fn me(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<User>> {
    Ok(Json(accounts::load(&state.db, &auth.id).await?.into()))
}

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
