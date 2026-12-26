//! Registration, sign-in, the own profile, two-factor authentication and app passwords.

use serde_json::{Value, json};

use super::support::{Reply, TestApp, TestUser};

/// Signs in and returns the account with the token of the new session.
async fn login(app: &TestApp, email: &str, password: &str, code: Option<&str>) -> Reply {
    let mut body = json!({ "email": email, "password": password });
    if let Some(code) = code {
        body["code"] = json!(code);
    }
    app.send("POST", "/api/auth/login", &[("content-type", "application/json")], body.to_string()).await
}

fn session(reply: &Reply, app_password: &str) -> TestUser {
    let body = reply.json();
    TestUser {
        id: body["user"]["id"].as_str().unwrap().to_string(),
        token: body["token"].as_str().unwrap().to_string(),
        app_password: app_password.to_string(),
    }
}

async fn register(app: &TestApp, body: Value) -> Reply {
    app.send("POST", "/api/auth/register", &[("content-type", "application/json")], body.to_string()).await
}

/// Current code of the authenticator app for a Base32 secret
fn code(secret: &str) -> String {
    let secret = crate::totp::base32_decode(secret).unwrap();
    format!("{:06}", crate::totp::code_at(&secret, crate::totp::current_step()))
}

async fn totp_status(app: &TestApp, user: &TestUser) -> Value {
    app.api(user, "GET", "/auth/totp", Value::Null).await.json()
}

#[tokio::test]
async fn first_account_needs_the_setup_token() {
    let app = TestApp::start().await;
    let info = app.send("GET", "/api/info", &[], "").await.json();
    assert_eq!((info["setup_required"].clone(), info["allow_registration"].clone()), (json!(true), json!(false)));

    let account = json!({ "email": "Admin@Example.org", "password": "long-enough", "name": "" });
    let r = register(&app, account.clone()).await;
    assert_eq!(r.status, 403);
    let mut with_token = account.clone();
    with_token["setup_token"] = json!(std::fs::read_to_string(app.state.config.data_dir.join("setup_token")).unwrap());
    let r = register(&app, with_token).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let body = r.json();
    assert_eq!(body["token_type"], "Bearer");
    assert_eq!(body["user"]["email"], "admin@example.org");
    assert_eq!(body["user"]["name"], "admin");
    assert_eq!(body["user"]["is_admin"], true);
    let admin = session(&r, "");

    // The account starts with its initial data
    let lists = app.api(&admin, "GET", "/task-lists", Value::Null).await.json();
    assert_eq!(lists.as_array().unwrap().len(), 1);
    let calendars = app.api(&admin, "GET", "/calendars", Value::Null).await.json();
    assert_eq!(calendars.as_array().unwrap().len(), 2, "default and birthday calendar");

    // Afterwards registration follows the admin setting
    let other = json!({ "email": "anna@example.org", "password": "long-enough" });
    assert_eq!(register(&app, other.clone()).await.status, 403);
    app.api(&admin, "PUT", "/admin/settings", json!({ "allow_registration": true })).await;
    assert_eq!(register(&app, json!({ "email": "anna@example.org", "password": "short" })).await.status, 400);
    assert_eq!(register(&app, json!({ "email": "not-an-address", "password": "long-enough" })).await.status, 400);
    let r = register(&app, other.clone()).await;
    assert_eq!(r.status, 201);
    assert_eq!(r.json()["user"]["is_admin"], false);
    let r = register(&app, json!({ "email": "ANNA@example.org", "password": "long-enough" })).await;
    assert_eq!(r.status, 409);
}

#[tokio::test]
async fn sign_in_and_throttling() {
    let app = TestApp::start().await;
    let user = app.user_with_password("anna@example.org", "correct-horse").await;

    let r = login(&app, "Anna@example.org ", "correct-horse", None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["user"]["id"], user.id.as_str());
    let last_login: Option<String> = sqlx::query_scalar("SELECT last_login_at FROM users WHERE id = ?")
        .bind(&user.id)
        .fetch_one(app.state.db.pool())
        .await
        .unwrap();
    assert!(last_login.is_some());

    let r = login(&app, "anna@example.org", "wrong-password", None).await;
    assert_eq!((r.status.as_u16(), r.json()["error"].clone()), (401, json!("unauthorized")));
    assert_eq!(login(&app, "nobody@example.org", "whatever", None).await.status, 401);

    // Refreshing gives a new token for the same session
    let r = app.api(&user, "POST", "/auth/refresh", Value::Null).await;
    assert_eq!(r.status, 200);
    assert!(r.json()["token"].is_string());

    // Disabled accounts learn it only with the correct password
    sqlx::query("UPDATE users SET disabled = 1 WHERE id = ?")
        .bind(&user.id)
        .execute(app.state.db.pool())
        .await
        .unwrap();
    assert_eq!(login(&app, "anna@example.org", "wrong-password", None).await.status, 401);
    assert_eq!(login(&app, "anna@example.org", "correct-horse", None).await.status, 403);

    // Unknown addresses are throttled like known ones
    for _ in 0..crate::throttle::FREE_ATTEMPTS {
        assert_eq!(login(&app, "ghost@example.org", "x", None).await.status, 401);
    }
    let r = login(&app, "ghost@example.org", "x", None).await;
    assert_eq!(r.status, 429);
    assert_eq!(r.json()["error"], "too_many_requests");
}

