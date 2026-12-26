//! Contacts linked to events through the REST API.

use serde_json::{Value, json};

use super::support::{TestApp, TestUser};

async fn id_of(app: &TestApp, user: &TestUser, path: &str, body: Value) -> String {
    let r = app.api(user, "POST", path, body).await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.json()["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn link_contacts_to_an_event() {
    let app = TestApp::start().await;
    let (anna, ben) = (app.user("anna@example.org").await, app.user("ben@example.org").await);
    let calendar = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let book = id_of(&app, &anna, "/addressbooks", json!({ "name": "Freunde" })).await;
    let carl = id_of(&app, &anna, "/contacts", json!({ "addressbook_id": book, "given_name": "Carl" })).await;
    let dora = id_of(&app, &anna, "/contacts", json!({ "addressbook_id": book, "given_name": "Dora" })).await;
    let other_book = id_of(&app, &ben, "/addressbooks", json!({ "name": "B" })).await;
    let foreign = id_of(&app, &ben, "/contacts", json!({ "addressbook_id": other_book, "given_name": "Eve" })).await;

    let event = |contacts: Option<Value>| {
        let mut e = json!({ "calendar_id": calendar, "title": "Lunch",
                            "start": "2027-03-01T12:00:00Z", "end": "2027-03-01T13:00:00Z" });
        if let Some(c) = contacts {
            e["contact_ids"] = c;
        }
        e
    };

    // Created without the field: no links
    let r = app.api(&anna, "POST", "/events", event(None)).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.json()["contact_ids"], json!([]));

    // Created with contacts: order kept, duplicates dropped
    let r = app.api(&anna, "POST", "/events", event(Some(json!([dora, carl, dora])))).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.json()["id"].as_str().unwrap().to_string();
    assert_eq!(r.json()["contact_ids"], json!([dora, carl]));

    // Without the field (older clients) the links stay; a list replaces them
    let r = app.api(&anna, "PUT", &format!("/events/{id}"), event(None)).await;
    assert_eq!(r.json()["contact_ids"], json!([dora, carl]));
    let r = app.api(&anna, "PUT", &format!("/events/{id}"), event(Some(json!([carl])))).await;
    assert_eq!(r.json()["contact_ids"], json!([carl]));

    // Someone else's or unknown contacts are rejected and change nothing
    for bad in [json!([foreign]), json!(["nobody"])] {
        let r = app.api(&anna, "PUT", &format!("/events/{id}"), event(Some(bad))).await;
        assert_eq!(r.status, 400, "{}", r.body);
    }
    let r = app.api(&anna, "POST", "/events", event(Some(json!([foreign])))).await;
    assert_eq!(r.status, 400, "{}", r.body);

    // All ways of reading the event carry the links
    let get = app.api(&anna, "GET", &format!("/events/{id}"), Value::Null).await.json();
    assert_eq!(get["contact_ids"], json!([carl]));
    let series = app.api(&anna, "GET", &format!("/calendars/{calendar}/events"), Value::Null).await.json();
    let linked = series.as_array().unwrap().iter().find(|e| e["id"] == id.as_str()).unwrap();
    assert_eq!(linked["contact_ids"], json!([carl]));
    let range = "start=2027-03-01T00:00:00Z&end=2027-03-02T00:00:00Z";
    let list = app.api(&anna, "GET", &format!("/events?{range}"), Value::Null).await.json();
    let occ = list.as_array().unwrap().iter().find(|o| o["event_id"] == id.as_str()).unwrap();
    assert_eq!(occ["contact_ids"], json!([carl]));

    // Deleting the contact removes the link
    assert_eq!(app.api(&anna, "DELETE", &format!("/contacts/{carl}"), Value::Null).await.status, 204);
    let get = app.api(&anna, "GET", &format!("/events/{id}"), Value::Null).await.json();
    assert_eq!(get["contact_ids"], json!([]));
}

