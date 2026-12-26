//! Export and import of the whole database from the admin page (the format is in [`crate::backup`]).

use axum::{
    Json,
    body::Bytes,
    extract::{FromRequest, Query, Request, State},
    http::{HeaderMap, header},
    response::IntoResponse,
};
use base64::Engine;
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::{TAG, require_admin};
use crate::{
    AppState, accounts,
    auth::AuthUser,
    backup::{self, ImportReport},
    error::{AppError, AppResult, ErrorBody},
    i18n::tr,
};

#[derive(Deserialize, ToSchema)]
#[schema(as = AdminExportInput)]
pub struct ExportInput {
    current_password: Option<String>,
    /// Code of the second factor – only if the administrator has two-factor authentication on
    code: Option<String>,
    /// Encrypts the file with this passphrase (see [crate::export_crypto]); without it the file is plaintext JSON
    #[expect(clippy::doc_markdown, reason = "the text is the OpenAPI description, which the frontend types pin")]
    passphrase: Option<String>,
}

/// The whole database as a JSON file. It contains every account's password hash and two-factor secret in plaintext,
/// so the session alone (e.g. a stolen token) is not enough: it needs the administrator's password and, with
/// two-factor authentication on, a code.
#[utoipa::path(post, path = "/admin/export", operation_id = "export_database",
    tag = TAG, security(("bearer" = [])),
    request_body = ExportInput,
    responses(
        (status = 200, content_type = "application/json", body = serde_json::Value,
            description = "Export file (download); with `passphrase` an encrypted JSON envelope"),
        (status = 400, body = ErrorBody, description = "Passphrase too weak"),
        (status = 401, body = ErrorBody,
            description = "Not signed in, `current_password` is wrong, or `totp_required` / `totp_invalid`"),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 429, body = ErrorBody, description = "Too many wrong codes"),
    ))]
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
        crate::export_crypto::check_passphrase(p)?;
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

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ImportQuery {
    /// Replace all existing data; without it the import only runs into an empty database
    #[serde(default)]
    replace: bool,
}

/// Header with the passphrase of an encrypted export, Base64 of its UTF-8 bytes (headers are ASCII only)
const PASSPHRASE_HEADER: &str = "x-export-passphrase";

/// Replaces all data of all users with the export in the body.
#[utoipa::path(post, path = "/admin/import", operation_id = "import_database",
    tag = TAG, security(("bearer" = [])),
    params(
        ImportQuery,
        ("X-Export-Passphrase" = Option<String>, Header,
            description = "Passphrase of an encrypted export, Base64 of its UTF-8 bytes"),
    ),
    request_body(content = serde_json::Value, content_type = "application/json",
        description = "Export file from `POST /admin/export`, plain or encrypted (up to 512 MiB)"),
    responses(
        (status = 200, body = ImportReport),
        (status = 400, body = ErrorBody, description = "Not a usable export, or a missing or wrong passphrase"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 409, body = ErrorBody, description = "The database already contains data and `replace` is not set"),
    ))]
pub async fn import(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ImportQuery>,
    headers: HeaderMap,
    req: Request,
) -> AppResult<Json<ImportReport>> {
    require_admin(&state, &auth).await?;
    // Only now: other accounts must not be able to fill the memory with bodies of this size
    let body =
        Bytes::from_request(req, &state).await.map_err(|_| AppError::BadRequest(tr!("error.request_too_large")))?;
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
