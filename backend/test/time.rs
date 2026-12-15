use super::*;
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};

async fn db() -> SqlitePool {
    SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap()
}

async fn decode(db: &SqlitePool, sql: &str) -> Result<DateTime<Utc>, sqlx::Error> {
    sqlx::query_scalar(sql).fetch_one(db).await
}

#[tokio::test]
async fn sqlx_decodes_the_storage_format() {
    let db = db().await;
    let expected = Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap();
    assert_eq!(decode(&db, "SELECT '2024-05-01T12:00:00Z'").await.unwrap(), expected);
    // Round trip of what the server writes
    let now = now();
    let read: DateTime<Utc> = sqlx::query_scalar("SELECT ?").bind(to_db(now)).fetch_one(&db).await.unwrap();
    assert_eq!(read, now);
    let none: Option<DateTime<Utc>> = sqlx::query_scalar("SELECT NULL").fetch_one(&db).await.unwrap();
    assert_eq!(none, None);
}

#[tokio::test]
async fn sqlx_decodes_timestamps_written_by_sqlite() {
    let db = db().await;
    let expected = Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap();
    // `datetime()`/`CURRENT_TIMESTAMP` write `YYYY-MM-DD HH:MM:SS` (UTC)
    assert_eq!(decode(&db, "SELECT datetime('2024-05-01T12:00:00Z')").await.unwrap(), expected);
    assert_eq!(decode(&db, "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', '2024-05-01 12:00:00')").await.unwrap(), expected);
    let current = decode(&db, "SELECT CURRENT_TIMESTAMP").await.unwrap();
    assert!((current - Utc::now()).num_seconds().abs() < 5, "{current}");
}

#[tokio::test]
async fn sqlx_rejects_invalid_timestamps() {
    let db = db().await;
    assert!(decode(&db, "SELECT 'now'").await.is_err());
    assert!(decode(&db, "SELECT ''").await.is_err());
    assert!(decode(&db, "SELECT '2024-13-01T12:00:00Z'").await.is_err());
}

/// Why writes go through [`to_db`]: sqlx's own encoding is another format, which doesn't compare correctly with
/// the stored values as text.
#[tokio::test]
async fn sqlx_encodes_another_format() {
    let db = db().await;
    let t = Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap();
    let encoded: String = sqlx::query_scalar("SELECT ?").bind(t).fetch_one(&db).await.unwrap();
    assert_ne!(encoded, to_db(t));
    assert_eq!(to_db(t), "2024-05-01T12:00:00Z");
}

#[test]
fn from_db_rejects_invalid_values() {
    assert_eq!(from_db("2024-05-01T12:00:00Z"), Some(Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap()));
    assert_eq!(from_db("2024-05-01T14:00:00+02:00"), Some(Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap()));
    assert_eq!(from_db("now"), None);
    assert_eq!(from_db(""), None);
}
