//! Rules for contacts that need no database: validation, derived columns, ETags and resource names.

use sha2::{Digest, Sha256};

use crate::{
    error::{AppError, AppResult},
    i18n::tr,
    vcard::{self, Card, ContactData},
};

/// Largest photo accepted from the web UI (length of the data: URL)
const MAX_PHOTO: usize = 5_000_000;

/// Longest UID accepted on import
pub(super) const MAX_UID: usize = 500;

/// ETag of a stored vCard: the first 128 bits of its SHA-256 in hex.
pub fn etag_of(vcard: &str) -> String {
    crate::hex::encode(&Sha256::digest(vcard.as_bytes())[..16])
}

/// File name of the CardDAV resource for a new card.
pub(super) fn href_for(uid: &str) -> String {
    let safe =
        !uid.is_empty() && uid.len() <= 200 && uid.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@".contains(c));
    if safe { format!("{uid}.vcf") } else { format!("{}.vcf", uuid::Uuid::new_v4()) }
}

pub(super) fn new_uid() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// UID for an imported card without one, derived from its content (in the form of a UUID): importing the same
/// file again finds the card again instead of creating a duplicate.
pub(super) fn stable_uid(card: &Card) -> String {
    let h = etag_of(&card.serialize());
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// Columns derived from the vCard text.
pub struct Indexed {
    pub uid: String,
    pub kind: String,
    pub full_name: String,
    pub search: String,
}

pub fn index(card: &Card, fallback_uid: &str) -> Indexed {
    let data = vcard::extract(card);
    Indexed {
        uid: card.uid().unwrap_or_else(|| fallback_uid.to_string()),
        kind: card.kind(),
        search: vcard::search_text(&data),
        full_name: data.full_name,
    }
}

/// Normalizes the form data and checks it: a name is needed, lengths are limited, the birthday must be a date.
pub(super) fn validate_contact(mut data: ContactData) -> AppResult<ContactData> {
    data.normalize();
    if data.full_name.is_empty() {
        return Err(AppError::BadRequest(tr!("contacts.name_required")));
    }
    if data.full_name.chars().count() > 500 || data.note.chars().count() > 20_000 {
        return Err(AppError::BadRequest(tr!("contacts.too_long")));
    }
    if data.categories.len() > 100 || data.categories.iter().any(|c| c.chars().count() > 100) {
        return Err(AppError::BadRequest(tr!("contacts.categories")));
    }
    let b = &data.birthday;
    let valid_bday = b.is_empty()
        || chrono::NaiveDate::parse_from_str(b, "%Y-%m-%d").is_ok()
        || b.strip_prefix("--")
            .is_some_and(|md| chrono::NaiveDate::parse_from_str(&format!("2000-{md}"), "%Y-%m-%d").is_ok());
    if !valid_bday {
        return Err(AppError::BadRequest(tr!("contacts.invalid_birthday")));
    }
    Ok(data)
}

/// Checks the size of a new photo and scales it down if it is large.
pub(super) async fn prepare_photo(photo: Option<String>) -> AppResult<Option<String>> {
    let Some(url) = photo else { return Ok(None) };
    if url.len() > MAX_PHOTO {
        return Err(AppError::BadRequest(tr!("contacts.photo_too_large")));
    }
    Ok(Some(super::photo::shrink_url(url.trim().to_string()).await.unwrap_or(url)))
}

/// Sets or removes the photo (`None` keeps it, see [`vcard::set_photo`]).
pub(super) fn apply_photo(card: &mut Card, photo: Option<&str>) -> AppResult<()> {
    match photo {
        Some(p) if !vcard::set_photo(card, p) => Err(AppError::BadRequest(tr!("contacts.photo_format"))),
        _ => Ok(()),
    }
}

/// Categories after renaming `name` (lower case) to `new_name`, or removing it with `None`; `None` if the
/// contact doesn't have the category.
pub(super) fn rename_category(categories: &[String], name: &str, new_name: Option<&str>) -> Option<Vec<String>> {
    if !categories.iter().any(|c| c.to_lowercase() == name) {
        return None;
    }
    let renamed: Vec<&str> =
        categories.iter().filter_map(|c| if c.to_lowercase() == name { new_name } else { Some(c.as_str()) }).collect();
    Some(vcard::clean_categories(&renamed))
}

#[cfg(test)]
#[path = "../../test/contacts.rs"]
mod tests;
