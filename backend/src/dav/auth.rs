//! HTTP Basic sign-in of CardDAV clients with an app password or – only while two-factor authentication is off –
//! the account password, with a cache of recent sign-ins and the shared sign-in throttle.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::{auth::verify_password, error::AppResult, i18n::tr, models::UserRow, AppState};
use axum::{
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use rand::RngCore;
use sha2::Sha256;

/// Cache of successful sign-ins: sync clients send the password with every
/// request, but Argon2 is deliberately slow.
///
/// Entries are keyed by an HMAC under a random key that only lives in this process, so a leaked
/// memory image does not allow a fast offline guess of the password.
pub struct AuthCache {
    entries: Mutex<HashMap<String, Instant>>,
    key: [u8; 32],
}

impl Default for AuthCache {
    fn default() -> Self {
        let mut key = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key);
        Self { entries: Mutex::default(), key }
    }
}

impl AuthCache {
    /// Discard all cached sign-ins (e.g. after a database import)
    pub fn clear(&self) {
        self.entries().clear();
    }

    /// The map stays usable even if a thread panicked while holding the lock: it holds no invariant that could
    /// be left broken, at worst a sign-in is checked again.
    fn entries(&self) -> std::sync::MutexGuard<'_, HashMap<String, Instant>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_cached(&self, key: &str) -> bool {
        self.entries().get(key).is_some_and(|exp| *exp > Instant::now())
    }

    fn remember(&self, key: String) {
        let mut map = self.entries();
        let now = Instant::now();
        if map.len() > 1000 {
            map.retain(|_, exp| *exp > now);
        }
        map.insert(key, now + AUTH_TTL);
    }

    fn key_for(&self, email: &str, password: &str, hash: &str) -> String {
        // The stored hash is part of the key: after a password change the entry no longer matches.
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.key).expect("HMAC accepts keys of any length");
        mac.update(format!("{email}\0{password}\0{hash}").as_bytes());
        mac.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
}

const AUTH_TTL: Duration = Duration::from_secs(15 * 60);

pub(super) struct DavUser {
    pub id: String,
    pub name: String,
}

/// Result of the Basic authentication of a request
pub(super) enum DavAuth {
    User(DavUser),
    /// Missing or wrong credentials
    Denied,
    /// Too many failed attempts for this address: try again after the waiting time
    Throttled(std::time::Duration),
}

pub(super) async fn authenticate(state: &AppState, headers: &HeaderMap) -> AppResult<DavAuth> {
    let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return Ok(DavAuth::Denied);
    };
    let Some(b64) = value.strip_prefix("Basic ").or_else(|| value.strip_prefix("basic ")) else {
        return Ok(DavAuth::Denied);
    };
    let Some(decoded) =
        base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok().and_then(|b| String::from_utf8(b).ok())
    else {
        return Ok(DavAuth::Denied);
    };
    let Some((email, password)) = decoded.split_once(':') else { return Ok(DavAuth::Denied) };
    let email = email.trim().to_lowercase();
    let Some(user) = sqlx::query_as::<_, UserRow>("SELECT * FROM users WHERE email = ?")
        .bind(&email)
        .fetch_optional(&state.db)
        .await?
    else {
        // Counted like a wrong password, so the answer doesn't reveal whether the account exists
        if let Err(wait) = state.login_throttle.check(&email) {
            return Ok(DavAuth::Throttled(wait));
        }
        state.login_throttle.failure(&email);
        tracing::warn!("CardDAV: rejected sign-in with unknown email address");
        return Ok(DavAuth::Denied);
    };
    if user.disabled {
        tracing::warn!("CardDAV: rejected sign-in to disabled account {}", user.id);
        return Ok(DavAuth::Denied);
    }

    // App passwords are long random strings: a SHA-256 lookup is enough, no cache needed – a deleted one
    // stops working immediately. They can't be guessed, so they are not throttled: someone guessing the account
    // password doesn't stop sync clients that use one.
    if let Some(app_id) = app_password(state, &user.id, password).await? {
        tracing::debug!("CardDAV: account {} signed in with app password {app_id}", user.id);
        return Ok(DavAuth::User(DavUser { id: user.id, name: user.name }));
    }
    if user.totp_secret.is_some() {
        tracing::warn!(
            "CardDAV: rejected sign-in for account {}: two-factor authentication is on, an app password is needed",
            user.id
        );
        return Ok(DavAuth::Denied);
    }

    let key = state.dav_auth.key_for(&email, password, &user.password_hash);
    let cached = state.dav_auth.is_cached(&key);
    // A cached sign-in was confirmed with the correct password recently: it is not throttled either
    if !cached {
        if let Err(wait) = state.login_throttle.check(&email) {
            tracing::warn!("CardDAV: sign-in for account {} refused: too many failed attempts", user.id);
            return Ok(DavAuth::Throttled(wait));
        }
        let (password, hash) = (password.to_string(), user.password_hash.clone());
        let ok = tokio::task::spawn_blocking(move || verify_password(&password, &hash)).await.unwrap_or(false);
        if !ok {
            state.login_throttle.failure(&email);
            tracing::warn!("CardDAV: failed sign-in for account {}: wrong password", user.id);
            return Ok(DavAuth::Denied);
        }
        state.login_throttle.success(&email);
        tracing::debug!("CardDAV: account {} signed in", user.id);
        state.dav_auth.remember(key);
    }
    Ok(DavAuth::User(DavUser { id: user.id, name: user.name }))
}

/// ID of the account's app password `password`, if it is one; records its use (at most once per hour).
async fn app_password(state: &AppState, user_id: &str, password: &str) -> AppResult<Option<String>> {
    let hash = crate::totp::hash_code(password);
    let id: Option<(String,)> = sqlx::query_as("SELECT id FROM app_passwords WHERE user_id = ? AND password_hash = ?")
        .bind(user_id)
        .bind(&hash)
        .fetch_optional(&state.db)
        .await?;
    let Some((id,)) = id else { return Ok(None) };
    let now = crate::time::now();
    sqlx::query(
        "UPDATE app_passwords SET last_used_at = ? WHERE id = ? AND (last_used_at IS NULL OR last_used_at < ?)",
    )
    .bind(crate::time::to_db(now))
    .bind(&id)
    .bind(crate::time::to_db(now - chrono::Duration::hours(1)))
    .execute(&state.db)
    .await?;
    Ok(Some(id))
}

pub(super) fn unauthorized() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, "Basic realm=\"Synchaven\", charset=\"UTF-8\"")],
        tr!("auth.required"),
    )
        .into_response()
}

pub(super) fn too_many_attempts(wait: std::time::Duration) -> Response {
    (
        StatusCode::TOO_MANY_REQUESTS,
        [(header::RETRY_AFTER, wait.as_secs().max(1).to_string())],
        tr!("auth.too_many_attempts", minutes = crate::throttle::minutes(wait)),
    )
        .into_response()
}
