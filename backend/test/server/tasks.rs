//! Task lists and tasks through the REST API: subtasks, completion rules, recurrence and manual order.

use serde_json::{Value, json};

use super::support::{TestApp, TestUser};

async fn first_list(app: &TestApp, user: &TestUser) -> String {
    let lists = app.api(user, "GET", "/task-lists", Value::Null).await.json();
    assert_eq!(lists.as_array().unwrap().len(), 1, "default list is created");
    lists[0]["id"].as_str().unwrap().to_string()
}

async fn task(app: &TestApp, user: &TestUser, body: Value) -> Value {
    let r = app.api(user, "POST", "/tasks", body).await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.json()
}

async fn get(app: &TestApp, user: &TestUser, id: &Value) -> Value {
    app.api(user, "GET", &format!("/tasks/{}", id.as_str().unwrap()), Value::Null).await.json()
}

async fn complete(app: &TestApp, user: &TestUser, id: &Value, done: bool) -> Value {
    let r =
        app.api(user, "PUT", &format!("/tasks/{}/completed", id.as_str().unwrap()), json!({ "completed": done })).await;
    assert_eq!(r.status, 200, "{}", r.body);
    r.json()
}

#[tokio::test]
async fn subtasks_follow_their_parent() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let list = first_list(&app, &user).await;
    let parent = task(&app, &user, json!({ "list_id": list, "title": "Umzug" })).await;
    let a = task(&app, &user, json!({ "list_id": list, "title": "Kisten", "parent_id": parent["id"] })).await;
    let b = task(&app, &user, json!({ "list_id": list, "title": "Auto", "parent_id": parent["id"] })).await;
    // New subtasks come last, new top-level tasks first
    assert!(b["position"].as_i64() > a["position"].as_i64());
    let other = task(&app, &user, json!({ "list_id": list, "title": "Später" })).await;
    assert!(other["position"].as_i64() < parent["position"].as_i64());

    // Nesting rules
    let r = app.api(&user, "POST", "/tasks", json!({ "list_id": list, "title": "x", "parent_id": a["id"] })).await;
    assert_eq!(r.status, 400);
    let r = app.api(&user, "POST", "/tasks", json!({ "list_id": list, "title": "x", "parent_id": "missing" })).await;
    assert_eq!(r.status, 400);
    let mut input = parent.clone();
    input["parent_id"] = other["id"].clone();
    let r = app.api(&user, "PUT", &format!("/tasks/{}", parent["id"].as_str().unwrap()), input).await;
    assert_eq!(r.status, 400, "a task with subtasks cannot become a subtask");
    let mut input = other.clone();
    input["parent_id"] = other["id"].clone();
    let r = app.api(&user, "PUT", &format!("/tasks/{}", other["id"].as_str().unwrap()), input).await;
    assert_eq!(r.status, 400);

    // Completing the parent completes the open subtasks; reopening a subtask reopens the parent
    complete(&app, &user, &parent["id"], true).await;
    assert_eq!(get(&app, &user, &a["id"]).await["completed"], true);
    assert_eq!(get(&app, &user, &b["id"]).await["completed"], true);
    complete(&app, &user, &a["id"], false).await;
    assert_eq!(get(&app, &user, &parent["id"]).await["completed"], false);
    assert_eq!(get(&app, &user, &b["id"]).await["completed"], true);

    // Subtasks move along to another list
    let r = app.api(&user, "POST", "/task-lists", json!({ "name": "Zweite" })).await;
    assert_eq!(r.status, 201);
    let second = r.json()["id"].clone();
    let mut input = get(&app, &user, &parent["id"]).await;
    input["list_id"] = second.clone();
    assert_eq!(app.api(&user, "PUT", &format!("/tasks/{}", parent["id"].as_str().unwrap()), input).await.status, 200);
    assert_eq!(get(&app, &user, &a["id"]).await["list_id"], second);
    assert_eq!(get(&app, &user, &b["id"]).await["list_id"], second);

    // A subtask moved to another list on its own becomes a top-level task
    let mut input = get(&app, &user, &a["id"]).await;
    input["list_id"] = json!(list);
    let moved = app.api(&user, "PUT", &format!("/tasks/{}", a["id"].as_str().unwrap()), input).await.json();
    assert_eq!(moved["parent_id"], Value::Null);

    // Deleting the parent deletes its subtasks
    assert_eq!(
        app.api(&user, "DELETE", &format!("/tasks/{}", parent["id"].as_str().unwrap()), Value::Null).await.status,
        204
    );
    assert_eq!(app.api(&user, "GET", &format!("/tasks/{}", b["id"].as_str().unwrap()), Value::Null).await.status, 404);
}

#[tokio::test]
async fn recurring_task_moves_on_when_checked_off() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let list = first_list(&app, &user).await;
    let t = task(
        &app,
        &user,
        json!({ "list_id": list, "title": "Gießen", "due": "2099-01-01T00:00:00Z", "rrule": "freq=weekly;count=3", "timezone": "Europe/Berlin" }),
    )
    .await;
    assert_eq!(t["rrule"], "FREQ=WEEKLY;COUNT=3");
    assert_eq!(t["timezone"], "Europe/Berlin");
    let sub = task(&app, &user, json!({ "list_id": list, "title": "Dünger", "parent_id": t["id"] })).await;
    complete(&app, &user, &sub["id"], true).await;

    let done = complete(&app, &user, &t["id"], true).await;
    assert_eq!(done["completed"], false);
    assert_eq!(done["due"], "2099-01-08T00:00:00Z");
    assert_eq!(done["rrule"], "FREQ=WEEKLY;COUNT=2");
    assert_eq!(get(&app, &user, &sub["id"]).await["completed"], false, "subtasks are open again");

    // At the end of the series the task is completed for good
    complete(&app, &user, &t["id"], true).await;
    let final_state = complete(&app, &user, &t["id"], true).await;
    assert_eq!(final_state["completed"], true);

    // Rules need a due date and a top-level task
    let r = app.api(&user, "POST", "/tasks", json!({ "list_id": list, "title": "x", "rrule": "FREQ=DAILY" })).await;
    assert_eq!(r.status, 400);
    let r = app
        .api(
            &user,
            "POST",
            "/tasks",
            json!({ "list_id": list, "title": "x", "due": "2099-01-01T00:00:00Z", "rrule": "FREQ=DAILY", "parent_id": t["id"] }),
        )
        .await;
    assert_eq!(r.status, 400);
}

