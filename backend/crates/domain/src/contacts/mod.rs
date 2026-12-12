//! Address books and contacts: the operations behind the REST API. CardDAV uses [`store`] directly.
//!
//! Contacts are stored as complete vCard text (see [`synchaven_core::vcard`]); the columns `uid`, `kind`, `full_name` and
//! `search` are derived from it ([`rules::index`]). Every write runs in one write transaction that also reads the
//! rows it changes, so concurrent changes are neither lost nor half applied.

mod rules;
pub mod store;

use serde::Deserialize;
use sqlx::SqlitePool;

use store::{AddressBookRow, ContactRow};
use synchaven_core::{
    error::{AppError, AppResult},
    i18n::tr,
    time, validate,
    vcard::{self, Card, ContactData},
};

pub use rules::{etag_of, index};

/// Every user has at least one address book (the first one named in the user's language).
pub async fn ensure_default_book(db: &SqlitePool, user_id: &str) -> AppResult<()> {
    let mut conn = db.acquire().await?;
    let lang = synchaven_core::i18n::user_lang(&mut conn, user_id).await?;
    let name = synchaven_core::i18n::tr_in!(lang, "contacts.default_book_name");
    store::create_first_book(&mut conn, user_id, &uuid::Uuid::new_v4().to_string(), &name).await
}

// ---------- Address books ----------

/// The user's address books with their number of contacts; creates the default one first if needed.
pub async fn books(db: &SqlitePool, user_id: &str) -> AppResult<Vec<(AddressBookRow, i64)>> {
    ensure_default_book(db, user_id).await?;
    let counts = store::contact_counts(db, user_id).await?;
    let rows = store::list_books(db, user_id).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let n = counts.get(&r.id).copied().unwrap_or(0);
            (r, n)
        })
        .collect())
}

