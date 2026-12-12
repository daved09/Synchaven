//! Request paths and headers: which resource is meant, `Depth`, and the ETag preconditions.
//!
//! ```text
//! /dav/                                     entry point (current-user-principal)
//! /dav/principals/{user}/                   Principal (addressbook-home-set)
//! /dav/addressbooks/{user}/                 collection of all address books
//! /dav/addressbooks/{user}/{book}/          address book
//! /dav/addressbooks/{user}/{book}/{x}.vcf   contact
//! ```

use axum::http::{header, HeaderMap};

pub(super) enum Target {
    Root,
    Principal(String),
    Home(String),
    Book(String, String),
    Object(String, String, String),
    Unknown,
}

pub(super) fn parse_target(path: &str) -> Target {
    let rest = path.strip_prefix("/dav").unwrap_or(path);
    let segs: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    match segs.as_slice() {
        [] => Target::Root,
        ["principals", u] => Target::Principal(u.to_string()),
        ["addressbooks", u] => Target::Home(u.to_string()),
        ["addressbooks", u, b] => Target::Book(u.to_string(), b.to_string()),
        ["addressbooks", u, b, o] => Target::Object(u.to_string(), b.to_string(), o.to_string()),
        _ => Target::Unknown,
    }
}

pub(super) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
            if let (2, Ok(v)) = (hex.len(), u8::from_str_radix(hex, 16)) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub(super) fn depth(headers: &HeaderMap) -> u8 {
    match headers.get("depth").and_then(|v| v.to_str().ok()).map(str::trim) {
        Some("0") => 0,
        _ => 1,
    }
}

/// Checks If-Match / If-None-Match against the current ETag (`None` = resource missing).
pub(super) fn preconditions_ok(headers: &HeaderMap, current: Option<&str>) -> bool {
    let list = |name: header::HeaderName| -> Option<Vec<String>> {
        let v = headers.get(name)?.to_str().ok()?;
        Some(v.split(',').map(|t| t.trim().trim_start_matches("W/").trim_matches('"').to_string()).collect())
    };
    if let Some(tags) = list(header::IF_MATCH) {
        let ok = match current {
            Some(cur) => tags.iter().any(|t| t == "*" || t == cur),
            None => false,
        };
        if !ok {
            return false;
        }
    }
    if let Some(tags) = list(header::IF_NONE_MATCH) {
        if let Some(cur) = current {
            if tags.iter().any(|t| t == "*" || t == cur) {
                return false;
            }
        }
    }
    true
}
