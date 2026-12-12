//! Contacts linked to events (migration 0009).

use super::*;
use crate::models::{Event, EventInput, EventRow};
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use std::str::FromStr;

/// Users u1 and u2, each with a calendar (c1/c2), an address book (b1/b2) and contacts:
/// anna and ben belong to u1, carl to u2. Event e1 is in u1's calendar.
async fn db() -> SqlitePool {
    let options = SqliteConnectOptions::from_str("sqlite::memory:").unwrap().foreign_keys(true);
    let db = SqlitePoolOptions::new().max_connections(1).connect_with(options).await.unwrap();
    sqlx::migrate!("./migrations").run(&db).await.unwrap();
    for n in ["1", "2"] {
        for sql in [
            "INSERT INTO users (id, email, name, password_hash, created_at, updated_at) VALUES ('u' || ?1, 'u' || ?1 || '@example.org', 'U', 'x', 'now', 'now')",
            "INSERT INTO calendars (id, user_id, name, color, created_at, updated_at) VALUES ('c' || ?1, 'u' || ?1, 'C', '#000', 'now', 'now')",
            "INSERT INTO addressbooks (id, user_id, name, created_at, updated_at) VALUES ('b' || ?1, 'u' || ?1, 'B', 'now', 'now')",
        ] {
            sqlx::query(sql).bind(n).execute(&db).await.unwrap();
        }
    }
    for (id, book) in [("anna", "b1"), ("ben", "b1"), ("carl", "b2")] {
        sqlx::query(
            "INSERT INTO contacts (id, addressbook_id, uid, href, etag, vcard, full_name, created_at, updated_at)
             VALUES (?1, ?2, ?1, ?1 || '.vcf', '1', 'BEGIN:VCARD', ?1, 'now', 'now')",
        )
        .bind(id)
        .bind(book)
        .execute(&db)
        .await
        .unwrap();
    }
    sqlx::query(
        "INSERT INTO events (id, calendar_id, uid, title, start_at, end_at, created_at, updated_at)
         VALUES ('e1', 'c1', 'e1@x', 'Lunch', '2026-12-01T12:00:00Z', '2026-12-01T13:00:00Z', 'now', 'now')",
    )
    .execute(&db)
    .await
    .unwrap();
    db
}

/// The event as the API returns it (with the linked contacts)
async fn event(db: &SqlitePool, id: &str) -> Event {
    sqlx::query_as::<_, EventRow>(&format!("SELECT e.*, {LINKED_CONTACTS} FROM events e WHERE e.id = ?"))
        .bind(id)
        .fetch_one(db)
        .await
        .unwrap()
        .into()
}

fn ids(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

async fn rev(db: &SqlitePool, user: &str) -> i64 {
    sqlx::query_scalar("SELECT data_rev FROM users WHERE id = ?").bind(user).fetch_one(db).await.unwrap()
}

#[test]
fn contact_ids_are_trimmed_and_deduplicated_in_order() {
    let cleaned = clean_contact_ids(ids(&[" ben ", "anna", "", "ben", "  "])).unwrap();
    assert_eq!(cleaned, ["ben", "anna"]);
    assert!(clean_contact_ids(vec![]).unwrap().is_empty());
}

#[test]
fn too_many_contacts_are_rejected() {
    let many: Vec<String> = (0..=MAX_CONTACTS).map(|i| format!("c{i}")).collect();
    assert!(clean_contact_ids(many[..MAX_CONTACTS].to_vec()).is_ok());
    assert!(clean_contact_ids(many).is_err());
}

#[test]
fn missing_contact_ids_keep_the_links() {
    let parse = |j: &str| {
        serde_json::from_str::<EventInput>(&format!(
            r#"{{"calendar_id":"c1","title":"x","start":"2026-12-01T12:00:00Z","end":"2026-12-01T13:00:00Z"{j}}}"#
        ))
        .unwrap()
    };
    // Older clients (e.g. the Android app) don't send the field: nothing changes
    assert_eq!(EventData::validate(parse("")).unwrap().contact_ids, None);
    assert_eq!(EventData::validate(parse(r#","contact_ids":[]"#)).unwrap().contact_ids, Some(vec![]));
    assert_eq!(
        EventData::validate(parse(r#","contact_ids":["anna","anna","ben"]"#)).unwrap().contact_ids,
        Some(ids(&["anna", "ben"]))
    );
}

#[tokio::test]
async fn only_own_contacts_can_be_linked() {
    let db = db().await;
    assert!(check_contacts(&db, "u1", &[]).await.is_ok());
    assert!(check_contacts(&db, "u1", &ids(&["anna", "ben"])).await.is_ok());
    // carl belongs to u2, nobody is unknown
    assert!(check_contacts(&db, "u1", &ids(&["anna", "carl"])).await.is_err());
    assert!(check_contacts(&db, "u1", &ids(&["nobody"])).await.is_err());
    assert!(check_contacts(&db, "u2", &ids(&["carl"])).await.is_ok());
}

#[tokio::test]
async fn links_are_replaced_and_keep_their_order() {
    let db = db().await;
    assert!(event(&db, "e1").await.contact_ids.is_empty());

    set_contacts(&db, "e1", &ids(&["ben", "anna"])).await.unwrap();
    assert_eq!(event(&db, "e1").await.contact_ids, ["ben", "anna"]);

    set_contacts(&db, "e1", &ids(&["anna"])).await.unwrap();
    assert_eq!(event(&db, "e1").await.contact_ids, ["anna"]);

    set_contacts(&db, "e1", &[]).await.unwrap();
    assert!(event(&db, "e1").await.contact_ids.is_empty());
}

#[tokio::test]
async fn deleting_the_contact_or_the_event_removes_the_link() {
    let db = db().await;
    set_contacts(&db, "e1", &ids(&["anna", "ben"])).await.unwrap();

    sqlx::query("DELETE FROM contacts WHERE id = 'anna'").execute(&db).await.unwrap();
    assert_eq!(event(&db, "e1").await.contact_ids, ["ben"]);

    sqlx::query("DELETE FROM events WHERE id = 'e1'").execute(&db).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM event_contacts").fetch_one(&db).await.unwrap();
    assert_eq!(left, 0);
}

#[tokio::test]
async fn linking_counts_as_a_change_of_the_owner() {
    let db = db().await;
    let (before, other) = (rev(&db, "u1").await, rev(&db, "u2").await);
    set_contacts(&db, "e1", &ids(&["anna"])).await.unwrap();
    let after_link = rev(&db, "u1").await;
    assert!(after_link > before);
    set_contacts(&db, "e1", &[]).await.unwrap();
    assert!(rev(&db, "u1").await > after_link);
    assert_eq!(rev(&db, "u2").await, other);
}

#[tokio::test]
async fn queries_without_the_column_have_no_links() {
    let db = db().await;
    set_contacts(&db, "e1", &ids(&["anna"])).await.unwrap();
    // e.g. iCalendar export, reminders: they don't select the linked contacts
    let ev: Event =
        sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE id = 'e1'").fetch_one(&db).await.unwrap().into();
    assert!(ev.contact_ids.is_empty());
}

#[test]
fn exdates_are_added_once_and_sorted() {
    let at = |s: &str| s.parse::<chrono::DateTime<chrono::Utc>>().unwrap();
    let mut list = vec![at("2027-01-18T18:00:00Z")];
    assert!(add_exdate(&mut list, at("2027-01-11T18:00:00Z")));
    assert!(!add_exdate(&mut list, at("2027-01-18T18:00:00Z")));
    assert_eq!(list, [at("2027-01-11T18:00:00Z"), at("2027-01-18T18:00:00Z")]);
}
