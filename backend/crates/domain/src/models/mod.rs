//! Database rows (`…Row`), API responses and API inputs (`…Input`) of calendars, events, tasks and accounts.
//! Address books and contacts have theirs in [`crate::contacts`] and the server's `routes::contacts`.

mod calendars;
mod events;
mod tasks;
mod users;

use serde::Deserialize;

pub use calendars::{Calendar, CalendarInput, CalendarRow};
pub use events::{Event, EventInput, EventRow, Occurrence};
pub use tasks::{Task, TaskInput, TaskList, TaskListInput, TaskListRow, TaskRow};
pub use users::{Language, User, UserRow, ViewMode};

/// Distinguishes between "missing" (`None`) and `null` (`Some(None)`) for optional fields.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
