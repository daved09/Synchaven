//! Rules for task lists and tasks that need no database: validation, recurrence, completion time and order.

use chrono::{DateTime, Utc};

use crate::{
    db::tasks::TaskRow,
    error::{AppError, AppResult},
    i18n::tr,
    models::{TaskInput, TaskListInput},
    recurrence, time, validate,
};

pub const DEFAULT_LIST_COLOR: &str = "#1A73E8";

/// Ways to sort a list's open tasks
const SORT_BY: [&str; 2] = ["manual", "due"];

/// Validated list data; `None` keeps the stored value (new lists: the default).
pub(super) struct ListData {
    pub name: String,
    pub color: Option<String>,
    pub sort_by: Option<String>,
}

pub(super) fn validate_list(input: &TaskListInput) -> AppResult<ListData> {
    let name = validate::name(&input.name)?;
    if input.sort_by.as_deref().is_some_and(|s| !SORT_BY.contains(&s)) {
        return Err(AppError::BadRequest(tr!("tasks.sort_by")));
    }
    Ok(ListData { name, color: validate::color(input.color.as_deref())?, sort_by: input.sort_by.clone() })
}

/// Validated task ready to be stored.
pub(super) struct TaskData {
    pub list_id: String,
    pub title: String,
    pub notes: String,
    /// All-day tasks at midnight UTC
    pub due: Option<DateTime<Utc>>,
    pub all_day: bool,
    pub completed: Option<bool>,
    /// As in [`TaskInput::parent_id`]: `None` = keep, `Some(None)` = top-level task
    pub parent_id: Option<Option<String>>,
    /// As in [`TaskInput::rrule`]: `None` = keep, `Some(None)` = end the recurrence
    pub rrule: Option<Option<String>>,
    pub timezone: Option<chrono_tz::Tz>,
}

pub(super) fn validate_task(input: TaskInput) -> AppResult<TaskData> {
    let title = input.title.trim().to_string();
    if title.is_empty() || title.chars().count() > 500 {
        return Err(AppError::BadRequest(tr!("validation.title_length")));
    }
    // Without a date there is no time
    let all_day = input.all_day || input.due.is_none();
    let due = input.due.map(|d| if all_day { time::midnight_utc(d.date_naive()) } else { d });
    if due.is_some_and(|d| !time::storable(d)) {
        return Err(AppError::BadRequest(tr!("validation.date_range")));
    }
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
        due,
        all_day,
        completed: input.completed,
        parent_id: input.parent_id,
        rrule,
        timezone,
    })
}

/// Recurrence and time zone after saving. A rule given now needs a due date and a top-level task; a rule that is
/// only kept is dropped when the task loses its date or becomes a subtask.
pub(super) fn resolve_recurrence(
    existing: Option<&TaskRow>,
    data: &TaskData,
    parent_id: Option<&str>,
) -> AppResult<(Option<String>, String)> {
    let tz = data.timezone.or_else(|| existing.and_then(|t| time::parse_tz(&t.timezone))).unwrap_or(chrono_tz::UTC);
    let tz_name = tz.name().to_string();
    let (rule, explicit) = match &data.rrule {
        Some(r) => (r.clone(), true),
        None => (existing.and_then(|t| t.rrule.clone()), false),
    };
    let Some(rule) = rule else { return Ok((None, tz_name)) };
    let due = match (data.due, parent_id) {
        (Some(due), None) => due,
        (due, _) => {
            if !explicit {
                return Ok((None, tz_name));
            }
            let msg = if due.is_none() { tr!("tasks.recurring_without_due") } else { tr!("tasks.recurring_subtask") };
            return Err(AppError::BadRequest(msg));
        }
    };
    let rule = recurrence::normalize(&rule, due, tz, data.all_day)?;
    Ok((Some(rule), tz_name))
}

/// New value for `completed_at`: the completion time is kept as long as the task stays completed.
pub(super) fn completed_at(existing: &TaskRow, completed: Option<bool>) -> Option<DateTime<Utc>> {
    match completed {
        None => existing.completed_at,
        Some(false) => None,
        Some(true) => existing.completed_at.or_else(|| Some(time::now())),
    }
}

/// Order of a task (or list) among its siblings after moving it behind `after` (`None` = to the front).
/// `siblings` are the other tasks with the same list and parent task in their current order.
pub(super) fn reorder(siblings: Vec<String>, id: &str, after: Option<&str>) -> AppResult<Vec<String>> {
    let index = match after {
        None => 0,
        Some(a) => {
            siblings.iter().position(|s| s == a).ok_or_else(|| AppError::BadRequest(tr!("tasks.not_sibling")))? + 1
        }
    };
    let mut order = siblings;
    order.insert(index, id.to_string());
    Ok(order)
}

#[cfg(test)]
#[path = "../../test/tasks.rs"]
mod tests;
