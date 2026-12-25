//! `ETag`s of the list endpoints.

use serde_json::{Value, json};

use super::support::{Reply, TestApp, TestUser};

async fn get(app: &TestApp, user: &TestUser, path: &str, etag: &str) -> Reply {
    let auth = format!("Bearer {}", user.token);
    app.send("GET", &format!("/api{path}"), &[("authorization", &auth), ("if-none-match", etag)], "").await
}

#[tokio::test]
async fn unchanged_lists_are_not_sent_again() {
    let app = TestApp::start().await;
    let (anna, ben) = (app.user("anna@example.org").await, app.user("ben@example.org").await);
    let paths = [
        "/addressbooks",
        "/contacts",
        "/events?start=2027-01-01T00:00:00Z&end=2027-02-01T00:00:00Z",
        "/task-lists",
        "/tasks",
    ];
    // The first calls may create default objects, which counts as a change
    for path in paths {
        get(&app, &anna, path, "").await;
    }
    let mut etags = Vec::new();
    for path in paths {
        let r = get(&app, &anna, path, "").await;
        assert_eq!(r.status, 200, "{path}: {}", r.body);
        assert_eq!(r.header("cache-control"), Some("private, no-cache"), "{path}");
        let etag = r.header("etag").unwrap().to_string();
        assert!(etag.starts_with("W/\""), "{etag}");
        let r = get(&app, &anna, path, &etag).await;
        assert_eq!((r.status.as_u16(), r.body.as_str()), (304, ""), "{path}");
        assert_eq!(r.header("etag"), Some(etag.as_str()));
        // Someone else's tag doesn't match, and no sign-in means no answer
        assert_eq!(get(&app, &ben, path, &etag).await.status, 200, "{path}");
        let r = app.send("GET", &format!("/api{path}"), &[("if-none-match", &etag)], "").await;
        assert_eq!(r.status, 401, "{path}");
        etags.push(etag);
    }

    app.api(&anna, "POST", "/calendars", json!({ "name": "Privat" })).await;
    for (path, etag) in paths.iter().zip(&etags) {
        assert_eq!(get(&app, &anna, path, etag).await.status, 200, "{path}");
    }

    // A disabled account gets no 304 either
    let etag = get(&app, &anna, "/tasks", "").await.header("etag").unwrap().to_string();
    sqlx::query("UPDATE users SET disabled = 1 WHERE id = ?")
        .bind(&anna.id)
        .execute(app.state.db.pool())
        .await
        .unwrap();
    assert_eq!(get(&app, &anna, "/tasks", &etag).await.status, 401);

    // Errors and single objects carry no tag
    let r = app.api(&ben, "GET", "/events?start=2027-02-01T00:00:00Z&end=2027-01-01T00:00:00Z", Value::Null).await;
    assert_eq!((r.status.as_u16(), r.header("etag")), (400, None));
}
