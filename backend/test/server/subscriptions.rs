//! Subscribed calendars: the test server delivers the .ics file itself.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::support::TestApp;

fn ics(events: &[(&str, &str, &str)]) -> String {
    let mut out = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Feiertage\r\n");
    for (uid, title, day) in events {
        let _ =
            write!(out, "BEGIN:VEVENT\r\nUID:{uid}\r\nSUMMARY:{title}\r\nDTSTART;VALUE=DATE:{day}\r\nEND:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}

#[tokio::test]
async fn subscribe_refresh_and_failures() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    app.static_file("feed.ics", Some(&ics(&[("ny", "Neujahr", "20270101"), ("may", "Maifeiertag", "20270501")])));

    let r = app.api(&user, "POST", "/calendars", json!({ "name": "", "source_url": app.url("/missing.ics") })).await;
    assert_eq!(r.status, 400, "a wrong address is reported right away");
    let r = app.api(&user, "POST", "/calendars", json!({ "name": "", "source_url": app.url("/feed.ics") })).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let cal = r.json();
    assert_eq!((cal["name"].clone(), cal["kind"].clone()), (json!("Feiertage"), json!("subscription")));
    assert_eq!(cal["sync_error"], Value::Null);
    assert_eq!(cal["default_reminders"], json!([]));
    let id = cal["id"].as_str().unwrap();

    let events = app.api(&user, "GET", &format!("/calendars/{id}/events"), Value::Null).await.json();
    assert_eq!(events.as_array().unwrap().len(), 2);
    let new_year = events.as_array().unwrap().iter().find(|e| e["title"] == "Neujahr").unwrap().clone();
    let r = app.api(&user, "DELETE", &format!("/events/{}", new_year["id"].as_str().unwrap()), Value::Null).await;
    assert_eq!(r.status, 400, "subscribed events are read-only");

    // Refreshing keeps unchanged events (same ID), applies changes and removes what is gone from the file
    app.static_file("feed.ics", Some(&ics(&[("ny", "Neujahr", "20270101"), ("day3", "Tag der Einheit", "20271003")])));
    let r = app.api(&user, "POST", &format!("/calendars/{id}/refresh"), Value::Null).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["sync_error"], Value::Null);
    let events = app.api(&user, "GET", &format!("/calendars/{id}/events"), Value::Null).await.json();
    let titles: Vec<_> = events.as_array().unwrap().iter().map(|e| e["title"].as_str().unwrap().to_string()).collect();
    assert_eq!(titles, ["Neujahr", "Tag der Einheit"]);
    assert_eq!(events[0]["id"], new_year["id"]);

    // A failed refresh is no error of the request: it is recorded, and the events stay
    app.static_file("feed.ics", None);
    let r = app.api(&user, "POST", &format!("/calendars/{id}/refresh"), Value::Null).await;
    assert_eq!(r.status, 200);
    assert!(r.json()["sync_error"].is_string());
    let events = app.api(&user, "GET", &format!("/calendars/{id}/events"), Value::Null).await.json();
    assert_eq!(events.as_array().unwrap().len(), 2);
}
