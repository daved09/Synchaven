//! Subscribed calendars: the server fetches an iCalendar file (e.g. public holidays) from a URL and keeps the
//! calendar's events in line with it – on creation, on request and in the background every few hours.
//!
//! The events are read-only (`events.subscribed`). They keep their IDs across refreshes (matched by UID), so clients
//! that sync (Android calendar) only see what really changed. Reminders of the file (VALARM) are ignored: a
//! subscription starts without default reminders, the user can set some for the calendar.
//!
//! The server fetches the address on behalf of the user. So that it cannot be used to probe the server's own network,
//! addresses that resolve to loopback, private or link-local IPs are refused unless the administrator allows them
//! (`SUBSCRIPTIONS_ALLOW_PRIVATE`, e.g. for a calendar on the home network).
//!
//! - [`fetch`]: fetching the file safely
//! - [`feed`]: reading its events
//! - [`crate::db::subscriptions`]: replacing the calendar's events and recording the sync status

mod feed;
pub(crate) mod fetch;

use std::time::Duration as StdDuration;

use chrono::Duration;

use crate::{AppState, db, error::AppResult, i18n::Language, time};

pub use feed::{events_of, feed_name};
pub use fetch::{Feed, FetchError, Fetcher, normalize_url};

pub const KIND: &str = "subscription";
/// Refresh interval after a successful refresh
pub const REFRESH_EVERY: Duration = Duration::hours(6);
/// After a failed refresh, the next attempt comes sooner
const RETRY_AFTER: Duration = Duration::hours(1);
/// How often the background service looks for due subscriptions
const CHECK_EVERY: StdDuration = StdDuration::from_secs(10 * 60);

/// Fetches a subscription and stores the result (events or error). `Err` only for database errors;
/// a failed fetch is returned as `Ok(Some(error))` and stored in `sync_error`.
pub async fn refresh(state: &AppState, calendar_id: &str, lang: Language) -> AppResult<Option<FetchError>> {
    let Some(source_url) = db::subscriptions::source_url(&state.db, calendar_id, KIND).await? else { return Ok(None) };

    let result = match normalize_url(&source_url) {
        Ok(url) => match state.subscriptions.fetch(&url).await {
            Ok(feed) => events_of(&feed, calendar_id),
            Err(e) => Err(e),
        },
        Err(e) => Err(e),
    };
    let now = time::to_db(time::now());
    let _guard = state.subscriptions.apply_lock.lock().await;
    let mut tx = state.db.begin_write().await?;
    let error = match result {
        Ok(events) => {
            let (changed, removed) = db::subscriptions::apply(&mut tx, calendar_id, &events).await?;
            db::subscriptions::mark_synced(&mut tx, calendar_id, &now).await?;
            tracing::info!(
                "Subscribed calendar {calendar_id} refreshed: {} event(s), {changed} added or changed, {removed} removed",
                events.len()
            );
            None
        }
        Err(e) => {
            db::subscriptions::mark_failed(&mut tx, calendar_id, &now, &e.message(lang)).await?;
            tracing::info!("Subscribed calendar {calendar_id} could not be refreshed: {e:?}");
            Some(e)
        }
    };
    tx.commit().await?;
    Ok(error)
}

/// Starts the background service that refreshes due subscriptions.
pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(CHECK_EVERY);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            ticker.tick().await;
            if let Err(e) = refresh_due(&state).await {
                tracing::warn!("Could not refresh subscribed calendars: {e:?}");
            }
        }
    });
}

async fn refresh_due(state: &AppState) -> AppResult<()> {
    let now = time::now();
    let due =
        db::subscriptions::due(&state.db, KIND, &time::to_db(now - REFRESH_EVERY), &time::to_db(now - RETRY_AFTER))
            .await?;
    for (id, lang) in due {
        refresh(state, &id, lang).await?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../test/subscriptions.rs"]
mod tests;
