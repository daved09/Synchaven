//! Export and import of the whole database as JSON – from the admin page or the command line ([`cli`]).
//!
//! Intended as a backup before updates: if a migration fails, the old database is set aside,
//! and on import the new version creates an empty database with the current schema and loads the data.
//!
//! The format is deliberately schema-independent: each table is a list of objects with column names.
//! On import, only tables and columns that exist in the current schema are taken over; missing columns
//! get their default value. Anything skipped is reported as a warning.
//!
//! The events in the birthday calendar are not exported: they are derived from the contacts and are
//! regenerated on import. The birthday calendar itself (color, visibility, reminders) stays in the export.
//!
//! The TOTP secrets are encrypted in the database with a key outside of it (see [`crate::crypto`]); the export
//! contains them decrypted, so it can be imported on a server with a different key. On import they are encrypted
//! again (web UI: right away, command line: on the next server start). Keep exports as safe as the database itself.
//!
//! Push subscriptions are missing as well (`NOT_EXPORTED`): they belong to individual browsers and to the VAPID key
//! in the data directory. The web UI re-registers a subscription that is still enabled the next time it is opened.

mod cli;

use crate::{
    crypto::SecretBox,
    db::{self, Db, DbError, Tx},
    i18n::tr,
};
use std::collections::BTreeMap;

use anyhow::{Context, bail};

pub use cli::run_cli;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const FORMAT: &str = "synchaven-export";

/// Tables that are neither exported nor imported (not even from older exports that contain them)
const NOT_EXPORTED: &[&str] = &["push_subscriptions"];
const FORMAT_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
pub struct Export {
    format: String,
    format_version: u32,
    app_version: String,
    exported_at: String,
    /// Last applied migration of the exported database (for information only)
    migration: Option<i64>,
    tables: BTreeMap<String, Vec<Map<String, Value>>>,
}

/// Reads all tables in one read transaction – a consistent state, even while the server is running.
/// `secrets` decrypts the TOTP secrets; without it, an export of accounts with two-factor authentication fails.
pub async fn export_db(db: &Db, secrets: Option<&SecretBox>) -> anyhow::Result<(Export, Vec<String>)> {
    let mut tx = db.begin_read().await?;
    let mut tables_out = BTreeMap::new();
    let mut summary = Vec::new();
    for table in db::backup::tables(&mut tx).await? {
        if NOT_EXPORTED.contains(&table.as_str()) {
            continue;
        }
        let mut out = db::backup::dump_table(&mut tx, &table, crate::birthdays::KIND).await?;
        if table == "users" {
            for obj in &mut out {
                decrypt_secrets(obj, secrets)?;
            }
        }
        summary.push(format!("{table}: {}", out.len()));
        tables_out.insert(table, out);
    }
    let export = Export {
        format: FORMAT.into(),
        format_version: FORMAT_VERSION,
        app_version: env!("SYNCHAVEN_VERSION").into(),
        exported_at: chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string(),
        migration: db::backup::last_migration(&mut tx).await,
        tables: tables_out,
    };
    tx.rollback().await?;
    Ok((export, summary))
}

const SECRET_COLUMNS: [&str; 2] = ["totp_secret", "totp_pending_secret"];

fn decrypt_secrets(user: &mut Map<String, Value>, secrets: Option<&SecretBox>) -> anyhow::Result<()> {
    let id = user.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
    for col in SECRET_COLUMNS {
        let Some(Value::String(stored)) = user.get(col) else { continue };
        if !crate::crypto::is_encrypted(stored) {
            continue;
        }
        let Some(secrets) = secrets else {
            bail!(
                "The key for the two-factor secrets is missing (TOTP_ENCRYPTION_KEY or totp_key in the data directory)"
            )
        };
        let plain = secrets.decrypt(&id, stored).with_context(|| format!("Account {id}"))?;
        user.insert(col.to_string(), Value::String(plain));
    }
    Ok(())
}

