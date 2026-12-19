//! The OpenAPI description at `/api/openapi.json`: public, complete for the documented routes and in line with what
//! the routes really return.

use serde_json::{Value, json};

use super::support::TestApp;

async fn spec(app: &TestApp) -> Value {
    let r = app.send("GET", "/api/openapi.json", &[], "").await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.json()
}

#[tokio::test]
async fn is_served_without_sign_in() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    assert!(spec["openapi"].as_str().unwrap().starts_with("3."));
    assert_eq!(spec["info"]["version"], env!("SYNCHAVEN_VERSION"));
    assert_eq!(spec["servers"][0]["url"], "/api");
    assert_eq!(spec["components"]["securitySchemes"]["bearer"]["scheme"], "bearer");
}

#[tokio::test]
async fn describes_every_documented_route() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let expected = [
        ("/changes", &["get"][..]),
        ("/auth/me", &["get", "put"]),
        ("/auth/refresh", &["post"]),
        ("/auth/totp", &["get"]),
        ("/auth/totp/setup", &["post"]),
        ("/auth/totp/enable", &["post"]),
        ("/auth/totp/disable", &["post"]),
        ("/auth/totp/recovery-codes", &["post"]),
        ("/auth/app-passwords", &["get", "post"]),
        ("/auth/app-passwords/{id}", &["delete"]),
        ("/calendars", &["get", "post"]),
        ("/calendars/{id}", &["get", "put", "delete"]),
        ("/calendars/{id}/refresh", &["post"]),
        ("/calendars/{id}/events", &["get"]),
        ("/calendars/{id}/export", &["get"]),
        ("/calendars/{id}/import", &["post"]),
        ("/events", &["get", "post"]),
        ("/events/{id}", &["get", "put", "delete"]),
        ("/events/{id}/exdates", &["post"]),
        ("/addressbooks", &["get", "post"]),
        ("/addressbooks/{id}", &["put", "delete"]),
        ("/addressbooks/{id}/export", &["get"]),
        ("/addressbooks/{id}/import", &["post"]),
        ("/contacts", &["get", "post"]),
        ("/contacts/{id}", &["get", "put", "delete"]),
        ("/contact-categories/rename", &["post"]),
        ("/contact-categories/delete", &["post"]),
        ("/task-lists", &["get", "post"]),
        ("/task-lists/{id}", &["put", "delete"]),
        ("/task-lists/{id}/position", &["put"]),
        ("/task-lists/{id}/clear-completed", &["post"]),
        ("/tasks", &["get", "post"]),
        ("/tasks/{id}", &["get", "put", "delete"]),
        ("/tasks/{id}/completed", &["put"]),
        ("/tasks/{id}/position", &["put"]),
        ("/push/subscriptions", &["post", "delete"]),
        ("/push/test", &["post"]),
        ("/admin/overview", &["get"]),
        ("/admin/settings", &["get", "put"]),
        ("/admin/logs", &["get", "delete"]),
        ("/admin/users", &["get", "post"]),
        ("/admin/users/{id}", &["put", "delete"]),
        ("/admin/users/{id}/logout", &["post"]),
        ("/admin/export", &["post"]),
        ("/admin/import", &["post"]),
    ];
    for (path, methods) in expected {
        for method in methods {
            let op = &spec["paths"][path][method];
            assert!(op.is_object(), "{method} {path} is missing");
            assert_eq!(op["security"][0]["bearer"], json!([]), "{method} {path} needs a token");
        }
    }
    let public = [("/info", "get"), ("/auth/register", "post"), ("/auth/login", "post"), ("/push/public-key", "get")];
    for (path, method) in public {
        let op = &spec["paths"][path][method];
        assert!(op.is_object(), "{method} {path} is missing");
        assert!(op.get("security").is_none(), "{method} {path} is public");
    }
}

#[tokio::test]
async fn operation_ids_are_unique() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let mut ids: Vec<&str> = spec["paths"]
        .as_object()
        .unwrap()
        .values()
        .flat_map(|ops| ops.as_object().unwrap().values().map(|op| op["operationId"].as_str().unwrap()))
        .collect();
    let count = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), count, "operationIds must be unique");
}

