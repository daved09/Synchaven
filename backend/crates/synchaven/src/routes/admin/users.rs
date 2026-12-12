//! Accounts in the admin page: list, create, change, sign out everywhere, delete.

use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{require_admin, TAG};
use crate::{routes::extract::AuthUser, AppState};
use synchaven_core::{
    error::{AppError, AppResult, ErrorBody},
    i18n::tr,
    time,
};
use synchaven_domain::accounts::{self, admin::AdminUpdate};

#[derive(sqlx::FromRow)]
struct AdminUserRow {
    id: String,
    email: String,
    name: String,
    is_admin: bool,
    disabled: bool,
    created_at: String,
    last_login_at: Option<String>,
    totp_enabled: bool,
    calendars: i64,
    events: i64,
    contacts: i64,
    tasks: i64,
    devices: i64,
}

/// Account in the admin page's user list
#[derive(Serialize, ToSchema)]
pub struct AdminUser {
    id: String,
    email: String,
    name: String,
    is_admin: bool,
    /// Disabled: no sign-in, no sync
    disabled: bool,
    created_at: DateTime<Utc>,
    last_login_at: Option<DateTime<Utc>>,
    /// Sign-in with two-factor authentication (TOTP)
    totp_enabled: bool,
    /// Own calendars (without the birthday calendar)
    calendars: i64,
    /// Events without birthdays
    events: i64,
    contacts: i64,
    tasks: i64,
    /// Browsers with notifications enabled
    devices: i64,
}

impl From<AdminUserRow> for AdminUser {
    fn from(r: AdminUserRow) -> Self {
        Self {
            id: r.id,
            email: r.email,
            name: r.name,
            is_admin: r.is_admin,
            disabled: r.disabled,
            created_at: time::from_db(&r.created_at),
            last_login_at: r.last_login_at.as_deref().map(time::from_db),
            totp_enabled: r.totp_enabled,
            calendars: r.calendars,
            events: r.events,
            contacts: r.contacts,
            tasks: r.tasks,
            devices: r.devices,
        }
    }
}

const USER_SELECT: &str = "SELECT u.id, u.email, u.name, u.is_admin, u.disabled, u.created_at, u.last_login_at, \
    u.totp_secret IS NOT NULL AS totp_enabled, \
    (SELECT COUNT(*) FROM calendars c WHERE c.user_id = u.id AND c.kind = 'default') AS calendars, \
    (SELECT COUNT(*) FROM events e JOIN calendars c ON c.id = e.calendar_id \
       WHERE c.user_id = u.id AND e.contact_id IS NULL AND e.subscribed = 0) AS events, \
    (SELECT COUNT(*) FROM contacts k JOIN addressbooks a ON a.id = k.addressbook_id WHERE a.user_id = u.id) AS contacts, \
    (SELECT COUNT(*) FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE l.user_id = u.id) AS tasks, \
    (SELECT COUNT(*) FROM push_subscriptions p WHERE p.user_id = u.id) AS devices \
    FROM users u";

async fn load_admin_user(state: &AppState, id: &str) -> AppResult<AdminUser> {
    Ok(sqlx::query_as::<_, AdminUserRow>(&format!("{USER_SELECT} WHERE u.id = ?"))
        .bind(id)
        .fetch_one(&state.db)
        .await?
        .into())
}

/// All accounts, oldest first.
#[utoipa::path(get, path = "/admin/users", operation_id = "list_admin_users",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = Vec<AdminUser>),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
    ))]
pub async fn list_users(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<AdminUser>>> {
    require_admin(&state, &auth).await?;
    let rows = sqlx::query_as::<_, AdminUserRow>(&format!("{USER_SELECT} ORDER BY u.created_at, u.rowid"))
        .fetch_all(&state.db)
        .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

#[derive(Deserialize, ToSchema)]
#[schema(as = AdminUserCreate)]
pub struct CreateUserInput {
    email: String,
    password: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    is_admin: bool,
    /// Language for the initial data; default: the administrator's request language
    #[schema(value_type = Option<synchaven_domain::models::Language>)]
    language: Option<String>,
}

/// Creates an account, even if registration is closed.
#[utoipa::path(post, path = "/admin/users", operation_id = "create_admin_user",
    tag = TAG, security(("bearer" = [])),
    request_body = CreateUserInput,
    responses(
        (status = 201, body = AdminUser),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 409, body = ErrorBody, description = "Email already registered"),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CreateUserInput>,
) -> AppResult<(StatusCode, Json<AdminUser>)> {
    require_admin(&state, &auth).await?;
    let lang =
        synchaven_core::i18n::parse_choice(input.language.as_deref())?.unwrap_or_else(synchaven_core::i18n::current);
    let id =
        accounts::create(&state.db, &input.email, &input.name, &input.password, Some(input.is_admin), lang).await?;
    tracing::info!("Account {id} created by administrator {}", auth.id);
    Ok((StatusCode::CREATED, Json(load_admin_user(&state, &id).await?)))
}

/// Changes an account; missing fields keep their value. Administrators cannot demote or disable themselves.
#[utoipa::path(put, path = "/admin/users/{id}", operation_id = "update_admin_user",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Account")),
    request_body = AdminUpdate,
    responses(
        (status = 200, body = AdminUser),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 404, body = ErrorBody),
        (status = 409, body = ErrorBody, description = "Email already registered"),
    ))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<AdminUpdate>,
) -> AppResult<Json<AdminUser>> {
    require_admin(&state, &auth).await?;
    accounts::admin::update_by_admin(&state.db, &auth.id, &id, input).await?;
    tracing::info!("Account {id} changed by administrator {}", auth.id);
    Ok(Json(load_admin_user(&state, &id).await?))
}

/// Ends all sessions and push subscriptions of an account (CardDAV with app passwords keeps working).
#[utoipa::path(post, path = "/admin/users/{id}/logout", operation_id = "logout_admin_user",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Account")),
    responses(
        (status = 200, body = AdminUser),
        (status = 400, body = ErrorBody, description = "The own account"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 404, body = ErrorBody),
    ))]
pub async fn logout_everywhere(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<AdminUser>> {
    require_admin(&state, &auth).await?;
    if id == auth.id {
        return Err(AppError::BadRequest(tr!("admin.sign_out_self")));
    }
    if !accounts::admin::sign_out_everywhere(&state.db, &id).await? {
        return Err(AppError::NotFound);
    }
    accounts::remove_push_subscriptions(&state.db, &id).await?;
    tracing::info!("Account {id} signed out everywhere by administrator {}", auth.id);
    Ok(Json(load_admin_user(&state, &id).await?))
}

/// Deletes an account with all its data.
#[utoipa::path(delete, path = "/admin/users/{id}", operation_id = "delete_admin_user",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Account")),
    responses(
        (status = 204),
        (status = 400, body = ErrorBody, description = "The own account"),
        (status = 401, body = ErrorBody),
        (status = 403, body = ErrorBody, description = "Not an administrator"),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    require_admin(&state, &auth).await?;
    if id == auth.id {
        return Err(AppError::BadRequest(tr!("admin.cannot_delete_self")));
    }
    let res = sqlx::query("DELETE FROM users WHERE id = ?").bind(&id).execute(&state.db).await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    tracing::info!("Account {id} deleted by administrator {}", auth.id);
    Ok(StatusCode::NO_CONTENT)
}
