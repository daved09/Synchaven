//! API responses and API inputs (`…Input`) of calendars, events, tasks and accounts, and their conversion from the
//! database rows in [`crate::db`]. Address books and contacts have theirs in [`crate::contacts`] and
//! [`crate::routes::contacts`].

mod calendars;
mod events;
mod tasks;
mod users;

use serde::Deserialize;

pub use calendars::{Calendar, CalendarInput};
pub use events::{Event, EventCreateInput, EventInput, Occurrence};
pub use tasks::{Task, TaskInput, TaskList, TaskListInput};
pub use users::{Language, User, ViewMode};

/// Distinguishes between "missing" (`None`) and `null` (`Some(None)`) for optional fields.
fn present<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}
