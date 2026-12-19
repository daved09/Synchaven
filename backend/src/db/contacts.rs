//! SQL for address books and contacts – shared by the REST API and CardDAV.
//!
//! Every change to a contact increments its address book's `revision` (the CardDAV `getctag`). Bringing the
//! contact's birthday event up to date is up to the caller (see `contacts::insert_contact`).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{Access, DbError, DbResult, Tx};
use crate::time;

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

/// Metadata (and optionally the card) of a contact, as listed by CardDAV.
#[derive(Debug, FromRow)]
pub struct ObjMeta {
    pub href: String,
    pub etag: String,
    pub size: i64,
    pub updated_at: DateTime<Utc>,
    pub vcard: Option<String>,
}

/// What is stored of a contact besides its IDs and timestamps; derived from the card by the caller.
pub struct ContactValues<'a> {
    pub uid: &'a str,
    pub etag: &'a str,
    pub vcard: &'a str,
    pub kind: &'a str,
    pub full_name: &'a str,
    pub search: &'a str,
}

// ---------- Address books ----------

pub async fn create_book(
    on: impl Into<Access<'_>>,
    user_id: &str,
    id: &str,
    name: &str,
    description: &str,
) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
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
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Creates the address book only if the user has none yet. One statement, so two concurrent first requests
/// cannot both create one.
pub async fn create_first_book(on: impl Into<Access<'_>>, user_id: &str, id: &str, name: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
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
    .execute(&mut *c)
    .await?;
    Ok(())
}

pub async fn list_books(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<AddressBookRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, AddressBookRow>("SELECT * FROM addressbooks WHERE user_id = ? ORDER BY created_at, name")
        .bind(user_id)
        .fetch_all(&mut *c)
        .await?)
}

pub async fn owned_book(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<AddressBookRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, AddressBookRow>("SELECT * FROM addressbooks WHERE id = ? AND user_id = ?")
        .bind(id)
        .bind(user_id)
        .fetch_optional(&mut *c)
        .await?
        .ok_or_else(DbError::not_found)
}

/// Does an address book with this ID exist (of any user)?
pub async fn book_exists(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let found: Option<String> =
        sqlx::query_scalar("SELECT id FROM addressbooks WHERE id = ?").bind(id).fetch_optional(&mut *c).await?;
    Ok(found.is_some())
}

/// New name and description; sync clients see the change through the incremented revision.
pub async fn update_book(on: impl Into<Access<'_>>, id: &str, name: &str, description: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query(
        "UPDATE addressbooks SET name = ?, description = ?, revision = revision + 1, updated_at = ? WHERE id = ?",
    )
    .bind(name)
    .bind(description)
    .bind(time::to_db(time::now()))
    .bind(id)
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// Contacts are deleted along with it via ON DELETE CASCADE.
pub async fn delete_book(on: impl Into<Access<'_>>, id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM addressbooks WHERE id = ?").bind(id).execute(&mut *c).await?;
    Ok(())
}

