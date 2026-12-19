//! SQL for task lists and tasks. Ownership is checked by joining the list's `user_id`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{Access, DbError, DbResult, Tx};
use crate::time;

#[derive(Debug, Clone, FromRow)]
pub struct TaskListRow {
    pub id: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub user_id: String,
    pub name: String,
    pub color: String,
    pub visible: bool,
    pub sort_by: String,
    pub position: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TaskRow {
    pub id: String,
    pub list_id: String,
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: String,
    pub due_at: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub position: i64,
    pub rrule: Option<String>,
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Creates the user's default list unless the user has a list already.
pub async fn ensure_default_list(
    on: impl Into<Access<'_>>,
    id: &str,
    user_id: &str,
    name: &str,
    color: &str,
    now: &str,
) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, created_at, updated_at)
         SELECT ?, ?, ?, ?, 1, ?, ? WHERE NOT EXISTS (SELECT 1 FROM task_lists WHERE user_id = ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(color)
    .bind(now)
    .bind(now)
    .bind(user_id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

// ---------- Lists ----------

pub async fn owned_list(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<TaskListRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, TaskListRow>("SELECT * FROM task_lists WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or_else(DbError::not_found)
}

pub async fn user_lists(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<TaskListRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as("SELECT * FROM task_lists WHERE user_id = ? ORDER BY position, created_at, name")
        .bind(user_id)
        .fetch_all(&mut *c)
        .await?)
}

/// Number of open tasks per list
pub async fn open_counts(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<HashMap<String, i64>> {
    let mut c = on.into().acquire().await?;
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT t.list_id, COUNT(*) FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND t.completed_at IS NULL GROUP BY t.list_id",
    )
    .bind(user_id)
    .fetch_all(&mut *c)
    .await?;
    Ok(rows.into_iter().collect())
}

pub async fn count_lists(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<i64> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM task_lists WHERE user_id = ?").bind(user_id).fetch_one(&mut *c).await?)
}

/// A new list with all values decided.
pub struct NewList<'a> {
    pub name: &'a str,
    pub color: &'a str,
    pub visible: bool,
    pub sort_by: &'a str,
}

/// A new list goes behind the user's other lists.
pub async fn insert_list(
    on: impl Into<Access<'_>>,
    id: &str,
    user_id: &str,
    data: &NewList<'_>,
    now: &str,
) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "INSERT INTO task_lists (id, user_id, name, color, visible, sort_by, position, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, (SELECT COALESCE(MAX(position) + 1, 0) FROM task_lists WHERE user_id = ?), ?, ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(data.name)
    .bind(data.color)
    .bind(data.visible)
    .bind(data.sort_by)
    .bind(user_id)
    .bind(now)
    .bind(now)
    .execute(&mut *c)
    .await?;
    Ok(())
}

pub async fn update_list(on: impl Into<Access<'_>>, list: &TaskListRow, now: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("UPDATE task_lists SET name = ?, color = ?, visible = ?, sort_by = ?, updated_at = ? WHERE id = ?")
        .bind(&list.name)
        .bind(&list.color)
        .bind(list.visible)
        .bind(&list.sort_by)
        .bind(now)
        .bind(&list.id)
        .execute(&mut *c)
        .await?;
    Ok(())
}

/// The user's other lists in their current order
pub async fn other_list_ids(tx: &mut Tx, user_id: &str, id: &str) -> DbResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM task_lists WHERE user_id = ? AND id != ? ORDER BY position, created_at, name",
    )
    .bind(user_id)
    .bind(id)
    .fetch_all(tx.conn())
    .await?)
}

/// Stores `order` as the lists' positions (only rows that change are written) and marks `moved` as changed.
pub async fn write_list_order(tx: &mut Tx, order: &[String], moved: &str, now: &str) -> DbResult<()> {
    for (pos, id) in (0_i64..).zip(order) {
        sqlx::query("UPDATE task_lists SET position = ? WHERE id = ? AND position != ?")
            .bind(pos)
            .bind(id)
            .bind(pos)
            .execute(tx.conn())
            .await?;
    }
    sqlx::query("UPDATE task_lists SET updated_at = ? WHERE id = ?").bind(now).bind(moved).execute(tx.conn()).await?;
    Ok(())
}

