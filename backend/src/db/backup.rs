//! SQL for the JSON export and import of the whole database (see `crate::backup`). The tables are read and
//! written generically: by names from `sqlite_master` and column names from `pragma_table_info`.

use anyhow::bail;
use serde_json::{Map, Value};
use sqlx::{Column, Row, TypeInfo, ValueRef};

use super::{DbResult, Tx};

/// The application's tables in creation order (without SQLite-internal and sqlx tables).
pub async fn tables(tx: &mut Tx) -> DbResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' \
         AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx_%' ORDER BY rowid",
    )
    .fetch_all(tx.conn())
    .await?)
}

pub async fn columns(tx: &mut Tx, table: &str) -> DbResult<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT name FROM pragma_table_info(?) ORDER BY cid")
        .bind(table)
        .fetch_all(tx.conn())
        .await?)
}

fn quote(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

/// The last applied migration; `None` if there is none or it cannot be read.
pub async fn last_migration(tx: &mut Tx) -> Option<i64> {
    sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations WHERE success = 1")
        .fetch_one(tx.conn())
        .await
        .ok()
        .flatten()
}

/// All rows of a table as JSON objects. The events of calendars of the kind `skip_events_of_kind` are left out.
pub async fn dump_table(
    tx: &mut Tx,
    table: &str,
    skip_events_of_kind: &str,
) -> anyhow::Result<Vec<Map<String, Value>>> {
    let filter = if table == "events" {
        // Birthday events are regenerated from the contacts on import
        format!(" WHERE calendar_id NOT IN (SELECT id FROM calendars WHERE kind = '{skip_events_of_kind}')")
    } else {
        String::new()
    };
    let rows = sqlx::query(&format!("SELECT * FROM {}{filter}", quote(table))).fetch_all(tx.conn()).await?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let mut obj = Map::new();
        for (i, col) in row.columns().iter().enumerate() {
            let raw = row.try_get_raw(i)?;
            let value = if raw.is_null() {
                Value::Null
            } else {
                match raw.type_info().name() {
                    "INTEGER" => Value::from(row.try_get::<i64, _>(i)?),
                    "REAL" => Value::from(row.try_get::<f64, _>(i)?),
                    "TEXT" => Value::from(row.try_get::<String, _>(i)?),
                    other => bail!("Table {table}, column {}: type {other} is not supported", col.name()),
                }
            };
            obj.insert(col.name().to_string(), value);
        }
        out.push(obj);
    }
    Ok(out)
}

// ---------- Import ----------

/// Foreign keys are only checked on COMMIT.
pub async fn defer_foreign_keys(tx: &mut Tx) -> DbResult<()> {
    sqlx::query("PRAGMA defer_foreign_keys = ON").execute(tx.conn()).await?;
    Ok(())
}

pub async fn count_rows(tx: &mut Tx, table: &str) -> DbResult<i64> {
    Ok(sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {}", quote(table))).fetch_one(tx.conn()).await?)
}

pub async fn clear_table(tx: &mut Tx, table: &str) -> DbResult<()> {
    sqlx::query(&format!("DELETE FROM {}", quote(table))).execute(tx.conn()).await?;
    Ok(())
}

/// Inserts a row with the given columns (a subset of the keys of `row`).
pub async fn insert_row(tx: &mut Tx, table: &str, cols: &[&String], row: &Map<String, Value>) -> DbResult<()> {
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        quote(table),
        cols.iter().map(|c| quote(c)).collect::<Vec<_>>().join(", "),
        vec!["?"; cols.len()].join(", ")
    );
    let mut query = sqlx::query(&sql);
    for col in cols {
        query = match &row[col.as_str()] {
            Value::Null => query.bind(None::<String>),
            Value::Bool(b) => query.bind(i64::from(*b)),
            Value::Number(num) => match num.as_i64() {
                Some(i) => query.bind(i),
                None => query.bind(num.as_f64()),
            },
            Value::String(s) => query.bind(s.as_str()),
            // Should not happen; store as JSON text instead of aborting
            other => query.bind(other.to_string()),
        };
    }
    query.execute(tx.conn()).await?;
    Ok(())
}

pub async fn has_admin(tx: &mut Tx) -> DbResult<bool> {
    let has_admin: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM users WHERE is_admin = 1 LIMIT 1").fetch_optional(tx.conn()).await?;
    Ok(has_admin.is_some())
}

/// Makes the oldest account an administrator; `true` if there was one.
pub async fn promote_oldest_admin(tx: &mut Tx) -> DbResult<bool> {
    let promoted = sqlx::query(
        "UPDATE users SET is_admin = 1 WHERE id = (SELECT id FROM users ORDER BY created_at, rowid LIMIT 1)",
    )
    .execute(tx.conn())
    .await?;
    Ok(promoted.rows_affected() > 0)
}
