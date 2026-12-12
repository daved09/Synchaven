//! Task lists and tasks: the operations behind the REST API.
//!
//! Subtasks are one level deep and stay in their parent's list. Completion follows Google Tasks: checking off a
//! parent task also checks off its open subtasks, reopening a subtask reopens its parent. A recurring task that is
//! checked off moves on to its next due date and stays open (see [`recurrence::next_task_due`]).
//!
//! [`rules`] holds what needs no database, [`store`] the SQL; this module combines them. Creating, changing,
//! checking off and reordering tasks each run in one write transaction that also reads what they depend on, so an
//! aborted request leaves nothing half done and concurrent changes cannot slip in between.

mod rules;
mod store;

use sqlx::{SqliteConnection, SqlitePool};

use crate::{
    models::{TaskInput, TaskList, TaskListInput, TaskListRow, TaskRow},
    recurrence,
};
use rules::TaskData;
use store::TaskValues;
use synchaven_core::{
    error::{AppError, AppResult},
    i18n::tr,
    time,
};

pub use rules::DEFAULT_LIST_COLOR;

/// Creates the default list (named in the user's language) if the user doesn't have a task list yet.
pub async fn ensure_list(conn: &mut SqliteConnection, user_id: &str) -> AppResult<()> {
    let lang = synchaven_core::i18n::user_lang(&mut *conn, user_id).await?;
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, created_at, updated_at)
         SELECT ?, ?, ?, ?, 1, ?, ? WHERE NOT EXISTS (SELECT 1 FROM task_lists WHERE user_id = ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(synchaven_core::i18n::tr_in!(lang, "tasks.default_list_name"))
    .bind(DEFAULT_LIST_COLOR)
    .bind(&now)
    .bind(&now)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

// ---------- Lists ----------

/// The user's lists in their own order with their open counts; creates the default list first if needed.
pub async fn lists(db: &SqlitePool, user_id: &str) -> AppResult<Vec<TaskList>> {
    ensure_list(&mut *db.acquire().await?, user_id).await?;
    let rows = store::user_lists(db, user_id).await?;
    let counts = store::open_counts(db, user_id).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let n = counts.get(&r.id).copied().unwrap_or(0);
            TaskList::from_row(r, n)
        })
        .collect())
}

