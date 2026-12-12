//! The `AuthUser` extractor: add it as handler argument to require sign-in.

use axum::{extract::FromRequestParts, http::request::Parts};
use synchaven_core::i18n::tr;

use crate::AppState;
use synchaven_core::{auth::revoked, error::AppError};

/// Signed-in user, determined from `Authorization: Bearer <token>`.
pub struct AuthUser {
    pub id: String,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized(tr!("auth.required")))?;
        let token = header
            .strip_prefix("Bearer ")
            .or_else(|| header.strip_prefix("bearer "))
            .ok_or_else(|| AppError::Unauthorized(tr!("auth.bearer_expected")))?;
        let (id, issued_at) = state.jwt.verify(token.trim())?;

        // Make sure the user still exists (e.g. after deletion), is not disabled
        // and the token has not been revoked by "sign out everywhere" or a password reset.
        let row: Option<(bool, Option<i64>)> =
            sqlx::query_as("SELECT disabled, tokens_valid_after FROM users WHERE id = ?")
                .bind(&id)
                .fetch_optional(&state.db)
                .await?;
        match row {
            None => Err(AppError::Unauthorized(tr!("auth.user_gone"))),
            Some((true, _)) => Err(AppError::Unauthorized(tr!("auth.account_disabled"))),
            Some((false, after)) if revoked(issued_at, after) => Err(AppError::Unauthorized(tr!("auth.session_ended"))),
            Some(_) => Ok(AuthUser { id }),
        }
    }
}
