//! End-to-end tests through the whole router (REST API and CardDAV) against a real database in a temporary data
//! directory. They pin the externally visible behaviour: status codes, JSON fields and the CardDAV protocol.

#[path = "server/admin.rs"]
mod admin;
#[path = "server/auth.rs"]
mod auth;
#[path = "server/calendars.rs"]
mod calendars;
#[path = "server/compression.rs"]
mod compression;
#[path = "server/contacts.rs"]
mod contacts;
#[path = "server/dav.rs"]
mod dav;
#[path = "server/events.rs"]
mod events;
#[path = "server/openapi.rs"]
mod openapi;
#[path = "server/revalidate.rs"]
mod revalidate;
#[path = "server/subscriptions.rs"]
mod subscriptions;
#[path = "server/support.rs"]
mod support;
#[path = "server/tasks.rs"]
mod tasks;
