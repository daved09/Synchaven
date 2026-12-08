//! The OpenAPI description at `/api/openapi.json`: public, complete for the documented routes and in line with what
//! the routes really return.

use serde_json::{json, Value};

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
async fn describes_every_task_route() {
    let app = TestApp::start().await;
    let spec = spec(&app).await;
    let expected = [
        ("/task-lists", &["get", "post"][..]),
        ("/task-lists/{id}", &["put", "delete"]),
        ("/task-lists/{id}/position", &["put"]),
        ("/task-lists/{id}/clear-completed", &["post"]),
        ("/tasks", &["get", "post"]),
        ("/tasks/{id}", &["get", "put", "delete"]),
        ("/tasks/{id}/completed", &["put"]),
        ("/tasks/{id}/position", &["put"]),
    ];
    for (path, methods) in expected {
        for method in methods {
            let op = &spec["paths"][path][method];
            assert!(op.is_object(), "{method} {path} is missing");
            assert_eq!(op["security"][0]["bearer"], json!([]), "{method} {path} needs a token");
        }
    }
}

/// Every field the API returns is in the schema, and every field the schema requires is returned.
fn matches_schema(spec: &Value, name: &str, object: &Value) {
    let schema = &spec["components"]["schemas"][name];
    let properties = schema["properties"].as_object().unwrap();
    let object = object.as_object().unwrap();
    for key in object.keys() {
        assert!(properties.contains_key(key), "{name}.{key} is returned but not described");
    }
    for key in schema["required"].as_array().unwrap() {
        assert!(object.contains_key(key.as_str().unwrap()), "{name}.{key} is required but not returned");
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