/// Tasks are deleted along with it via ON DELETE CASCADE.
pub async fn delete_list(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM task_lists WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

pub async fn delete_completed(on: impl Into<Access<'_>>, list_id: &str) -> DbResult<u64> {
    let mut c = on.into().acquire().await?;
    let res = sqlx::query("DELETE FROM tasks WHERE list_id = ? AND completed_at IS NOT NULL")
        .bind(list_id)
        .execute(&mut *c)
        .await?;
    Ok(res.rows_affected())
}

// ---------- Tasks ----------

pub async fn owned_task(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<TaskRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, TaskRow>(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE t.id = ? AND l.user_id = ?",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(DbError::not_found)
}

/// Open before completed, then by due date (without date last).
pub async fn user_tasks(on: impl Into<Access<'_>>, user_id: &str, list_id: Option<&str>) -> DbResult<Vec<TaskRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id
         WHERE l.user_id = ? AND (? IS NULL OR t.list_id = ?)
         ORDER BY t.completed_at IS NOT NULL, t.due_at IS NULL, t.due_at, t.created_at, t.id",
    )
    .bind(user_id)
    .bind(list_id)
    .bind(list_id)
    .fetch_all(&mut *c)
    .await?)
}

/// Position for a task that newly joins the tasks with this list and parent task: new top-level tasks
/// come first (as in Google Tasks), new subtasks last – they are usually entered one after another.
pub async fn new_position(tx: &mut Tx, list_id: &str, parent_id: Option<&str>) -> DbResult<i64> {
    let sql = if parent_id.is_none() {
        "SELECT COALESCE(MIN(position) - 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    } else {
        "SELECT COALESCE(MAX(position) + 1, 0) FROM tasks WHERE list_id = ? AND parent_id IS ?"
    };
    Ok(sqlx::query_scalar(sql).bind(list_id).bind(parent_id).fetch_one(tx.conn()).await?)
}

pub async fn count_subtasks(tx: &mut Tx, task_id: &str) -> DbResult<i64> {
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE parent_id = ?").bind(task_id).fetch_one(tx.conn()).await?)
}

/// Everything stored for a task besides its ID and timestamps, after all checks.
pub struct TaskValues<'a> {
    pub list_id: &'a str,
    pub title: &'a str,
    pub notes: &'a str,
    pub due: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub parent_id: Option<&'a str>,
    pub rrule: Option<&'a str>,
    pub timezone: &'a str,
    pub position: i64,
    pub completed_at: Option<DateTime<Utc>>,
}

