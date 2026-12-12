//! Reading methods: PROPFIND and REPORT (addressbook-multiget, addressbook-query).

use axum::{
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use super::{
    filter::Filter,
    paths::{depth, percent_decode, Target},
    props::{parse_propfind, Ctx, ObjMeta, PropReq, Res},
    xml::{parse_xml, precondition, Multistatus, NS_CARD, NS_DAV},
};
use synchaven_core::{error::AppResult, vcard};
use synchaven_domain::contacts::store as contacts;

pub(super) async fn list_objects(db: &SqlitePool, book_id: &str, with_data: bool) -> AppResult<Vec<ObjMeta>> {
    Ok(sqlx::query_as::<_, ObjMeta>(
        "SELECT href, etag, length(CAST(vcard AS BLOB)) AS size, updated_at,
                CASE WHEN ? THEN vcard END AS vcard
         FROM contacts WHERE addressbook_id = ? ORDER BY href",
    )
    .bind(with_data)
    .bind(book_id)
    .fetch_all(db)
    .await?)
}

pub(super) async fn find_object(
    db: &SqlitePool,
    book_id: &str,
    name: &str,
    with_data: bool,
) -> AppResult<Option<ObjMeta>> {
    let decoded = percent_decode(name);
    Ok(sqlx::query_as::<_, ObjMeta>(
        "SELECT href, etag, length(CAST(vcard AS BLOB)) AS size, updated_at,
                CASE WHEN ? THEN vcard END AS vcard
         FROM contacts WHERE addressbook_id = ? AND (href = ? OR href = ?) LIMIT 1",
    )
    .bind(with_data)
    .bind(book_id)
    .bind(name)
    .bind(&decoded)
    .fetch_optional(db)
    .await?)
}

pub(super) async fn propfind(
    db: &SqlitePool,
    ctx: &Ctx<'_>,
    target: &Target,
    path: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> AppResult<Response> {
    let Some(req) = parse_propfind(body) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let depth = depth(headers);
    let mut ms = Multistatus::new();
    match target {
        Target::Root => {
            let href = if path.starts_with("/dav") { "/dav/" } else { "/" };
            ctx.respond(&mut ms, href, &Res::Root, &req);
        }
        Target::Principal(_) => ctx.respond(&mut ms, &ctx.principal(), &Res::Principal, &req),
        Target::Home(_) => {
            ctx.respond(&mut ms, &ctx.home(), &Res::Home, &req);
            if depth > 0 {
                for b in contacts::list_books(db, &ctx.user.id).await? {
                    ctx.respond(&mut ms, &ctx.book(&b.id), &Res::Book(&b), &req);
                }
            }
        }
        Target::Book(_, id) => {
            let book = contacts::owned_book(db, &ctx.user.id, id).await?;
            let base = ctx.book(&book.id);
            ctx.respond(&mut ms, &base, &Res::Book(&book), &req);
            if depth > 0 {
                for o in list_objects(db, &book.id, req.wants_data()).await? {
                    ctx.respond(&mut ms, &format!("{base}{}", o.href), &Res::Object(&o), &req);
                }
            }
        }
        Target::Object(_, b, name) => {
            let book = contacts::owned_book(db, &ctx.user.id, b).await?;
            let Some(o) = find_object(db, &book.id, name, req.wants_data()).await? else {
                return Ok(StatusCode::NOT_FOUND.into_response());
            };
            ctx.respond(&mut ms, &format!("{}{}", ctx.book(&book.id), o.href), &Res::Object(&o), &req);
        }
        Target::Unknown => return Ok(StatusCode::NOT_FOUND.into_response()),
    }
    Ok(ms.finish())
}

// ---------- REPORT ----------

pub(super) async fn report(db: &SqlitePool, ctx: &Ctx<'_>, book_id: &str, body: &[u8]) -> AppResult<Response> {
    let book = contacts::owned_book(db, &ctx.user.id, book_id).await?;
    let base = ctx.book(&book.id);
    let Some(root) = parse_xml(body) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let req = PropReq::from_prop(root.child(NS_DAV, "prop"));
    let mut ms = Multistatus::new();

    if root.is(NS_CARD, "addressbook-multiget") {
        for h in root.children.iter().filter(|c| c.is(NS_DAV, "href")) {
            let href = h.text.trim();
            // Shorten absolute URLs to the path
            let path = match href.find("://") {
                Some(i) => href[i + 3..].find('/').map(|j| &href[i + 3 + j..]).unwrap_or("/"),
                None => href,
            };
            let name = path.rsplit('/').next().unwrap_or("");
            let in_book = percent_decode(path).starts_with(&base) || path.starts_with(&base);
            match (in_book && !name.is_empty()).then_some(()) {
                Some(()) => match find_object(db, &book.id, name, req.wants_data()).await? {
                    Some(o) => ctx.respond(&mut ms, &format!("{base}{}", o.href), &Res::Object(&o), &req),
                    None => ms.status(href, "404 Not Found"),
                },
                None => ms.status(href, "404 Not Found"),
            }
        }
        return Ok(ms.finish());
    }

    if root.is(NS_CARD, "addressbook-query") {
        let filter = match Filter::parse(root.child(NS_CARD, "filter")) {
            Ok(f) => f,
            Err(condition) => return Ok(precondition(StatusCode::FORBIDDEN, condition)),
        };
        let limit = root
            .child(NS_CARD, "limit")
            .and_then(|l| l.child(NS_CARD, "nresults"))
            .and_then(|n| n.text.trim().parse::<usize>().ok());
        let wants_data = req.wants_data();
        let mut found = 0;
        for mut o in list_objects(db, &book.id, wants_data || !filter.is_empty()).await? {
            if !filter.is_empty() {
                let card = o.vcard.as_deref().and_then(|t| vcard::parse_cards(t).into_iter().next());
                if !card.is_some_and(|c| filter.matches(&c)) {
                    continue;
                }
            }
            if limit.is_some_and(|l| found >= l) {
                // RFC 6352, section 8.6.1: the result was truncated
                ms.status(&base, "507 Insufficient Storage");
                break;
            }
            if !wants_data {
                o.vcard = None;
            }
            ctx.respond(&mut ms, &format!("{base}{}", o.href), &Res::Object(&o), &req);
            found += 1;
        }
        return Ok(ms.finish());
    }

    Ok(precondition(StatusCode::FORBIDDEN, "<D:supported-report/>"))
}