async fn list(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<TaskList> {
    let row = store::owned_list(db, user_id, id).await?;
    let count = store::open_counts(db, user_id).await?.get(id).copied().unwrap_or(0);
    Ok(TaskList::from_row(row, count))
}

pub async fn create_list(db: &SqlitePool, user_id: &str, input: TaskListInput) -> AppResult<TaskList> {
    let data = rules::validate_list(&input)?;
    let id = uuid::Uuid::new_v4().to_string();
    store::insert_list(db, &id, user_id, data, input.visible.unwrap_or(true), &time::to_db(time::now())).await?;
    list(db, user_id, &id).await
}

/// Changes a list; fields missing in `input` keep their value.
pub async fn update_list(db: &SqlitePool, user_id: &str, id: &str, input: TaskListInput) -> AppResult<TaskList> {
    let existing = store::owned_list(db, user_id, id).await?;
    let data = rules::validate_list(&input)?;
    let updated = TaskListRow {
        name: data.name,
        color: data.color.unwrap_or(existing.color),
        visible: input.visible.unwrap_or(existing.visible),
        sort_by: data.sort_by.unwrap_or(existing.sort_by),
        ..existing
    };
    store::update_list(db, &updated, &time::to_db(time::now())).await?;
    list(db, user_id, id).await
}

/// Moves a list behind `after` among the user's lists (`None` = first). Returns all lists in their new order.
pub async fn move_list(db: &SqlitePool, user_id: &str, id: &str, after: Option<&str>) -> AppResult<Vec<TaskList>> {
    store::owned_list(db, user_id, id).await?;
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let others = store::other_list_ids(&mut tx, user_id, id).await?;
    let order = rules::reorder(others, id, after).map_err(|_| AppError::BadRequest(tr!("tasks.list_missing")))?;
    store::write_list_order(&mut tx, &order, id, &time::to_db(time::now())).await?;
    tx.commit().await?;
    lists(db, user_id).await
}

/// Deletes a list with its tasks; the user's last list stays.
pub async fn delete_list(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<()> {
    store::owned_list(db, user_id, id).await?;
    if store::count_lists(db, user_id).await? <= 1 {
        return Err(AppError::BadRequest(tr!("tasks.last_list")));
    }
    store::delete_list(db, id).await
}

/// Deletes all completed tasks of a list; returns their number.
pub async fn clear_completed(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<u64> {
    store::owned_list(db, user_id, id).await?;
    store::delete_completed(db, id).await
}

// ---------- Tasks ----------

/// All of the user's tasks (or those of one list): open before completed, then by due date (without date last).
pub async fn tasks(db: &SqlitePool, user_id: &str, list_id: Option<&str>) -> AppResult<Vec<TaskRow>> {
    store::user_tasks(db, user_id, list_id).await
}

pub async fn task(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<TaskRow> {
    store::owned_task(db, user_id, id).await
}

pub async fn create(db: &SqlitePool, user_id: &str, input: TaskInput) -> AppResult<TaskRow> {
    let data = rules::validate_task(input)?;
    let mut tx = synchaven_core::db::begin_write(db).await?;
    store::owned_list(&mut *tx, user_id, &data.list_id).await?;
    let parent_id = resolve_parent(&mut tx, user_id, None, &data).await?;
    let (rrule, timezone) = rules::resolve_recurrence(None, &data, parent_id.as_deref())?;
    let position = store::new_position(&mut tx, &data.list_id, parent_id.as_deref()).await?;
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    let completed_at = data.completed.unwrap_or(false).then(|| now.clone());
    let values = TaskValues { data: &data, parent_id, rrule, timezone, position, completed_at };
    store::insert_task(&mut tx, &id, &values, &now).await?;
    let mut row = store::owned_task(&mut *tx, user_id, &id).await?;
    if data.completed.is_some() {
        row = after_completion(&mut tx, user_id, row).await?;
    }
    tx.commit().await?;
    Ok(row)
}

/// Changes a task; fields missing in `input` keep their value (see [`TaskInput`]).
pub async fn update(db: &SqlitePool, user_id: &str, id: &str, input: TaskInput) -> AppResult<TaskRow> {
    let data = rules::validate_task(input)?;
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let existing = store::owned_task(&mut *tx, user_id, id).await?;
    store::owned_list(&mut *tx, user_id, &data.list_id).await?;
    let parent_id = resolve_parent(&mut tx, user_id, Some(&existing), &data).await?;
    let (rrule, timezone) = rules::resolve_recurrence(Some(&existing), &data, parent_id.as_deref())?;
    let other_list = data.list_id != existing.list_id;
    // In another list or under another parent task, it gets a place among its new siblings
    let position = if other_list || parent_id != existing.parent_id {
        store::new_position(&mut tx, &data.list_id, parent_id.as_deref()).await?
    } else {
        existing.position
    };
    let now = time::to_db(time::now());
    let completed_at = rules::completed_at(&existing, data.completed);
    let values = TaskValues { data: &data, parent_id, rrule, timezone, position, completed_at };
    store::update_task(&mut tx, id, &values, &now).await?;
    // Subtasks move along with their parent task to the other list
    if other_list {
        store::move_subtasks_to_list(&mut tx, id, &data.list_id, &now).await?;
    }
    let mut row = store::owned_task(&mut *tx, user_id, id).await?;
    if row.completed_at.is_some() != existing.completed_at.is_some() {
        row = after_completion(&mut tx, user_id, row).await?;
    }
    tx.commit().await?;
    Ok(row)
}

/// Checks off a task or reopens it. A recurring task moves on to its next due date instead (see
/// [`after_completion`]).
pub async fn set_completed(db: &SqlitePool, user_id: &str, id: &str, completed: bool) -> AppResult<TaskRow> {
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let existing = store::owned_task(&mut *tx, user_id, id).await?;
    let completed_at = rules::completed_at(&existing, Some(completed));
    store::set_completed_at(&mut tx, id, completed_at.as_deref(), &time::to_db(time::now())).await?;
    let mut row = store::owned_task(&mut *tx, user_id, id).await?;
    // Checking off an already completed task again doesn't move a recurrence on
    if row.completed_at.is_some() && existing.completed_at.is_some() {
        cascade_completed(&mut tx, &row).await?;
    } else {
        row = after_completion(&mut tx, user_id, row).await?;
    }
    tx.commit().await?;
    Ok(row)
}

/// Moves a task within its list and parent task (manual order) behind `after` (`None` = first). Returns all tasks
/// of that level with their new positions.
pub async fn move_task(db: &SqlitePool, user_id: &str, id: &str, after: Option<&str>) -> AppResult<Vec<TaskRow>> {
    let task = store::owned_task(db, user_id, id).await?;
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let siblings = store::sibling_ids(&mut tx, &task).await?;
    let order = rules::reorder(siblings, id, after)?;
    store::write_task_order(&mut tx, &order, id, &time::to_db(time::now())).await?;
    let rows = store::level(&mut tx, &task.list_id, task.parent_id.as_deref()).await?;
    tx.commit().await?;
    Ok(rows)
}

/// Deletes a task with its subtasks.
pub async fn delete(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<()> {
    store::owned_task(db, user_id, id).await?;
    store::delete_task(db, id).await
}

/// Parent task after saving. Subtasks are only one level deep and only within one
/// list: if a subtask changes its list, it becomes a top-level task.
async fn resolve_parent(
    conn: &mut SqliteConnection,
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
    let parent = store::owned_task(&mut *conn, user_id, &parent_id)
        .await
        .map_err(|_| AppError::BadRequest(tr!("tasks.parent_missing")))?;
    if parent.parent_id.is_some() {
        return Err(AppError::BadRequest(tr!("tasks.nested_subtask")));
    }
    if parent.list_id != data.list_id {
        return Ok(None);
    }
    if let Some(t) = existing {
        if store::count_subtasks(conn, &t.id).await? > 0 {
            return Err(AppError::BadRequest(tr!("tasks.parent_with_subtasks")));
        }
    }
    Ok(Some(parent_id))
}

/// Consequences of checking off, as in Google Tasks: completing a parent task also checks off its open subtasks,
/// reopening a subtask also reopens its parent task.
async fn cascade_completed(conn: &mut SqliteConnection, task: &TaskRow) -> AppResult<()> {
    let now = time::to_db(time::now());
    if let Some(done) = &task.completed_at {
        store::complete_open_subtasks(conn, &task.id, done, &now).await
    } else if let Some(parent) = &task.parent_id {
        store::reopen_task(conn, parent, &now).await
    } else {
        Ok(())
    }
}

/// After a task was checked off or reopened: a recurring task that was just checked off moves on to its next due
/// date and stays open, with its subtasks open again; otherwise the consequences of [`cascade_completed`] apply.
/// Returns the task as stored afterwards.
async fn after_completion(conn: &mut SqliteConnection, user_id: &str, task: TaskRow) -> AppResult<TaskRow> {
    if let (Some(_), Some(rule), Some(due)) = (&task.completed_at, task.rrule.as_deref(), task.due_at.as_deref()) {
        let tz = time::parse_tz(&task.timezone).unwrap_or(chrono_tz::UTC);
        if let Some((next, rule)) = recurrence::next_task_due(rule, time::from_db(due), tz, task.all_day, time::now()) {
            let now = time::to_db(time::now());
            store::advance_recurring(&mut *conn, &task.id, &time::to_db(next), &rule, &now).await?;
            store::reopen_subtasks(&mut *conn, &task.id, &now).await?;
            return store::owned_task(&mut *conn, user_id, &task.id).await;
        }
    }
    cascade_completed(conn, &task).await?;
    Ok(task)
}
