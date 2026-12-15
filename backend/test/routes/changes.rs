//! The change counter (migration 0007) must increase with every change to a user's data, whichever way it is made.

use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;

async fn db() -> SqlitePool {
    let options = SqliteConnectOptions::from_str("sqlite::memory:").unwrap().foreign_keys(true);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(options).await.unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    for user in ["u1", "u2"] {
        sqlx::query(
            "INSERT INTO users (id, email, name, password_hash, created_at, updated_at) VALUES (?, ?, ?, 'x', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
        )
        .bind(user)
        .bind(format!("{user}@example.org"))
        .bind(user)
        .execute(&db)
        .await
        .unwrap();
    }
    db
}

async fn rev(db: &SqlitePool, user: &str) -> i64 {
    sqlx::query_scalar("SELECT data_rev FROM users WHERE id = ?").bind(user).fetch_one(db).await.unwrap()
}

/// Runs `sql` and checks that it increased the counter of u1 (and only of u1)
async fn bumps(db: &SqlitePool, sql: &str) {
    let (before, other) = (rev(db, "u1").await, rev(db, "u2").await);
    sqlx::query(sql).execute(db).await.unwrap();
    assert!(rev(db, "u1").await > before, "no change counted for: {sql}");
    assert_eq!(rev(db, "u2").await, other, "change counted for another user: {sql}");
}

#[tokio::test]
async fn every_change_increases_the_counter() {
    let db = db().await;
    bumps(&db, "INSERT INTO calendars (id, user_id, name, color, created_at, updated_at) VALUES ('c', 'u1', 'C', '#000', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')").await;
    bumps(&db, "UPDATE calendars SET visible = 0 WHERE id = 'c'").await;
    bumps(
        &db,
        "INSERT INTO events (id, calendar_id, uid, title, start_at, end_at, created_at, updated_at)
                VALUES ('e', 'c', 'e@x', 'E', '2026-12-01T10:00:00Z', '2026-12-01T11:00:00Z', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .await;
    bumps(&db, "UPDATE events SET exdates = '[]' WHERE id = 'e'").await;
    bumps(&db, "DELETE FROM events WHERE id = 'e'").await;

    bumps(
        &db,
        "INSERT INTO addressbooks (id, user_id, name, created_at, updated_at) VALUES ('b', 'u1', 'B', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .await;
    bumps(
        &db,
        "INSERT INTO contacts (id, addressbook_id, uid, href, etag, vcard, full_name, created_at, updated_at)
                VALUES ('p', 'b', 'p@x', 'p.vcf', '1', 'BEGIN:VCARD', 'P', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
    )
    .await;
    bumps(&db, "UPDATE contacts SET href = 'q.vcf' WHERE id = 'p'").await;
    bumps(&db, "DELETE FROM contacts WHERE id = 'p'").await;

    bumps(&db, "INSERT INTO task_lists (id, user_id, name, color, created_at, updated_at) VALUES ('l', 'u1', 'L', '#000', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')").await;
    bumps(&db, "INSERT INTO tasks (id, list_id, title, created_at, updated_at) VALUES ('t', 'l', 'T', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')")
        .await;
    bumps(&db, "UPDATE tasks SET position = 3 WHERE id = 't'").await;
    bumps(&db, "DELETE FROM tasks WHERE id = 't'").await;
    bumps(&db, "DELETE FROM task_lists WHERE id = 'l'").await;
    bumps(&db, "DELETE FROM calendars WHERE id = 'c'").await;
}

#[tokio::test]
async fn fetching_a_subscription_without_changes_is_not_counted() {
    let db = db().await;
    sqlx::query("INSERT INTO calendars (id, user_id, name, color, kind, created_at, updated_at) VALUES ('c', 'u1', 'C', '#000', 'subscription', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')")
        .execute(&db)
        .await
        .unwrap();
    let before = rev(&db, "u1").await;
    sqlx::query("UPDATE calendars SET synced_at = 'later', sync_attempted_at = 'later' WHERE id = 'c'")
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(rev(&db, "u1").await, before);
    bumps(&db, "UPDATE calendars SET sync_error = 'offline' WHERE id = 'c'").await;
}

#[tokio::test]
async fn deleting_a_user_still_works() {
    let db = db().await;
    sqlx::query("INSERT INTO calendars (id, user_id, name, color, created_at, updated_at) VALUES ('c', 'u1', 'C', '#000', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')")
        .execute(&db)
        .await
        .unwrap();
    sqlx::query("DELETE FROM users WHERE id = 'u1'").execute(&db).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM calendars").fetch_one(&db).await.unwrap();
    assert_eq!(left, 0);
}
