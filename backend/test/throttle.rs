use super::*;

#[test]
fn free_attempts_then_growing_delay() {
    let t = Throttle::default();
    let now = Instant::now();
    for _ in 0..FREE_ATTEMPTS {
        assert!(t.try_attempt_at("a@example.org", now).is_ok());
    }
    assert_eq!(t.try_attempt_at("a@example.org", now), Err(BASE_DELAY));
    assert!(t.try_attempt_at("a@example.org", now + BASE_DELAY).is_ok());

    // Each further failure doubles the waiting time …
    assert_eq!(t.try_attempt_at("a@example.org", now + BASE_DELAY), Err(BASE_DELAY * 2));
    // … up to the maximum
    let mut at = now + BASE_DELAY;
    for _ in 0..20 {
        at += MAX_DELAY;
        let _ = t.try_attempt_at("a@example.org", at);
    }
    assert_eq!(t.try_attempt_at("a@example.org", at), Err(MAX_DELAY));
}

#[test]
fn success_resets_and_addresses_are_separate() {
    let t = Throttle::default();
    let now = Instant::now();
    for _ in 0..FREE_ATTEMPTS {
        t.try_attempt_at("a@example.org", now).unwrap();
    }
    // Spelling doesn't matter, other addresses aren't affected
    assert!(t.try_attempt_at(" A@Example.org ", now).is_err());
    assert!(t.try_attempt_at("b@example.org", now).is_ok());
    t.success("a@example.org");
    assert!(t.try_attempt_at("a@example.org", now).is_ok());
}

#[test]
fn failures_are_forgotten() {
    let t = Throttle::default();
    let now = Instant::now();
    for _ in 0..FREE_ATTEMPTS {
        t.try_attempt_at("a@example.org", now).unwrap();
    }
    // Long after: counting starts again, no waiting time
    assert!(t.try_attempt_at("a@example.org", now + FORGET_AFTER).is_ok());
}

#[test]
fn attempts_beyond_the_free_ones_are_refused_without_a_success_in_between() {
    // What parallel requests do: all count before any of them is checked
    let t = Throttle::default();
    let allowed = (0..500).filter(|_| t.try_attempt("a@example.org").is_ok()).count();
    assert_eq!(allowed, FREE_ATTEMPTS as usize);
}

#[test]
fn minutes_round_up() {
    assert_eq!(minutes(Duration::from_secs(1)), 1);
    assert_eq!(minutes(Duration::from_secs(60)), 1);
    assert_eq!(minutes(Duration::from_secs(61)), 2);
}

#[test]
fn long_addresses_are_not_kept() {
    let t = Throttle::default();
    let _ = t.try_attempt(&"a".repeat(1_000_000));
    assert!(t.entries.lock().unwrap().keys().all(|k| size_of_val(k) == 32));
}
