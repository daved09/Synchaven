//! The admin page: access, account changes and their consequences, and a backup round trip.

use serde_json::{Value, json};

use super::support::{TestApp, TestUser};

async fn admin(app: &TestApp) -> TestUser {
    let user = app.user("admin@example.org").await;
    sqlx::query("UPDATE users SET is_admin = 1 WHERE id = ?")
        .bind(&user.id)
        .execute(app.state.db.pool())
        .await
        .unwrap();
    user
}

#[tokio::test]
async fn only_administrators_get_in() {
    let app = TestApp::start().await;
    let boss = admin(&app).await;
    let user = app.user("anna@example.org").await;
    let r = app.api(&user, "GET", "/admin/users", Value::Null).await;
    assert_eq!(r.status, 403);
    assert_eq!(r.json()["error"], "forbidden");

    let users = app.api(&boss, "GET", "/admin/users", Value::Null).await.json();
    assert_eq!(users.as_array().unwrap().len(), 2);
    assert_eq!(users[0]["email"], "admin@example.org");
    let overview = app.api(&boss, "GET", "/admin/overview", Value::Null).await.json();
    assert_eq!(overview["counts"]["users"], 2);
    let settings = app.api(&boss, "PUT", "/admin/settings", json!({ "token_ttl_days": 0 })).await;
    assert_eq!(settings.status, 400);
    let settings = app.api(&boss, "PUT", "/admin/settings", json!({ "allow_registration": true })).await.json();
    assert_eq!(settings["allow_registration"], true);
    assert_eq!(settings["defaults"]["allow_registration"], false);
}

#[tokio::test]
async fn account_changes_and_their_consequences() {
    let app = TestApp::start().await;
    let boss = admin(&app).await;
    let user = app.user("anna@example.org").await;
    let other = app.user("ben@example.org").await;
    let path = |u: &TestUser| format!("/admin/users/{}", u.id);

    // Administrators cannot lock themselves out
    assert_eq!(app.api(&boss, "PUT", &path(&boss), json!({ "is_admin": false })).await.status, 400);
    assert_eq!(app.api(&boss, "PUT", &path(&boss), json!({ "disabled": true })).await.status, 400);
    assert_eq!(app.api(&boss, "DELETE", &path(&boss), Value::Null).await.status, 400);
    assert_eq!(app.api(&boss, "POST", &format!("{}/logout", path(&boss)), Value::Null).await.status, 400);

    assert_eq!(app.api(&boss, "PUT", &path(&user), json!({ "name": " " })).await.status, 400);
    assert_eq!(app.api(&boss, "PUT", &path(&user), json!({ "email": "BEN@example.org" })).await.status, 409);
    assert_eq!(app.api(&boss, "PUT", &path(&user), json!({ "password": "short" })).await.status, 400);
    assert_eq!(app.api(&boss, "PUT", "/admin/users/missing", json!({})).await.status, 404);

    // A new password ends the sessions and app passwords of the account
    let r = app.api(&boss, "PUT", &path(&user), json!({ "password": "a-new-password", "name": "Anna B." })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["name"], "Anna B.");
    assert_eq!(app.api(&user, "GET", "/auth/me", Value::Null).await.status, 401);
    assert_eq!(app.dav(&user, "PROPFIND", "/dav/", &[], "").await.status, 401);
    assert_eq!(
        app.api(&boss, "GET", "/auth/me", Value::Null).await.status,
        200,
        "the administrator's own session stays"
    );

    // Signing out everywhere ends the sessions, but not the app passwords
    assert_eq!(app.api(&boss, "POST", &format!("{}/logout", path(&other)), Value::Null).await.status, 200);
    assert_eq!(app.api(&other, "GET", "/auth/me", Value::Null).await.status, 401);
    assert_eq!(app.dav(&other, "PROPFIND", "/dav/", &[("depth", "0")], "").await.status, 207);

    // Disabled accounts cannot sync either
    let r = app.api(&boss, "PUT", &path(&other), json!({ "disabled": true })).await;
    assert_eq!(r.json()["disabled"], true);
    assert_eq!(app.dav(&other, "PROPFIND", "/dav/", &[], "").await.status, 401);

    assert_eq!(app.api(&boss, "DELETE", &path(&other), Value::Null).await.status, 204);
    assert_eq!(app.api(&boss, "DELETE", &path(&other), Value::Null).await.status, 404);
}

#[tokio::test]
async fn export_needs_the_password() {
    let app = TestApp::start().await;
    let boss = admin(&app).await;
    let r = app.api(&boss, "POST", "/admin/export", json!({ "current_password": "wrong" })).await;
    assert_eq!(r.status, 401);
}

