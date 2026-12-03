//! Task lists and tasks. Clients show tasks with a due date in the calendar.

use crate::i18n::tr;
use std::collections::HashMap;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::SqliteConnection;

use super::calendars::parse_color;
use crate::{
    auth::AuthUser,
    error::{AppError, AppResult},
    models::{Task, TaskInput, TaskList, TaskListInput, TaskListRow, TaskRow},
    recurrence, time, AppState,
};

pub const DEFAULT_LIST_COLOR: &str = "#1A73E8";

/// Creates the default list (named in the user's language) if the user doesn't have a task list yet.
pub async fn ensure_list(conn: &mut SqliteConnection, user_id: &str) -> AppResult<()> {
    let lang = crate::i18n::user_lang(&mut *conn, user_id).await?;
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, created_at, updated_at)
         SELECT ?, ?, ?, ?, 1, ?, ? WHERE NOT EXISTS (SELECT 1 FROM task_lists WHERE user_id = ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(crate::i18n::tr_in!(lang, "tasks.default_list_name"))
    .bind(DEFAULT_LIST_COLOR)
    .bind(&now)
    .bind(&now)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

async fn owned_list(state: &AppState, user_id: &str, id: &str) -> AppResult<TaskListRow> {
    sqlx::query_as::<_, TaskListRow>("SELECT * FROM task_lists WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::NotFound)
}

async fn open_counts(state: &AppState, user_id: &str) -> AppResult<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT t.list_id, COUNT(*) FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND t.completed_at IS NULL GROUP BY t.list_id",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await?;
    Ok(rows.into_iter().collect())
}

async fn list_response(state: &AppState, user_id: &str, id: &str) -> AppResult<TaskList> {
    let row = owned_list(state, user_id, id).await?;
    let count = open_counts(state, user_id).await?.get(id).copied().unwrap_or(0);
    Ok(TaskList::from_row(row, count))
}

/// Ways to sort a list's open tasks
const SORT_BY: [&str; 2] = ["manual", "due"];

struct ListData {
    name: String,
    color: Option<String>,
    sort_by: Option<String>,
}

fn validate_list(input: &TaskListInput) -> AppResult<ListData> {
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > 100 {
        return Err(AppError::BadRequest(tr!("validation.name_length")));
    }
    if input.sort_by.as_deref().is_some_and(|s| !SORT_BY.contains(&s)) {
        return Err(AppError::BadRequest(tr!("tasks.sort_by")));
    }
    Ok(ListData {
        name: name.to_string(),
        color: parse_color(input.color.as_deref())?,
        sort_by: input.sort_by.clone(),
    })
}

pub async fn list_lists(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<TaskList>>> {
    ensure_list(&mut *state.db.acquire().await?, &auth.id).await?;
    let rows = sqlx::query_as::<_, TaskListRow>("SELECT * FROM task_lists WHERE user_id = ? ORDER BY position, created_at, name")
        .bind(&auth.id)
        .fetch_all(&state.db)
        .await?;
    let counts = open_counts(&state, &auth.id).await?;
    Ok(Json(
        rows.into_iter()
            .map(|r| {
                let n = counts.get(&r.id).copied().unwrap_or(0);
                TaskList::from_row(r, n)
            })
            .collect(),
    ))
}

pub async fn create_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskListInput>,
) -> AppResult<(StatusCode, Json<TaskList>)> {
    let data = validate_list(&input)?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, sort_by, position, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, (SELECT COALESCE(MAX(position) + 1, 0) FROM task_lists WHERE user_id = ?), ?, ?)",
    )
    .bind(&id)
    .bind(&auth.id)
    .bind(&data.name)
    .bind(data.color.unwrap_or_else(|| DEFAULT_LIST_COLOR.into()))
    .bind(input.visible.unwrap_or(true))
    .bind(data.sort_by.as_deref().unwrap_or("manual"))
    .bind(&auth.id)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await?;
    Ok((StatusCode::CREATED, Json(list_response(&state, &auth.id, &id).await?)))
}

