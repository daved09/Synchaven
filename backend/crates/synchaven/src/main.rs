mod accounts;
mod backup;
mod birthdays;
mod contacts;
mod dav;
mod events;
mod logs;
mod models;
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

pub use state::AppState;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(cmd) = args.first() {
        if cmd == "healthcheck" {
            return server::healthcheck().await;
        }
        // `synchaven openapi` – prints the OpenAPI description, e.g. to generate client types from it
        if cmd == "openapi" {
            println!("{}", routes::openapi().to_pretty_json()?);
            return Ok(());
        }
        if let Some(result) = backup::run_cli(cmd, &args[1..]).await {
            return result;
        }
    }
    let logs = init_logging();

    tracing::info!("Synchaven {} starting", env!("SYNCHAVEN_VERSION"));
    let config = synchaven_core::config::Config::from_env()?;
    tracing::info!("Database: {}", config.db_path().display());
    let db = synchaven_core::db::open_for_server(&config.db_path()).await?;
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