#[tokio::test]
async fn profile_changes() {
    let app = TestApp::start().await;
    let user = app.user_with_password("anna@example.org", "correct-horse").await;
    app.user("ben@example.org").await;

    let me = app.api(&user, "GET", "/auth/me", Value::Null).await.json();
    assert_eq!((me["email"].clone(), me["default_view"].clone()), (json!("anna@example.org"), json!("month")));

    let r = app
        .api(&user, "PUT", "/auth/me", json!({ "name": "  Anna  ", "default_view": "week", "language": "de" }))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let body = r.json();
    assert_eq!(
        (body["name"].clone(), body["default_view"].clone(), body["language"].clone()),
        (json!("Anna"), json!("week"), json!("de"))
    );
    assert!(body.get("token").is_none());
    assert_eq!(app.api(&user, "PUT", "/auth/me", json!({ "default_view": "year" })).await.status, 400);
    assert_eq!(app.api(&user, "PUT", "/auth/me", json!({ "language": "fr" })).await.status, 400);

    // A new email address or password needs the current password
    assert_eq!(app.api(&user, "PUT", "/auth/me", json!({ "email": "a@example.org" })).await.status, 401);
    let r = app
        .api(&user, "PUT", "/auth/me", json!({ "email": "ben@example.org", "current_password": "correct-horse" }))
        .await;
    assert_eq!(r.status, 409);
    let r = app
        .api(&user, "PUT", "/auth/me", json!({ "email": "A@Example.org", "current_password": "correct-horse" }))
        .await;
    assert_eq!(r.json()["email"], "a@example.org");
    let r =
        app.api(&user, "PUT", "/auth/me", json!({ "new_password": "tiny", "current_password": "correct-horse" })).await;
    assert_eq!(r.status, 400);

    // A new password ends the other sessions and the app passwords; the response carries a new token
    let r = app
        .api(&user, "PUT", "/auth/me", json!({ "new_password": "battery-staple", "current_password": "correct-horse" }))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let token = r.json()["token"].as_str().unwrap().to_string();
    assert!(r.json()["expires_at"].is_string());
    assert_eq!(app.api(&user, "GET", "/auth/me", Value::Null).await.status, 401);
    assert_eq!(app.dav(&user, "PROPFIND", "/dav/", &[], "").await.status, 401);
    let renewed = TestUser { token, ..user };
    assert_eq!(app.api(&renewed, "GET", "/auth/me", Value::Null).await.status, 200);
    assert_eq!(login(&app, "a@example.org", "battery-staple", None).await.status, 200);
}

