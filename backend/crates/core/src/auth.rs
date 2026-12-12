//! Password hashing, JWT creation and verification. The `AuthUser` extractor is in `routes/extract.rs`.

use crate::i18n::tr;
use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

pub struct JwtKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    iat: i64,
    exp: i64,
    /// Issue time in Unix milliseconds: `iat` has whole seconds only, too coarse to tell a token issued just
    /// before "sign out everywhere" from one issued just after it. Missing in tokens of older versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    iat_ms: Option<i64>,
}

impl JwtKeys {
    pub fn new(secret: &str) -> Self {
        Self {
            encoding: EncodingKey::from_secret(secret.as_bytes()),
            decoding: DecodingKey::from_secret(secret.as_bytes()),
        }
    }

    /// Issues a token that is valid for `ttl_days` days (admin setting).
    pub fn issue(&self, user_id: &str, ttl_days: i64) -> Result<(String, chrono::DateTime<Utc>), AppError> {
        let now = Utc::now();
        let exp = now + Duration::days(ttl_days);
        let claims = Claims {
            sub: user_id.to_string(),
            iat: now.timestamp(),
            exp: exp.timestamp(),
            iat_ms: Some(now.timestamp_millis()),
        };
        let token = encode(&Header::default(), &claims, &self.encoding).map_err(|e| AppError::Internal(e.into()))?;
        Ok((token, exp))
    }

    /// User ID and issue time (Unix milliseconds) of a valid token
    pub fn verify(&self, token: &str) -> Result<(String, i64), AppError> {
        decode::<Claims>(token, &self.decoding, &Validation::default())
            .map(|d| (d.claims.sub, d.claims.iat_ms.unwrap_or(d.claims.iat * 1000)))
            .map_err(|_| AppError::Unauthorized(tr!("auth.token_invalid")))
    }
}

/// Value for `users.tokens_valid_after` that ends all sessions issued until now (Unix milliseconds)
pub fn revoke_tokens_now() -> i64 {
    Utc::now().timestamp_millis()
}

/// Was a token issued at `issued_at_ms` ended by "sign out everywhere" or a new password at `valid_after_ms`?
pub fn revoked(issued_at_ms: i64, valid_after_ms: Option<i64>) -> bool {
    valid_after_ms.is_some_and(|after| issued_at_ms < after)
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(anyhow::anyhow!("Hashing failed: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

#[cfg(test)]
#[path = "../test/auth.rs"]
mod tests;
