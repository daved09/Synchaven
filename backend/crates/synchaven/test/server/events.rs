//! Contacts linked to events through the REST API.

use serde_json::{json, Value};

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
    let cal = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let book = id_of(&app, &anna, "/addressbooks", json!({ "name": "Freunde" })).await;
    let carl = id_of(&app, &anna, "/contacts", json!({ "addressbook_id": book, "given_name": "Carl" })).await;
    let dora = id_of(&app, &anna, "/contacts", json!({ "addressbook_id": book, "given_name": "Dora" })).await;
    let other_book = id_of(&app, &ben, "/addressbooks", json!({ "name": "B" })).await;
    let foreign = id_of(&app, &ben, "/contacts", json!({ "addressbook_id": other_book, "given_name": "Eve" })).await;

    let event = |contacts: Option<Value>| {
        let mut e = json!({ "calendar_id": cal, "title": "Lunch",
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
    let series = app.api(&anna, "GET", &format!("/calendars/{cal}/events"), Value::Null).await.json();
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
async fn series_occurrences_and_exdates() {
    let app = TestApp::start().await;
    let anna = app.user("anna@example.org").await;
    let cal = id_of(&app, &anna, "/calendars", json!({ "name": "Privat" })).await;
    let series = id_of(
        &app,
        &anna,
        "/events",
        json!({ "calendar_id": cal, "title": "Yoga", "start": "2027-03-01T18:00:00Z",
                "end": "2027-03-01T19:00:00Z", "rrule": "FREQ=DAILY;COUNT=3" }),
    )
    .await;
    let single = id_of(
        &app,
        &anna,
        "/events",
        json!({ "calendar_id": cal, "title": "Arzt", "start": "2027-03-02T08:00:00Z",
                "end": "2027-03-02T09:00:00Z" }),
    )
    .await;
    let list = || async {
        let r = app.api(&anna, "GET", "/events?start=2027-03-01T00:00:00Z&end=2027-03-05T00:00:00Z", Value::Null).await;
        assert_eq!(r.status, 200, "{}", r.body);
        r.json().as_array().unwrap().clone()
    };

    // Series expanded with ids `<event>_<timestamp>`, sorted by start, single events keep their id
    let all = list().await;
    let ids: Vec<&str> = all.iter().map(|o| o["id"].as_str().unwrap()).collect();
    let occ = |ts: i64| format!("{series}_{ts}");
    assert_eq!(ids, [occ(1_803_924_000), single.clone(), occ(1_804_010_400), occ(1_804_096_800)]);
    assert_eq!(all[0]["recurring"], json!(true));
    assert_eq!(all[0]["event_id"], json!(series));
    assert_eq!(all[0]["end"], json!("2027-03-01T19:00:00Z"));
    assert_eq!(all[1]["recurring"], json!(false));

    // Excluding an occurrence (twice: no duplicate), sorted
    for at in ["2027-03-03T18:00:00Z", "2027-03-02T18:00:00Z", "2027-03-02T18:00:00Z"] {
        let r = app.api(&anna, "POST", &format!("/events/{series}/exdates"), json!({ "occurrence_start": at })).await;
        assert_eq!(r.status, 200, "{}", r.body);
    }
    let ev = app.api(&anna, "GET", &format!("/events/{series}"), Value::Null).await.json();
    assert_eq!(ev["exdates"], json!(["2027-03-02T18:00:00Z", "2027-03-03T18:00:00Z"]));
    assert_eq!(list().await.len(), 2);

    // Only for series
    let r = app
        .api(&anna, "POST", &format!("/events/{single}/exdates"), json!({ "occurrence_start": "2027-03-02T08:00:00Z" }))
        .await;
    assert_eq!(r.status, 400, "{}", r.body);
}
