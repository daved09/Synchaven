//! Methods on single resources: GET of cards and books, PUT and DELETE of cards, MKCOL and PROPPATCH of books.

use std::borrow::Cow;

use axum::{
    body::Body,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};

use super::{
    MAX_VCARD,
    paths::{percent_decode, preconditions_ok},
    props::{Ctx, http_date},
    query::list_objects,
    xml::{El, Multistatus, NS_CARD, NS_DAV, QName, esc, parse_xml, precondition, render_prop},
};
use crate::{
    contacts,
    db::{
        Db,
        contacts::{self as store, ContactRow},
    },
    error::AppResult,
    i18n::tr,
    validate::MAX_NAME_CHARS,
    vcard,
};

/// New values for display name/description from PROPPATCH or extended MKCOL.
struct BookProps {
    name: Option<String>,
    description: Option<String>,
    rejected: Vec<QName>,
    accepted: Vec<QName>,
}

fn book_props(root: &El) -> BookProps {
    let mut p = BookProps { name: None, description: None, rejected: vec![], accepted: vec![] };
    for action in root.children.iter().filter(|c| c.ns == NS_DAV && (c.name == "set" || c.name == "remove")) {
        let set = action.name == "set";
        let Some(prop) = action.child(NS_DAV, "prop") else { continue };
        for el in &prop.children {
            let q = (el.ns.clone(), el.name.clone());
            let value = if set { el.text.trim().to_string() } else { String::new() };
            match (el.ns.as_str(), el.name.as_str()) {
                (NS_DAV, "displayname") => p.name = Some(value),
                (NS_CARD, "addressbook-description") => p.description = Some(value),
                // When creating via MKCOL, the resource type is part of it
                (NS_DAV, "resourcetype") if el.child(NS_CARD, "addressbook").is_some() => {}
                // Colors and the like are silently accepted but not stored
                (ns, _) if ns != NS_DAV && ns != NS_CARD => {}
                _ => {
                    p.rejected.push(q);
                    continue;
                }
            }
            p.accepted.push((el.ns.clone(), el.name.clone()));
        }
    }
    p
}

/// Display name from a client: not empty, cut to the length allowed in the web UI.
fn book_name(name: &str) -> Option<String> {
    (!name.is_empty()).then(|| name.chars().take(MAX_NAME_CHARS).collect())
}

pub(super) async fn proppatch(db: &Db, ctx: &Ctx<'_>, book_id: &str, body: &[u8]) -> AppResult<Response> {
    let book = store::owned_book(db, &ctx.user.id, book_id).await?;
    let Some(root) = parse_xml(body).filter(|r| r.is(NS_DAV, "propertyupdate")) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let p = book_props(&root);
    let render = |list: &[QName]| list.iter().map(|q| render_prop(q, None)).collect::<Vec<_>>();
    let mut ms = Multistatus::new();
    let href = ctx.book(&book.id);
    if !p.rejected.is_empty() {
        ms.propstat(&href, &[("403 Forbidden", render(&p.rejected)), ("424 Failed Dependency", render(&p.accepted))]);
        return Ok(ms.finish());
    }
    let name = p.name.as_deref().and_then(book_name).unwrap_or(book.name);
    let description = p.description.unwrap_or(book.description);
    store::update_book(db, &book.id, &name, &description).await?;
    ms.propstat(&href, &[("200 OK", render(&p.accepted))]);
    Ok(ms.finish())
}

