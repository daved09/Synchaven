//! SQL for task lists and tasks. Ownership is checked by joining the list's `user_id`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{SqliteConnection, SqlitePool};

use super::rules::{ListData, TaskData, DEFAULT_LIST_COLOR};
use crate::{
    error::{AppError, AppResult},
    models::{TaskListRow, TaskRow},
    time,
};

// ---------- Lists ----------

pub(super) async fn owned_list<'e, E>(db: E, user_id: &str, id: &str) -> AppResult<TaskListRow>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, TaskListRow>("SELECT * FROM task_lists WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::NotFound)
}

pub(super) async fn user_lists(db: &SqlitePool, user_id: &str) -> AppResult<Vec<TaskListRow>> {
    Ok(sqlx::query_as("SELECT * FROM task_lists WHERE user_id = ? ORDER BY position, created_at, name")
        .bind(user_id)
        .fetch_all(db)
        .await?)
}

/// Number of open tasks per list
pub(super) async fn open_counts(db: &SqlitePool, user_id: &str) -> AppResult<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT t.list_id, COUNT(*) FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND t.completed_at IS NULL GROUP BY t.list_id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

pub(super) async fn count_lists(db: &SqlitePool, user_id: &str) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM task_lists WHERE user_id = ?").bind(user_id).fetch_one(db).await?)
}

/// A new list goes behind the user's other lists.
pub(super) async fn insert_list(
    db: &SqlitePool,
    id: &str,
    user_id: &str,
    data: ListData,
    visible: bool,
    now: &str,
) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, sort_by, position, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, (SELECT COALESCE(MAX(position) + 1, 0) FROM task_lists WHERE user_id = ?), ?, ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(&data.name)
    .bind(data.color.as_deref().unwrap_or(DEFAULT_LIST_COLOR))
    .bind(visible)
    .bind(data.sort_by.as_deref().unwrap_or("manual"))
    .bind(user_id)
    .bind(now)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

pub(super) async fn update_list(db: &SqlitePool, list: &TaskListRow, now: &str) -> AppResult<()> {
    sqlx::query("UPDATE task_lists SET name = ?, color = ?, visible = ?, sort_by = ?, updated_at = ? WHERE id = ?")
        .bind(&list.name)
        .bind(&list.color)
        .bind(list.visible)
        .bind(&list.sort_by)
        .bind(now)
        .bind(&list.id)
        .execute(db)
        .await?;
    Ok(())
}

/// The user's other lists in their current order
pub(super) async fn other_list_ids(conn: &mut SqliteConnection, user_id: &str, id: &str) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM task_lists WHERE user_id = ? AND id != ? ORDER BY position, created_at, name",
    )
    .bind(user_id)
    .bind(id)
    .fetch_all(conn)
    .await?)
}

/// Stores `order` as the lists' positions (only rows that change are written) and marks `moved` as changed.
pub(super) async fn write_list_order(
    conn: &mut SqliteConnection,
    order: &[String],
    moved: &str,
    now: &str,
) -> AppResult<()> {
    for (pos, id) in order.iter().enumerate() {
        sqlx::query("UPDATE task_lists SET position = ? WHERE id = ? AND position != ?")
            .bind(pos as i64)
            .bind(id)
            .bind(pos as i64)
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("UPDATE task_lists SET updated_at = ? WHERE id = ?").bind(now).bind(moved).execute(conn).await?;
    Ok(())
}

/// Tasks are deleted along with it via ON DELETE CASCADE.
pub(super) async fn delete_list(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM task_lists WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}

pub(super) async fn delete_completed(db: &SqlitePool, list_id: &str) -> AppResult<u64> {
    let res = sqlx::query("DELETE FROM tasks WHERE list_id = ? AND completed_at IS NOT NULL")
        .bind(list_id)
        .execute(db)
        .await?;
    Ok(res.rows_affected())
}

// ---------- Tasks ----------

pub(super) async fn owned_task<'e, E>(db: E, user_id: &str, id: &str) -> AppResult<TaskRow>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, TaskRow>(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE t.id = ? AND l.user_id = ?",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

/// Open before completed, then by due date (without date last).
pub(super) async fn user_tasks(db: &SqlitePool, user_id: &str, list_id: Option<&str>) -> AppResult<Vec<TaskRow>> {
    Ok(sqlx::query_as(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND (? IS NULL OR t.list_id = ?)
         ORDER BY t.completed_at IS NOT NULL, t.due_at IS NULL, t.due_at, t.created_at, t.id",
    )
    .bind(user_id)
    .bind(list_id)
    .bind(list_id)
    .fetch_all(db)
    .await?)
}

/// Position for a task that newly joins the tasks with this list and parent task: new top-level tasks
/// come first (as in Google Tasks), new subtasks last – they are usually entered one after another.
pub(super) async fn new_position(
    conn: &mut SqliteConnection,
    list_id: &str,
    parent_id: Option<&str>,
) -> AppResult<i64> {
    let sql = if parent_id.is_none() {
        "SELECT COALESCE(MIN(position) - 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    } else {
        "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    };
    Ok(sqlx::query_scalar(sql).bind(list_id).bind(parent_id).fetch_one(conn).await?)
}

pub(super) async fn count_subtasks(conn: &mut SqliteConnection, task_id: &str) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE parent_id = ?").bind(task_id).fetch_one(conn).await?)
}

/// Everything stored for a task besides its ID and timestamps, after all checks.
pub(super) struct TaskValues<'a> {
    pub data: &'a TaskData,
    pub parent_id: Option<String>,
    pub rrule: Option<String>,
    pub timezone: String,
    pub position: i64,
    pub completed_at: Option<DateTime<Utc>>,
}

