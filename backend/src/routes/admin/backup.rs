//! Export and import of the whole database from the admin page (the format is in [`crate::backup`]).

use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{header, HeaderMap},
    response::IntoResponse,
    Json,
};
use base64::Engine;
use serde::Deserialize;

use super::require_admin;
use crate::{
    accounts,
    auth::AuthUser,
    backup::{self, ImportReport},
    error::{AppError, AppResult},
    i18n::tr,
    AppState,
};

#[derive(Deserialize)]
pub struct ExportInput {
    current_password: Option<String>,
    /// Code of the second factor – only if the administrator has two-factor authentication on
    code: Option<String>,
    /// Encrypts the file with this passphrase (see [crate::export_crypto]); without it the file is plaintext JSON
    passphrase: Option<String>,
}

/// `POST /api/admin/export` – the whole database as a JSON file. It contains every account's password hash and
/// two-factor secret in plaintext, so the session alone (e.g. a stolen token) is not enough: it needs the
/// administrator's password and, with two-factor authentication on, a code.
pub async fn export(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ExportInput>,
) -> AppResult<impl IntoResponse> {
    require_admin(&state, &auth).await?;
    let user = accounts::load(&state.db, &auth.id).await?;
    accounts::require_password_and_code(&state, &user, input.current_password.as_deref(), input.code.as_deref())
        .await?;
    let passphrase = input.passphrase.filter(|p| !p.is_empty());
    if let Some(p) = &passphrase {
        crate::export_crypto::check_passphrase(p).map_err(AppError::BadRequest)?;
    }
    let (export, _) = backup::export_db(&state.db, Some(&state.secrets)).await?;
    let mut json = serde_json::to_vec_pretty(&export).map_err(anyhow::Error::from)?;
    if let Some(p) = passphrase {
        // Argon2id is deliberately compute-intensive
        json = tokio::task::spawn_blocking(move || crate::export_crypto::encrypt(&json, &p))
            .await
            .map_err(anyhow::Error::from)??;
        tracing::info!("Database exported (encrypted) by administrator {}", auth.id);
    } else {
        tracing::warn!("Database exported without encryption by administrator {}", auth.id);
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d");
    Ok((
        [
            (header::CONTENT_TYPE, "application/json".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"synchaven-export-{stamp}.json\"")),
        ],
        json,
    ))
}

#[derive(Deserialize)]
pub struct ImportQuery {
    #[serde(default)]
    replace: bool,
}

/// Header with the passphrase of an encrypted export, Base64 of its UTF-8 bytes (headers are ASCII only)
const PASSPHRASE_HEADER: &str = "x-export-passphrase";

/// `POST /api/admin/import?replace=true` – replaces all data of all users with the export in the body
pub async fn import(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ImportQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<ImportReport>> {
    require_admin(&state, &auth).await?;
    let body = if crate::export_crypto::is_encrypted(&body) {
        let passphrase = headers
            .get(PASSPHRASE_HEADER)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| base64::engine::general_purpose::STANDARD.decode(v.trim()).ok())
            .and_then(|b| String::from_utf8(b).ok())
            .filter(|p| !p.is_empty())
            .ok_or_else(|| AppError::BadRequest(tr!("backup.passphrase_required")))?;
        tokio::task::spawn_blocking(move || crate::export_crypto::decrypt(&body, &passphrase))
            .await
            .map_err(anyhow::Error::from)??
            .into()
    } else {
        body
    };
    let export = backup::parse(&body)?;
    // Separate task: if the browser aborts the request, the import still finishes cleanly
    // (otherwise the transaction would stay open on the pooled connection).
    let db = state.db.clone();
    let report = tokio::spawn(async move { backup::import_db(&db, &export, q.replace).await })
        .await
        .map_err(anyhow::Error::from)??;
    // The export contains the TOTP secrets decrypted
    crate::crypto::encrypt_plaintext(&state.db, &state.secrets).await?;
    // Cached CardDAV sign-ins and settings belong to the old data
    state.dav_auth.clear();
    state.settings.reload(&state.db).await?;
    state.setup.prepare(&state.db).await?;
    tracing::info!("Database imported from export ({})", report.summary.join(", "));
    Ok(Json(report))
}