pub(super) async fn mkcol(db: &Db, ctx: &Ctx<'_>, id: &str, body: &[u8]) -> AppResult<Response> {
    let valid = !id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if !valid {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    if store::book_exists(db, id).await? {
        return Ok(StatusCode::METHOD_NOT_ALLOWED.into_response());
    }
    let mut name = tr!("contacts.new_book_name");
    let mut description = String::new();
    if !body.iter().all(u8::is_ascii_whitespace) {
        let Some(root) = parse_xml(body) else {
            return Ok(StatusCode::BAD_REQUEST.into_response());
        };
        // Address books only, no other collection types (e.g. calendars)
        if let Some(rt) = root.find(NS_DAV, "resourcetype")
            && rt.child(NS_CARD, "addressbook").is_none()
        {
            return Ok(precondition(StatusCode::FORBIDDEN, "<D:valid-resourcetype/>"));
        }
        let p = book_props(&root);
        if let Some(n) = p.name.as_deref().and_then(book_name) {
            name = n;
        }
        description = p.description.unwrap_or_default();
    }
    store::create_book(db, &ctx.user.id, id, &name, &description).await?;
    Ok(StatusCode::CREATED.into_response())
}

async fn find_row(db: &Db, book_id: &str, name: &str) -> AppResult<Option<ContactRow>> {
    Ok(store::find_by_href(db, book_id, name, &percent_decode(name)).await?)
}

fn etag_header(etag: &str) -> (header::HeaderName, String) {
    (header::ETAG, format!("\"{etag}\""))
}

pub(super) async fn get_object(db: &Db, ctx: &Ctx<'_>, book_id: &str, name: &str) -> AppResult<Response> {
    let book = store::owned_book(db, &ctx.user.id, book_id).await?;
    let Some(row) = find_row(db, &book.id, name).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    Ok((
        [
            (header::CONTENT_TYPE, "text/vcard; charset=utf-8".to_string()),
            etag_header(&row.etag),
            (header::LAST_MODIFIED, http_date(row.updated_at)),
        ],
        row.vcard,
    )
        .into_response())
}

pub(super) async fn get_book(db: &Db, ctx: &Ctx<'_>, book_id: &str) -> AppResult<Response> {
    let book = store::owned_book(db, &ctx.user.id, book_id).await?;
    let mut body = String::new();
    for o in list_objects(db, &book.id, true).await? {
        body.push_str(o.vcard.unwrap_or_default().trim_end());
        body.push_str("\r\n");
    }
    Ok(([(header::CONTENT_TYPE, "text/vcard; charset=utf-8")], body).into_response())
}

pub(super) async fn put_object(
    db: &Db,
    ctx: &Ctx<'_>,
    book_id: &str,
    name: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> AppResult<Response> {
    let book = store::owned_book(db, &ctx.user.id, book_id).await?;
    let existing = find_row(db, &book.id, name).await?;
    if !preconditions_ok(headers, existing.as_ref().map(|r| r.etag.as_str())) {
        return Ok(StatusCode::PRECONDITION_FAILED.into_response());
    }
    if body.len() > MAX_VCARD {
        return Ok(precondition(StatusCode::FORBIDDEN, "<C:max-resource-size/>"));
    }
    let Ok(text) = std::str::from_utf8(body) else {
        return Ok(precondition(StatusCode::FORBIDDEN, "<C:supported-address-data/>"));
    };
    let mut cards = vcard::parse_cards(text);
    if cards.len() != 1 {
        return Ok(precondition(StatusCode::FORBIDDEN, "<C:valid-address-data/>"));
    }
    let mut card = cards.remove(0);
    let shrunk = contacts::shrink_photo(&mut card).await;
    // Otherwise stored exactly as sent
    let text = if shrunk { Cow::Owned(card.serialize()) } else { Cow::Borrowed(text) };
    let stem = percent_decode(name);
    let stem = stem.strip_suffix(".vcf").unwrap_or(&stem);
    let idx = contacts::index(&card, stem);

    let mut tx = db.begin_write().await?;
    if let Some(other) = store::find_by_uid(&mut tx, &book.id, &idx.uid).await?
        && existing.as_ref().is_none_or(|e| e.id != other.id)
    {
        return Ok(precondition(
            StatusCode::CONFLICT,
            &format!(
                "<C:no-uid-conflict><D:href>{}{}</D:href></C:no-uid-conflict>",
                esc(&ctx.book(&book.id)),
                esc(&other.href)
            ),
        ));
    }
    let created = existing.is_none();
    match &existing {
        Some(row) => contacts::update_contact(&mut tx, row, &text, &idx).await?,
        None => {
            contacts::insert_contact(&mut tx, &book.id, name, &text, &idx, None).await?;
        }
    }
    tx.commit().await?;
    let code = if created { StatusCode::CREATED } else { StatusCode::NO_CONTENT };
    if shrunk {
        // No ETag: the client must fetch the card again, as it isn't stored as sent (RFC 6352, 6.3.2.3)
        return Ok(code.into_response());
    }
    Ok((code, [etag_header(&contacts::etag_of(&text))], Body::empty()).into_response())
}

pub(super) async fn delete_object(
    db: &Db,
    ctx: &Ctx<'_>,
    book_id: &str,
    name: &str,
    headers: &HeaderMap,
) -> AppResult<Response> {
    let book = store::owned_book(db, &ctx.user.id, book_id).await?;
    let Some(row) = find_row(db, &book.id, name).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    if !preconditions_ok(headers, Some(&row.etag)) {
        return Ok(StatusCode::PRECONDITION_FAILED.into_response());
    }
    // Contact and its book's revision change together
    let mut tx = db.begin_write().await?;
    store::delete(&mut tx, &row).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub(super) async fn delete_book(db: &Db, ctx: &Ctx<'_>, book_id: &str) -> AppResult<Response> {
    store::owned_book(db, &ctx.user.id, book_id).await?;
    store::delete_book(db, book_id).await?;
    tracing::info!("CardDAV: address book {book_id} deleted by account {}", ctx.user.id);
    Ok(StatusCode::NO_CONTENT.into_response())
}
