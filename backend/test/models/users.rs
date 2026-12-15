use super::*;
use chrono::TimeZone;
use sqlx::sqlite::SqlitePoolOptions;

async fn db() -> sqlx::SqlitePool {
    let db = SqlitePoolOptions::new().max_connections(1).connect("sqlite::memory:").await.unwrap();
    crate::db::MIGRATOR.run(&db).await.unwrap();
    db
}

#[test]
fn view_mode_and_language_use_lowercase_names_in_json() {
    assert_eq!(serde_json::to_value(ViewMode::Month).unwrap(), "month");
    assert_eq!(serde_json::to_value(ViewMode::List).unwrap(), "list");
    assert_eq!(serde_json::to_value(Language::De).unwrap(), "de");
    assert_eq!(serde_json::from_str::<ViewMode>("\"week\"").unwrap(), ViewMode::Week);
    assert_eq!(serde_json::from_str::<Language>("\"en\"").unwrap(), Language::En);
    assert!(serde_json::from_str::<ViewMode>("\"year\"").is_err());
    assert!(serde_json::from_str::<ViewMode>("\"Month\"").is_err());
    assert!(serde_json::from_str::<Language>("\"fr\"").is_err());
}

#[test]
fn view_mode_parses_its_names() {
    for view in [ViewMode::Month, ViewMode::Week, ViewMode::Day, ViewMode::List] {
        assert_eq!(ViewMode::parse(serde_json::to_value(view).unwrap().as_str().unwrap()), Some(view));
    }
    assert_eq!(ViewMode::parse("year"), None);
    assert_eq!(ViewMode::parse(""), None);
}

#[tokio::test]
async fn view_mode_and_language_are_stored_as_lowercase_text() {
    let db = db().await;
    let stored: (String, String) =
        sqlx::query_as("SELECT ?, ?").bind(ViewMode::Week).bind(Language::En).fetch_one(&db).await.unwrap();
    assert_eq!(stored, ("week".to_string(), "en".to_string()));
    let read: (ViewMode, Language) = sqlx::query_as("SELECT 'day', 'de'").fetch_one(&db).await.unwrap();
    assert_eq!(read, (ViewMode::Day, Language::De));
    assert!(sqlx::query_scalar::<_, ViewMode>("SELECT 'year'").fetch_one(&db).await.is_err());
    assert!(sqlx::query_scalar::<_, Language>("SELECT 'fr'").fetch_one(&db).await.is_err());
}

#[tokio::test]
async fn user_row_reads_the_column_defaults() {
    let db = db().await;
    sqlx::query(
        "INSERT INTO users (id, email, name, password_hash, created_at, updated_at)
         VALUES ('u', 'u@example.org', 'U', 'x', '2024-05-01T12:00:00Z', '2024-05-01T12:00:00Z')",
    )
    .execute(&db)
    .await
    .unwrap();
    let user = sqlx::query_as::<_, UserRow>("SELECT * FROM users").fetch_one(&db).await.unwrap();
    assert_eq!((user.default_view, user.language), (ViewMode::Month, Language::De));
    assert_eq!(user.created_at, Utc.with_ymd_and_hms(2024, 5, 1, 12, 0, 0).unwrap());

    // A broken value is an error instead of a silent default
    sqlx::query("UPDATE users SET default_view = 'year'").execute(&db).await.unwrap();
    assert!(sqlx::query_as::<_, UserRow>("SELECT * FROM users").fetch_one(&db).await.is_err());
}

#[test]
fn user_row_debug_hides_secrets() {
    let user = UserRow {
        id: "u".into(),
        email: "anna@example.org".into(),
        name: "Anna".into(),
        password_hash: "$argon2id$secret-hash".into(),
        default_view: ViewMode::Month,
        language: Language::De,
        created_at: DateTime::UNIX_EPOCH,
        is_admin: false,
        disabled: false,
        totp_secret: Some("JBSWY3DPEHPK3PXP".into()),
    };
    let text = format!("{user:?}");
    assert!(text.contains("anna@example.org"), "{text}");
    assert!(text.contains("[redacted]"), "{text}");
    assert!(!text.contains("secret-hash") && !text.contains("JBSWY3DPEHPK3PXP"), "{text}");
    let without_totp = UserRow { totp_secret: None, ..user };
    assert!(format!("{without_totp:?}").contains("totp_secret: None"));
}