/// Number of contacts (without groups) per address book
pub async fn contact_counts(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<HashMap<String, i64>> {
    let mut c = on.into().acquire().await?;
    let rows: Vec<(String, i64)> = sqlx::query_as(
        "SELECT c.addressbook_id, COUNT(*) FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id
         WHERE b.user_id = ? AND c.kind <> 'group' GROUP BY c.addressbook_id",
    )
    .bind(user_id)
    .fetch_all(&mut *c)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Increment the change counter so sync clients notice the change.
async fn bump(tx: &mut Tx, book_id: &str) -> DbResult<()> {
    sqlx::query("UPDATE addressbooks SET revision = revision + 1, updated_at = ? WHERE id = ?")
        .bind(time::to_db(time::now()))
        .bind(book_id)
        .execute(tx.conn())
        .await?;
    Ok(())
}

// ---------- Contacts ----------

pub async fn owned_contact(on: impl Into<Access<'_>>, user_id: &str, id: &str) -> DbResult<ContactRow> {
    let mut c = on.into().acquire().await?;
    sqlx::query_as::<_, ContactRow>(
        "SELECT c.* FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id WHERE c.id = ? AND b.user_id = ?",
    )
    .bind(id)
    .bind(user_id)
    .fetch_optional(&mut *c)
    .await?
    .ok_or_else(DbError::not_found)
}

/// The user's contacts (without groups) by name, optionally of one address book and matching a `LIKE` pattern
/// on the search column.
pub async fn search(
    on: impl Into<Access<'_>>,
    user_id: &str,
    book_id: Option<&str>,
    pattern: Option<&str>,
) -> DbResult<Vec<ContactRow>> {
    let mut c = on.into().acquire().await?;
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
    .fetch_all(&mut *c)
    .await?)
}

/// All of the user's contacts (groups too) whose search column matches a `LIKE` pattern
pub async fn matching(tx: &mut Tx, user_id: &str, pattern: &str) -> DbResult<Vec<ContactRow>> {
    Ok(sqlx::query_as::<_, ContactRow>(
        "SELECT c.* FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id
         WHERE b.user_id = ? AND c.search LIKE ? ESCAPE '\\'",
    )
    .bind(user_id)
    .bind(pattern)
    .fetch_all(tx.conn())
    .await?)
}

/// vCard texts of an address book, sorted by name
pub async fn vcards(on: impl Into<Access<'_>>, book_id: &str) -> DbResult<Vec<String>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT vcard FROM contacts WHERE addressbook_id = ? ORDER BY full_name COLLATE NOCASE")
        .bind(book_id)
        .fetch_all(&mut *c)
        .await?)
}

pub async fn find_by_uid(tx: &mut Tx, book_id: &str, uid: &str) -> DbResult<Option<ContactRow>> {
    Ok(sqlx::query_as::<_, ContactRow>("SELECT * FROM contacts WHERE addressbook_id = ? AND uid = ?")
        .bind(book_id)
        .bind(uid)
        .fetch_optional(tx.conn())
        .await?)
}

pub async fn href_taken(tx: &mut Tx, book_id: &str, href: &str) -> DbResult<bool> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE addressbook_id = ? AND href = ?")
        .bind(book_id)
        .bind(href)
        .fetch_one(tx.conn())
        .await?;
    Ok(n > 0)
}

