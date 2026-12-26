//! Slows down password guessing for sign-ins (web UI, app and CardDAV).
//!
//! Attempts are counted per email address (before the password is checked, so parallel requests can't slip through;
//! a correct password takes the attempt back) – unknown addresses as well, so a refusal doesn't reveal whether
//! an account exists. The first [`FREE_ATTEMPTS`] attempts cost nothing; after that each attempt has to wait, starting
//! at [`BASE_DELAY`] and doubling up to [`MAX_DELAY`]. A correct password resets the count.
//!
//! Counting per account rather than per IP address works behind a reverse proxy (all requests then come from the
//! proxy). The price is that someone can slow down another person's sign-ins – but only new ones: sessions,
//! app passwords and CardDAV sign-ins confirmed recently (see `dav::AuthCache`) are not affected.
//!
//! Asking for the password again within a session (`accounts::require_password`) is counted the same way, but under
//! the account's ID: guessing with a stolen session doesn't block the owner's sign-in, and the other way round.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use sha2::{Digest, Sha256};

/// Failed attempts without any waiting time
pub const FREE_ATTEMPTS: u32 = 5;
/// Waiting time after the first attempt beyond [`FREE_ATTEMPTS`]
pub const BASE_DELAY: Duration = Duration::from_secs(30);
/// Longest waiting time between two attempts
pub const MAX_DELAY: Duration = Duration::from_secs(15 * 60);
/// Failures are forgotten after this long without a new attempt
const FORGET_AFTER: Duration = Duration::from_secs(60 * 60);
/// Above this many entries, forgotten ones are removed
const PRUNE_ABOVE: usize = 10_000;

struct Entry {
    failures: u32,
    last: Instant,
}

impl Entry {
    /// Waiting time after the last failure
    fn delay(&self) -> Duration {
        if self.failures < FREE_ATTEMPTS {
            return Duration::ZERO;
        }
        let doublings = (self.failures - FREE_ATTEMPTS).min(16);
        BASE_DELAY.saturating_mul(1 << doublings).min(MAX_DELAY)
    }
}

#[derive(Default)]
pub struct Throttle {
    entries: Mutex<HashMap<[u8; 32], Entry>>,
}

/// Key of an email address: the same for every spelling the sign-in accepts. A hash, so that megabytes sent as an
/// "email address" don't stay in memory.
fn key(email: &str) -> [u8; 32] {
    Sha256::digest(email.trim().to_lowercase().as_bytes()).into()
}

impl Throttle {
    /// `Err(remaining)` if the next attempt for `email` has to wait. Otherwise the attempt is counted as a failure
    /// right away – before the slow password check, so parallel requests can't all pass the check first – and
    /// [`Throttle::success`] takes it back when the password was correct.
    pub fn try_attempt(&self, email: &str) -> Result<(), Duration> {
        self.try_attempt_at(email, Instant::now())
    }

    fn try_attempt_at(&self, email: &str, now: Instant) -> Result<(), Duration> {
        let mut map = self.entries.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if map.len() > PRUNE_ABOVE {
            map.retain(|_, e| now.saturating_duration_since(e.last) < FORGET_AFTER);
        }
        let entry = map.entry(key(email)).or_insert(Entry { failures: 0, last: now });
        if now.saturating_duration_since(entry.last) >= FORGET_AFTER {
            entry.failures = 0;
        }
        let ready = entry.last + entry.delay();
        if now < ready {
            return Err(ready - now);
        }
        entry.failures = entry.failures.saturating_add(1);
        entry.last = now;
        Ok(())
    }

    /// A correct password: the count starts again.
    pub fn success(&self, email: &str) {
        self.entries.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&key(email));
    }
}

/// Whole minutes of a waiting time, rounded up (for messages)
pub fn minutes(wait: Duration) -> u64 {
    wait.as_secs().div_ceil(60).max(1)
}

#[cfg(test)]
#[path = "../test/throttle.rs"]
mod tests;
