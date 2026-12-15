//! Manage the browsers' Web Push subscriptions.

use crate::i18n::tr;
use std::time::Duration;

use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    AppState,
    auth::AuthUser,
    error::{AppError, AppResult, ErrorBody},
    push::{Outcome, Subscription},
    time,
};

const TAG: &str = "push";

/// The Web Push routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new().routes(routes!(public_key)).routes(routes!(subscribe, unsubscribe)).routes(routes!(test))
}

#[derive(Serialize, ToSchema)]
pub struct PushPublicKey {
    /// For `pushManager.subscribe({ applicationServerKey })`
    public_key: String,
}

/// The server's public VAPID key.
#[utoipa::path(get, path = "/push/public-key", operation_id = "get_push_public_key",
    tag = TAG,
    responses((status = 200, body = PushPublicKey)))]
pub async fn public_key(State(state): State<AppState>) -> Json<PushPublicKey> {
    Json(PushPublicKey { public_key: state.push.public_key.clone() })
}

/// Keys of a push subscription, as in `PushSubscription.toJSON()`
#[derive(Deserialize, ToSchema)]
#[schema(as = PushKeys)]
pub struct Keys {
    p256dh: String,
    auth: String,
}

/// A browser's subscription as returned by `PushSubscription.toJSON()`, plus its time zone
#[derive(Deserialize, ToSchema)]
#[schema(as = PushSubscriptionInput)]
pub struct SubscribeInput {
    endpoint: String,
    keys: Keys,
    /// The browser's IANA time zone, e.g. `Europe/Berlin`
    /// The browser's IANA time zone, e.g. `Europe/Berlin` (default `UTC`): reminders of all-day events and tasks
    /// arrive at their time in this zone
    timezone: Option<String>,
    /// The browser's user agent, stored with the subscription (at most 300 characters)
    #[serde(default)]
    user_agent: String,
}

/// The server calls the endpoint itself – only allow HTTPS addresses of public hosts.
fn validate_endpoint(endpoint: &str) -> AppResult<()> {
    let bad = || AppError::BadRequest(tr!("push.invalid_endpoint"));
    let url = reqwest::Url::parse(endpoint).map_err(|_| bad())?;
    if url.scheme() != "https" || endpoint.len() > 2000 {
        return Err(bad());
    }
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let is_ip = host.starts_with('[') || host.parse::<std::net::IpAddr>().is_ok();
    #[expect(clippy::case_sensitive_file_extension_comparisons, reason = "host name suffixes; `host` is lowercase")]
    let local = host.ends_with(".local") || host.ends_with(".localhost");
    if is_ip || !host.contains('.') || local {
        return Err(bad());
    }
    Ok(())
}

/// Subscribes this browser to reminders of the signed-in user. An endpoint subscribed before (also by another user)
/// now belongs to this user.
#[utoipa::path(post, path = "/push/subscriptions", operation_id = "subscribe_push",
    tag = TAG, security(("bearer" = [])),
    request_body = SubscribeInput,
    responses(
        (status = 204),
        (status = 400, body = ErrorBody, description = "Endpoint is not an HTTPS address of a public host, or invalid keys"),
        (status = 401, body = ErrorBody),
    ))]
pub async fn subscribe(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<SubscribeInput>,
) -> AppResult<StatusCode> {
    validate_endpoint(&input.endpoint)?;
    if input.keys.p256dh.len() > 200 || input.keys.auth.len() > 100 {
        return Err(AppError::BadRequest(tr!("push.invalid_keys")));
    }
    let tz = input.timezone.as_deref().and_then(time::parse_tz).map_or_else(|| "UTC".into(), |t| t.name().to_string());
    let ua: String = input.user_agent.chars().take(300).collect();
    let now = time::to_db(time::now());
    // A browser can switch users: the endpoint always belongs to the one who subscribed last.
    sqlx::query(
        "INSERT INTO push_subscriptions (id, user_id, endpoint, p256dh, auth, timezone, user_agent, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(endpoint) DO UPDATE SET user_id = excluded.user_id, p256dh = excluded.p256dh,
            auth = excluded.auth, timezone = excluded.timezone, user_agent = excluded.user_agent,
            updated_at = excluded.updated_at",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(&auth.id)
    .bind(&input.endpoint)
    .bind(input.keys.p256dh.trim())
    .bind(input.keys.auth.trim())
    .bind(tz)
    .bind(ua)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[schema(as = PushEndpoint)]
pub struct EndpointInput {
    endpoint: String,
}

/// Ends this browser's subscription (nothing happens if it doesn't exist).
#[utoipa::path(delete, path = "/push/subscriptions", operation_id = "unsubscribe_push",
    tag = TAG, security(("bearer" = [])),
    request_body = EndpointInput,
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
    ))]
pub async fn unsubscribe(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<EndpointInput>,
) -> AppResult<StatusCode> {
    sqlx::query("DELETE FROM push_subscriptions WHERE endpoint = ? AND user_id = ?")
        .bind(&input.endpoint)
        .bind(&auth.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize, ToSchema)]
#[schema(as = PushTestInput)]
pub struct TestInput {
    /// Only send to this browser (otherwise to all of the user's browsers)
    endpoint: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct PushTestResult {
    /// Browsers the notification was sent to
    sent: u32,
}

/// Sends a test notification.
#[utoipa::path(post, path = "/push/test", operation_id = "test_push",
    tag = TAG, security(("bearer" = [])),
    request_body = TestInput,
    responses(
        (status = 200, body = PushTestResult),
        (status = 400, body = ErrorBody, description = "No subscribed browser, or the push service rejected it"),
        (status = 401, body = ErrorBody),
    ))]
pub async fn test(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TestInput>,
) -> AppResult<Json<PushTestResult>> {
    let subs: Vec<(String, String, String, String)> =
        sqlx::query_as("SELECT id, endpoint, p256dh, auth FROM push_subscriptions WHERE user_id = ?")
            .bind(&auth.id)
            .fetch_all(&state.db)
            .await?;
    let body = json!({
        "type": "test",
        "title": "Synchaven",
        "body": "Benachrichtigungen sind eingerichtet.",
    })
    .to_string();
    let mut sent = 0;
    for (id, endpoint, p256dh, key) in &subs {
        if input.endpoint.as_ref().is_some_and(|e| e != endpoint) {
            continue;
        }
        let target = Subscription { endpoint, p256dh, auth: key };
        match state.push.send(&target, body.as_bytes(), Duration::from_secs(300)).await {
            Ok(Outcome::Sent) => sent += 1,
            Ok(Outcome::Gone) => {
                sqlx::query("DELETE FROM push_subscriptions WHERE id = ?").bind(id).execute(&state.db).await?;
            }
            Err(e) => {
                tracing::warn!("Test push failed: {e:#}");
                return Err(AppError::BadRequest(tr!("push.rejected", error = e)));
            }
        }
    }
    if sent == 0 {
        return Err(AppError::BadRequest(tr!("push.not_subscribed")));
    }
    Ok(Json(PushTestResult { sent }))
}