/// Collects the properties of a schema, following `$ref` and `allOf` (flattened structs). A property counts as
/// always present if it is required or has a default: the generated client types treat both as present.
fn collect<'a>(spec: &'a Value, schema: &'a Value, properties: &mut Vec<&'a str>, present: &mut Vec<&'a str>) {
    if let Some(reference) = schema["$ref"].as_str() {
        let name = reference.trim_start_matches("#/components/schemas/");
        return collect(spec, &spec["components"]["schemas"][name], properties, present);
    }
    for part in schema["allOf"].as_array().into_iter().flatten() {
        collect(spec, part, properties, present);
    }
    for (key, property) in schema["properties"].as_object().into_iter().flatten() {
        properties.push(key);
        if property.get("default").is_some() {
            present.push(key);
        }
    }
    present.extend(schema["required"].as_array().into_iter().flatten().map(|k| k.as_str().unwrap()));
}

/// Every field the API returns is in the schema, and every field the schema says is always there is returned.
fn matches_schema(spec: &Value, name: &str, object: &Value) {
    let (mut properties, mut present) = (Vec::new(), Vec::new());
    collect(spec, &spec["components"]["schemas"][name], &mut properties, &mut present);
    assert!(!properties.is_empty(), "schema {name} is missing");
    let object = object.as_object().unwrap();
    for key in object.keys() {
        assert!(properties.contains(&key.as_str()), "{name}.{key} is returned but not described");
    }
    for key in present {
        assert!(object.contains_key(key), "{name}.{key} is described as always present but not returned");
    }
}

#[tokio::test]
async fn schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let user = app.user("anna@example.org").await;
    let lists = app.api(&user, "GET", "/task-lists", Value::Null).await.json();
    matches_schema(&spec, "TaskList", &lists[0]);
    let r = app
        .api(
            &user,
            "POST",
            "/tasks",
            json!({ "list_id": lists[0]["id"], "title": "Milch", "due": "2026-12-24T00:00:00Z" }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    matches_schema(&spec, "Task", &r.json());
    let r = app.api(&user, "GET", "/tasks/missing", Value::Null).await;
    matches_schema(&spec, "ErrorBody", &r.json());
}

#[tokio::test]
async fn calendar_schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let user = app.user("anna@example.org").await;
    let r = app.api(&user, "POST", "/calendars", json!({ "name": "Arbeit" })).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let own = r.json();
    matches_schema(&spec, "Calendar", &own);
    let calendars = app.api(&user, "GET", "/calendars", Value::Null).await.json();
    for calendar in calendars.as_array().unwrap() {
        matches_schema(&spec, "Calendar", calendar);
    }
    let calendar = own["id"].as_str().unwrap();
    let r = app
        .api(
            &user,
            "POST",
            "/events",
            json!({ "calendar_id": calendar, "title": "Standup", "start": "2026-12-07T09:00:00Z",
                    "end": "2026-12-07T09:15:00Z", "rrule": "FREQ=DAILY;COUNT=5" }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    matches_schema(&spec, "Event", &r.json());
    let occurrences =
        app.api(&user, "GET", "/events?start=2026-12-07T00:00:00Z&end=2026-12-14T00:00:00Z", Value::Null).await.json();
    assert_eq!(occurrences.as_array().unwrap().len(), 5);
    matches_schema(&spec, "Occurrence", &occurrences[0]);
    let series = app.api(&user, "GET", &format!("/calendars/{calendar}/events"), Value::Null).await.json();
    matches_schema(&spec, "Event", &series[0]);

    let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a@example.org\r\nSUMMARY:Party\r\n\
               DTSTART:20261212T180000Z\r\nDTEND:20261212T230000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let r = app.api_raw(&user, "POST", &format!("/calendars/{calendar}/import"), ics).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "ImportResult", &r.json());
}

#[tokio::test]
async fn contact_schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let user = app.user("anna@example.org").await;
    let r = app.api(&user, "POST", "/addressbooks", json!({ "name": "Freunde" })).await;
    assert_eq!(r.status, 201, "{}", r.body);
    matches_schema(&spec, "AddressBook", &r.json());
    let book = r.json()["id"].as_str().unwrap().to_string();

    let r = app
        .api(
            &user,
            "POST",
            "/contacts",
            json!({ "addressbook_id": book, "given_name": "Ben", "family_name": "Huber",
                    "phones": [{ "type": "mobile", "value": "+49 170 1234567" }],
                    "addresses": [{ "type": "home", "street": "Hauptstr. 1", "locality": "Berlin" }],
                    "categories": ["Familie"] }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let contact = r.json();
    matches_schema(&spec, "Contact", &contact);
    matches_schema(&spec, "TypedValue", &contact["phones"][0]);
    matches_schema(&spec, "Address", &contact["addresses"][0]);
    let list = app.api(&user, "GET", &format!("/contacts?addressbook_id={book}"), Value::Null).await.json();
    matches_schema(&spec, "Contact", &list[0]);
    assert!(list[0].get("photo").is_none(), "lists come without photos");

    let r = app
        .api(&user, "POST", "/contact-categories/rename", json!({ "name": "Familie", "new_name": "Verwandte" }))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "CategoryUpdate", &r.json());

    let vcf = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:c@example.org\r\nFN:Clara\r\nEND:VCARD\r\n";
    let r = app.api_raw(&user, "POST", &format!("/addressbooks/{book}/import"), vcf).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "ContactImportResult", &r.json());
    let books = app.api(&user, "GET", "/addressbooks", Value::Null).await.json();
    matches_schema(&spec, "AddressBook", &books[0]);
}

