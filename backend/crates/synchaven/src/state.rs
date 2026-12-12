//! Shared state of the request handlers and background tasks.

use std::sync::Arc;

use anyhow::Context;
use sqlx::SqlitePool;

use crate::{dav, logs};
use synchaven_core::{auth, config::Config, crypto, push, throttle};
use synchaven_domain::{birthdays, settings, setup, subscriptions};

#[derive(Clone)]
pub struct AppState {
    pub db: SqlitePool,
    pub config: Arc<Config>,
    pub jwt: Arc<auth::JwtKeys>,
    pub dav_auth: Arc<dav::AuthCache>,
    /// Failed sign-ins per email address (web UI, app, CardDAV)
    pub login_throttle: Arc<throttle::Throttle>,
    pub push: Arc<push::WebPush>,
    /// Settings from the admin page (registration, session lifetime)
    pub settings: Arc<settings::SettingsStore>,
    /// Server start time (for the overview in the admin page)
    pub started_at: chrono::DateTime<chrono::Utc>,
    /// Recent log output (for the admin page)
    pub logs: &'static logs::LogBuffer,
    /// Key for the TOTP secrets in the database
    pub secrets: Arc<crypto::SecretBox>,
    /// One-time token for creating the first account
    pub setup: Arc<setup::Setup>,
    /// Fetches subscribed calendars
    pub subscriptions: Arc<subscriptions::Fetcher>,
}

impl AppState {
    /// Prepares the services on a migrated database: brings the birthday calendars up to date, loads or creates
    /// the keys in the data directory, encrypts left-over plaintext two-factor secrets and prepares the initial
    /// setup.
    pub async fn new(db: SqlitePool, config: Config, logs: &'static logs::LogBuffer) -> anyhow::Result<Self> {
        birthdays::sync_all(&db).await.context("Could not sync birthday calendars")?;

        let push = push::WebPush::load_or_create(
            &config.data_dir,
            config.vapid_subject.clone(),
            concat!("Synchaven/", env!("SYNCHAVEN_VERSION")),
        )?;
        let settings = settings::SettingsStore::load(&db, &config).await.context("Cannot read settings")?;
        let secrets = crypto::SecretBox::load_or_create(&config.data_dir)?;
        let encrypted = crypto::encrypt_plaintext(&db, &secrets).await.context("Cannot encrypt two-factor secrets")?;
        if encrypted > 0 {
            tracing::info!("Encrypted the two-factor secrets of {encrypted} account(s)");
        }
        let setup = setup::Setup::new(&config.data_dir);
        setup.prepare(&db).await.context("Cannot prepare the initial setup")?;
        Ok(Self {
            settings: Arc::new(settings),
            started_at: chrono::Utc::now(),
            logs,
            db,
            push: Arc::new(push),
            jwt: Arc::new(auth::JwtKeys::new(&config.jwt_secret)),
            subscriptions: Arc::new(subscriptions::Fetcher::new(
                config.subscriptions_allow_private,
                concat!("Synchaven/", env!("SYNCHAVEN_VERSION"), " (calendar subscription)"),
            )?),
            config: Arc::new(config),
            dav_auth: Arc::default(),
            login_throttle: Arc::default(),
            secrets: Arc::new(secrets),
            setup: Arc::new(setup),
        })
    }
}
