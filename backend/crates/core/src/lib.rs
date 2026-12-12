//! Shared foundation of the Synchaven server: errors, translations, configuration, database access,
//! time and validation helpers, iCalendar/vCard parsing and writing, password hashing and JWT,
//! TOTP, encryption, Web Push and login throttling. Has no knowledge of the domain modules or `AppState`.

pub mod auth;
pub mod config;
pub mod content_line;
pub mod crypto;
pub mod db;
pub mod error;
pub mod export_crypto;
pub mod i18n;
pub mod ical;
pub mod push;
pub mod throttle;
pub mod time;
pub mod totp;
pub mod validate;
pub mod vcard;

// Texts per language from locales/*.json, see the i18n module
rust_i18n::i18n!("locales", fallback = "en");
