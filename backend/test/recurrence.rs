use super::*;
use chrono::TimeZone;

fn event(start: DateTime<Utc>, end: DateTime<Utc>, tz: &str, rrule: &str) -> Event {
    Event {
        id: "e".into(),
        calendar_id: "c".into(),
        uid: "u".into(),
        title: "t".into(),
        description: String::new(),
        location: String::new(),
        start,
        end,
        all_day: false,
        timezone: tz.into(),
        rrule: Some(rrule.into()),
        exdates: vec![],
        reminders: None,
        contact_id: None,
        contact_ids: vec![],
        read_only: false,
        created_at: start,
        updated_at: start,
    }
}

#[test]
fn weekly_keeps_local_time_across_dst() {
    // 09:00 Berlin (winter time = 08:00 UTC), weekly into the summer
    let start = Utc.with_ymd_and_hms(2026, 3, 16, 8, 0, 0).unwrap();
    let ev = event(start, start + Duration::hours(1), "Europe/Berlin", "FREQ=WEEKLY;COUNT=4");
    let occ = occurrences(&ev, start, start + Duration::days(30));
    assert_eq!(occ.len(), 4);
    // After the change on March 29, 09:00 Berlin is 07:00 UTC
    assert_eq!(occ[2], Utc.with_ymd_and_hms(2026, 3, 30, 7, 0, 0).unwrap());
}

#[test]
fn exdates_and_range() {
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).unwrap();
    let mut ev = event(start, start + Duration::hours(2), "UTC", "FREQ=DAILY");
    ev.exdates = vec![Utc.with_ymd_and_hms(2026, 1, 3, 10, 0, 0).unwrap()];
    let from = Utc.with_ymd_and_hms(2026, 1, 2, 11, 0, 0).unwrap();
    let to = Utc.with_ymd_and_hms(2026, 1, 5, 0, 0, 0).unwrap();
    let occ = occurrences(&ev, from, to);
    // Jan 2 (still running until 12:00), Jan 3 excluded, Jan 4
    assert_eq!(
        occ,
        vec![Utc.with_ymd_and_hms(2026, 1, 2, 10, 0, 0).unwrap(), Utc.with_ymd_and_hms(2026, 1, 4, 10, 0, 0).unwrap(),]
    );
}

#[test]
fn until_date_is_normalized() {
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 8, 0, 0).unwrap();
    let r = normalize("rrule:freq=daily;until=20260105", start, chrono_tz::Europe::Berlin, false).unwrap();
    assert_eq!(r, "FREQ=DAILY;UNTIL=20260105T225959Z");
    let err = normalize("FREQ=SOMETIMES", start, chrono_tz::UTC, false).unwrap_err();
    assert!(matches!(err, RecurrenceError::Invalid(_)));
    assert!(err.to_string().starts_with("Invalid recurrence rule: "), "{err}");
    assert!(matches!(normalize(" ; ", start, chrono_tz::UTC, false), Err(RecurrenceError::Empty)));
}

fn utc(y: i32, m: u32, d: u32, h: u32, min: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, m, d, h, min, 0).unwrap()
}

#[test]
fn task_done_early_moves_one_step() {
    let due = utc(2026, 12, 1, 0, 0);
    let (next, rule) =
        next_task_due("FREQ=MONTHLY;BYMONTHDAY=1", due, chrono_tz::UTC, true, utc(2026, 11, 28, 10, 0)).unwrap();
    assert_eq!(next, utc(2027, 1, 1, 0, 0));
    assert_eq!(rule, "FREQ=MONTHLY;BYMONTHDAY=1");
}

#[test]
fn overdue_all_day_task_jumps_past_today() {
    // Daily, due four days ago: next is tomorrow, not today or a day in the past
    let due = utc(2026, 11, 25, 0, 0);
    let now = utc(2026, 11, 29, 10, 0);
    let (next, _) = next_task_due("FREQ=DAILY", due, chrono_tz::UTC, true, now).unwrap();
    assert_eq!(next, utc(2026, 11, 30, 0, 0));
    // Weekly on Mondays, done on Wednesday: next Monday
    let (next, _) =
        next_task_due("FREQ=WEEKLY;BYDAY=MO", utc(2026, 11, 23, 0, 0), chrono_tz::UTC, true, utc(2026, 11, 25, 9, 0))
            .unwrap();
    assert_eq!(next, utc(2026, 11, 30, 0, 0));
}