#[tokio::test]
async fn manual_order_of_tasks_and_lists() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let list = first_list(&app, &user).await;
    let c = task(&app, &user, json!({ "list_id": list, "title": "c" })).await;
    let b = task(&app, &user, json!({ "list_id": list, "title": "b" })).await;
    let a = task(&app, &user, json!({ "list_id": list, "title": "a" })).await;

    let r = app
        .api(&user, "PUT", &format!("/tasks/{}/position", a["id"].as_str().unwrap()), json!({ "after": c["id"] }))
        .await;
    assert_eq!(r.status, 200);
    let titles: Vec<_> =
        r.json().as_array().unwrap().iter().map(|t| t["title"].as_str().unwrap().to_string()).collect();
    assert_eq!(titles, ["b", "c", "a"]);
    let r = app
        .api(&user, "PUT", &format!("/tasks/{}/position", a["id"].as_str().unwrap()), json!({ "after": "nope" }))
        .await;
    assert_eq!(r.status, 400);
    let r = app.api(&user, "PUT", &format!("/tasks/{}/position", b["id"].as_str().unwrap()), json!({})).await;
    assert_eq!(r.json()[0]["title"], "b");

    let second = app.api(&user, "POST", "/task-lists", json!({ "name": "Zweite", "sort_by": "due" })).await.json();
    assert_eq!(second["sort_by"], "due");
    assert_eq!(second["position"], 1);
    let r = app
        .api(
            &user,
            "PUT",
            &format!("/task-lists/{}/position", second["id"].as_str().unwrap()),
            json!({ "after": null }),
        )
        .await;
    let names: Vec<_> = r.json().as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names[0], "Zweite");
    let r = app.api(&user, "POST", "/task-lists", json!({ "name": "x", "sort_by": "title" })).await;
    assert_eq!(r.status, 400);

    // Open counts and clearing completed tasks
    complete(&app, &user, &a["id"], true).await;
    let lists = app.api(&user, "GET", "/task-lists", Value::Null).await.json();
    let first = lists.as_array().unwrap().iter().find(|l| l["id"] == list.as_str()).unwrap();
    assert_eq!(first["open_count"], 2);
    let r = app.api(&user, "POST", &format!("/task-lists/{list}/clear-completed"), Value::Null).await;
    assert_eq!(r.json(), json!({ "deleted": 1 }));

    // The last list cannot be deleted
    assert_eq!(
        app.api(&user, "DELETE", &format!("/task-lists/{}", second["id"].as_str().unwrap()), Value::Null).await.status,
        204
    );
    assert_eq!(app.api(&user, "DELETE", &format!("/task-lists/{list}"), Value::Null).await.status, 400);
}

#[tokio::test]
async fn tasks_of_other_users_are_not_found() {
    let app = TestApp::start().await;
    let anna = app.user("anna@example.org").await;
    let ben = app.user("ben@example.org").await;
    let list = first_list(&app, &anna).await;
    let t = task(&app, &anna, json!({ "list_id": list, "title": "privat" })).await;
    assert_eq!(app.api(&ben, "GET", &format!("/tasks/{}", t["id"].as_str().unwrap()), Value::Null).await.status, 404);
    let r = app.api(&ben, "POST", "/tasks", json!({ "list_id": list, "title": "x" })).await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "not_found");
    let r = app.send("GET", "/api/tasks", &[], "").await;
    assert_eq!(r.status, 401);
    assert_eq!(r.json()["error"], "unauthorized");
}

#[tokio::test]
async fn create_with_client_id_is_idempotent() {
    let app = TestApp::start().await;
    let (anna, ben) = (app.user("anna@example.org").await, app.user("ben@example.org").await);
    let list = first_list(&app, &anna).await;
    let id = "3f1c2b9e-7a44-4c55-9b0d-1d2e3f4a5b6c";
    let first = task(&app, &anna, json!({ "id": id, "list_id": list, "title": "Einmal" })).await;
    let second = task(&app, &anna, json!({ "id": id, "list_id": list, "title": "Einmal" })).await;
    assert_eq!(first["id"], id);
    assert_eq!(second["id"], id);
    let all = app.api(&anna, "GET", "/tasks", Value::Null).await.json();
    assert_eq!(all.as_array().unwrap().len(), 1);

    let ben_list = first_list(&app, &ben).await;
    let r = app.api(&ben, "POST", "/tasks", json!({ "id": id, "list_id": ben_list, "title": "x" })).await;
    assert_eq!(r.status, 409, "{}", r.body);
    let r = app.api(&anna, "POST", "/tasks", json!({ "id": "nope", "list_id": list, "title": "x" })).await;
    assert_eq!(r.status, 400);
}
