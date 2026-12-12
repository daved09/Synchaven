//! Automatic birthday calendar: for each contact with a birthday there is a
//! yearly, all-day event in the user's birthday calendar.
//!
//! Names and descriptions use the language saved for the user, since they are also
//! generated without a request (on startup).
//!
//! The events are updated on every contact change (REST and CardDAV) and are
//! read-only. Deleted contacts take their event with them via `ON DELETE CASCADE`.

use chrono::{Datelike, Duration, NaiveDate};
use sqlx::{SqliteConnection, SqlitePool};

use crate::models::EventRow;
use synchaven_core::{
    error::AppResult,
    i18n::{tr_in, Lang},
    time,
    vcard::{self},
};

pub const KIND: &str = "birthdays";
const COLOR: &str = "#D81B60";
/// Year for birthdays without a year (a leap year, so Feb 29 is valid too)
const NO_YEAR: i32 = 2000;

/// Returns the ID of the birthday calendar and creates it if needed.
pub async fn ensure_calendar(conn: &mut SqliteConnection, user_id: &str, lang: Lang) -> AppResult<String> {
    let now = time::to_db(time::now());
    sqlx::query(
        "INSERT INTO calendars (id, user_id, name, color, description, visible, kind, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, 1, ?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(uuid::Uuid::new_v4().to_string())
    .bind(user_id)
    .bind(tr_in!(lang, "birthdays.calendar_name"))
    .bind(COLOR)
    .bind(tr_in!(lang, "birthdays.calendar_description"))
    .bind(KIND)
    .bind(&now)
    .bind(&now)
    .execute(&mut *conn)
    .await?;
    let (id,): (String,) = sqlx::query_as("SELECT id FROM calendars WHERE user_id = ? AND kind = ?")
        .bind(user_id)
        .bind(KIND)
        .fetch_one(&mut *conn)
        .await?;
    Ok(id)
}

/// Birthday from `YYYY-MM-DD` or `--MM-DD`: (date of the first event, birth year if known)
pub fn parse(birthday: &str) -> Option<(NaiveDate, Option<i32>)> {
    let b = birthday.trim();
    if let Some(md) = b.strip_prefix("--") {
        let date = NaiveDate::parse_from_str(&format!("{NO_YEAR}-{md}"), "%Y-%m-%d").ok()?;
        return Some((date, None));
    }
    let date = NaiveDate::parse_from_str(b, "%Y-%m-%d").ok()?;
    Some((date, Some(date.year())))
}

/// Yearly recurrence; people born on Feb 29 celebrate on Feb 28 in non-leap years.
pub fn rrule_for(date: NaiveDate) -> &'static str {
    if date.month() == 2 && date.day() == 29 {
        "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1"
    } else {
        "FREQ=YEARLY"
    }
}

pub fn title_for(name: &str) -> String {
    format!("🎂 {name}")
}

/// Title of a single occurrence, with age if known: "🎂 Erika Mustermann (62)"
pub fn occurrence_title(title: &str, birth_year: Option<i64>, occurrence_year: i32) -> String {
    match birth_year.map(|y| i64::from(occurrence_year) - y) {
        Some(age) if age > 0 => format!("{title} ({age})"),
        _ => title.to_string(),
    }
}

pub fn description_for(date: NaiveDate, year: Option<i32>, lang: Lang) -> String {
    if year.is_none() {
        return String::new();
    }
    let date = match lang {
        Lang::En => date.format("%B %-d, %Y"),
        Lang::De => date.format("%d.%m.%Y"),
    };
    tr_in!(lang, "birthdays.born_on", date = date)
}

fn uid_for(contact_id: &str) -> String {
    format!("birthday-{contact_id}@synchaven")
}

/// Create, update or remove a contact's birthday event.
pub async fn sync_contact(conn: &mut SqliteConnection, contact_id: &str) -> AppResult<()> {
    let row: Option<(String, String, String, String)> = sqlx::query_as(
        "SELECT c.vcard, c.kind, b.user_id, u.language FROM contacts c
         JOIN addressbooks b ON b.id = c.addressbook_id JOIN users u ON u.id = b.user_id WHERE c.id = ?",
    )
    .bind(contact_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((text, kind, user_id, language)) = row else {
        return Ok(());
    };
    let wanted = if kind == "group" {
        None
    } else {
        let card = vcard::parse_cards(&text).into_iter().next().unwrap_or_default();
        let data = vcard::extract(&card);
        parse(&data.birthday).map(|b| (b, data.full_name))
    };
    let existing = sqlx::query_as::<_, EventRow>("SELECT * FROM events WHERE contact_id = ?")
        .bind(contact_id)
        .fetch_optional(&mut *conn)
        .await?;

    let Some(((date, year), name)) = wanted else {
        if existing.is_some() {
            sqlx::query("DELETE FROM events WHERE contact_id = ?").bind(contact_id).execute(&mut *conn).await?;
        }
        return Ok(());
    };

    let lang = Lang::from_tag(&language).unwrap_or_default();
    let calendar_id = ensure_calendar(conn, &user_id, lang).await?;
    let title = title_for(&name);
    let description = description_for(date, year, lang);
    let start = time::to_db(time::midnight_utc(date));
    let end = time::to_db(time::midnight_utc(date + Duration::days(1)));
    let rrule = rrule_for(date);
    let birth_year = year.map(i64::from);
    let now = time::to_db(time::now());

    match existing {
        Some(ev)
            if ev.calendar_id == calendar_id
                && ev.title == title
                && ev.description == description
                && ev.start_at == start
                && ev.rrule.as_deref() == Some(rrule)
                && ev.birth_year == birth_year => {}
        Some(ev) => {
            sqlx::query(
                "UPDATE events SET calendar_id = ?, title = ?, description = ?, start_at = ?, end_at = ?,
                 all_day = 1, timezone = 'UTC', rrule = ?, exdates = '[]', birth_year = ?, updated_at = ? WHERE id = ?",
            )
            .bind(&calendar_id)
            .bind(&title)
            .bind(&description)
            .bind(&start)
            .bind(&end)
            .bind(rrule)
            .bind(birth_year)
            .bind(&now)
            .bind(&ev.id)
            .execute(&mut *conn)
            .await?;
        }
        None => {
            sqlx::query(
                "INSERT INTO events (id, calendar_id, uid, title, description, location, start_at, end_at, all_day,
                 timezone, rrule, exdates, contact_id, birth_year, created_at, updated_at)
                 VALUES (?, ?, ?, ?, ?, '', ?, ?, 1, 'UTC', ?, '[]', ?, ?, ?, ?)",
            )
            .bind(uuid::Uuid::new_v4().to_string())
            .bind(&calendar_id)
            .bind(uid_for(contact_id))
            .bind(&title)
            .bind(&description)
            .bind(&start)
            .bind(&end)
            .bind(rrule)
            .bind(contact_id)
            .bind(birth_year)
            .bind(&now)
            .bind(&now)
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

/// Syncs all contacts on startup (e.g. for contacts from before the birthday calendar existed).
pub async fn sync_all(db: &SqlitePool) -> AppResult<()> {
    let ids: Vec<(String,)> = sqlx::query_as("SELECT id FROM contacts").fetch_all(db).await?;
    let mut tx = synchaven_core::db::begin_write(db).await?;
    for (id,) in &ids {
        sync_contact(&mut tx, id).await?;
    }
    tx.commit().await?;
    tracing::info!("Synced birthday calendar with {} contact(s)", ids.len());
    Ok(())
}

#[cfg(test)]
#[path = "../test/birthdays.rs"]
mod tests;
