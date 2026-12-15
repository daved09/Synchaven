use std::{net::SocketAddr, path::PathBuf};

use anyhow::Context;
use rand::RngCore;

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub data_dir: PathBuf,
    pub static_dir: PathBuf,
    pub jwt_secret: String,
    pub token_ttl_days: i64,
    pub allow_registration: bool,
    /// Origins of other web pages that may call the API; empty = only the web UI itself (same origin)
    pub cors_origins: Vec<String>,
    /// Contact address for push services (VAPID `sub`), `mailto:` or `https:`
    pub vapid_subject: String,
    /// Calendar subscriptions may fetch addresses in private networks (home network, localhost)
    pub subscriptions_allow_private: bool,
}

/// Prints all fields except the JWT secret, so it cannot end up in logs or error messages.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("bind", &self.bind)
            .field("data_dir", &self.data_dir)
            .field("static_dir", &self.static_dir)
            .field("jwt_secret", &"[redacted]")
            .field("token_ttl_days", &self.token_ttl_days)
            .field("allow_registration", &self.allow_registration)
            .field("cors_origins", &self.cors_origins)
            .field("vapid_subject", &self.vapid_subject)
            .field("subscriptions_allow_private", &self.subscriptions_allow_private)
            .finish()
    }
}

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).ok().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| default.to_string())
}

/// Data directory from `DATA_DIR` (default `./data`)
pub fn data_dir_from_env() -> PathBuf {
    PathBuf::from(env_or("DATA_DIR", "./data"))
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let bind = env_or("BIND_ADDR", "0.0.0.0:8080").parse().context("Invalid BIND_ADDR")?;
        let data_dir = data_dir_from_env();
        std::fs::create_dir_all(&data_dir).context("Cannot create DATA_DIR")?;
        let static_dir = PathBuf::from(env_or("STATIC_DIR", "./static"));
        let token_ttl_days = env_or("TOKEN_TTL_DAYS", "30").parse().context("Invalid TOKEN_TTL_DAYS")?;
        let allow_registration =
            matches!(env_or("ALLOW_REGISTRATION", "false").to_lowercase().as_str(), "1" | "true" | "yes" | "ja");
        let cors_origins =
            env_or("CORS_ORIGINS", "").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();

        if std::env::var("ADMIN_EMAILS").is_ok_and(|v| !v.trim().is_empty()) {
            tracing::warn!(
                "ADMIN_EMAILS is no longer evaluated: the administrator is the first account, created with the setup token \
                 (the oldest one for existing databases)"
            );
        }

        let subscriptions_allow_private = matches!(
            env_or("SUBSCRIPTIONS_ALLOW_PRIVATE", "false").to_lowercase().as_str(),
            "1" | "true" | "yes" | "ja"
        );

        let vapid_subject = env_or("VAPID_SUBJECT", "mailto:synchaven@example.org");

        let jwt_secret = match std::env::var("JWT_SECRET").ok().filter(|s| !s.is_empty()) {
            Some(s) if s.len() >= 32 => s,
            Some(_) => {
                tracing::warn!(
                    "JWT_SECRET is shorter than 32 characters and is ignored; using the secret in the data directory"
                );
                load_or_create_secret(&data_dir)?
            }
            None => load_or_create_secret(&data_dir)?,
        };

        Ok(Self {
            bind,
            data_dir,
            static_dir,
            jwt_secret,
            token_ttl_days,
            allow_registration,
            cors_origins,
            vapid_subject,
            subscriptions_allow_private,
        })
    }

    pub fn db_path(&self) -> PathBuf {
        self.data_dir.join("synchaven.db")
    }
}

/// Without JWT_SECRET, a random secret is stored in the data directory
/// so tokens survive a container restart.
fn load_or_create_secret(data_dir: &std::path::Path) -> anyhow::Result<String> {
    let path = data_dir.join("jwt_secret");
    if let Ok(s) = std::fs::read_to_string(&path) {
        let s = s.trim().to_string();
        if s.len() >= 32 {
            return Ok(s);
        }
    }
    let mut bytes = [0u8; 48];
    rand::thread_rng().fill_bytes(&mut bytes);
    let secret: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(&path, &secret).with_context(|| {
        format!(
            "Cannot save {} – does the process have write permission for {}? \
             (Docker: set PUID/PGID to the owner of the data directory)",
            path.display(),
            data_dir.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    tracing::info!("Generated new JWT secret in {}", path.display());
    Ok(secret)
}