pub async fn update_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskListInput>,
) -> AppResult<Json<TaskList>> {
    let existing = owned_list(&state, &auth.id, &id).await?;
    let data = validate_list(&input)?;
    sqlx::query("UPDATE task_lists SET name = ?, color = ?, visible = ?, sort_by = ?, updated_at = ? WHERE id = ?")
        .bind(&data.name)
        .bind(data.color.unwrap_or(existing.color))
        .bind(input.visible.unwrap_or(existing.visible))
        .bind(data.sort_by.unwrap_or(existing.sort_by))
        .bind(time::to_db(time::now()))
        .bind(&id)
        .execute(&state.db)
        .await?;
    Ok(Json(list_response(&state, &auth.id, &id).await?))
}

/// Moves a list behind `after` among the user's lists (`null` = first). Returns all lists in their new order.
pub async fn move_list(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<TaskList>>> {
    owned_list(&state, &auth.id, &id).await?;
    let mut tx = crate::begin_write(&state.db).await?;
    let others: Vec<(String,)> =
        sqlx::query_as("SELECT id FROM task_lists WHERE user_id = ? AND id != ? ORDER BY position, created_at, name")
            .bind(&auth.id)
            .bind(&id)
            .fetch_all(&mut *tx)
            .await?;
    let order = reorder(others.into_iter().map(|(s,)| s).collect(), &id, input.after.as_deref())
        .map_err(|_| AppError::BadRequest(tr!("tasks.list_missing")))?;
    for (pos, lid) in order.iter().enumerate() {
        sqlx::query("UPDATE task_lists SET position = ? WHERE id = ? AND position != ?")
            .bind(pos as i64)
            .bind(lid)
            .bind(pos as i64)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE task_lists SET updated_at = ? WHERE id = ?")
        .bind(time::to_db(time::now()))
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    list_lists(State(state), auth).await
}

pub async fn delete_list(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    owned_list(&state, &auth.id, &id).await?;
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM task_lists WHERE user_id = ?")
        .bind(&auth.id)
        .fetch_one(&state.db)
        .await?;
    if n <= 1 {
        return Err(AppError::BadRequest(tr!("tasks.last_list")));
    }
    // Tasks are deleted along with it via ON DELETE CASCADE.
    sqlx::query("DELETE FROM task_lists WHERE id = ?").bind(&id).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes all completed tasks of a list.
pub async fn clear_completed(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Value>> {
    owned_list(&state, &auth.id, &id).await?;
    let res = sqlx::query("DELETE FROM tasks WHERE list_id = ? AND completed_at IS NOT NULL")
        .bind(&id)
        .execute(&state.db)
        .await?;
    Ok(Json(json!({ "deleted": res.rows_affected() })))
}

// ---------- Tasks ----------

/// Validated task ready to be stored.
struct TaskData {
    list_id: String,
    title: String,
    notes: String,
    due: Option<String>,
    all_day: bool,
    completed: Option<bool>,
    parent_id: Option<Option<String>>,
    /// As in [`TaskInput::rrule`]: `None` = keep, `Some(None)` = end the recurrence
    rrule: Option<Option<String>>,
    timezone: Option<chrono_tz::Tz>,
}

fn validate_task(input: TaskInput) -> AppResult<TaskData> {
    let title = input.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 500 {
        return Err(AppError::BadRequest(tr!("validation.title_length")));
    }
    // Without a date there is no time
    let all_day = input.all_day || input.due.is_none();
    let due = input.due.map(|d| if all_day { time::midnight_utc(d.date_naive()) } else { d });
    let timezone = match input.timezone.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
        Some(name) => {
            Some(time::parse_tz(name).ok_or_else(|| AppError::BadRequest(tr!("event.unknown_time_zone", tz = name)))?)
        }
        None => None,
    };
    let rrule = input.rrule.map(|r| r.map(|r| r.trim().to_string()).filter(|r| !r.is_empty()));
    Ok(TaskData {
        list_id: input.list_id,
        title,
        notes: input.notes.trim_end().to_string(),
        due: due.map(time::to_db),
        all_day,
        completed: input.completed,
        parent_id: input.parent_id,
        rrule,
        timezone,
    })
}

/// Recurrence and time zone after saving. A rule given now needs a due date and a top-level task; a rule that is
/// only kept is dropped when the task loses its date or becomes a subtask.
fn resolve_recurrence(
    existing: Option<&TaskRow>,
    data: &TaskData,
    parent_id: Option<&str>,
) -> AppResult<(Option<String>, String)> {
    let tz = data
        .timezone
        .or_else(|| existing.and_then(|t| time::parse_tz(&t.timezone)))
        .unwrap_or(chrono_tz::UTC);
    let (rule, explicit) = match &data.rrule {
        Some(r) => (r.clone(), true),
        None => (existing.and_then(|t| t.rrule.clone()), false),
    };
    let Some(rule) = rule else { return Ok((None, tz.name().to_string())) };
    let due = data.due.as_deref().map(time::from_db);
    let problem = match (due, parent_id) {
        (None, _) => Some(tr!("tasks.recurring_without_due")),
        (_, Some(_)) => Some(tr!("tasks.recurring_subtask")),
        (Some(_), None) => None,
    };
    if let Some(msg) = problem {
        return if explicit { Err(AppError::BadRequest(msg)) } else { Ok((None, tz.name().to_string())) };
    }
    let rule = recurrence::normalize(&rule, due.unwrap(), tz, data.all_day).map_err(AppError::BadRequest)?;
    Ok((Some(rule), tz.name().to_string()))
}

async fn owned_task(state: &AppState, user_id: &str, id: &str) -> AppResult<TaskRow> {
    sqlx::query_as::<_, TaskRow>(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE t.id = ? AND l.user_id = ?",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(AppError::NotFound)
}

/// Position for a task that newly joins the tasks with this list and parent task: new top-level tasks
/// come first (as in Google Tasks), new subtasks last – they are usually entered one after another.
async fn new_position(state: &AppState, list_id: &str, parent_id: Option<&str>) -> AppResult<i64> {
    let sql = if parent_id.is_none() {
        "SELECT COALESCE(MIN(position) - 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    } else {
        "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    };
    let (pos,): (i64,) = sqlx::query_as(sql).bind(list_id).bind(parent_id).fetch_one(&state.db).await?;
    Ok(pos)
}

/// Parent task after saving. Subtasks are only one level deep and only within one
/// list: if a subtask changes its list, it becomes a top-level task.
async fn resolve_parent(
    state: &AppState,
    user_id: &str,
    existing: Option<&TaskRow>,
    data: &TaskData,
) -> AppResult<Option<String>> {
    let parent_id = match &data.parent_id {
        Some(p) => p.clone(),
        None => existing.and_then(|t| t.parent_id.clone()),
    };
    let Some(parent_id) = parent_id else { return Ok(None) };
    if existing.is_some_and(|t| t.id == parent_id) {
        return Err(AppError::BadRequest(tr!("tasks.own_subtask")));
    }
    let parent = owned_task(state, user_id, &parent_id)
        .await
        .map_err(|_| AppError::BadRequest(tr!("tasks.parent_missing")))?;
    if parent.parent_id.is_some() {
        return Err(AppError::BadRequest(tr!("tasks.nested_subtask")));
    }
    if parent.list_id != data.list_id {
        return Ok(None);
    }
    if let Some(t) = existing {
        let (children,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE parent_id = ?")
            .bind(&t.id)
            .fetch_one(&state.db)
            .await?;
        if children > 0 {
            return Err(AppError::BadRequest(tr!("tasks.parent_with_subtasks")));
        }
    }
    Ok(Some(parent_id))
}

/// Consequences of checking off, as in Google Tasks: completing a parent task also checks off its open subtasks,
/// reopening a subtask also reopens its parent task.
async fn cascade_completed(state: &AppState, task: &TaskRow) -> AppResult<()> {
    let now = time::to_db(time::now());
    if let Some(done) = &task.completed_at {
        sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE parent_id = ? AND completed_at IS NULL")
            .bind(done)
            .bind(&now)
            .bind(&task.id)
            .execute(&state.db)
            .await?;
    } else if let Some(parent) = &task.parent_id {
        sqlx::query("UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE id = ? AND completed_at IS NOT NULL")
            .bind(&now)
            .bind(parent)
            .execute(&state.db)
            .await?;
    }
    Ok(())
}

/// After a task was checked off or reopened: a recurring task that was just checked off moves on to its next due
/// date and stays open, with its subtasks open again; otherwise the consequences of [`cascade_completed`] apply.
/// Returns the task as stored afterwards.
async fn after_completion(state: &AppState, user_id: &str, task: TaskRow) -> AppResult<TaskRow> {
    if task.completed_at.is_some() {
        if let (Some(rule), Some(due)) = (task.rrule.as_deref(), task.due_at.as_deref()) {
            let tz = time::parse_tz(&task.timezone).unwrap_or(chrono_tz::UTC);
            if let Some((next, rule)) = recurrence::next_task_due(rule, time::from_db(due), tz, task.all_day, time::now()) {
                let now = time::to_db(time::now());
                sqlx::query("UPDATE tasks SET due_at = ?, rrule = ?, completed_at = NULL, updated_at = ? WHERE id = ?")
                    .bind(time::to_db(next))
                    .bind(&rule)
                    .bind(&now)
                    .bind(&task.id)
                    .execute(&state.db)
                    .await?;
                sqlx::query("UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE parent_id = ? AND completed_at IS NOT NULL")
                    .bind(&now)
                    .bind(&task.id)
                    .execute(&state.db)
                    .await?;
                return owned_task(state, user_id, &task.id).await;
            }
        }
    }
    cascade_completed(state, &task).await?;
    Ok(task)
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
    let rows: Vec<TaskRow> = sqlx::query_as(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND (? IS NULL OR t.list_id = ?)
         ORDER BY t.completed_at IS NOT NULL, t.due_at IS NULL, t.due_at, t.created_at, t.id",
    )
    .bind(&auth.id)
    .bind(&q.list_id)
    .bind(&q.list_id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Task>> {
    Ok(Json(owned_task(&state, &auth.id, &id).await?.into()))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<TaskInput>,
) -> AppResult<(StatusCode, Json<Task>)> {
    let data = validate_task(input)?;
    owned_list(&state, &auth.id, &data.list_id).await?;
    let parent_id = resolve_parent(&state, &auth.id, None, &data).await?;
    let (rrule, timezone) = resolve_recurrence(None, &data, parent_id.as_deref())?;
    let position = new_position(&state, &data.list_id, parent_id.as_deref()).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO tasks (id, list_id, parent_id, title, notes, due_at, all_day, completed_at, position, rrule, timezone,
         created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&data.list_id)
    .bind(&parent_id)
    .bind(&data.title)
    .bind(&data.notes)
    .bind(&data.due)
    .bind(data.all_day)
    .bind(data.completed.unwrap_or(false).then(|| now.clone()))
    .bind(position)
    .bind(&rrule)
    .bind(&timezone)
    .bind(&now)
    .bind(&now)
    .execute(&state.db)
    .await?;
    let mut row = owned_task(&state, &auth.id, &id).await?;
    if data.completed.is_some() {
        row = after_completion(&state, &auth.id, row).await?;
    }
    Ok((StatusCode::CREATED, Json(row.into())))
}

/// New value for `completed_at`: the completion time is kept as long as the task stays completed.
fn completed_at(existing: &TaskRow, completed: Option<bool>) -> Option<String> {
    match completed {
        None => existing.completed_at.clone(),
        Some(false) => None,
        Some(true) => existing.completed_at.clone().or_else(|| Some(time::to_db(time::now()))),
    }
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<TaskInput>,
) -> AppResult<Json<Task>> {
    let existing = owned_task(&state, &auth.id, &id).await?;
    let data = validate_task(input)?;
    owned_list(&state, &auth.id, &data.list_id).await?;
    let parent_id = resolve_parent(&state, &auth.id, Some(&existing), &data).await?;
    let (rrule, timezone) = resolve_recurrence(Some(&existing), &data, parent_id.as_deref())?;
    // In another list or under another parent task, it gets a place among its new siblings
    let position = if data.list_id != existing.list_id || parent_id != existing.parent_id {
        new_position(&state, &data.list_id, parent_id.as_deref()).await?
    } else {
        existing.position
    };
    let now = time::to_db(time::now());
    sqlx::query(
        "UPDATE tasks SET list_id = ?, parent_id = ?, title = ?, notes = ?, due_at = ?, all_day = ?, completed_at = ?,
         position = ?, rrule = ?, timezone = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&data.list_id)
    .bind(&parent_id)
    .bind(&data.title)
    .bind(&data.notes)
    .bind(&data.due)
    .bind(data.all_day)
    .bind(completed_at(&existing, data.completed))
    .bind(position)
    .bind(&rrule)
    .bind(&timezone)
    .bind(&now)
    .bind(&id)
    .execute(&state.db)
    .await?;
    // Subtasks move along with their parent task to the other list
    if data.list_id != existing.list_id {
        sqlx::query("UPDATE tasks SET list_id = ?, updated_at = ? WHERE parent_id = ?")
            .bind(&data.list_id)
            .bind(&now)
            .bind(&id)
            .execute(&state.db)
            .await?;
    }
    let mut row = owned_task(&state, &auth.id, &id).await?;
    if row.completed_at.is_some() != existing.completed_at.is_some() {
        row = after_completion(&state, &auth.id, row).await?;
    }
    Ok(Json(row.into()))
}

#[derive(Deserialize)]
pub struct CompletedInput {
    completed: bool,
}

/// Checks off a task or reopens it. A recurring task moves on to its next due date instead (see [`after_completion`]).
pub async fn set_completed(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<CompletedInput>,
) -> AppResult<Json<Task>> {
    let existing = owned_task(&state, &auth.id, &id).await?;
    sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE id = ?")
        .bind(completed_at(&existing, Some(input.completed)))
        .bind(time::to_db(time::now()))
        .bind(&id)
        .execute(&state.db)
        .await?;
    let row = owned_task(&state, &auth.id, &id).await?;
    // Checking off an already completed task again doesn't move a recurrence on
    let row = if row.completed_at.is_some() && existing.completed_at.is_some() {
        cascade_completed(&state, &row).await?;
        row
    } else {
        after_completion(&state, &auth.id, row).await?
    };
    Ok(Json(row.into()))
}

#[derive(Deserialize)]
pub struct MoveInput {
    /// Task (or list) directly before it afterwards (same list and parent task); `null` = first
    #[serde(default)]
    after: Option<String>,
}

/// Order of a task (or list) among its siblings after moving it behind `after` (`None` = to the front).
/// `siblings` are the other tasks with the same list and parent task in their current order.
fn reorder(siblings: Vec<String>, id: &str, after: Option<&str>) -> AppResult<Vec<String>> {
    let index = match after {
        None => 0,
        Some(a) => siblings
            .iter()
            .position(|s| s == a)
            .ok_or_else(|| AppError::BadRequest(tr!("tasks.not_sibling")))?
            + 1,
    };
    let mut order = siblings;
    order.insert(index, id.to_string());
    Ok(order)
}

/// Moves a task within its list and parent task (manual order). Returns all tasks of that level with their
/// new positions.
pub async fn move_task(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<MoveInput>,
) -> AppResult<Json<Vec<Task>>> {
    let task = owned_task(&state, &auth.id, &id).await?;
    let mut tx = crate::begin_write(&state.db).await?;
    let siblings: Vec<(String,)> = sqlx::query_as(
        "SELECT id FROM tasks WHERE list_id = ? AND parent_id IS ? AND id != ? ORDER BY position, created_at, id",
    )
    .bind(&task.list_id)
    .bind(&task.parent_id)
    .bind(&id)
    .fetch_all(&mut *tx)
    .await?;
    let order = reorder(siblings.into_iter().map(|(s,)| s).collect(), &id, input.after.as_deref())?;
    for (pos, sid) in order.iter().enumerate() {
        sqlx::query("UPDATE tasks SET position = ? WHERE id = ? AND position != ?")
            .bind(pos as i64)
            .bind(sid)
            .bind(pos as i64)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("UPDATE tasks SET updated_at = ? WHERE id = ?")
        .bind(time::to_db(time::now()))
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    let rows: Vec<TaskRow> =
        sqlx::query_as("SELECT * FROM tasks WHERE list_id = ? AND parent_id IS ? ORDER BY position, created_at, id")
            .bind(&task.list_id)
            .bind(&task.parent_id)
            .fetch_all(&mut *tx)
            .await?;
    tx.commit().await?;
    Ok(Json(rows.into_iter().map(Into::into).collect()))
}

pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    owned_task(&state, &auth.id, &id).await?;
    // Subtasks are deleted along with it via ON DELETE CASCADE.
    sqlx::query("DELETE FROM tasks WHERE id = ?").bind(&id).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
#[path = "../../test/routes/tasks.rs"]
mod tests;
