//! Domain of the Synchaven server: accounts, calendars and events, tasks, contacts, birthdays, reminders,
//! recurrence, calendar subscriptions, admin settings, the initial setup and backups – the rules and SQL behind the
//! REST API and CardDAV. Builds on `synchaven-core` and has no knowledge of the HTTP layer or `AppState`.

pub mod accounts;
pub mod backup;
pub mod birthdays;
pub mod contacts;
pub mod events;
pub mod models;
pub mod recurrence;
pub mod reminders;
pub mod settings;
pub mod setup;
pub mod subscriptions;
pub mod tasks;
