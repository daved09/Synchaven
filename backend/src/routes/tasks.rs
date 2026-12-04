//! Task lists and tasks. Clients show tasks with a due date in the calendar. The rules are in [`crate::tasks`].

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    auth::AuthUser,
    error::AppResult,
    models::{Task, TaskInput, TaskList, TaskListInput},
    tasks, AppState,
};

#[derive(Deserialize)]
pub struct MoveInput {
    /// Task (or list) directly before it afterwards (same list and parent task); `null` = first
    #[serde(default)]
    after: Option<String>,
}

pub async fn list_lists(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<TaskList>>> {
    Ok(Json(tasks::lists(&state.db, &auth.id).await?))
}

pub async fn create_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskListInput>,
) -> AppResult<(StatusCode, Json<TaskList>)> {
    Ok((StatusCode::CREATED, Json(tasks::create_list(&state.db, &auth.id, input).await?)))
}

pub async fn update_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskListInput>,
) -> AppResult<Json<TaskList>> {
    Ok(Json(tasks::update_list(&state.db, &auth.id, &id, input).await?))
}

/// Moves a list behind `after` among the user's lists (`null` = first). Returns all lists in their new order.
pub async fn move_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<TaskList>>> {
    Ok(Json(tasks::move_list(&state.db, &auth.id, &id, input.after.as_deref()).await?))
}

pub async fn delete_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    tasks::delete_list(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes all completed tasks of a list.
pub async fn clear_completed(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    let deleted = tasks::clear_completed(&state.db, &auth.id, &id).await?;
    Ok(Json(json!({ "deleted": deleted })))
}

#[derive(Deserialize)]
pub struct TaskQuery {
    /// Only tasks of this list (optional)
    list_id: Option<String>,
}

/// All of the user's tasks: open before completed, then by due date (without date last).
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<TaskQuery>,
) -> AppResult<Json<Vec<Task>>> {
    let rows = tasks::tasks(&state.db, &auth.id, q.list_id.as_deref()).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Task>> {
    Ok(Json(tasks::task(&state.db, &auth.id, &id).await?.into()))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskInput>,
) -> AppResult<(StatusCode, Json<Task>)> {
    Ok((StatusCode::CREATED, Json(tasks::create(&state.db, &auth.id, input).await?.into())))
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskInput>,
) -> AppResult<Json<Task>> {
    Ok(Json(tasks::update(&state.db, &auth.id, &id, input).await?.into()))
}

#[derive(Deserialize)]
pub struct CompletedInput {
    completed: bool,
}

/// Checks off a task or reopens it. A recurring task moves on to its next due date instead.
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
pub async fn move_task(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<Task>>> {
    let rows = tasks::move_task(&state.db, &auth.id, &id, input.after.as_deref()).await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    tasks::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}
