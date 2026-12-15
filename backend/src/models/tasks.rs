//! Task lists and tasks.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use utoipa::ToSchema;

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

#[derive(Debug, Serialize, ToSchema)]
pub struct TaskList {
    pub id: String,
    pub name: String,
    pub color: String,
    /// Show this list's tasks in the calendar
    pub visible: bool,
    /// Order of the open tasks: `manual` (own order, see `Task::position`) or `due` (by due date)
    #[schema(value_type = TaskSortBy)]
    pub sort_by: String,
    /// Own order among the user's lists (smaller first)
    pub position: i64,
    /// Number of open tasks
    pub open_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Order of a list's open tasks
// Stored and validated as a string (see `tasks::rules`): this type only describes the allowed values in the OpenAPI
// description.
#[expect(dead_code, reason = "only describes the OpenAPI schema")]
#[derive(ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum TaskSortBy {
    /// Own order (`Task::position`)
    Manual,
    /// By due date
    Due,
}

impl TaskList {
    pub fn from_row(r: TaskListRow, open_count: i64) -> Self {
        Self {
            id: r.id,
            name: r.name,
            color: r.color,
            visible: r.visible,
            sort_by: r.sort_by,
            position: r.position,
            open_count,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TaskListInput {
    pub name: String,
    pub color: Option<String>,
    pub visible: Option<bool>,
    /// `manual` or `due`; if the field is missing, it is kept (new lists: `manual`)
    #[schema(value_type = Option<TaskSortBy>)]
    pub sort_by: Option<String>,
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

#[derive(Debug, Serialize, ToSchema)]
pub struct Task {
    pub id: String,
    pub list_id: String,
    /// Parent task if this is a subtask
    #[schema(required = true)]
    pub parent_id: Option<String>,
    pub title: String,
    pub notes: String,
    /// Due date; all-day as midnight UTC. `null` = without date
    #[schema(required = true)]
    pub due: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub completed: bool,
    #[schema(required = true)]
    pub completed_at: Option<DateTime<Utc>>,
    /// Manual order among the tasks with the same list and parent task (smaller first)
    pub position: i64,
    /// Recurrence (RFC 5545 RRULE without `RRULE:`); `null` = one-off. Checking off moves the due date to the next
    /// occurrence instead of completing the task.
    #[schema(required = true)]
    pub rrule: Option<String>,
    /// Time zone the recurrence is computed in
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<TaskRow> for Task {
    fn from(r: TaskRow) -> Self {
        Self {
            id: r.id,
            list_id: r.list_id,
            parent_id: r.parent_id,
            title: r.title,
            notes: r.notes,
            due: r.due_at,
            all_day: r.all_day,
            completed: r.completed_at.is_some(),
            completed_at: r.completed_at,
            position: r.position,
            rrule: r.rrule,
            timezone: r.timezone,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

#[derive(Debug, Deserialize, ToSchema)]
pub struct TaskInput {
    pub list_id: String,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub due: Option<DateTime<Utc>>,
    #[serde(default = "default_true")]
    pub all_day: bool,
    /// If the field is missing, the status is kept (new tasks: open).
    pub completed: Option<bool>,
    /// Parent task. If the field is missing, the assignment is kept (new tasks: top-level task);
    /// `null` turns a subtask into a top-level task.
    #[serde(default, deserialize_with = "super::present")]
    #[schema(value_type = Option<String>, nullable)]
    pub parent_id: Option<Option<String>>,
    /// Recurrence (needs a due date, not for subtasks). If the field is missing, it is kept (new tasks: one-off);
    /// `null` or `""` ends the recurrence.
    #[serde(default, deserialize_with = "super::present")]
    #[schema(value_type = Option<String>, nullable)]
    pub rrule: Option<Option<String>>,
    /// IANA time zone for the recurrence; if missing, it is kept (new tasks: UTC)
    pub timezone: Option<String>,
}

fn default_true() -> bool {
    true
}
