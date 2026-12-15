//! Minimal iCalendar (RFC 5545) export and import for VEVENTs.
//!
//! - [`export`]: events → .ics
//! - [`import`]: .ics → [`ParsedEvent`]s
//! - [`values`]: date-times, durations, alarm triggers

mod export;
mod import;
mod values;

pub use export::export;
pub use import::{ParsedEvent, calendar_property, parse};

#[cfg(test)]
#[path = "../../test/ical.rs"]
mod tests;
