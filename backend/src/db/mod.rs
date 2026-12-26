//! The only module that talks to the database.
//!
//! Everything else in the crate goes through the functions in the submodules (one per area: `users`, `tasks`,
//! `contacts`, …), which hold all SQL and the row types. No other file may name `sqlx`; the architecture test
//! (`test/architecture.rs`) and the `disallowed-*` lints in `clippy.toml` enforce it.
//!
//! The functions take where to run as their first argument:
//!
//! - `&Db` – the connection pool: a single statement or a read outside of a transaction;
//! - `&mut Tx` – inside the write transaction of the caller (see [`begin_write`]);
//! - `impl Into<Access>` – either of the two (call [`Access::by_ref`] to hand it on more than once).
//!
//! Domain modules own the transaction boundaries and the rules; this module only stores and loads.
//! Errors are [`DbError`]; they turn into an [`crate::error::AppError`] with `?`.

// This is where sqlx is used (see `clippy.toml`)
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

pub mod app_passwords;
pub mod backup;
pub mod birthdays;
pub mod calendars;
pub mod contacts;
mod error;
pub mod events;
pub mod push;
pub mod settings;
pub mod subscriptions;
pub mod tasks;
mod types;
pub mod users;

use std::{
    path::{Path, PathBuf},
    str::FromStr,
    time::Duration,
};

use anyhow::Context;
use sqlx::{
    Sqlite, SqliteConnection,
    migrate::Migrator,
    pool::PoolConnection,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions},
};

pub use error::{DbError, DbResult};

/// The schema migrations in `migrations/`, embedded at compile time
static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// The database: a pool of connections.
#[derive(Clone)]
pub struct Db {
    pool: SqlitePool,
}

/// A write transaction (see [`begin_write`]). Dropping it without [`Tx::commit`] rolls everything back.
pub struct Tx(sqlx::Transaction<'static, Sqlite>);

impl Tx {
    pub async fn commit(self) -> DbResult<()> {
        Ok(self.0.commit().await?)
    }

    pub async fn rollback(self) -> DbResult<()> {
        Ok(self.0.rollback().await?)
    }

    fn conn(&mut self) -> &mut SqliteConnection {
        &mut self.0
    }
}

/// Where a database function runs: on the pool or inside a transaction.
pub struct Access<'a>(Target<'a>);

enum Target<'a> {
    Pool(&'a SqlitePool),
    Conn(&'a mut SqliteConnection),
}

impl<'a> From<&'a Db> for Access<'a> {
    fn from(db: &'a Db) -> Self {
        Access(Target::Pool(&db.pool))
    }
}

impl<'a> From<&'a mut Tx> for Access<'a> {
    fn from(tx: &'a mut Tx) -> Self {
        Access(Target::Conn(tx.conn()))
    }
}

impl Access<'_> {
    /// Borrows this access to use it for several calls.
    pub fn by_ref(&mut self) -> Access<'_> {
        Access(match &mut self.0 {
            Target::Pool(pool) => Target::Pool(pool),
            Target::Conn(conn) => Target::Conn(conn),
        })
    }
}

impl<'a> Access<'a> {
    async fn acquire(self) -> DbResult<Handle<'a>> {
        Ok(match self.0 {
            Target::Pool(pool) => Handle::Pooled(pool.acquire().await?),
            Target::Conn(conn) => Handle::Borrowed(conn),
        })
    }
}

/// A connection to run statements on (pooled or borrowed from the transaction).
enum Handle<'a> {
    Pooled(PoolConnection<Sqlite>),
    Borrowed(&'a mut SqliteConnection),
}

impl std::ops::Deref for Handle<'_> {
    type Target = SqliteConnection;
    fn deref(&self) -> &SqliteConnection {
        match self {
            Handle::Pooled(c) => c,
            Handle::Borrowed(c) => c,
        }
    }
}

impl std::ops::DerefMut for Handle<'_> {
    fn deref_mut(&mut self) -> &mut SqliteConnection {
        match self {
            Handle::Pooled(c) => c,
            Handle::Borrowed(c) => c,
        }
    }
}

/// Connection settings shared by the server and the command line tools: foreign keys on, write-ahead log.
/// The files become readable for their owner only; SQLite creates new `-wal`/`-shm` files with the mode of the database.
fn options(path: &Path) -> anyhow::Result<SqliteConnectOptions> {
    for suffix in ["", "-wal", "-shm"] {
        let file = PathBuf::from(format!("{}{suffix}", path.display()));
        if file.exists()
            && let Err(e) = crate::fsutil::restrict(&file)
        {
            // Not fatal: some file systems and bind mounts have no permissions
            tracing::warn!("Cannot restrict the permissions of {}: {e}", file.display());
        }
    }
    Ok(SqliteConnectOptions::from_str(&format!("sqlite://{}", path.display()))?
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal))
}

/// Creates the database file if it is missing (an empty file is an empty database), readable for its owner only.
fn create_private(path: &Path) -> anyhow::Result<()> {
    if !path.exists() {
        crate::fsutil::write_private(path, b"").with_context(|| format!("Cannot create {}", path.display()))?;
    }
    Ok(())
}

/// Opens (and creates if needed) the server's database and brings its schema up to date.
pub async fn open_for_server(path: &Path) -> anyhow::Result<Db> {
    create_private(path)?;
    let options = options(path)?.busy_timeout(Duration::from_secs(5));
    let pool =
        SqlitePoolOptions::new().max_connections(8).connect_with(options).await.context("Cannot open database")?;
    let db = Db { pool };
    db.migrate().await.context("Migration failed")?;
    tracing::info!("Database schema up to date (migration {})", MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0));
    Ok(db)
}

/// Opens the database for a command line tool (one connection, a longer busy timeout because the server may be
/// writing). Without `create` the database must already exist.
pub async fn open_for_cli(path: &Path, create: bool) -> anyhow::Result<Db> {
    if create {
        create_private(path)?;
    }
    let options = options(path)?.busy_timeout(Duration::from_secs(10));
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .with_context(|| format!("Cannot open database {}", path.display()))?;
    Ok(Db { pool })
}

impl Db {
    /// A migrated database in memory (one connection, as every connection would get its own database), for tests.
    #[cfg(test)]
    pub(crate) async fn open_in_memory() -> Db {
        let options = SqliteConnectOptions::from_str("sqlite::memory:").unwrap().foreign_keys(true);
        let pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await.unwrap();
        let db = Db { pool };
        db.migrate().await.unwrap();
        db
    }

    /// The pool, for tests that set up or check data with their own SQL.
    #[cfg(test)]
    pub(crate) fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Starts a transaction that writes. It takes the write lock right away (`BEGIN IMMEDIATE`) and waits for it
    /// with the busy timeout; a plain (deferred) transaction that reads first and then writes fails at once with
    /// "database is locked" when another connection has written in between. Use it for every write transaction.
    pub async fn begin_write(&self) -> DbResult<Tx> {
        Ok(Tx(self.pool.begin_with("BEGIN IMMEDIATE").await?))
    }

    /// Starts a read transaction: everything read in it is one consistent state, even while others write.
    pub async fn begin_read(&self) -> DbResult<Tx> {
        Ok(Tx(self.pool.begin().await?))
    }

    /// Brings the schema of the database up to date.
    pub async fn migrate(&self) -> anyhow::Result<()> {
        MIGRATOR.run(&self.pool).await?;
        Ok(())
    }

    /// Closes all connections (checkpoints the write-ahead log).
    pub async fn close(&self) {
        self.pool.close().await;
    }
}
