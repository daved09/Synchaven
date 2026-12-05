//! Opening the SQLite database, schema migrations and write transactions.

use std::{path::Path, str::FromStr, time::Duration};

use anyhow::Context;
use sqlx::{
    migrate::Migrator,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions},
};

/// The schema migrations in `migrations/`, embedded at compile time
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// Connection settings shared by the server and the command line tools: foreign keys on, write-ahead log.
fn options(path: &Path) -> anyhow::Result<SqliteConnectOptions> {
    Ok(SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal))
}

/// Opens (and creates if needed) the server's database and brings its schema up to date.
pub async fn open_for_server(path: &Path) -> anyhow::Result<SqlitePool> {
    let options = options(path)?.create_if_missing(true).busy_timeout(Duration::from_secs(5));
    let db = SqlitePoolOptions::new().max_connections(8).connect_with(options).await.context("Cannot open database")?;
    MIGRATOR.run(&db).await.context("Migration failed")?;
    tracing::info!("Database schema up to date (migration {})", MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0));
    Ok(db)
}

/// Opens the database for a command line tool (one connection, a longer busy timeout because the server may be
/// writing). Without `create` the database must already exist.
pub async fn open_for_cli(path: &Path, create: bool) -> anyhow::Result<SqlitePool> {
    let options = options(path)?.create_if_missing(create).busy_timeout(Duration::from_secs(10));
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .with_context(|| format!("Cannot open database {}", path.display()))
}

/// Starts a transaction that writes. It takes the write lock right away (`BEGIN IMMEDIATE`) and waits for it with
/// the busy timeout; a plain (deferred) transaction that reads first and then writes fails at once with
/// "database is locked" when another connection has written in between.
pub async fn begin_write(db: &SqlitePool) -> Result<sqlx::Transaction<'static, sqlx::Sqlite>, sqlx::Error> {
    db.begin_with("BEGIN IMMEDIATE").await
}