pub async fn insert_task(tx: &mut Tx, id: &str, v: &TaskValues<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO tasks (id, list_id, parent_id, title, notes, due_at, all_day, completed_at, position, rrule, timezone,
         created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(v.list_id)
    .bind(v.parent_id)
    .bind(v.title)
    .bind(v.notes)
    .bind(v.due.map(time::to_db))
    .bind(v.all_day)
    .bind(v.completed_at.map(time::to_db))
    .bind(v.position)
    .bind(v.rrule)
    .bind(v.timezone)
    .bind(now)
    .bind(now)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub async fn update_task(tx: &mut Tx, id: &str, v: &TaskValues<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET list_id = ?, parent_id = ?, title = ?, notes = ?, due_at = ?, all_day = ?, completed_at = ?,
         position = ?, rrule = ?, timezone = ?, updated_at = ? WHERE id = ?",
    )
    .bind(v.list_id)
    .bind(v.parent_id)
    .bind(v.title)
    .bind(v.notes)
    .bind(v.due.map(time::to_db))
    .bind(v.all_day)
    .bind(v.completed_at.map(time::to_db))
    .bind(v.position)
    .bind(v.rrule)
    .bind(v.timezone)
    .bind(now)
    .bind(id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub async fn move_subtasks_to_list(tx: &mut Tx, parent_id: &str, list_id: &str, now: &str) -> DbResult<()> {
    sqlx::query("UPDATE tasks SET list_id = ?, updated_at = ? WHERE parent_id = ?")
        .bind(list_id)
        .bind(now)
        .bind(parent_id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn set_completed_at(tx: &mut Tx, id: &str, completed_at: Option<&str>, now: &str) -> DbResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE id = ?")
        .bind(completed_at)
        .bind(now)
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn complete_open_subtasks(tx: &mut Tx, parent_id: &str, done: &str, now: &str) -> DbResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = ?, updated_at = ? WHERE parent_id = ? AND completed_at IS NULL")
        .bind(done)
        .bind(now)
        .bind(parent_id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

pub async fn reopen_subtasks(tx: &mut Tx, parent_id: &str, now: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE parent_id = ? AND completed_at IS NOT NULL",
    )
    .bind(now)
    .bind(parent_id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub async fn reopen_task(tx: &mut Tx, id: &str, now: &str) -> DbResult<()> {
    sqlx::query("UPDATE tasks SET completed_at = NULL, updated_at = ? WHERE id = ? AND completed_at IS NOT NULL")
        .bind(now)
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// Moves a recurring task on to its next due date and leaves it open.
pub async fn advance_recurring(tx: &mut Tx, id: &str, due: &str, rule: &str, now: &str) -> DbResult<()> {
    sqlx::query("UPDATE tasks SET due_at = ?, rrule = ?, completed_at = NULL, updated_at = ? WHERE id = ?")
        .bind(due)
        .bind(rule)
        .bind(now)
        .bind(id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

/// The other tasks with this list and parent task, in their current order
pub async fn sibling_ids(tx: &mut Tx, task: &TaskRow) -> DbResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT id FROM tasks WHERE list_id = ? AND parent_id IS ? AND id != ? ORDER BY position, created_at, id",
    )
    .bind(&task.list_id)
    .bind(&task.parent_id)
    .bind(&task.id)
    .fetch_all(tx.conn())
    .await?)
}

/// Stores `order` as the tasks' positions (only rows that change are written) and marks `moved` as changed.
pub async fn write_task_order(tx: &mut Tx, order: &[String], moved: &str, now: &str) -> DbResult<()> {
    for (pos, id) in (0_i64..).zip(order) {
        sqlx::query("UPDATE tasks SET position = ? WHERE id = ? AND position != ?")
            .bind(pos)
            .bind(id)
            .bind(pos)
            .execute(tx.conn())
            .await?;
    }
    sqlx::query("UPDATE tasks SET updated_at = ? WHERE id = ?").bind(now).bind(moved).execute(tx.conn()).await?;
    Ok(())
}

/// All tasks with this list and parent task in their manual order
pub async fn level(tx: &mut Tx, list_id: &str, parent_id: Option<&str>) -> DbResult<Vec<TaskRow>> {
    Ok(sqlx::query_as("SELECT * FROM tasks WHERE list_id = ? AND parent_id IS ? ORDER BY position, created_at, id")
        .bind(list_id)
        .bind(parent_id)
        .fetch_all(tx.conn())
        .await?)
}

/// Subtasks are deleted along with it via ON DELETE CASCADE.
pub async fn delete_task(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM tasks WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Open tasks of a user with a due date in the range (for the reminders).
pub async fn due_between(on: impl Into<Access<'_>>, user_id: &str, from: &str, to: &str) -> DbResult<Vec<TaskRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, TaskRow>(
        "SELECT t.* FROM tasks t JOIN task_lists l ON l.id = t.list_id WHERE l.user_id = ?
             AND t.completed_at IS NULL AND t.due_at IS NOT NULL AND t.due_at >= ? AND t.due_at <= ?",
    )
    .bind(user_id)
    .bind(from)
    .bind(to)
    .fetch_all(&mut *c)
    .await?)
}

/// Does a row with this ID exist (of any user)?
pub async fn exists(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?").bind(id).fetch_one(&mut *c).await?;
    Ok(n > 0)
}