#[tokio::test]
async fn two_factor_authentication() {
    let app = TestApp::start().await;
    let user = app.user_with_password("anna@example.org", "correct-horse").await;
    assert_eq!(totp_status(&app, &user).await, json!({ "enabled": false, "recovery_codes_left": 0 }));
    assert_eq!(
        app.api(&user, "POST", "/auth/totp/enable", json!({ "code": "123456" })).await.status,
        400,
        "no setup yet"
    );

    let r = app.api(&user, "POST", "/auth/totp/setup", json!({ "current_password": "wrong" })).await;
    assert_eq!(r.status, 401);
    let r = app.api(&user, "POST", "/auth/totp/setup", json!({ "current_password": "correct-horse" })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let setup = r.json();
    let secret = setup["secret"].as_str().unwrap().to_string();
    assert!(setup["otpauth_uri"].as_str().unwrap().starts_with("otpauth://totp/"));
    assert!(setup["qr_code"].as_str().unwrap().starts_with("data:image/svg+xml;base64,"));
    assert_eq!(totp_status(&app, &user).await["enabled"], false, "only after a confirmed code");

    let r = app.api(&user, "POST", "/auth/totp/enable", json!({ "code": "000000x" })).await;
    assert_eq!((r.status.as_u16(), r.json()["error"].clone()), (401, json!("totp_invalid")));
    let r = app.api(&user, "POST", "/auth/totp/enable", json!({ "code": code(&secret) })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let recovery: Vec<String> =
        r.json()["recovery_codes"].as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect();
    assert_eq!(recovery.len(), 10);
    assert_eq!(totp_status(&app, &user).await, json!({ "enabled": true, "recovery_codes_left": 10 }));
    let r = app.api(&user, "POST", "/auth/totp/setup", json!({ "current_password": "correct-horse" })).await;
    assert_eq!(r.status, 409);

    // Sign-in needs a code now; a recovery code works once
    let r = login(&app, "anna@example.org", "correct-horse", None).await;
    assert_eq!(r.json()["error"], "totp_required");
    assert_eq!(login(&app, "anna@example.org", "correct-horse", Some(&recovery[0])).await.status, 200);
    assert_eq!(login(&app, "anna@example.org", "correct-horse", Some(&recovery[0])).await.status, 401);
    assert_eq!(totp_status(&app, &user).await["recovery_codes_left"], 9);
    // CardDAV only with app passwords while two-factor authentication is on
    sqlx::query("DELETE FROM app_passwords WHERE user_id = ?")
        .bind(&user.id)
        .execute(app.state.db.pool())
        .await
        .unwrap();
    assert_eq!(
        app.dav(&TestUser { app_password: "correct-horse".into(), ..user.clone() }, "PROPFIND", "/dav/", &[], "")
            .await
            .status,
        401
    );

    // New recovery codes and turning it off need password and code
    let r = app.api(&user, "POST", "/auth/totp/recovery-codes", json!({ "current_password": "correct-horse" })).await;
    assert_eq!(r.json()["error"], "totp_required");
    let r = app
        .api(
            &user,
            "POST",
            "/auth/totp/recovery-codes",
            json!({ "current_password": "correct-horse", "code": recovery[1] }),
        )
        .await;
    assert_eq!(r.status, 200);
    let fresh = r.json()["recovery_codes"][0].as_str().unwrap().to_string();
    assert_eq!(totp_status(&app, &user).await["recovery_codes_left"], 10);
    let r = app
        .api(&user, "POST", "/auth/totp/disable", json!({ "current_password": "correct-horse", "code": recovery[2] }))
        .await;
    assert_eq!(r.status, 401, "old recovery codes are gone");
    let r = app
        .api(&user, "POST", "/auth/totp/disable", json!({ "current_password": "correct-horse", "code": fresh }))
        .await;
    assert_eq!(r.status, 204);
    assert_eq!(totp_status(&app, &user).await, json!({ "enabled": false, "recovery_codes_left": 0 }));
    let r = app.api(&user, "POST", "/auth/totp/disable", json!({ "current_password": "correct-horse" })).await;
    assert_eq!(r.status, 400);
}

#[tokio::test]
async fn app_passwords() {
    let app = TestApp::start().await;
    let user = app.user_with_password("anna@example.org", "correct-horse").await;
    let r = app.api(&user, "POST", "/auth/app-passwords", json!({ "name": "Phone" })).await;
    assert_eq!(r.status, 401);
    let r = app
        .api(&user, "POST", "/auth/app-passwords", json!({ "name": "  ", "current_password": "correct-horse" }))
        .await;
    assert_eq!(r.status, 400);
    let r = app
        .api(&user, "POST", "/auth/app-passwords", json!({ "name": " Phone ", "current_password": "correct-horse" }))
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let created = r.json();
    assert_eq!(created["name"], "Phone");
    assert_eq!(created["last_used_at"], Value::Null);
    let password = created["password"].as_str().unwrap().to_string();
    assert_eq!(password.len(), 19);

    // It signs CardDAV clients in and records its use
    let phone = TestUser { app_password: password, ..user.clone() };
    assert_eq!(app.dav(&phone, "PROPFIND", "/dav/", &[("depth", "0")], "").await.status, 207);
    let list = app.api(&user, "GET", "/auth/app-passwords", Value::Null).await.json();
    let names: Vec<_> = list.as_array().unwrap().iter().map(|p| p["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["Phone", "test"], "newest first");
    assert!(list[0]["last_used_at"].is_string());
    assert!(list[0].get("password").is_none());

    let id = created["id"].as_str().unwrap();
    assert_eq!(app.api(&user, "DELETE", &format!("/auth/app-passwords/{id}"), Value::Null).await.status, 204);
    assert_eq!(app.api(&user, "DELETE", &format!("/auth/app-passwords/{id}"), Value::Null).await.status, 404);
    assert_eq!(app.dav(&phone, "PROPFIND", "/dav/", &[], "").await.status, 401);
}

/// A stolen session must not allow guessing the password through the endpoints that ask for it again.
#[tokio::test]
async fn confirming_the_password_is_throttled() {
    let app = TestApp::start().await;
    let password = uuid::Uuid::new_v4().to_string();
    let user = app.user_with_password("anna@example.org", &password).await;
    let wrong = |i: u32| json!({ "name": "x", "email": "new@example.org", "current_password": format!("wrong-{i}") });
    for (i, (method, path)) in (0..).zip([
        ("PUT", "/auth/me"),
        ("POST", "/auth/app-passwords"),
        ("POST", "/auth/totp/setup"),
        ("PUT", "/auth/me"),
        ("POST", "/auth/app-passwords"),
    ]) {
        assert_eq!(app.api(&user, method, path, wrong(i)).await.status, 401, "{path}");
    }
    let right = json!({ "name": "x", "email": "new@example.org", "current_password": password });
    for (method, path) in [("PUT", "/auth/me"), ("POST", "/auth/app-passwords"), ("POST", "/auth/totp/setup")] {
        assert_eq!(app.api(&user, method, path, right.clone()).await.status, 429, "{path}");
    }
    // Changes that don't need the password, and signing in, still work
    assert_eq!(app.api(&user, "PUT", "/auth/me", json!({ "name": "Anna" })).await.status, 200);
    let login = json!({ "email": "anna@example.org", "password": password });
    assert_eq!(app.api(&user, "POST", "/auth/login", login).await.status, 200);
}
