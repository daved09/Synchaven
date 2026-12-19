//! SQL for the birthday events generated from contacts.

use super::{Access, DbResult, Tx, events::EventRow};
use crate::i18n::Language;

/// What the birthday sync needs of a contact: (vCard, kind, owner, owner's language). `None` if there is no
/// such contact.
pub async fn contact(
    on: impl Into<Access<'_>>,
    contact_id: &str,
) -> DbResult<Option<(String, String, String, Language)>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as(
        "SELECT c.vcard, c.kind, b.user_id, u.language FROM contacts c
         JOIN addressbooks b ON b.id = c.addressbook_id JOIN users u ON u.id = b.user_id WHERE c.id = ?",
    )
    .bind(contact_id)
    .fetch_optional(&mut *c)
    .await?)
}

/// The birthday event of a contact.
pub async fn event_of(on: impl Into<Access<'_>>, contact_id: &str) -> DbResult<Option<EventRow>> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE contact_id = ?")
        .bind(contact_id)
        .fetch_optional(&mut *c)
        .await?)
}

pub async fn delete_event(on: impl Into<Access<'_>>, contact_id: &str) -> DbResult<()> {
    let mut c = on.into().acquire().await?;
    sqlx::query("DELETE FROM events WHERE contact_id = ?").bind(contact_id).execute(&mut *c).await?;
    Ok(())
}

/// The values of a birthday event.
pub struct Birthday<'a> {
    pub calendar_id: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub start: &'a str,
    pub end: &'a str,
    pub rrule: &'a str,
    pub birth_year: Option<i64>,
}

pub async fn update_event(tx: &mut Tx, event_id: &str, b: &Birthday<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "UPDATE events SET calendar_id = ?, title = ?, description = ?, start_at = ?, end_at = ?,
         all_day = 1, timezone = 'UTC', rrule = ?, exdates = '[]', birth_year = ?, updated_at = ? WHERE id = ?",
    )
    .bind(b.calendar_id)
    .bind(b.title)
    .bind(b.description)
    .bind(b.start)
    .bind(b.end)
    .bind(b.rrule)
    .bind(b.birth_year)
    .bind(now)
    .bind(event_id)
    .execute(tx.conn())
    .await?;
    Ok(())
}

pub async fn insert_event(tx: &mut Tx, contact_id: &str, uid: &str, b: &Birthday<'_>, now: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO events (id, calendar_id, uid, title, description, location, start_at, end_at, all_day,
         timezone, rrule, exdates, contact_id, birth_year, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, '', ?, ?, 1, 'UTC', ?, '[]', ?, ?, ?, ?)",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(b.calendar_id)
    .bind(uid)
    .bind(b.title)
    .bind(b.description)
    .bind(b.start)
    .bind(b.end)
    .bind(b.rrule)
    .bind(contact_id)
    .bind(b.birth_year)
    .bind(now)
    .bind(now)
    .execute(tx.conn())
    .await?;
    Ok(())
}

/// Number of birthday events (of all users).
pub async fn count_events(on: impl Into<Access<'_>>) -> DbResult<i64> {
    let mut c = on.into().acquire().await?;
    Ok(sqlx::query_scalar("SELECT COUNT(*) FROM events WHERE contact_id IS NOT NULL").fetch_one(&mut *c).await?)
}
