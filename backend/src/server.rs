//! HTTP server: routing of the REST API, CardDAV and the web UI, middleware, start and shutdown.

use std::time::Duration;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::HeaderValue,
    routing::{any, get_service},
};
use tower_http::{
    compression::{CompressionLayer, DefaultPredicate, Predicate, predicate::NotForContentType},
    cors::{Any, CorsLayer},
    services::{ServeDir, ServeFile},
    trace::TraceLayer,
};

use crate::{config::Config, dav, i18n, routes, security_headers, state::AppState};

/// The complete application: REST API under `/api`, CardDAV under `/dav` and the web UI for everything else.
pub fn router(state: AppState) -> Router {
    let config = &state.config;
    let api = routes::api_router().layer(axum::middleware::from_fn_with_state(state.clone(), routes::revalidate));
    let api = match cors(config) {
        Some(cors) => api.layer(cors),
        None => api,
    };

    // Single-page app: unknown paths serve index.html.
    let index = config.static_dir.join("index.html");
    let spa = ServeDir::new(&config.static_dir).fallback(ServeFile::new(index));

    Router::new()
        .nest("/api", api)
        // CardDAV (DAVx⁵ and others)
        .route("/.well-known/carddav", any(dav::well_known))
        .route("/dav", any(dav::handle))
        .route("/dav/", any(dav::handle))
        .route("/dav/{*path}", any(dav::handle))
        // Some clients first query the start page via PROPFIND
        .route("/", get_service(spa.clone()).fallback(dav::handle))
        .fallback_service(spa)
        .layer(axum::middleware::from_fn(cache_headers))
        .layer(axum::middleware::from_fn(security_headers::layer))
        .layer(axum::middleware::from_fn(i18n::detect))
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
        // ETags stay as they are: CardDAV clients compare a GET's ETag with the one from PROPFIND.
        // WOFF/WOFF2 fonts are compressed already (the prefix covers both).
        .layer(CompressionLayer::new().compress_when(DefaultPredicate::new().and(NotForContentType::new("font/woff"))))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

/// Starts the background tasks, then serves until SIGINT/SIGTERM and lets open requests finish.
pub async fn serve(state: AppState) -> anyhow::Result<()> {
    crate::reminders::spawn(state.clone());
    crate::subscriptions::spawn(state.clone());

    let bind = state.config.bind;
    let app = router(state);
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!("Synchaven listening on http://{bind}");
    axum::serve(listener, app).with_graceful_shutdown(shutdown_signal()).await?;
    tracing::info!("Synchaven stopped");
    Ok(())
}

/// Without `CORS_ORIGINS` no CORS headers are sent: browsers then only allow the web UI of the same origin.
/// Apps and CardDAV clients are not affected by CORS.
fn cors(config: &Config) -> Option<CorsLayer> {
    if config.cors_origins.is_empty() {
        None
    } else if config.cors_origins.iter().any(|o| o == "*") {
        tracing::warn!("CORS_ORIGINS=*: web pages of any origin may call the API");
        Some(CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any))
    } else {
        let origins: Vec<HeaderValue> = config.cors_origins.iter().filter_map(|o| o.parse().ok()).collect();
        Some(CorsLayer::new().allow_origin(origins).allow_methods(Any).allow_headers(Any))
    }
}

/// Hashed build files may be cached permanently, everything else (especially index.html)
/// must be revalidated – otherwise browsers see the old version after an update.
async fn cache_headers(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    use axum::http::header::CACHE_CONTROL;
    let immutable = req.uri().path().starts_with("/assets/");
    let mut res = next.run(req).await;
    if !res.headers().contains_key(CACHE_CONTROL) {
        let value = if immutable { "public, max-age=31536000, immutable" } else { "no-cache" };
        res.headers_mut().insert(CACHE_CONTROL, HeaderValue::from_static(value));
    }
    res
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! { () = ctrl_c => {}, () = terminate => {} }
    tracing::info!("Shutdown signal received, finishing open requests");
}

/// `synchaven healthcheck` – for the Docker HEALTHCHECK (no curl in the image).
///
/// # Errors
///
/// If `BIND_ADDR` is invalid, or the local server doesn't answer `/api/info` with 200 within a few seconds.
pub async fn healthcheck() -> anyhow::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let bind: std::net::SocketAddr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into()).parse()?;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], bind.port()));
    let mut stream = tokio::time::timeout(Duration::from_secs(3), tokio::net::TcpStream::connect(addr)).await??;
    stream.write_all(b"GET /api/info HTTP/1.0\r\nHost: localhost\r\n\r\n").await?;
    let mut buf = vec![0u8; 64];
    let n = tokio::time::timeout(Duration::from_secs(3), stream.read(&mut buf)).await??;
    let head = String::from_utf8_lossy(&buf[..n]);
    anyhow::ensure!(head.contains(" 200 "), "Unexpected response: {head}");
    Ok(())
}

#[cfg(test)]
#[path = "../test/server.rs"]
mod tests;
