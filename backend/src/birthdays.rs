//! Automatic birthday calendar: for each contact with a birthday there is a
//! yearly, all-day event in the user's birthday calendar.
//!
//! Names and descriptions use the language saved for the user, since they are also
//! generated without a request (on startup).
//!
//! The events are updated on every contact change (REST and CardDAV) and are
//! read-only. Deleted contacts take their event with them via `ON DELETE CASCADE`.

use chrono::{Datelike, Duration, NaiveDate};

use crate::{
    db::{
        self, Access, Db, Tx,
        birthdays::{self as store, Birthday},
    },
    error::AppResult,
    i18n::{Language, tr_in},
    time,
    vcard::{self},
};

pub const KIND: &str = "birthdays";
const COLOR: &str = "#D81B60";
/// Year for birthdays without a year (a leap year, so Feb 29 is valid too)
const NO_YEAR: i32 = 2000;

/// Returns the ID of the birthday calendar and creates it if needed.
pub async fn ensure_calendar(on: impl Into<Access<'_>>, user_id: &str, lang: Language) -> AppResult<String> {
    Ok(db::calendars::ensure_automatic(
        on,
        user_id,
        KIND,
        &tr_in!(lang, "birthdays.calendar_name"),
        COLOR,
        &tr_in!(lang, "birthdays.calendar_description"),
    )
    .await?)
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
    if date.month() == 2 && date.day() == 29 { "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=-1" } else { "FREQ=YEARLY" }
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

pub fn description_for(date: NaiveDate, year: Option<i32>, lang: Language) -> String {
    if year.is_none() {
        return String::new();
    }
    let date = match lang {
        Language::En => date.format("%B %-d, %Y"),
        Language::De => date.format("%d.%m.%Y"),
    };
    tr_in!(lang, "birthdays.born_on", date = date)
}

fn uid_for(contact_id: &str) -> String {
    format!("birthday-{contact_id}@synchaven")
}

/// Create, update or remove a contact's birthday event.
pub async fn sync_contact(tx: &mut Tx, contact_id: &str) -> AppResult<()> {
    let Some((text, kind, user_id, lang)) = store::contact(&mut *tx, contact_id).await? else {
        return Ok(());
    };
    let wanted = if kind == "group" {
        None
    } else {
        let card = vcard::parse_cards(&text).into_iter().next().unwrap_or_default();
        let data = vcard::extract(&card);
        parse(&data.birthday).map(|b| (b, data.full_name))
    };
    let existing = store::event_of(&mut *tx, contact_id).await?;

    let Some(((date, year), name)) = wanted else {
        if existing.is_some() {
            store::delete_event(&mut *tx, contact_id).await?;
        }
        return Ok(());
    };

    let calendar_id = ensure_calendar(&mut *tx, &user_id, lang).await?;
    let title = title_for(&name);
    let description = description_for(date, year, lang);
    let start = time::to_db(time::midnight_utc(date));
    let end = time::to_db(time::midnight_utc(date + Duration::days(1)));
    let rrule = rrule_for(date);
    let birth_year = year.map(i64::from);
    let now = time::to_db(time::now());
    let values = Birthday {
        calendar_id: &calendar_id,
        title: &title,
        description: &description,
        start: &start,
        end: &end,
        rrule,
        birth_year,
    };

    match existing {
        Some(ev)
            if ev.calendar_id == calendar_id
                && ev.title == title
                && ev.description == description
                && time::to_db(ev.start_at) == start
                && ev.rrule.as_deref() == Some(rrule)
                && ev.birth_year == birth_year => {}
        Some(ev) => store::update_event(tx, &ev.id, &values, &now).await?,
        None => store::insert_event(tx, contact_id, &uid_for(contact_id), &values, &now).await?,
    }
    Ok(())
}

/// Syncs all contacts on startup (e.g. for contacts from before the birthday calendar existed).
pub async fn sync_all(db: &Db) -> AppResult<()> {
    let ids = db::contacts::all_ids(db).await?;
    let mut tx = db.begin_write().await?;
    for id in &ids {
        sync_contact(&mut tx, id).await?;
    }
    tx.commit().await?;
    tracing::info!("Synced birthday calendar with {} contact(s)", ids.len());
    Ok(())
}

#[cfg(test)]
#[path = "../test/birthdays.rs"]
mod tests;