#[tokio::test]
async fn account_schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let r = app.send("GET", "/api/info", &[], "").await;
    matches_schema(&spec, "ServerInfo", &r.json());

    // Passwords made at run time: the test only needs some valid ones
    let (password, new_password) = (uuid::Uuid::new_v4().to_string(), uuid::Uuid::new_v4().to_string());
    let user = app.user_with_password("anna@example.org", &password).await;
    let body = json!({ "email": "anna@example.org", "password": password }).to_string();
    let r = app.send("POST", "/api/auth/login", &[("content-type", "application/json")], body).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "AuthResponse", &r.json());
    matches_schema(&spec, "User", &r.json()["user"]);
    let r = app.api(&user, "POST", "/auth/refresh", Value::Null).await;
    matches_schema(&spec, "AuthResponse", &r.json());
    matches_schema(&spec, "User", &app.api(&user, "GET", "/auth/me", Value::Null).await.json());
    matches_schema(&spec, "DataRevision", &app.api(&user, "GET", "/changes", Value::Null).await.json());

    let r = app.api(&user, "PUT", "/auth/me", json!({ "name": "Anna" })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "UpdateMeResponse", &r.json());
    assert!(r.json().get("token").is_none());
    let r =
        app.api(&user, "PUT", "/auth/me", json!({ "current_password": password, "new_password": new_password })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "UpdateMeResponse", &r.json());
    assert!(r.json()["token"].is_string() && r.json()["expires_at"].is_string());
    let user = super::support::TestUser { token: r.json()["token"].as_str().unwrap().to_string(), ..user };

    matches_schema(&spec, "TotpStatus", &app.api(&user, "GET", "/auth/totp", Value::Null).await.json());
    let r = app.api(&user, "POST", "/auth/totp/setup", json!({ "current_password": new_password })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "TotpSetup", &r.json());
    let secret = crate::totp::base32_decode(r.json()["secret"].as_str().unwrap()).unwrap();
    let code = format!("{:06}", crate::totp::code_at(&secret, crate::totp::current_step()));
    let r = app.api(&user, "POST", "/auth/totp/enable", json!({ "code": code })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "RecoveryCodes", &r.json());
    let recovery = r.json()["recovery_codes"][0].clone();
    let r = app
        .api(&user, "POST", "/auth/totp/recovery-codes", json!({ "current_password": new_password, "code": recovery }))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "RecoveryCodes", &r.json());

    let r = app
        .api(&user, "POST", "/auth/app-passwords", json!({ "name": "Phone", "current_password": new_password }))
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    matches_schema(&spec, "AppPassword", &r.json());
    let list = app.api(&user, "GET", "/auth/app-passwords", Value::Null).await.json();
    matches_schema(&spec, "AppPassword", &list[0]);
    assert!(list[0].get("password").is_none(), "lists come without passwords");
}