/// An export loaded into a fresh server gives the same data; birthday events are generated again.
#[tokio::test]
async fn backup_round_trip() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let books = app.api(&user, "GET", "/addressbooks", Value::Null).await.json();
    let book = books[0]["id"].as_str().unwrap();
    let r = app
        .api(
            &user,
            "POST",
            "/contacts",
            json!({ "addressbook_id": book, "given_name": "Ben", "birthday": "1990-05-01" }),
        )
        .await;
    assert_eq!(r.status, 201);
    let lists = app.api(&user, "GET", "/task-lists", Value::Null).await.json();
    let r = app.api(&user, "POST", "/tasks", json!({ "list_id": lists[0]["id"], "title": "Packen" })).await;
    assert_eq!(r.status, 201);

    let (export, summary) = crate::backup::export_db(&app.state.db, Some(&app.state.secrets)).await.unwrap();
    assert!(summary.iter().any(|s| s == "contacts: 1"), "{summary:?}");
    let json = serde_json::to_vec(&export).unwrap();

    let fresh = TestApp::start().await;
    let other = fresh.user("someone@example.org").await;
    let parsed = crate::backup::parse(&json).unwrap();
    let err = crate::backup::import_db(&fresh.state.db, &parsed, false).await.unwrap_err();
    assert!(matches!(err, crate::backup::ImportError::NotEmpty(_)));
    let report = crate::backup::import_db(&fresh.state.db, &parsed, true).await.unwrap();
    assert!(report.summary.iter().any(|s| s == "tasks: 1"), "{:?}", report.summary);

    for sql in [
        "SELECT COUNT(*) FROM users",
        "SELECT COUNT(*) FROM contacts",
        "SELECT COUNT(*) FROM tasks",
        "SELECT COUNT(*) FROM events WHERE contact_id IS NOT NULL",
        "SELECT COUNT(*) FROM app_passwords",
    ] {
        let before: i64 = sqlx::query_scalar(sql).fetch_one(app.state.db.pool()).await.unwrap();
        let after: i64 = sqlx::query_scalar(sql).fetch_one(fresh.state.db.pool()).await.unwrap();
        assert_eq!(before, after, "{sql}");
    }
    let gone: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = ?")
        .bind(&other.id)
        .fetch_one(fresh.state.db.pool())
        .await
        .unwrap();
    assert_eq!(gone, 0, "--replace removes the existing data");

    // Restoring an older export never rewinds the change counter (it is part of the ETags)
    let rev = || async {
        sqlx::query_scalar::<_, i64>("SELECT data_rev FROM users WHERE id = ?")
            .bind(&user.id)
            .fetch_one(app.state.db.pool())
            .await
            .unwrap()
    };
    let r = app.api(&user, "POST", "/tasks", json!({ "list_id": lists[0]["id"], "title": "Later" })).await;
    assert_eq!(r.status, 201);
    let before = rev().await;
    crate::backup::import_db(&app.state.db, &parsed, true).await.unwrap();
    assert!(rev().await > before);

    assert!(matches!(crate::backup::parse(b"{}"), Err(crate::backup::ImportError::Invalid(_))));
}

/// Taking over the administrator's account needs its password, not only a (stolen) session.
#[tokio::test]
async fn own_sign_in_cannot_be_changed_in_the_admin_page() {
    let app = TestApp::start().await;
    let boss = admin(&app).await;
    let path = format!("/admin/users/{}", boss.id);
    for change in
        [json!({ "password": "a-new-password" }), json!({ "email": "x@example.org" }), json!({ "reset_totp": true })]
    {
        assert_eq!(app.api(&boss, "PUT", &path, change.clone()).await.status, 400, "{change}");
    }
    // The dialog sends the unchanged address along with a new name
    let r = app.api(&boss, "PUT", &path, json!({ "name": "Boss", "email": "admin@example.org" })).await;
    assert_eq!(r.status, 200, "{}", r.body);
}

/// The import accepts 512 MiB: other accounts are refused before the body is read.
#[tokio::test]
async fn import_refuses_others_before_reading_the_body() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let host = app.url("").replace("http://", "");
    let mut stream = tokio::net::TcpStream::connect(&host).await.unwrap();
    let head = format!(
        "POST /api/admin/import HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {}\r\nContent-Length: 500000000\r\n\r\n",
        user.token
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    // The announced body is never sent
    let mut buf = [0u8; 12];
    tokio::time::timeout(std::time::Duration::from_secs(5), stream.read_exact(&mut buf)).await.unwrap().unwrap();
    assert_eq!(&buf, b"HTTP/1.1 403");
}
