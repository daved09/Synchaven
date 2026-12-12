//! REST endpoints for address books and contacts incl. vCard import/export. The rules are in [`synchaven_domain::contacts`].

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{routes::extract::AuthUser, AppState};
use synchaven_core::{
    error::{AppResult, ErrorBody},
    time::from_db,
    vcard::{self, ContactData},
};
use synchaven_domain::contacts::{
    self,
    store::{AddressBookRow, ContactRow},
    ContactInput,
};

const TAG: &str = "contacts";

/// The address book, contact and category routes together with their OpenAPI description.
pub fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(list_books, create_book))
        .routes(routes!(update_book, delete_book))
        .routes(routes!(export_book))
        .routes(routes!(import_book))
        .routes(routes!(list, create))
        .routes(routes!(get, update, delete))
        .routes(routes!(rename_category))
        .routes(routes!(delete_category))
}

// ---------- Data types ----------

#[derive(Serialize, ToSchema)]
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

#[derive(Deserialize, ToSchema)]
pub struct AddressBookInput {
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Serialize, ToSchema)]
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
    #[schema(nullable = false)]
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

/// All of the user's address books.
#[utoipa::path(get, path = "/addressbooks", operation_id = "list_address_books",
    tag = TAG, security(("bearer" = [])),
    responses(
        (status = 200, body = Vec<AddressBook>),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list_books(State(state): State<AppState>, auth: AuthUser) -> AppResult<Json<Vec<AddressBook>>> {
    let books = contacts::books(&state.db, &auth.id).await?;
    Ok(Json(books.into_iter().map(AddressBook::from_row).collect()))
}

/// Creates an address book.
#[utoipa::path(post, path = "/addressbooks", operation_id = "create_address_book",
    tag = TAG, security(("bearer" = [])),
    request_body = AddressBookInput,
    responses(
        (status = 201, body = AddressBook),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn create_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<AddressBookInput>,
) -> AppResult<(StatusCode, Json<AddressBook>)> {
    let id = contacts::create_book(&state.db, &auth.id, &input.name, &input.description).await?;
    Ok((StatusCode::CREATED, Json(AddressBook::from_row(contacts::book(&state.db, &auth.id, &id).await?))))
}

/// Changes an address book.
#[utoipa::path(put, path = "/addressbooks/{id}", operation_id = "update_address_book",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Address book")),
    request_body = AddressBookInput,
    responses(
        (status = 200, body = AddressBook),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn update_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<AddressBookInput>,
) -> AppResult<Json<AddressBook>> {
    contacts::update_book(&state.db, &auth.id, &id, &input.name, &input.description).await?;
    Ok(Json(AddressBook::from_row(contacts::book(&state.db, &auth.id, &id).await?)))
}

/// Deletes an address book with its contacts.
#[utoipa::path(delete, path = "/addressbooks/{id}", operation_id = "delete_address_book",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Address book")),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> AppResult<StatusCode> {
    contacts::delete_book(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Exports an address book as a vCard file (.vcf).
#[utoipa::path(get, path = "/addressbooks/{id}/export", operation_id = "export_address_book",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Address book")),
    responses(
        (status = 200, content_type = "text/vcard", body = String, description = "vCard file"),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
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
#[utoipa::path(post, path = "/addressbooks/{id}/import", operation_id = "import_address_book",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Address book")),
    request_body(content = String, content_type = "text/vcard", description = "vCard file"),
    responses(
        (status = 200, body = ContactImportResult),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn import_book(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    body: String,
) -> AppResult<Json<ContactImportResult>> {
    let s = contacts::import_book(&state.db, &auth.id, &id, &body).await?;
    Ok(Json(ContactImportResult {
        imported: s.created + s.updated + s.unchanged,
        created: s.created,
        updated: s.updated,
        unchanged: s.unchanged,
        skipped: s.skipped,
    }))
}

/// Result of a vCard import
#[derive(Serialize, ToSchema)]
pub struct ContactImportResult {
    /// Number of cards in the file that were imported: `created + updated + unchanged`
    imported: usize,
    created: usize,
    updated: usize,
    /// Already there with the same content
    unchanged: usize,
    /// Messages about cards that were not imported
    skipped: Vec<String>,
}

// ---------- Contacts ----------

#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListQuery {
    /// Only contacts of this address book (optional)
    addressbook_id: Option<String>,
    /// Search term (optional)
    q: Option<String>,
}

/// The user's contacts, without photos.
#[utoipa::path(get, path = "/contacts", operation_id = "list_contacts",
    tag = TAG, security(("bearer" = [])),
    params(ListQuery),
    responses(
        (status = 200, body = Vec<Contact>),
        (status = 401, body = ErrorBody),
    ))]
pub async fn list(
    State(state): State<AppState>,
    auth: AuthUser,
    Query(q): Query<ListQuery>,
) -> AppResult<Json<Vec<Contact>>> {
    let rows = contacts::list(&state.db, &auth.id, q.addressbook_id.as_deref(), q.q.as_deref()).await?;
    Ok(Json(rows.into_iter().map(|r| Contact::from_row(r, false)).collect()))
}

/// One contact with its photo.
#[utoipa::path(get, path = "/contacts/{id}", operation_id = "get_contact",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Contact")),
    responses(
        (status = 200, body = Contact),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn get(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<Json<Contact>> {
    Ok(Json(Contact::from_row(contacts::get(&state.db, &auth.id, &id).await?, true)))
}

/// Creates a contact.
#[utoipa::path(post, path = "/contacts", operation_id = "create_contact",
    tag = TAG, security(("bearer" = [])),
    request_body = ContactInput,
    responses(
        (status = 201, body = Contact),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn create(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<ContactInput>,
) -> AppResult<(StatusCode, Json<Contact>)> {
    let row = contacts::create(&state.db, &auth.id, input).await?;
    Ok((StatusCode::CREATED, Json(Contact::from_row(row, true))))
}

/// Changes a contact.
#[utoipa::path(put, path = "/contacts/{id}", operation_id = "update_contact",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Contact")),
    request_body = ContactInput,
    responses(
        (status = 200, body = Contact),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn update(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<ContactInput>,
) -> AppResult<Json<Contact>> {
    Ok(Json(Contact::from_row(contacts::update(&state.db, &auth.id, &id, input).await?, true)))
}

/// Deletes a contact.
#[utoipa::path(delete, path = "/contacts/{id}", operation_id = "delete_contact",
    tag = TAG, security(("bearer" = [])),
    params(("id" = String, Path, description = "Contact")),
    responses(
        (status = 204),
        (status = 401, body = ErrorBody),
        (status = 404, body = ErrorBody),
    ))]
pub async fn delete(State(state): State<AppState>, auth: AuthUser, Path(id): Path<String>) -> AppResult<StatusCode> {
    contacts::delete(&state.db, &auth.id, &id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Categories ----------

#[derive(Deserialize, ToSchema)]
pub struct CategoryInput {
    name: String,
    /// Only when renaming
    #[serde(default)]
    new_name: String,
}

#[derive(Serialize, ToSchema)]
pub struct CategoryUpdate {
    /// Number of changed contacts
    updated: usize,
}

/// Renames a category in all of the user's contacts.
#[utoipa::path(post, path = "/contact-categories/rename", operation_id = "rename_contact_category",
    tag = TAG, security(("bearer" = [])),
    request_body = CategoryInput,
    responses(
        (status = 200, body = CategoryUpdate),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn rename_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<CategoryUpdate>> {
    let updated = contacts::rewrite_category(&state.db, &auth.id, &input.name, Some(&input.new_name)).await?;
    Ok(Json(CategoryUpdate { updated }))
}

/// Removes a category from all of the user's contacts.
#[utoipa::path(post, path = "/contact-categories/delete", operation_id = "delete_contact_category",
    tag = TAG, security(("bearer" = [])),
    request_body = CategoryInput,
    responses(
        (status = 200, body = CategoryUpdate),
        (status = 400, body = ErrorBody),
        (status = 401, body = ErrorBody),
    ))]
pub async fn delete_category(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(input): Json<CategoryInput>,
) -> AppResult<Json<CategoryUpdate>> {
    let updated = contacts::rewrite_category(&state.db, &auth.id, &input.name, None).await?;
    Ok(Json(CategoryUpdate { updated }))
}
