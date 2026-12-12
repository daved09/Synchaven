//! A real server on a free local port with its own data directory and database, plus a few helpers to call it.

use std::path::PathBuf;

use reqwest::{header::HeaderMap, Method, StatusCode};
use serde_json::Value;

use crate::state::AppState;
use synchaven_core::config::Config;

pub struct TestApp {
    pub state: AppState,
    base: String,
    client: reqwest::Client,
    dir: PathBuf,
}

/// A signed-in account: `token` for the REST API, `app_password` for CardDAV
#[derive(Clone)]
pub struct TestUser {
    pub id: String,
    pub token: String,
    pub app_password: String,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: String,
}

impl Reply {
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|e| panic!("not JSON ({e}): {}", self.body))
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }
}

impl TestApp {
    pub async fn start() -> Self {
        let dir = std::env::temp_dir().join(format!("synchaven-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("static")).unwrap();
        let config = Config {
            bind: "127.0.0.1:0".parse().unwrap(),
            data_dir: dir.clone(),
            static_dir: dir.join("static"),
            jwt_secret: "test-secret-test-secret-test-secret".into(),
            token_ttl_days: 30,
            allow_registration: false,
            cors_origins: vec![],
            vapid_subject: "mailto:test@example.org".into(),
            // Subscriptions in the tests fetch files from this server itself
            subscriptions_allow_private: true,
        };
        let db = synchaven_core::db::open_for_server(&config.db_path()).await.unwrap();
        let logs: &'static crate::logs::LogBuffer = Box::leak(Box::default());
        let state = AppState::new(db, config, logs).await.unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let app = crate::server::router(state.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap();
        Self { state, base, client, dir }
    }

    /// Address of a path on this server
    pub fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// Writes a file that the server delivers as part of the web UI (`/name`); `None` removes it.
    pub fn static_file(&self, name: &str, content: Option<&str>) {
        let path = self.state.config.static_dir.join(name);
        match content {
            Some(c) => std::fs::write(path, c).unwrap(),
            None => std::fs::remove_file(path).unwrap(),
        }
    }

    /// Creates an account directly in the database (no slow Argon2 hash) with an app password for CardDAV.
    pub async fn user(&self, email: &str) -> TestUser {
        let id = uuid::Uuid::new_v4().to_string();
        let now = synchaven_core::time::to_db(synchaven_core::time::now());
        sqlx::query(
            "INSERT INTO users (id, email, name, password_hash, created_at, updated_at) VALUES (?, ?, ?, 'x', ?, ?)",
        )
        .bind(&id)
        .bind(email)
        .bind(email.split('@').next().unwrap())
        .bind(&now)
        .bind(&now)
        .execute(&self.state.db)
        .await
        .unwrap();
        let app_password = format!("app-{}", uuid::Uuid::new_v4());
        sqlx::query(
            "INSERT INTO app_passwords (id, user_id, name, password_hash, created_at) VALUES (?, ?, 'test', ?, ?)",
        )
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(&id)
        .bind(synchaven_core::totp::hash_code(&app_password))
        .bind(&now)
        .execute(&self.state.db)
        .await
        .unwrap();
        let (token, _) = self.state.jwt.issue(&id, 30).unwrap();
        TestUser { id, token, app_password }
    }

    /// Like [`TestApp::user`], with a real (Argon2) password for the sign-in endpoints.
    pub async fn user_with_password(&self, email: &str, password: &str) -> TestUser {
        let user = self.user(email).await;
        let hash = synchaven_core::auth::hash_password(password).unwrap();
        sqlx::query("UPDATE users SET password_hash = ? WHERE id = ?")
            .bind(hash)
            .bind(&user.id)
            .execute(&self.state.db)
            .await
            .unwrap();
        user
    }

    pub async fn send(&self, method: &str, path: &str, headers: &[(&str, &str)], body: impl Into<String>) -> Reply {
        let mut req =
            self.client.request(Method::from_bytes(method.as_bytes()).unwrap(), format!("{}{path}", self.base));
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let res = req.body(body.into()).send().await.unwrap();
        Reply { status: res.status(), headers: res.headers().clone(), body: res.text().await.unwrap() }
    }

    /// REST call with the user's token; `body` is sent as JSON unless it is `Value::Null`.
    pub async fn api(&self, user: &TestUser, method: &str, path: &str, body: Value) -> Reply {
        let auth = format!("Bearer {}", user.token);
        let mut headers = vec![("authorization", auth.as_str())];
        let body = if body.is_null() {
            String::new()
        } else {
            headers.push(("content-type", "application/json"));
            body.to_string()
        };
        self.send(method, &format!("/api{path}"), &headers, body).await
    }

    /// REST call with the user's token and a plain text body (vCard and iCalendar imports).
    pub async fn api_raw(&self, user: &TestUser, method: &str, path: &str, body: &str) -> Reply {
        let auth = format!("Bearer {}", user.token);
        let headers = [("authorization", auth.as_str()), ("content-type", "text/plain; charset=utf-8")];
        self.send(method, &format!("/api{path}"), &headers, body.to_string()).await
    }

    /// CardDAV call with HTTP Basic and the user's app password.
    pub async fn dav(&self, user: &TestUser, method: &str, path: &str, extra: &[(&str, &str)], body: &str) -> Reply {
        use base64::Engine;
        let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = ?")
            .bind(&user.id)
            .fetch_one(&self.state.db)
            .await
            .unwrap();
        let basic = base64::engine::general_purpose::STANDARD.encode(format!("{email}:{}", user.app_password));
        let auth = format!("Basic {basic}");
        let mut headers = vec![("authorization", auth.as_str())];
        headers.extend_from_slice(extra);
        self.send(method, path, &headers, body.to_string()).await
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}
