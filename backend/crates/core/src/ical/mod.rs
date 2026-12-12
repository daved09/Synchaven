//! Minimal iCalendar (RFC 5545) export and import for VEVENTs.
//!
//! - [`export`]: events → .ics
//! - [`import`]: .ics → [`ParsedEvent`]s
//! - [`values`]: date-times, durations, alarm triggers

mod export;
mod import;
mod values;

pub use export::{export, ExportEvent};
pub use import::{calendar_property, parse, ParsedEvent};

#[cfg(test)]
#[path = "../../test/ical.rs"]
mod tests;