/// Inserts a contact (with the given ID, else a new one) and increments its book's revision. Returns the ID.
pub async fn insert(
    tx: &mut Tx,
    id: Option<&str>,
    book_id: &str,
    href: &str,
    v: &ContactValues<'_>,
) -> DbResult<String> {
    let id = id.map_or_else(|| uuid::Uuid::new_v4().to_string(), str::to_string);
    let now = time::to_db(time::now());
    sqlx::query("INSERT INTO contacts (id, addressbook_id, uid, href, etag, vcard, kind, full_name, search, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
        .bind(&id)
        .bind(book_id)
        .bind(v.uid)
        .bind(href)
        .bind(v.etag)
        .bind(v.vcard)
        .bind(v.kind)
        .bind(v.full_name)
        .bind(v.search)
        .bind(&now)
        .bind(&now)
        .execute(tx.conn())
        .await?;
    bump(tx, book_id).await?;
    Ok(id)
}

/// Changes a contact and increments its book's revision.
pub async fn update(tx: &mut Tx, row: &ContactRow, v: &ContactValues<'_>) -> DbResult<()> {
    sqlx::query("UPDATE contacts SET uid = ?, etag = ?, vcard = ?, kind = ?, full_name = ?, search = ?, updated_at = ? WHERE id = ?")
        .bind(v.uid)
        .bind(v.etag)
        .bind(v.vcard)
        .bind(v.kind)
        .bind(v.full_name)
        .bind(v.search)
        .bind(time::to_db(time::now()))
        .bind(&row.id)
        .execute(tx.conn())
        .await?;
    bump(tx, &row.addressbook_id).await
}

/// Moves a contact to another address book under the resource name `href`; the old book notices it is gone.
/// The new book is bumped by the [`update`] that follows.
pub async fn move_to_book(tx: &mut Tx, row: &ContactRow, book_id: &str, href: &str) -> DbResult<()> {
    sqlx::query("UPDATE contacts SET addressbook_id = ?, href = ? WHERE id = ?")
        .bind(book_id)
        .bind(href)
        .bind(&row.id)
        .execute(tx.conn())
        .await?;
    bump(tx, &row.addressbook_id).await
}

/// An associated birthday event is deleted along with it via `ON DELETE CASCADE`.
pub async fn delete(tx: &mut Tx, row: &ContactRow) -> DbResult<()> {
    sqlx::query("DELETE FROM contacts WHERE id = ?").bind(&row.id).execute(tx.conn()).await?;
    bump(tx, &row.addressbook_id).await
}

/// IDs of all contacts of a user (for bringing the birthday events up to date).
pub async fn ids_of_user(on: impl Into<Access<'_>>, user_id: &str) -> DbResult<Vec<String>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar(
        "SELECT c.id FROM contacts c JOIN addressbooks b ON b.id = c.addressbook_id WHERE b.user_id = ?",
    )
    .bind(user_id)
    .fetch_all(&mut *c)
    .await?)
}

/// The contact with this resource name (`href`, as sent or percent-decoded) in the address book.
pub async fn find_by_href(
    on: impl Into<Access<'_>>,
    book_id: &str,
    name: &str,
    decoded_name: &str,
) -> DbResult<Option<ContactRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, ContactRow>(
        "SELECT * FROM contacts WHERE addressbook_id = ? AND (href = ? OR href = ?) LIMIT 1",
    )
    .bind(book_id)
    .bind(name)
    .bind(decoded_name)
    .fetch_optional(&mut *c)
    .await?)
}

/// All cards of an address book (with their text if `with_data`) for CardDAV.
pub async fn list_objects(on: impl Into<Access<'_>>, book_id: &str, with_data: bool) -> DbResult<Vec<ObjMeta>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, ObjMeta>(
        "SELECT href, etag, length(CAST(vcard AS BLOB)) AS size, updated_at,
                CASE WHEN ? THEN vcard END AS vcard
         FROM contacts WHERE addressbook_id = ? ORDER BY href",
    )
    .bind(with_data)
    .bind(book_id)
    .fetch_all(&mut *c)
    .await?)
}

/// One card of an address book by resource name (as sent or percent-decoded) for CardDAV.
pub async fn find_object(
    on: impl Into<Access<'_>>,
    book_id: &str,
    name: &str,
    decoded_name: &str,
    with_data: bool,
) -> DbResult<Option<ObjMeta>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, ObjMeta>(
        "SELECT href, etag, length(CAST(vcard AS BLOB)) AS size, updated_at,
                CASE WHEN ? THEN vcard END AS vcard
         FROM contacts WHERE addressbook_id = ? AND (href = ? OR href = ?) LIMIT 1",
    )
    .bind(with_data)
    .bind(book_id)
    .bind(name)
    .bind(decoded_name)
    .fetch_optional(&mut *c)
    .await?)
}

/// IDs of all contacts.
pub async fn all_ids(on: impl Into<Access<'_>>) -> DbResult<Vec<String>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT id FROM contacts").fetch_all(&mut *c).await?)
}

/// Does a row with this ID exist (of any user)?
pub async fn exists(on: impl Into<Access<'_>>, id: &str) -> DbResult<bool> {
    let mut c = on.into().acquire().await?;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM contacts WHERE id = ?").bind(id).fetch_one(&mut *c).await?;
    Ok(n > 0)
}
