//! Task lists and tasks. Clients show tasks with a due date in the calendar. The rules are in [`synchaven_domain::tasks`].
//!
//! These handlers carry their OpenAPI description (`#[utoipa::path]`); [`router`] registers them with it, so the
//! paths in the description cannot drift from the real routes.

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{routes::extract::AuthUser, AppState};
use synchaven_core::error::{AppResult, ErrorBody};
use synchaven_domain::{
    models::{Task, TaskInput, TaskList, TaskListInput},
    tasks,
};

const TAG: &str = "tasks";

/// The task routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_lists, create_list))
        .routes(routes!(update_list, delete_list))
        .routes(routes!(move_list))
        .routes(routes!(clear_completed))
        .routes(routes!(list, create))
        .routes(routes!(get, update, delete))
        .routes(routes!(set_completed))
        .routes(routes!(move_task))
}

#[derive(Deserialize, ToSchema)]
pub struct MoveInput {
    /// Task (or list) directly before it afterwards (same list and parent task); `null` = first
    #[serde(default)]
    after: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct ClearedCount {
    /// Number of deleted tasks
    deleted: u64,
}

/// All of the user's task lists in their own order.
#[utoipa::path(get, path = "/task-lists", operation_id = "list_task_lists",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = Vec<TaskList>),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list_lists(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<TaskList>>> {
    Ok(Json(tasks::lists(&state.db, &auth.id).await?))
}

/// Creates a task list.
#[utoipa::path(post, path = "/task-lists", operation_id = "create_task_list",
    tag = TAG, security(("bearer" = [])),
    request_body = TaskListInput,
    responses(
        (status = 201, body = TaskList),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn create_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskListInput>,
) -> AppResult<(StatusCode, Json<TaskList>)> {
    Ok((StatusCode::CREATED, Json(tasks::create_list(&state.db, &auth.id, input).await?)))
}

/// Changes a task list.
#[utoipa::path(put, path = "/task-lists/{id}", operation_id = "update_task_list",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task list")),
    request_body = TaskListInput,
    responses(
        (status = 200, body = TaskList),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn update_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskListInput>,
) -> AppResult<Json<TaskList>> {
    Ok(Json(tasks::update_list(&state.db, &auth.id, &id, input).await?))
}

/// Moves a list behind `after` among the user's lists (`null` = first). Returns all lists in their new order.
#[utoipa::path(put, path = "/task-lists/{id}/position", operation_id = "move_task_list",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task list")),
    request_body = MoveInput,
    responses(
        (status = 200, body = Vec<TaskList>),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn move_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<TaskList>>> {
    Ok(Json(tasks::move_list(&state.db, &auth.id, &id, input.after.as_deref()).await?))
}

/// Deletes a task list. The user's last list cannot be deleted (`400`).
#[utoipa::path(delete, path = "/task-lists/{id}", operation_id = "delete_task_list",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task list")),
    responses(
        (status = 204),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    tasks::delete_list(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes all completed tasks of a list.
#[utoipa::path(post, path = "/task-lists/{id}/clear-completed", operation_id = "clear_completed_tasks",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task list")),
    responses(
        (status = 200, body = ClearedCount),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn clear_completed(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<ClearedCount>> {
    let deleted = tasks::clear_completed(&state.db, &auth.id, &id).await?;
    Ok(Json(ClearedCount { deleted }))
}

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TaskQuery {
    /// Only tasks of this list (optional)
    list_id: Option<String>,
}

/// All of the user's tasks: open before completed, then by due date (without date last).
#[utoipa::path(get, path = "/tasks", operation_id = "list_tasks",
    tag = TAG, security(("bearer" = [])),
    params(TaskQuery),
    responses(
        (status = 200, body = Vec<Task>),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<TaskQuery>,
) -> AppResult<Json<Vec<Task>>> {
    let rows = tasks::tasks(&state.db, &auth.id, q.list_id.as_deref()).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// One task.
#[utoipa::path(get, path = "/tasks/{id}", operation_id = "get_task",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task")),
    responses(
        (status = 200, body = Task),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Task>> {
    Ok(Json(tasks::task(&state.db, &auth.id, &id).await?.into()))
}

/// Creates a task (or a subtask with `parent_id`).
#[utoipa::path(post, path = "/tasks", operation_id = "create_task",
    tag = TAG, security(("bearer" = [])),
    request_body = TaskInput,
    responses(
        (status = 201, body = Task),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskInput>,
) -> AppResult<(StatusCode, Json<Task>)> {
    Ok((StatusCode::CREATED, Json(tasks::create(&state.db, &auth.id, input).await?.into())))
}

/// Changes a task. Fields that are missing keep their value where [`TaskInput`] says so.
#[utoipa::path(put, path = "/tasks/{id}", operation_id = "update_task",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task")),
    request_body = TaskInput,
    responses(
        (status = 200, body = Task),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskInput>,
) -> AppResult<Json<Task>> {
    Ok(Json(tasks::update(&state.db, &auth.id, &id, input).await?.into()))
}

#[derive(Deserialize, ToSchema)]
pub struct CompletedInput {
    completed: bool,
}

/// Checks off a task or reopens it. A recurring task moves on to its next due date instead.
#[utoipa::path(put, path = "/tasks/{id}/completed", operation_id = "set_task_completed",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task")),
    request_body = CompletedInput,
    responses(
        (status = 200, body = Task),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn set_completed(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<CompletedInput>,
) -> AppResult<Json<Task>> {
    Ok(Json(tasks::set_completed(&state.db, &auth.id, &id, input.completed).await?.into()))
}

/// Moves a task within its list and parent task (manual order). Returns all tasks of that level with their
/// new positions.
#[utoipa::path(put, path = "/tasks/{id}/position", operation_id = "move_task",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task")),
    request_body = MoveInput,
    responses(
        (status = 200, body = Vec<Task>),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn move_task(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<Task>>> {
    let rows = tasks::move_task(&state.db, &auth.id, &id, input.after.as_deref()).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

/// Deletes a task.
#[utoipa::path(delete, path = "/tasks/{id}", operation_id = "delete_task",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Task")),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    tasks::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
