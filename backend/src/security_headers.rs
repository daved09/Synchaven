//! Security headers on every response: they limit what an injected script could do (CSP),
//! forbid embedding the web UI in other pages (clickjacking) and content-type sniffing.
//! A header already set by the handler is kept.

use axum::http::{HeaderMap, HeaderName, HeaderValue};

/// What the web UI needs: own scripts only, inline styles (Vuetify sets theme and layout that way),
/// contact photos and the favicon as `data:` URLs, downloads via `blob:`, and the update check on GitHub.
pub const CSP: &str = "default-src 'self'; \
    script-src 'self'; \
    style-src 'self' 'unsafe-inline'; \
    img-src 'self' data: blob:; \
    font-src 'self' data:; \
    connect-src 'self' https://api.github.com; \
    worker-src 'self'; \
    manifest-src 'self'; \
    object-src 'none'; \
    base-uri 'self'; \
    form-action 'self'; \
    frame-ancestors 'none'";

const HEADERS: [(&str, &str); 5] = [
    ("content-security-policy", CSP),
    // For browsers without frame-ancestors support
    ("x-frame-options", "DENY"),
    ("x-content-type-options", "nosniff"),
    ("referrer-policy", "strict-origin-when-cross-origin"),
    ("permissions-policy", "camera=(), microphone=(), geolocation=(), payment=()"),
];

pub fn apply(headers: &mut HeaderMap) {
    for (name, value) in HEADERS {
        headers
            .entry(HeaderName::from_static(name))
            .or_insert_with(|| HeaderValue::from_static(value));
    }
}

pub async fn layer(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    let mut res = next.run(req).await;
    apply(res.headers_mut());
    res
}

#[cfg(test)]
#[path = "../test/security_headers.rs"]
mod tests;
