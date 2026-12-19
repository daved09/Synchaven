//! Synchaven – calendar and contacts backend with REST API and CardDAV.
//!
//! The binary in `main.rs` only parses the command line and calls the functions below.

// Tests set up and check data with their own SQL (see `clippy.toml`)
#![cfg_attr(test, allow(clippy::disallowed_methods, clippy::disallowed_types))]

mod accounts;
mod auth;
mod backup;
mod birthdays;
mod config;
mod contacts;
mod content_line;
mod crypto;
mod dav;
mod db;
mod error;
mod events;
mod export_crypto;
mod fsutil;
mod hex;
mod i18n;
mod ical;
mod logs;
mod models;
mod push;
mod recurrence;
mod reminders;
mod routes;
mod security_headers;
mod server;
mod settings;
mod setup;
mod state;
mod subscriptions;
mod tasks;
mod throttle;
mod time;
mod totp;
mod validate;
mod vcard;

pub(crate) use state::AppState;

// Texts per language from locales/*.json, see the i18n module
rust_i18n::i18n!("locales", fallback = "en");

#[cfg(test)]
#[path = "../test/architecture.rs"]
mod architecture;

pub use backup::run_cli;
pub use server::healthcheck;

/// The OpenAPI description as pretty-printed JSON, e.g. to generate client types from it.
///
/// # Errors
///
/// If the description cannot be serialized.
pub fn openapi_json() -> anyhow::Result<String> {
    Ok(routes::openapi().to_pretty_json()?)
}

/// Starts logging, opens the database and runs the HTTP server until a shutdown signal arrives.
///
/// # Errors
///
/// If the configuration is invalid, the database cannot be opened or migrated, or the server cannot start.
pub async fn run_server() -> anyhow::Result<()> {
    let logs = init_logging();

    tracing::info!("Synchaven {} starting", env!("SYNCHAVEN_VERSION"));
    let config = config::Config::from_env()?;
    tracing::info!("Database: {}", config.db_path().display());
    let db = db::open_for_server(&config.db_path()).await?;
    let state = AppState::new(db, config, logs).await?;
    server::serve(state).await
}

/// Log output to the console and to the buffer shown in the admin page.
fn init_logging() -> &'static logs::LogBuffer {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
    // Lives as long as the process; the admin page reads it through `AppState::logs`
    let logs: &'static logs::LogBuffer = Box::leak(Box::default());
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "synchaven=info,tower_http=warn".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .with(logs)
        .init();
    logs
}