/// Reads and validates an export.
pub fn parse(json: &[u8]) -> Result<Export, ImportError> {
    let export: Export =
        serde_json::from_slice(json).map_err(|e| ImportError::Invalid(tr!("backup.invalid_file", error = e)))?;
    if export.format != FORMAT {
        return Err(ImportError::Invalid(tr!("backup.wrong_format", format = format!("{:?}", export.format))));
    }
    if export.format_version > FORMAT_VERSION {
        return Err(ImportError::Invalid(tr!(
            "backup.newer_version",
            version = export.format_version,
            supported = FORMAT_VERSION
        )));
    }
    Ok(export)
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
#[schema(as = DbImportReport)]
pub struct ImportReport {
    /// Number of imported entries per table, e.g. "events: 12"
    pub summary: Vec<String>,
    /// Skipped tables and columns
    pub warnings: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// File unusable or data doesn't fit (e.g. violated foreign keys)
    #[error("{0}")]
    Invalid(String),
    /// The database already contains data and `replace` is not set
    #[error("{0}")]
    NotEmpty(String),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl From<ImportError> for crate::error::AppError {
    fn from(e: ImportError) -> Self {
        match e {
            ImportError::Invalid(m) => Self::BadRequest(m),
            ImportError::NotEmpty(m) => Self::Conflict(m),
            ImportError::Other(e) => Self::Internal(e),
        }
    }
}

impl From<DbError> for ImportError {
    fn from(e: DbError) -> Self {
        Self::Other(e.into())
    }
}

/// Loads an export in a single transaction: all or nothing.
/// The schema must already be current (migrations have run).
pub async fn import_db(db: &Db, export: &Export, replace: bool) -> Result<ImportReport, ImportError> {
    // IMMEDIATE: take the write lock right away so the running server doesn't write in between.
    // If `import_rows` fails, dropping `tx` rolls the transaction back.
    let mut tx = db.begin_write().await?;
    let report = import_rows(&mut tx, export, replace).await?;
    // Deferred foreign keys are checked on COMMIT; a failed COMMIT is rolled back.
    tx.commit().await.map_err(|e| ImportError::Invalid(tr!("backup.inconsistent", error = e)))?;
    Ok(report)
}

async fn import_rows(tx: &mut Tx, export: &Export, replace: bool) -> Result<ImportReport, ImportError> {
    let mut warnings = Vec::new();
    db::backup::defer_foreign_keys(tx).await?;
    // Read before anything is deleted, see the end of the function
    let served_rev = db::users::max_data_rev(tx).await?;
    let target_tables = db::backup::tables(tx).await?;

    let mut non_empty = Vec::new();
    for table in &target_tables {
        let n = db::backup::count_rows(tx, table).await?;
        if n > 0 {
            non_empty.push(format!("{table}: {n}"));
        }
    }
    if !non_empty.is_empty() {
        if !replace {
            return Err(ImportError::NotEmpty(tr!("backup.not_empty", tables = non_empty.join(", "))));
        }
        for table in &target_tables {
            db::backup::clear_table(tx, table).await?;
        }
    }

    for table in export.tables.keys().filter(|t| !target_tables.contains(t) && !NOT_EXPORTED.contains(&t.as_str())) {
        warnings.push(tr!("backup.table_gone", table = table, count = export.tables[table].len()));
    }

    let mut summary = Vec::new();
    for table in target_tables.iter().filter(|t| !NOT_EXPORTED.contains(&t.as_str())) {
        let Some(rows) = export.tables.get(table) else {
            warnings.push(tr!("backup.table_missing", table = table));
            continue;
        };
        let target_cols = db::backup::columns(tx, table).await?;
        let mut skipped = std::collections::BTreeSet::new();
        for (n, row) in rows.iter().enumerate() {
            let cols: Vec<&String> = row.keys().filter(|c| target_cols.contains(c)).collect();
            skipped.extend(row.keys().filter(|c| !target_cols.contains(c)).cloned());
            if cols.is_empty() {
                continue;
            }
            db::backup::insert_row(tx, table, &cols, row).await.map_err(|e| {
                ImportError::Invalid(tr!("backup.insert_failed", table = table, row = n + 1, error = e))
            })?;
        }
        if !skipped.is_empty() {
            warnings.push(tr!(
                "backup.columns_gone",
                table = table,
                columns = skipped.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
        summary.push(format!("{table}: {}", rows.len()));
    }

    // Older exports don't know is_admin yet: then, as in the migration, the oldest account becomes administrator.
    if !db::backup::has_admin(tx).await? && db::backup::promote_oldest_admin(tx).await? {
        warnings.push(tr!("backup.admin_promoted"));
    }

    // Generate birthday events from the contacts (older exports already contain them, in which case they stay)
    let contacts = db::contacts::all_ids(&mut *tx).await?;
    for id in &contacts {
        crate::birthdays::sync_contact(tx, id)
            .await
            .map_err(|e| ImportError::Other(anyhow::Error::new(e).context("Birthday calendar")))?;
    }
    let birthdays = db::birthdays::count_events(&mut *tx).await?;
    summary.push(tr!("backup.birthdays_summary", count = birthdays));

    // The import may rewind the change counters; ETags must not repeat. After everything that fires triggers.
    db::users::raise_data_revs(tx, served_rev + 1).await?;

    Ok(ImportReport { summary, warnings })
}
