//! REST endpoints for address books and contacts incl. vCard import/export. The rules are in [`crate::contacts`].

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{
    auth::AuthUser,
    contacts::{
        self,
        store::{AddressBookRow, ContactRow},
        ContactInput,
    },
    error::AppResult,
    time::from_db,
    vcard::{self, ContactData},
    AppState,
};

// ---------- Data types ----------

#[derive(Serialize)]
pub struct AddressBook {
    id: String,
    name: String,
    description: String,
    contact_count: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl AddressBook {
    fn from_row((r, contact_count): (AddressBookRow, i64)) -> Self {
        Self {
            id: r.id,
            name: r.name,
            description: r.description,
            contact_count,
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

#[derive(Deserialize)]
pub struct AddressBookInput {
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Serialize)]
pub struct Contact {
    id: String,
    addressbook_id: String,
    uid: String,
    /// Changes with every change of the vCard (also of the photo) – for syncing
    etag: String,
    #[serde(flatten)]
    data: ContactData,
    has_photo: bool,
    /// Only for single queries: photo as a data: URL
    #[serde(skip_serializing_if = "Option::is_none")]
    photo: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Contact {
    fn from_row(r: ContactRow, with_photo: bool) -> Self {
        let card = contacts::card_of(&r);
        let photo = vcard::photo(&card);
        Self {
            id: r.id,
            addressbook_id: r.addressbook_id,
            uid: r.uid,
            etag: r.etag,
            data: vcard::extract(&card),
            has_photo: photo.is_some(),
            photo: if with_photo { photo } else { None },
            created_at: from_db(&r.created_at),
            updated_at: from_db(&r.updated_at),
        }
    }
}

// ---------- Address books ----------

pub async fn list_books(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<AddressBook>>> {
    let books = contacts::books(&state.db, &auth.id).await?;
    Ok(Json(books.into_iter().map(AddressBook::from_row).collect()))
}

pub async fn create_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<AddressBookInput>,
) -> AppResult<(StatusCode, Json<AddressBook>)> {
    let id = contacts::create_book(&state.db, &auth.id, &input.name, &input.description).await?;
    Ok((StatusCode::CREATED, Json(AddressBook::from_row(contacts::book(&state.db, &auth.id, &id).await?))))
}

pub async fn update_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<AddressBookInput>,
) -> AppResult<Json<AddressBook>> {
    contacts::update_book(&state.db, &auth.id, &id, &input.name, &input.description).await?;
    Ok(Json(AddressBook::from_row(contacts::book(&state.db, &auth.id, &id).await?)))
}

pub async fn delete_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    contacts::delete_book(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn export_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let (book, body) = contacts::export_book(&state.db, &auth.id, &id).await?;
    let filename: String =
        book.name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    Ok((
        [
            (header::CONTENT_TYPE, "text/vcard; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}.vcf\"")),
        ],
        body,
    ))
}

/// Imports a .vcf file (any number of cards, vCard 2.1/3.0/4.0).
/// Contacts with an existing UID are updated.
pub async fn import_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: String,
) -> AppResult<Json<Value>> {
    let s = contacts::import_book(&state.db, &auth.id, &id, &body).await?;
    Ok(Json(json!({
        "imported": s.created + s.updated + s.unchanged,
        "created": s.created,
        "updated": s.updated,
        "unchanged": s.unchanged,
        "skipped": s.skipped,
    })))
}

// ---------- Contacts ----------

#[derive(Deserialize)]
pub struct ListQuery {
    addressbook_id: Option<String>,
    q: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<Contact>>> {
    let rows = contacts::list(&state.db, &auth.id, q.addressbook_id.as_deref(), q.q.as_deref()).await?;
    Ok(Json(rows.into_iter().map(|r| Contact::from_row(r, false)).collect()))
}

pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Contact>> {
    Ok(Json(Contact::from_row(contacts::get(&state.db, &auth.id, &id).await?, true)))
}

pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ContactInput>,
) -> AppResult<(StatusCode, Json<Contact>)> {
    let row = contacts::create(&state.db, &auth.id, input).await?;
    Ok((StatusCode::CREATED, Json(Contact::from_row(row, true))))
}

pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<ContactInput>,
) -> AppResult<Json<Contact>> {
    Ok(Json(Contact::from_row(contacts::update(&state.db, &auth.id, &id, input).await?, true)))
}

pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    contacts::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Categories ----------

#[derive(Deserialize)]
pub struct CategoryInput {
    name: String,
    /// Only when renaming
    #[serde(default)]
    new_name: String,
}

pub async fn rename_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<Value>> {
    let updated = contacts::rewrite_category(&state.db, &auth.id, &input.name, Some(&input.new_name)).await?;
    Ok(Json(json!({ "updated": updated })))
}

pub async fn delete_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<Value>> {
    let updated = contacts::rewrite_category(&state.db, &auth.id, &input.name, None).await?;
    Ok(Json(json!({ "updated": updated })))
}
