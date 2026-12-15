//! The resources of the CardDAV tree and their properties (PROPFIND, REPORT).

use std::fmt::Write as _;

use chrono::{DateTime, Utc};
use sqlx::FromRow;

use super::{
    MAX_VCARD,
    auth::DavUser,
    xml::{El, Multistatus, NS_CARD, NS_CS, NS_DAV, QName, esc, parse_xml, qname, render_prop},
};
use crate::{contacts::store::AddressBookRow, i18n::tr};

#[derive(Debug, FromRow)]
pub(super) struct ObjMeta {
    pub href: String,
    pub etag: String,
    pub size: i64,
    pub updated_at: DateTime<Utc>,
    pub vcard: Option<String>,
}

pub(super) enum Res<'a> {
    Root,
    Principal,
    Home,
    Book(&'a AddressBookRow),
    Object(&'a ObjMeta),
}

pub(super) struct Ctx<'a> {
    pub user: &'a DavUser,
}

impl Ctx<'_> {
    pub(super) fn principal(&self) -> String {
        format!("/dav/principals/{}/", self.user.id)
    }
    pub(super) fn home(&self) -> String {
        format!("/dav/addressbooks/{}/", self.user.id)
    }
    pub(super) fn book(&self, id: &str) -> String {
        format!("/dav/addressbooks/{}/{}/", self.user.id, id)
    }

    /// Content of a property, or `None` if it doesn't exist for this resource.
    pub(super) fn prop(&self, res: &Res, q: &QName) -> Option<String> {
        let href = |h: String| format!("<D:href>{}</D:href>", esc(&h));
        let is_collection = !matches!(res, Res::Object(_));
        match (q.0.as_str(), q.1.as_str()) {
            (NS_DAV, "resourcetype") => Some(match res {
                Res::Root | Res::Home => "<D:collection/>".into(),
                Res::Principal => "<D:collection/><D:principal/>".into(),
                Res::Book(_) => "<D:collection/><C:addressbook/>".into(),
                Res::Object(_) => String::new(),
            }),
            (NS_DAV, "current-user-principal") => Some(href(self.principal())),
            (NS_DAV, "principal-URL") if matches!(res, Res::Principal) => Some(href(self.principal())),
            (NS_DAV, "displayname") => match res {
                Res::Root => Some("Synchaven".into()),
                Res::Principal => Some(esc(&self.user.name)),
                Res::Home => Some(esc(&tr!("contacts.address_books"))),
                Res::Book(b) => Some(esc(&b.name)),
                Res::Object(_) => None,
            },
            (NS_CARD, "addressbook-home-set") if matches!(res, Res::Root | Res::Principal) => Some(href(self.home())),
            (NS_DAV, "principal-collection-set") if matches!(res, Res::Root | Res::Principal) => {
                Some(href("/dav/principals/".into()))
            }
            (NS_DAV, "owner") if is_collection => Some(href(self.principal())),
            (NS_DAV, "current-user-privilege-set") => Some(
                [
                    "read",
                    "write",
                    "write-properties",
                    "write-content",
                    "bind",
                    "unbind",
                    "read-current-user-privilege-set",
                ]
                .iter()
                .fold(String::new(), |mut out, p| {
                    let _ = write!(out, "<D:privilege><D:{p}/></D:privilege>");
                    out
                }),
            ),
            (NS_DAV, "supported-report-set") if matches!(res, Res::Book(_)) => {
                Some(["C:addressbook-multiget", "C:addressbook-query"].iter().fold(String::new(), |mut out, r| {
                    let _ = write!(out, "<D:supported-report><D:report><{r}/></D:report></D:supported-report>");
                    out
                }))
            }
            (NS_CS, "getctag") => match res {
                Res::Book(b) => Some(format!("{}-{}", b.id, b.revision)),
                _ => None,
            },
            (NS_CARD, "addressbook-description") => match res {
                Res::Book(b) => Some(esc(&b.description)),
                _ => None,
            },
            (NS_CARD, "supported-address-data") if matches!(res, Res::Book(_)) => {
                Some("<C:address-data-type content-type=\"text/vcard\" version=\"3.0\"/>".into())
            }
            (NS_CARD, "max-resource-size") if matches!(res, Res::Book(_)) => Some(MAX_VCARD.to_string()),
            (NS_DAV, "getetag") => match res {
                Res::Object(o) => Some(esc(&format!("\"{}\"", o.etag))),
                _ => None,
            },
            (NS_DAV, "getcontenttype") => match res {
                Res::Object(_) => Some("text/vcard; charset=utf-8".into()),
                _ => None,
            },
            (NS_DAV, "getcontentlength") => match res {
                Res::Object(o) => Some(o.size.to_string()),
                _ => None,
            },
            (NS_DAV, "getlastmodified") => match res {
                Res::Object(o) => Some(http_date(o.updated_at)),
                _ => None,
            },
            (NS_CARD, "address-data") => match res {
                Res::Object(o) => o.vcard.as_deref().map(esc),
                _ => None,
            },
            _ => None,
        }
    }

    pub(super) fn respond(&self, ms: &mut Multistatus, href: &str, res: &Res, req: &PropReq) {
        let mut found = Vec::new();
        let mut missing = Vec::new();
        match req {
            PropReq::All => {
                for (ns, name) in [
                    (NS_DAV, "resourcetype"),
                    (NS_DAV, "displayname"),
                    (NS_DAV, "getetag"),
                    (NS_DAV, "getcontenttype"),
                    (NS_DAV, "getcontentlength"),
                    (NS_DAV, "getlastmodified"),
                    (NS_CS, "getctag"),
                ] {
                    let q = qname(ns, name);
                    if let Some(v) = self.prop(res, &q) {
                        found.push(render_prop(&q, Some(&v)));
                    }
                }
            }
            PropReq::Props(list) => {
                for q in list {
                    match self.prop(res, q) {
                        Some(v) => found.push(render_prop(q, Some(&v))),
                        None => missing.push(render_prop(q, None)),
                    }
                }
            }
        }
        ms.propstat(href, &[("200 OK", found), ("404 Not Found", missing)]);
    }
}

pub(super) fn http_date(dt: DateTime<Utc>) -> String {
    dt.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

pub(super) enum PropReq {
    All,
    Props(Vec<QName>),
}

impl PropReq {
    pub(super) fn wants_data(&self) -> bool {
        matches!(self, PropReq::Props(p) if p.iter().any(|q| q.0 == NS_CARD && q.1 == "address-data"))
    }

    pub(super) fn from_prop(el: Option<&El>) -> Self {
        match el {
            Some(p) => PropReq::Props(p.children.iter().map(|c| (c.ns.clone(), c.name.clone())).collect()),
            None => PropReq::All,
        }
    }
}

pub(super) fn parse_propfind(body: &[u8]) -> Option<PropReq> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Some(PropReq::All);
    }
    let root = parse_xml(body)?;
    if root.child(NS_DAV, "allprop").is_some() || root.child(NS_DAV, "propname").is_some() {
        return Some(PropReq::All);
    }
    Some(PropReq::from_prop(root.child(NS_DAV, "prop")))
}
