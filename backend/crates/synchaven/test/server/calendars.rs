//! iCalendar import and export of a calendar through the REST API.

use serde_json::{json, Value};

use super::support::TestApp;

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nX-WR-CALNAME:Verein\r\n\
BEGIN:VTIMEZONE\r\nTZID:W. Europe Standard Time\r\nBEGIN:STANDARD\r\nDTSTART:16010101T030000\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n\
BEGIN:VEVENT\r\nUID:training@x\r\nSUMMARY:Training\\, Halle 2\r\nDTSTART;TZID=W. Europe Standard Time:20270104T190000\r\n\
DURATION:PT1H30M\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nEXDATE;TZID=W. Europe Standard Time:20270111T190000\r\n\
BEGIN:VALARM\r\nACTION:DISPLAY\r\nTRIGGER:-PT30M\r\nEND:VALARM\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:training@x\r\nRECURRENCE-ID;TZID=W. Europe Standard Time:20270118T190000\r\nSUMMARY:Training (verlegt)\r\n\
DTSTART;TZID=W. Europe Standard Time:20270119T190000\r\nDTEND;TZID=W. Europe Standard Time:20270119T203000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:fest@x\r\nSUMMARY:Sommerfest\r\nDTSTART;VALUE=DATE:20270703\r\nDESCRIPTION:Zeile 1\\nZeile 2\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weg@x\r\nSUMMARY:Abgesagt\r\nSTATUS:CANCELLED\r\nDTSTART:20270801T100000Z\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

#[tokio::test]
async fn import_and_export_icalendar() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let r = app.api(&user, "POST", "/calendars", json!({ "name": "Verein" })).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let id = r.json()["id"].as_str().unwrap().to_string();

    assert_eq!(app.api_raw(&user, "POST", &format!("/calendars/{id}/import"), "kein Kalender").await.status, 400);
    let r = app.api_raw(&user, "POST", &format!("/calendars/{id}/import?timezone=Europe/Berlin"), ICS).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json(), json!({ "imported": 3, "skipped": [] }));

    let events = app.api(&user, "GET", &format!("/calendars/{id}/events"), Value::Null).await.json();
    let by_title = |t: &str| events.as_array().unwrap().iter().find(|e| e["title"] == t).unwrap().clone();
    let training = by_title("Training, Halle 2");
    assert_eq!(training["start"], "2027-01-04T18:00:00Z");
    assert_eq!(training["end"], "2027-01-04T19:30:00Z");
    assert_eq!(training["timezone"], "Europe/Berlin");
    assert_eq!(training["rrule"], "FREQ=WEEKLY;COUNT=4");
    assert_eq!(training["reminders"], json!([30]));
    assert_eq!(training["exdates"], json!(["2027-01-11T18:00:00Z", "2027-01-18T18:00:00Z"]), "the moved one too");
    assert_eq!(by_title("Training (verlegt)")["start"], "2027-01-19T18:00:00Z");
    let fest = by_title("Sommerfest");
    assert_eq!((fest["all_day"].clone(), fest["end"].clone()), (json!(true), json!("2027-07-04T00:00:00Z")));
    assert_eq!(fest["description"], "Zeile 1\nZeile 2");
    assert_eq!(events.as_array().unwrap().len(), 3, "cancelled events are skipped");

    // Importing again updates instead of duplicating
    let r = app.api_raw(&user, "POST", &format!("/calendars/{id}/import"), ICS).await;
    assert_eq!(r.json()["imported"], 3);
    let again = app.api(&user, "GET", &format!("/calendars/{id}/events"), Value::Null).await.json();
    assert_eq!(again.as_array().unwrap().len(), 3);

    let r = app.api(&user, "GET", &format!("/calendars/{id}/export"), Value::Null).await;
    assert_eq!(r.header("content-type"), Some("text/calendar; charset=utf-8"));
    assert_eq!(r.header("content-disposition"), Some("attachment; filename=\"Verein.ics\""));
    for line in [
        "X-WR-CALNAME:Verein\r\n",
        "UID:training@x\r\n",
        "DTSTART;TZID=Europe/Berlin:20270104T190000\r\n",
        "SUMMARY:Training\\, Halle 2\r\n",
        "RRULE:FREQ=WEEKLY;COUNT=4\r\n",
        "EXDATE;TZID=Europe/Berlin:20270111T190000\r\n",
        "TRIGGER:-PT30M\r\n",
        "DTSTART;VALUE=DATE:20270703\r\n",
        "DESCRIPTION:Zeile 1\\nZeile 2\r\n",
    ] {
        assert!(r.body.contains(line), "{line:?} missing:\n{}", r.body);
    }

    // The exported file can be imported again elsewhere with the same result
    let r = app.api(&user, "POST", "/calendars", json!({ "name": "Kopie" })).await;
    let copy = r.json()["id"].as_str().unwrap().to_string();
    let r = app.api_raw(&user, "POST", &format!("/calendars/{copy}/import"), &r.body.clone()).await;
    assert_eq!(r.status, 400, "a JSON body is no calendar");
    let export = app.api(&user, "GET", &format!("/calendars/{id}/export"), Value::Null).await.body;
    assert_eq!(app.api_raw(&user, "POST", &format!("/calendars/{copy}/import"), &export).await.json()["imported"], 3);
}