#[test]
fn all_day_today_follows_the_time_zone() {
    // 00:30 in Berlin on Nov 30 is still Nov 29 in UTC – "today" is Nov 30 there, so the next date is Dec 1
    let tz: chrono_tz::Tz = "Europe/Berlin".parse().unwrap();
    let (next, _) = next_task_due("FREQ=DAILY", utc(2026, 11, 29, 0, 0), tz, true, utc(2026, 11, 29, 23, 30)).unwrap();
    assert_eq!(next, utc(2026, 12, 1, 0, 0));
}

#[test]
fn timed_task_keeps_local_time_and_next_is_after_now() {
    let tz: chrono_tz::Tz = "Europe/Berlin".parse().unwrap();
    // Daily 08:00 Berlin, due yesterday, done today at 07:00 Berlin: today's 08:00 is still ahead
    let due = utc(2026, 11, 28, 7, 0);
    let (next, _) = next_task_due("FREQ=DAILY", due, tz, false, utc(2026, 11, 29, 6, 0)).unwrap();
    assert_eq!(next, utc(2026, 11, 29, 7, 0));
    // Across the change to summer time, 08:00 Berlin stays 08:00 (06:00 UTC)
    let (next, _) = next_task_due("FREQ=WEEKLY", utc(2027, 3, 22, 7, 0), tz, false, utc(2027, 3, 20, 0, 0)).unwrap();
    assert_eq!(next, utc(2027, 3, 29, 6, 0));
}

#[test]
fn count_is_reduced_and_series_ends() {
    let due = utc(2026, 11, 2, 0, 0);
    // Weekly, 3 times; done late on Nov 12 skips the occurrence on Nov 9: one left
    let (next, rule) =
        next_task_due("FREQ=WEEKLY;COUNT=3", due, chrono_tz::UTC, true, utc(2026, 11, 12, 0, 0)).unwrap();
    assert_eq!(next, utc(2026, 11, 16, 0, 0));
    assert_eq!(rule, "FREQ=WEEKLY;COUNT=1");
    assert!(next_task_due(&rule, next, chrono_tz::UTC, true, utc(2026, 11, 16, 9, 0)).is_none());
    // UNTIL: no occurrence left
    assert!(
        next_task_due(
            "FREQ=DAILY;UNTIL=20261130T235959Z",
            utc(2026, 11, 30, 0, 0),
            chrono_tz::UTC,
            true,
            utc(2026, 11, 30, 8, 0)
        )
        .is_none()
    );
    assert!(next_task_due("FREQ=NEVER", due, chrono_tz::UTC, true, due).is_none());
}

/// Rules with billions of occurrences before the range, or (almost) none at all, must not keep the server busy.
#[test]
fn hostile_rules_are_given_up_quickly() {
    let start = Utc.with_ymd_and_hms(1900, 1, 1, 0, 0, 0).unwrap();
    let from = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    let begun = std::time::Instant::now();
    for rule in
        ["FREQ=SECONDLY", "FREQ=SECONDLY;BYMONTH=2;BYMONTHDAY=30", "FREQ=SECONDLY;BYHOUR=0;BYMINUTE=0;BYSECOND=0"]
    {
        let ev = event(start, start + Duration::hours(1), "UTC", rule);
        assert!(occurrences(&ev, from, from + Duration::days(1)).is_empty(), "{rule}");
        assert!(next_task_due(rule, start, chrono_tz::UTC, false, from).is_none(), "{rule}");
    }
    assert!(begun.elapsed() < std::time::Duration::from_secs(10), "{:?}", begun.elapsed());
}

#[test]
fn until_beyond_every_calendar_does_not_panic() {
    let start = Utc.with_ymd_and_hms(2026, 1, 1, 0, 0, 0).unwrap();
    for until in ["+2621421231", "+2621421231T235959", "+2621421231T235959Z"] {
        for all_day in [true, false] {
            let _ = normalize(&format!("FREQ=DAILY;UNTIL={until}"), start, chrono_tz::America::New_York, all_day);
        }
    }
}
