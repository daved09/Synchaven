//! CardDAV server (RFC 6352) for syncing with DAVx⁵, Thunderbird, iOS and others.
//!
//! Sign-in via HTTP Basic with the account's email address and an app password or – only while
//! two-factor authentication is off – the account password ([`auth`]). The resource tree is described in
//! [`paths`]. Clients detect changes via `getctag` (change counter per address book) and `getetag`.
//!
//! - [`xml`]: parsing request bodies, writing multistatus responses
//! - [`props`]: the resources and their properties
//! - [`query`]: PROPFIND and REPORT
//! - [`resource`]: GET, PUT, DELETE, MKCOL, PROPPATCH

mod auth;
mod filter;
mod paths;
mod props;
mod query;
mod resource;
mod xml;

use axum::{
    extract::{Request, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};

use crate::AppState;
use auth::DavAuth;
use paths::{parse_target, Target};
use props::Ctx;
use synchaven_core::{
    error::{AppError, AppResult},
    i18n::tr,
};
use synchaven_domain::contacts;
use xml::precondition;

pub use auth::AuthCache;

/// Largest request body
const MAX_BODY: usize = 10 * 1024 * 1024;
/// Largest vCard accepted by PUT (also announced as `max-resource-size`)
const MAX_VCARD: usize = 5 * 1024 * 1024;

pub async fn well_known() -> Response {
    (StatusCode::MOVED_PERMANENTLY, [(header::LOCATION, "/dav/")]).into_response()
}

pub async fn handle(State(state): State<AppState>, req: Request) -> Response {
    match handle_inner(state, req).await {
        Ok(r) => r,
        Err(e) => e.into_response(),
    }
}

fn options() -> Response {
    let mut r = StatusCode::OK.into_response();
    let h = r.headers_mut();
    h.insert("DAV", HeaderValue::from_static("1, 3, addressbook"));
    h.insert(
        header::ALLOW,
        HeaderValue::from_static("OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, REPORT, MKCOL"),
    );
    r
}

async fn handle_inner(state: AppState, req: Request) -> AppResult<Response> {
    let (parts, body) = req.into_parts();
    let method = parts.method.as_str().to_ascii_uppercase();
    if method == "OPTIONS" {
        return Ok(options());
    }
    let user = match auth::authenticate(&state, &parts.headers).await? {
        DavAuth::User(user) => user,
        DavAuth::Denied => return Ok(auth::unauthorized()),
        DavAuth::Throttled(wait) => return Ok(auth::too_many_attempts(wait)),
    };
    let body =
        axum::body::to_bytes(body, MAX_BODY).await.map_err(|_| AppError::BadRequest(tr!("error.request_too_large")))?;
    let path = parts.uri.path().to_string();
    let headers = &parts.headers;
    let ctx = Ctx { user: &user };
    let target = parse_target(&path);

    // Own resources only
    let owner = match &target {
        Target::Principal(u) | Target::Home(u) | Target::Book(u, _) | Target::Object(u, _, _) => Some(u),
        _ => None,
    };
    if owner.is_some_and(|u| *u != user.id) {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    if matches!(target, Target::Unknown) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    if matches!(target, Target::Home(_) | Target::Root) {
        contacts::ensure_default_book(&state.db, &user.id).await?;
    }

    let db = &state.db;
    match (method.as_str(), &target) {
        ("PROPFIND", _) => query::propfind(db, &ctx, &target, &path, headers, &body).await,
        ("REPORT", Target::Book(_, b)) => query::report(db, &ctx, b, &body).await,
        ("REPORT", _) => Ok(precondition(StatusCode::FORBIDDEN, "<D:supported-report/>")),
        ("PROPPATCH", Target::Book(_, b)) => resource::proppatch(db, &ctx, b, &body).await,
        ("MKCOL", Target::Book(_, b)) => resource::mkcol(db, &ctx, b, &body).await,
        ("GET" | "HEAD", Target::Object(_, b, o)) => resource::get_object(db, &ctx, b, o).await,
        ("GET" | "HEAD", Target::Book(_, b)) => resource::get_book(db, &ctx, b).await,
        ("GET" | "HEAD", _) => {
            Ok(([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], tr!("dav.info")).into_response())
        }
        ("PUT", Target::Object(_, b, o)) => resource::put_object(db, &ctx, b, o, headers, &body).await,
        ("DELETE", Target::Object(_, b, o)) => resource::delete_object(db, &ctx, b, o, headers).await,
        ("DELETE", Target::Book(_, b)) => resource::delete_book(db, &ctx, b).await,
        ("PUT" | "DELETE" | "MKCOL" | "PROPPATCH", _) => Ok(StatusCode::FORBIDDEN.into_response()),
        _ => Ok(StatusCode::METHOD_NOT_ALLOWED.into_response()),
    }
}

#[cfg(test)]
#[path = "../../test/dav.rs"]
mod tests;