#[tokio::test]
async fn create_with_client_id_is_idempotent() {
    let app = TestApp::start().await;
    let (anna, ben) = (app.user("anna@example.org").await, app.user("ben@example.org").await);
    let calendar = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let new_id = "3f1c2b9e-7a44-4c55-9b0d-1d2e3f4a5b6c";
    let body = json!({ "id": new_id, "calendar_id": calendar, "title": "Lunch",
                       "start": "2027-03-01T12:00:00Z", "end": "2027-03-01T13:00:00Z" });
    for _ in 0..2 {
        let r = app.api(&anna, "POST", "/events", body.clone()).await;
        assert_eq!(r.status, 201, "{}", r.body);
        assert_eq!(r.json()["id"], new_id);
    }
    let list =
        app.api(&anna, "GET", "/events?start=2027-02-01T00:00:00Z&end=2027-04-01T00:00:00Z", Value::Null).await.json();
    assert_eq!(list.as_array().unwrap().len(), 1);

    // Someone else's ID: generic conflict; invalid IDs are rejected
    let ben_calendar = id_of(&app, &ben, "/calendars", json!({ "name": "B" })).await;
    let mut theirs = body.clone();
    theirs["calendar_id"] = json!(ben_calendar);
    assert_eq!(app.api(&ben, "POST", "/events", theirs).await.status, 409);
    let mut bad = body;
    bad["id"] = json!("not-a-uuid");
    assert_eq!(app.api(&anna, "POST", "/events", bad).await.status, 400);
}

#[tokio::test]
async fn parallel_exdates_are_all_kept() {
    let app = TestApp::start().await;
    let anna = app.user("anna@example.org").await;
    let calendar = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let series = json!({ "calendar_id": calendar, "title": "Training", "rrule": "FREQ=WEEKLY",
                         "start": "2027-03-01T12:00:00Z", "end": "2027-03-01T13:00:00Z" });
    let id = id_of(&app, &anna, "/events", series).await;
    let path = format!("/events/{id}/exdates");
    let remove =
        |day: u32| app.api(&anna, "POST", &path, json!({ "occurrence_start": format!("2027-03-{day:02}T12:00:00Z") }));
    let (a, b, c) = tokio::join!(remove(8), remove(15), remove(22));
    for r in [a, b, c] {
        assert_eq!(r.status, 200, "{}", r.body);
    }
    let event = app.api(&anna, "GET", &format!("/events/{id}"), Value::Null).await.json();
    assert_eq!(event["exdates"].as_array().unwrap().len(), 3);
}

/// Years the database format can't hold would make every later read of the event fail – also in the reminder
/// service, which would then stop for all accounts.
#[tokio::test]
async fn years_that_cannot_be_stored_are_refused() {
    let app = TestApp::start().await;
    let anna = app.user("anna@example.org").await;
    let calendar = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let lists = app.api(&anna, "GET", "/task-lists", Value::Null).await.json();
    for (start, end, all_day) in [
        ("2027-03-01T12:00:00Z", "+12027-03-01T13:00:00Z", false),
        ("-0001-03-01T12:00:00Z", "2027-03-01T13:00:00Z", false),
        ("9999-12-31T00:00:00Z", "9999-12-31T00:00:00Z", true),
        ("+262142-12-31T00:00:00Z", "+262142-12-31T00:00:00Z", true),
    ] {
        let body = json!({ "calendar_id": calendar, "title": "x", "start": start, "end": end,
                           "all_day": all_day, "rrule": "FREQ=YEARLY" });
        let r = app.api(&anna, "POST", "/events", body).await;
        assert_eq!(r.status, 400, "{start} – {end}: {}", r.body);
    }
    let task = json!({ "list_id": lists[0]["id"], "title": "x", "due": "+12027-03-01T13:00:00Z" });
    assert_eq!(app.api(&anna, "POST", "/tasks", task).await.status, 400);
    let r = app.api(&anna, "GET", "/events?start=2027-02-01T00:00:00Z&end=2027-04-01T00:00:00Z", Value::Null).await;
    assert_eq!(r.status, 200, "{}", r.body);
}