pub(super) async fn insert_task(conn: &mut SqliteConnection, id: &str, v: &TaskValues<'_>, now: &str) -> AppResult<()> {
    sqlx::query(
        "INSERT INTO tasks (id, list_id, parent_id, title, notes, due_at, all_day, completed_at, position, rrule, timezone,
         created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(&v.data.list_id)
    .bind(&v.parent_id)
    .bind(&v.data.title)
    .bind(&v.data.notes)
    .bind(v.data.due.map(time::to_db))
    .bind(v.data.all_day)
    .bind(v.completed_at.map(time::to_db))
    .bind(v.position)
    .bind(&v.rrule)
    .bind(&v.timezone)
    .bind(now)
    .bind(now)
    .execute(conn)
    .await?;
    Ok(())
}

pub(super) async fn update_task(conn: &mut SqliteConnection, id: &str, v: &TaskValues<'_>, now: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE tasks SET list_id = ?, parent_id = ?, title = ?, notes = ?, due_at = ?, all_day = ?, completed_at = ?,
         position = ?, rrule = ?, timezone = ?, updated_at = ? WHERE id = ?",
    )
    .bind(&v.data.list_id)
    .bind(&v.parent_id)
    .bind(&v.data.title)
    .bind(&v.data.notes)
    .bind(v.data.due.map(time::to_db))
    .bind(v.data.all_day)
    .bind(v.completed_at.map(time::to_db))
    .bind(v.position)
    .bind(&v.rrule)
    .bind(&v.timezone)
    .bind(now)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

pub(super) async fn move_subtasks_to_list(
    conn: &mut SqliteConnection,
    parent_id: &str,
    list_id: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE tasks SET list_id = ?, updated_at = ? WHERE parent_id = ?")
        .bind(list_id)
        .bind(now)
        .bind(parent_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(super) async fn set_completed_at(
    conn: &mut SqliteConnection,
    id: &str,
    completed_at: Option<&str>,
    now: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE id = ?")
        .bind(completed_at)
        .bind(now)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(super) async fn complete_open_subtasks(
    conn: &mut SqliteConnection,
    parent_id: &str,
    done: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE parent_id = ? AND completed_at IS NULL")
        .bind(done)
        .bind(now)
        .bind(parent_id)
        .execute(conn)
        .await?;
    Ok(())
}

pub(super) async fn reopen_subtasks(conn: &mut SqliteConnection, parent_id: &str, now: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE parent_id = ? AND completed_at IS NOT NULL",
    )
    .bind(now)
    .bind(parent_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub(super) async fn reopen_task(conn: &mut SqliteConnection, id: &str, now: &str) -> AppResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE id = ? AND completed_at IS NOT NULL")
        .bind(now)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Moves a recurring task on to its next due date and leaves it open.
pub(super) async fn advance_recurring(
    conn: &mut SqliteConnection,
    id: &str,
    due: &str,
    rule: &str,
    now: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE tasks SET due_at = ?, rrule = ?, completed_at = NULL, updated_at = ? WHERE id = ?")
        .bind(due)
        .bind(rule)
        .bind(now)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// The other tasks with this list and parent task, in their current order
pub(super) async fn sibling_ids(conn: &mut SqliteConnection, task: &TaskRow) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM tasks WHERE list_id = ? AND parent_id IS ? AND id != ? ORDER BY position, created_at, id",
    )
    .bind(&task.list_id)
    .bind(&task.parent_id)
    .bind(&task.id)
    .fetch_all(conn)
    .await?)
}

/// Stores `order` as the tasks' positions (only rows that change are written) and marks `moved` as changed.
pub(super) async fn write_task_order(
    conn: &mut SqliteConnection,
    order: &[String],
    moved: &str,
    now: &str,
) -> AppResult<()> {
    for (pos, id) in order.iter().enumerate() {
        sqlx::query("UPDATE tasks SET position = ? WHERE id = ? AND position != ?")
            .bind(pos as i64)
            .bind(id)
            .bind(pos as i64)
            .execute(&mut *conn)
            .await?;
    }
    sqlx::query("UPDATE tasks SET updated_at = ? WHERE id = ?").bind(now).bind(moved).execute(conn).await?;
    Ok(())
}

/// All tasks with this list and parent task in their manual order
pub(super) async fn level(
    conn: &mut SqliteConnection,
    list_id: &str,
    parent_id: Option<&str>,
) -> AppResult<Vec<TaskRow>> {
    Ok(sqlx::query_as("SELECT * FROM tasks WHERE list_id = ? AND parent_id IS ? ORDER BY position, created_at, id")
        .bind(list_id)
        .bind(parent_id)
        .fetch_all(conn)
        .await?)
}

/// Subtasks are deleted along with it via ON DELETE CASCADE.
pub(super) async fn delete_task(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM tasks WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}