/// One of the user's address books with its number of contacts
pub async fn book(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<(AddressBookRow, i64)> {
    let row = store::owned_book(db, user_id, id).await?;
    let n = store::contact_counts(db, user_id).await?.get(id).copied().unwrap_or(0);
    Ok((row, n))
}

/// Creates an address book and returns its ID.
pub async fn create_book(db: &SqlitePool, user_id: &str, name: &str, description: &str) -> AppResult<String> {
    let name = validate::name(name)?;
    let id = uuid::Uuid::new_v4().to_string();
    store::create_book(db, user_id, &id, &name, description.trim()).await?;
    Ok(id)
}

pub async fn update_book(db: &SqlitePool, user_id: &str, id: &str, name: &str, description: &str) -> AppResult<()> {
    store::owned_book(db, user_id, id).await?;
    let name = validate::name(name)?;
    store::update_book(db, id, &name, description.trim()).await
}

/// Deletes an address book with its contacts.
pub async fn delete_book(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<()> {
    store::owned_book(db, user_id, id).await?;
    store::delete_book(db, id).await?;
    tracing::info!("Address book {id} deleted by account {user_id}");
    Ok(())
}

/// The address book and all its cards as one .vcf text, sorted by name.
pub async fn export_book(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<(AddressBookRow, String)> {
    let book = store::owned_book(db, user_id, id).await?;
    let mut body = String::new();
    for text in store::vcards(db, id).await? {
        body.push_str(text.trim_end());
        body.push_str("\r\n");
    }
    Ok((book, body))
}

/// Result of a vCard import
pub struct ImportSummary {
    pub created: usize,
    pub updated: usize,
    pub unchanged: usize,
    /// Messages about cards that were not imported
    pub skipped: Vec<String>,
}

/// Imports a .vcf file (any number of cards, vCard 2.1/3.0/4.0) in one transaction.
/// Contacts with an existing UID are updated.
pub async fn import_book(db: &SqlitePool, user_id: &str, id: &str, text: &str) -> AppResult<ImportSummary> {
    store::owned_book(db, user_id, id).await?;
    let cards = vcard::parse_cards(text);
    if cards.is_empty() {
        return Err(AppError::BadRequest(tr!("contacts.no_vcards")));
    }
    // Stored in the card, so in the user's language rather than the request's
    let lang = synchaven_core::i18n::user_lang(&mut *db.acquire().await?, user_id).await?;
    let unnamed = synchaven_core::i18n::tr_in!(lang, "contacts.unnamed");
    let mut summary = ImportSummary { created: 0, updated: 0, unchanged: 0, skipped: Vec::new() };
    let mut tx = synchaven_core::db::begin_write(db).await?;
    for card in cards {
        // Cards without a UID (e.g. vCard 2.1 exports from phones) get a UID derived from
        // their content, so importing the same file again doesn't create duplicates.
        let uid = rules::stable_uid(&card);
        let card = vcard::normalize_import(card, || uid, &unnamed);
        let text = card.serialize();
        let idx = rules::index(&card, "");
        if idx.uid.len() > rules::MAX_UID {
            summary.skipped.push(tr!("contacts.uid_too_long", name = idx.full_name));
            continue;
        }
        match store::find_by_uid(&mut tx, id, &idx.uid).await? {
            Some(existing) if existing.vcard == text => summary.unchanged += 1,
            Some(existing) => {
                store::update(&mut tx, &existing, &text, &idx).await?;
                summary.updated += 1;
            }
            None => {
                store::insert(&mut tx, id, &rules::href_for(&idx.uid), &text, &idx).await?;
                summary.created += 1;
            }
        }
    }
    tx.commit().await?;
    tracing::info!(
        "Address book {id}: vCard import – {} new, {} updated, {} unchanged, {} skipped",
        summary.created,
        summary.updated,
        summary.unchanged,
        summary.skipped.len()
    );
    Ok(summary)
}

// ---------- Contacts ----------

/// A contact as entered in the web UI.
#[derive(Deserialize, utoipa::ToSchema)]
pub struct ContactInput {
    pub addressbook_id: String,
    /// New photo as a data: URL, `""` removes it; if the field is missing, the photo stays unchanged.
    #[serde(default)]
    photo: Option<String>,
    /// If the field is missing (older clients), the categories stay unchanged.
    #[serde(default)]
    categories: Option<Vec<String>>,
    #[serde(flatten)]
    data: ContactData,
}

impl ContactInput {
    /// Form data; without a `categories` field, the existing categories.
    fn data(self, old: &[String]) -> ContactData {
        ContactData { categories: self.categories.unwrap_or_else(|| old.to_vec()), ..self.data }
    }
}

/// The first card of a stored vCard text (an empty one if the text has none).
pub fn card_of(row: &ContactRow) -> Card {
    vcard::parse_cards(&row.vcard).into_iter().next().unwrap_or_default()
}

/// The user's contacts by name, optionally of one address book and matching a search term.
pub async fn list(
    db: &SqlitePool,
    user_id: &str,
    book_id: Option<&str>,
    query: Option<&str>,
) -> AppResult<Vec<ContactRow>> {
    let pattern = query.map(str::trim).filter(|s| !s.is_empty()).map(|s| validate::like_pattern(&s.to_lowercase()));
    store::search(db, user_id, book_id, pattern.as_deref()).await
}

pub async fn get(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<ContactRow> {
    store::owned_contact(db, user_id, id).await
}

/// Creates a contact as a new vCard 3.0.
pub async fn create(db: &SqlitePool, user_id: &str, input: ContactInput) -> AppResult<ContactRow> {
    store::owned_book(db, user_id, &input.addressbook_id).await?;
    let book_id = input.addressbook_id.clone();
    let photo = input.photo.clone();
    let data = rules::validate_contact(input.data(&[]))?;
    let uid = rules::new_uid();
    let mut card = vcard::create(&uid, &data, time::now());
    rules::apply_photo(&mut card, photo.as_deref())?;
    let text = card.serialize();
    // The contact, its book's revision and its birthday event are written together
    let mut tx = synchaven_core::db::begin_write(db).await?;
    store::owned_book(&mut *tx, user_id, &book_id).await?;
    let id = store::insert(&mut tx, &book_id, &rules::href_for(&uid), &text, &rules::index(&card, &uid)).await?;
    let row = store::owned_contact(&mut *tx, user_id, &id).await?;
    tx.commit().await?;
    Ok(row)
}

/// Applies the changes from the web UI to the stored card (see [`vcard::apply`]), possibly moving it to another
/// of the user's address books.
pub async fn update(db: &SqlitePool, user_id: &str, id: &str, input: ContactInput) -> AppResult<ContactRow> {
    // Read inside the write transaction, so a concurrent change cannot slip in between reading and writing
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let row = store::owned_contact(&mut *tx, user_id, id).await?;
    let mut card = card_of(&row);
    let old = vcard::extract(&card);
    rules::apply_photo(&mut card, input.photo.as_deref())?;
    let target = input.addressbook_id.clone();
    let new = rules::validate_contact(input.data(&old.categories))?;
    vcard::apply(&mut card, &old, &new);
    vcard::touch(&mut card, time::now());
    let text = card.serialize();
    let idx = rules::index(&card, &row.uid);

    if target != row.addressbook_id {
        store::owned_book(&mut *tx, user_id, &target).await?;
        if store::find_by_uid(&mut tx, &target, &idx.uid).await?.is_some() {
            return Err(AppError::Conflict(tr!("contacts.exists_in_target")));
        }
        let href = if store::href_taken(&mut tx, &target, &row.href).await? {
            rules::href_for(&rules::new_uid())
        } else {
            row.href.clone()
        };
        store::move_to_book(&mut tx, &row, &target, &href).await?;
        let moved = ContactRow { addressbook_id: target, href, ..row };
        store::update(&mut tx, &moved, &text, &idx).await?;
    } else {
        store::update(&mut tx, &row, &text, &idx).await?;
    }
    let row = store::owned_contact(&mut *tx, user_id, id).await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn delete(db: &SqlitePool, user_id: &str, id: &str) -> AppResult<()> {
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let row = store::owned_contact(&mut *tx, user_id, id).await?;
    store::delete(&mut tx, &row).await?;
    tx.commit().await?;
    Ok(())
}

// ---------- Categories ----------

/// Renames a category in all of the user's contacts (`new_name = None`: removes it). Returns the number of
/// changed contacts.
pub async fn rewrite_category(db: &SqlitePool, user_id: &str, name: &str, new_name: Option<&str>) -> AppResult<usize> {
    let name = name.trim().to_lowercase();
    if name.is_empty() {
        return Err(AppError::BadRequest(tr!("contacts.category_missing")));
    }
    if let Some(n) = new_name {
        validate::name(n)?;
    }
    // Read inside the write transaction, so a contact changed concurrently is not overwritten with its old state.
    // The categories are part of the search text – a pre-selection, the actual check is done on the card.
    let mut tx = synchaven_core::db::begin_write(db).await?;
    let rows = store::matching(&mut tx, user_id, &validate::like_pattern(&name)).await?;
    let mut updated = 0;
    for row in rows {
        let Some(mut card) = vcard::parse_cards(&row.vcard).into_iter().next() else { continue };
        let old = vcard::extract(&card);
        let Some(categories) = rules::rename_category(&old.categories, &name, new_name) else { continue };
        let new = ContactData { categories, ..old.clone() };
        vcard::apply(&mut card, &old, &new);
        vcard::touch(&mut card, time::now());
        store::update(&mut tx, &row, &card.serialize(), &rules::index(&card, &row.uid)).await?;
        updated += 1;
    }
    tx.commit().await?;
    Ok(updated)
}