#[tokio::test]
async fn push_schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let r = app.send("GET", "/api/push/public-key", &[], "").await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "PushPublicKey", &r.json());
    let user = app.user("anna@example.org").await;
    let r = app
        .api(
            &user,
            "POST",
            "/push/subscriptions",
            json!({ "endpoint": "https://push.example.org/abc", "keys": { "p256dh": "key", "auth": "secret" },
                    "timezone": "Europe/Berlin" }),
        )
        .await;
    assert_eq!(r.status, 204, "{}", r.body);
    let r =
        app.api(&user, "DELETE", "/push/subscriptions", json!({ "endpoint": "https://push.example.org/abc" })).await;
    assert_eq!(r.status, 204, "{}", r.body);
}

#[tokio::test]
async fn admin_schemas_match_the_responses() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    // Password made at run time: the test only needs some valid one
    let password = uuid::Uuid::new_v4().to_string();
    let boss = app.user_with_password("admin@example.org", &password).await;
    sqlx::query("UPDATE users SET is_admin = 1 WHERE id = ?")
        .bind(&boss.id)
        .execute(app.state.db.pool())
        .await
        .unwrap();

    let overview = app.api(&boss, "GET", "/admin/overview", Value::Null).await.json();
    matches_schema(&spec, "AdminOverview", &overview);
    matches_schema(&spec, "AdminCounts", &overview["counts"]);
    matches_schema(&spec, "AdminConfig", &overview["config"]);
    let settings = app.api(&boss, "GET", "/admin/settings", Value::Null).await.json();
    matches_schema(&spec, "AdminSettings", &settings);
    matches_schema(&spec, "AdminSettingsValues", &settings["defaults"]);
    let r = app.api(&boss, "PUT", "/admin/settings", json!({ "token_ttl_days": 14 })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "AdminSettings", &r.json());

    app.state.logs.push(chrono::Utc::now(), tracing::Level::WARN, "synchaven::test", "Something happened".into());
    let logs = app.api(&boss, "GET", "/admin/logs?after=0", Value::Null).await.json();
    matches_schema(&spec, "AdminLogs", &logs);
    let entry = logs["entries"].as_array().unwrap().last().unwrap();
    matches_schema(&spec, "LogEntry", entry);
    assert_eq!(entry["level"], "WARN");

    let r = app
        .api(
            &boss,
            "POST",
            "/admin/users",
            json!({ "email": "anna@example.org", "password": password, "language": "de" }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    matches_schema(&spec, "AdminUser", &r.json());
    let anna = r.json()["id"].as_str().unwrap().to_string();
    let r = app.api(&boss, "PUT", &format!("/admin/users/{anna}"), json!({ "name": "Anna" })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "AdminUser", &r.json());
    let r = app.api(&boss, "POST", &format!("/admin/users/{anna}/logout"), Value::Null).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "AdminUser", &r.json());
    let users = app.api(&boss, "GET", "/admin/users", Value::Null).await.json();
    matches_schema(&spec, "AdminUser", &users[0]);

    let r = app.api(&boss, "POST", "/admin/export", json!({ "current_password": password })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let r = app.api_raw(&boss, "POST", "/admin/import?replace=true", &r.body).await;
    assert_eq!(r.status, 200, "{}", r.body);
    matches_schema(&spec, "DbImportReport", &r.json());
}
