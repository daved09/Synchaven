//! SQL for address books and contacts – shared by the REST API and CardDAV.
//!
//! Every change to a contact increments its address book's `revision` (the CardDAV `getctag`) and brings the
//! contact's birthday event up to date.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqliteConnection, SqlitePool};

use super::rules::{Indexed, etag_of};
use crate::{
    error::{AppError, AppResult},
    time,
};

#[derive(Debug, Clone, FromRow)]
pub struct AddressBookRow {
    pub id: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub user_id: String,
    pub name: String,
    pub description: String,
    pub revision: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ContactRow {
    pub id: String,
    pub addressbook_id: String,
    pub uid: String,
    pub href: String,
    pub etag: String,
    pub vcard: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub kind: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub full_name: String,
    #[expect(dead_code, reason = "read with `SELECT *`, not used yet")]
    pub search: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

// ---------- Address books ----------

pub async fn create_book(db: &SqlitePool, user_id: &str, id: &str, name: &str, description: &str) -> AppResult<()> {
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO addressbooks (id, user_id, name, description, revision, created_at, updated_at) VALUES (?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(description)
    .bind(&now)
    .bind(&now)
    .execute(db)
    .await?;
    Ok(())
}

/// Creates the address book only if the user has none yet. One statement, so two concurrent first requests
/// cannot both create one.
pub(super) async fn create_first_book(
    conn: &mut SqliteConnection,
    user_id: &str,
    id: &str,
    name: &str,
) -> AppResult<()> {
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO addressbooks (id, user_id, name, description, revision, created_at, updated_at)
         SELECT ?, ?, ?, '', 0, ?, ? WHERE NOT EXISTS (SELECT 1 FROM addressbooks WHERE user_id = ?)",
    )
    .bind(id)
    .bind(user_id)
    .bind(name)
    .bind(&now)
    .bind(&now)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn list_books(db: &SqlitePool, user_id: &str) -> AppResult<Vec<AddressBookRow>> {
    Ok(sqlx::query_as::<_, AddressBookRow>("SELECT * FROM addressbooks WHERE user_id = ? ORDER BY created_at, name")
        .bind(user_id)
        .fetch_all(db)
        .await?)
}

pub async fn owned_book<'e, E>(db: E, user_id: &str, id: &str) -> AppResult<AddressBookRow>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, AddressBookRow>("SELECT * FROM addressbooks WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(db)
        .await?
        .ok_or(AppError::NotFound)
}

/// Does an address book with this ID exist (of any user)?
pub async fn book_exists(db: &SqlitePool, id: &str) -> AppResult<bool> {
    let found: Option<String> =
        sqlx::query_scalar("SELECT id FROM addressbooks WHERE id = ?").bind(id).fetch_optional(db).await?;
    Ok(found.is_some())
}

/// New name and description; sync clients see the change through the incremented revision.
pub async fn update_book(db: &SqlitePool, id: &str, name: &str, description: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE addressbooks SET name = ?, description = ?, revision = revision + 1, updated_at = ? WHERE id = ?",
    )
    .bind(name)
    .bind(description)
    .bind(time::to_db(time::now()))
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Contacts are deleted along with it via ON DELETE CASCADE.
pub async fn delete_book(db: &SqlitePool, id: &str) -> AppResult<()> {
    sqlx::query("DELETE FROM addressbooks WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}

/// Number of contacts (without groups) per address book
pub(super) async fn contact_counts(db: &SqlitePool, user_id: &str) -> AppResult<HashMap<String, i64>> {
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT c.addressbook_id, COUNT(*) FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id
         WHERE b.user_id = ? AND c.kind <> 'group' GROUP BY c.addressbook_id",
    )
    .bind(user_id)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Increment the change counter so sync clients notice the change.
async fn bump(conn: &mut SqliteConnection, book_id: &str) -> AppResult<()> {
    sqlx::query("UPDATE addressbooks SET revision = revision + 1, updated_at = ? WHERE id = ?")
        .bind(time::to_db(time::now()))
        .bind(book_id)
        .execute(conn)
        .await?;
    Ok(())
}

// ---------- Contacts ----------

pub(super) async fn owned_contact<'e, E>(db: E, user_id: &str, id: &str) -> AppResult<ContactRow>
where
    E: sqlx::Executor<'e, Database = sqlx::Sqlite>,
{
    sqlx::query_as::<_, ContactRow>(
        "SELECT c.* FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id WHERE c.id = ? AND b.user_id = ?",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::NotFound)
}

/// The user's contacts (without groups) by name, optionally of one address book and matching a `LIKE` pattern
/// on the search column.
pub(super) async fn search(
    db: &SqlitePool,
    user_id: &str,
    book_id: Option<&str>,
    pattern: Option<&str>,
) -> AppResult<Vec<ContactRow>> {
    Ok(sqlx::query_as::<_, ContactRow>(
        "SELECT c.* FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id
         WHERE b.user_id = ? AND c.kind <> 'group'
           AND (? IS NULL OR c.addressbook_id = ?)
           AND (? IS NULL OR c.search LIKE ? ESCAPE '\\')
         ORDER BY c.full_name COLLATE NOCASE",
    )
    .bind(user_id)
    .bind(book_id)
    .bind(book_id)
    .bind(pattern)
    .bind(pattern)
    .fetch_all(db)
    .await?)
}

/// All of the user's contacts (groups too) whose search column matches a `LIKE` pattern
pub(super) async fn matching(conn: &mut SqliteConnection, user_id: &str, pattern: &str) -> AppResult<Vec<ContactRow>> {
    Ok(sqlx::query_as::<_, ContactRow>(
        "SELECT c.* FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id
         WHERE b.user_id = ? AND c.search LIKE ? ESCAPE '\\'",
    )
    .bind(user_id)
    .bind(pattern)
    .fetch_all(conn)
    .await?)
}

/// vCard texts of an address book, sorted by name
pub(super) async fn vcards(db: &SqlitePool, book_id: &str) -> AppResult<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT vcard FROM contacts WHERE addressbook_id = ? ORDER BY full_name COLLATE NOCASE")
        .bind(book_id)
        .fetch_all(db)
        .await?)
}

pub async fn find_by_uid(conn: &mut SqliteConnection, book_id: &str, uid: &str) -> AppResult<Option<ContactRow>> {
    Ok(sqlx::query_as::<_, ContactRow>("SELECT * FROM contacts WHERE addressbook_id = ? AND uid = ?")
        .bind(book_id)
        .bind(uid)
        .fetch_optional(conn)
        .await?)
}

pub(super) async fn href_taken(conn: &mut SqliteConnection, book_id: &str, href: &str) -> AppResult<bool> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE addressbook_id = ? AND href = ?")
        .bind(book_id)
        .bind(href)
        .fetch_one(conn)
        .await?;
    Ok(n > 0)
}

pub async fn insert(
    conn: &mut SqliteConnection,
    book_id: &str,
    href: &str,
    text: &str,
    idx: &Indexed,
) -> AppResult<String> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = time::to_db(time::now());
    sqlx::query("INSERT INTO contacts (id, addressbook_id, uid, href, etag, vcard, kind, full_name, search, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(book_id)
        .bind(&idx.uid)
        .bind(href)
        .bind(etag_of(text))
        .bind(text)
        .bind(&idx.kind)
        .bind(&idx.full_name)
        .bind(&idx.search)
        .bind(&now)
        .bind(&now)
        .execute(&mut *conn)
        .await?;
    bump(conn, book_id).await?;
    crate::birthdays::sync_contact(conn, &id).await?;
    Ok(id)
}

pub async fn update(conn: &mut SqliteConnection, row: &ContactRow, text: &str, idx: &Indexed) -> AppResult<()> {
    sqlx::query("UPDATE contacts SET uid = ?, etag = ?, vcard = ?, kind = ?, full_name = ?, search = ?, updated_at = ? WHERE id = ?")
        .bind(&idx.uid)
        .bind(etag_of(text))
        .bind(text)
        .bind(&idx.kind)
        .bind(&idx.full_name)
        .bind(&idx.search)
        .bind(time::to_db(time::now()))
        .bind(&row.id)
        .execute(&mut *conn)
        .await?;
    bump(conn, &row.addressbook_id).await?;
    crate::birthdays::sync_contact(conn, &row.id).await
}

/// Moves a contact to another address book under the resource name `href`; the old book notices it is gone.
/// The new book is bumped by the [`update`] that follows.
pub(super) async fn move_to_book(
    conn: &mut SqliteConnection,
    row: &ContactRow,
    book_id: &str,
    href: &str,
) -> AppResult<()> {
    sqlx::query("UPDATE contacts SET addressbook_id = ?, href = ? WHERE id = ?")
        .bind(book_id)
        .bind(href)
        .bind(&row.id)
        .execute(&mut *conn)
        .await?;
    bump(conn, &row.addressbook_id).await
}

/// An associated birthday event is deleted along with it via `ON DELETE CASCADE`.
pub async fn delete(conn: &mut SqliteConnection, row: &ContactRow) -> AppResult<()> {
    sqlx::query("DELETE FROM contacts WHERE id = ?").bind(&row.id).execute(&mut *conn).await?;
    bump(conn, &row.addressbook_id).await
}
