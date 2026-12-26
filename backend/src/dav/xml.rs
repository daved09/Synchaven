//! The XML of WebDAV: a small namespace-aware element tree for request bodies and the multistatus responses.

use std::fmt::Write as _;

use axum::{
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use quick_xml::{
    NsReader, XmlVersion,
    events::{BytesStart, Event},
    name::ResolveResult,
};

pub(super) const NS_DAV: &str = "DAV:";
pub(super) const NS_CARD: &str = "urn:ietf:params:xml:ns:carddav";
pub(super) const NS_CS: &str = "http://calendarserver.org/ns/";

#[derive(Debug, Default)]
pub(super) struct El {
    pub ns: String,
    pub name: String,
    pub children: Vec<El>,
    pub text: String,
    /// Attributes by local name (namespace declarations left out)
    pub attrs: Vec<(String, String)>,
}

impl El {
    pub(super) fn is(&self, ns: &str, name: &str) -> bool {
        self.ns == ns && self.name == name
    }
    pub(super) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
    }
    pub(super) fn child(&self, ns: &str, name: &str) -> Option<&El> {
        self.children.iter().find(|c| c.is(ns, name))
    }
    /// First matching element at any depth.
    pub(super) fn find(&self, ns: &str, name: &str) -> Option<&El> {
        self.children.iter().find_map(|c| if c.is(ns, name) { Some(c) } else { c.find(ns, name) })
    }
}

/// Deepest nesting accepted. The tree is searched and freed recursively: a few 10,000 levels would overflow the
/// stack, which ends the whole server.
const MAX_DEPTH: usize = 100;

pub(super) fn parse_xml(body: &[u8]) -> Option<El> {
    let text = std::str::from_utf8(body).ok()?;
    let mut reader = NsReader::from_str(text);
    let mut stack = vec![El::default()];
    let element = |ns: ResolveResult, e: &BytesStart| El {
        ns: match ns {
            ResolveResult::Bound(n) => n.0.to_string(),
            _ => String::new(),
        },
        name: e.local_name().as_ref().to_string(),
        attrs: e
            .attributes()
            .flatten()
            .filter(|a| a.key.as_namespace_binding().is_none())
            .filter_map(|a| {
                let value = a.normalized_value(XmlVersion::Implicit1_0).ok()?.into_owned();
                Some((a.key.local_name().as_ref().to_string(), value))
            })
            .collect(),
        ..El::default()
    };
    loop {
        match reader.read_resolved_event().ok()? {
            (_, Event::Start(_)) if stack.len() > MAX_DEPTH => return None,
            (ns, Event::Start(e)) => stack.push(element(ns, &e)),
            (ns, Event::Empty(e)) => {
                let el = element(ns, &e);
                stack.last_mut()?.children.push(el);
            }
            (_, Event::End(_)) => {
                let el = stack.pop()?;
                stack.last_mut()?.children.push(el);
            }
            (_, Event::Text(t)) => stack.last_mut()?.text.push_str(&t.xml10_content()),
            (_, Event::CData(t)) => stack.last_mut()?.text.push_str(&t),
            (_, Event::GeneralRef(r)) => {
                let resolved = match r.resolve_char_ref() {
                    Ok(Some(c)) => c.to_string(),
                    _ => quick_xml::escape::resolve_xml_entity(&r).unwrap_or("").to_string(),
                };
                stack.last_mut()?.text.push_str(&resolved);
            }
            (_, Event::Eof) => break,
            _ => {}
        }
    }
    if stack.len() != 1 {
        return None;
    }
    stack.pop()?.children.into_iter().next()
}

pub(super) fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub(super) type QName = (String, String);

pub(super) fn qname(ns: &str, name: &str) -> QName {
    (ns.to_string(), name.to_string())
}

pub(super) fn render_prop(q: &QName, inner: Option<&str>) -> String {
    let (open, close) = match q.0.as_str() {
        NS_DAV => (format!("D:{}", q.1), format!("D:{}", q.1)),
        NS_CARD => (format!("C:{}", q.1), format!("C:{}", q.1)),
        NS_CS => (format!("CS:{}", q.1), format!("CS:{}", q.1)),
        ns => (format!("X:{} xmlns:X=\"{}\"", q.1, esc(ns)), format!("X:{}", q.1)),
    };
    match inner {
        Some(i) if !i.is_empty() => format!("<{open}>{i}</{close}>"),
        _ => format!("<{open}/>"),
    }
}

pub(super) struct Multistatus(String);

impl Multistatus {
    pub(super) fn new() -> Self {
        Self(String::from(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:carddav\" xmlns:CS=\"http://calendarserver.org/ns/\">",
        ))
    }

    pub(super) fn propstat(&mut self, href: &str, groups: &[(&str, Vec<String>)]) {
        let _ = write!(self.0, "<D:response><D:href>{}</D:href>", esc(href));
        for (status, props) in groups.iter().filter(|(_, p)| !p.is_empty()) {
            self.0.push_str("<D:propstat><D:prop>");
            for p in props {
                self.0.push_str(p);
            }
            let _ = write!(self.0, "</D:prop><D:status>HTTP/1.1 {status}</D:status></D:propstat>");
        }
        self.0.push_str("</D:response>");
    }

    pub(super) fn status(&mut self, href: &str, status: &str) {
        let _ = write!(
            self.0,
            "<D:response><D:href>{}</D:href><D:status>HTTP/1.1 {status}</D:status></D:response>",
            esc(href)
        );
    }

    pub(super) fn finish(mut self) -> Response {
        self.0.push_str("</D:multistatus>");
        xml_response(StatusCode::MULTI_STATUS, self.0)
    }
}

pub(super) fn xml_response(status: StatusCode, body: String) -> Response {
    (status, [(header::CONTENT_TYPE, "application/xml; charset=utf-8")], body).into_response()
}

/// Error response with a precondition, e.g. `<C:no-uid-conflict/>`.
pub(super) fn precondition(status: StatusCode, condition: &str) -> Response {
    xml_response(
        status,
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:error xmlns:D=\"DAV:\" xmlns:C=\"urn:ietf:params:xml:ns:carddav\">{condition}</D:error>"
        ),
    )
}
