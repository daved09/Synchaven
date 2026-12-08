//! Preparing imported cards for storage: vCard 2.1 is converted to 3.0, missing required properties are added.

use super::{
    card::Card,
    contact::extract,
    line::{escape, split_unquoted, Line},
};

fn qp_decode(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'=' && i + 2 < b.len() {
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
    out
}

fn decode_charset(bytes: Vec<u8>, charset: Option<&str>) -> String {
    let latin = charset.is_some_and(|c| {
        let c = c.to_lowercase();
        c.contains("8859") || c.contains("1252") || c == "latin1"
    });
    if latin {
        return bytes.iter().map(|&b| b as char).collect();
    }
    match String::from_utf8(bytes) {
        Ok(s) => s,
        // Not valid UTF-8: probably Latin-1 without a CHARSET parameter
        Err(e) => e.into_bytes().iter().map(|&b| b as char).collect(),
    }
}

const STRUCTURED: [&str; 3] = ["N", "ADR", "ORG"];
const TEXT: [&str; 9] = ["FN", "NICKNAME", "TITLE", "ROLE", "NOTE", "LABEL", "CATEGORIES", "X-ABLABEL", "SORT-STRING"];

/// Prepares an imported card for storage: vCard 2.1 is converted to 3.0,
/// missing required fields (UID, FN, N) are added. A card without any name gets `unnamed` as its FN.
pub fn normalize_import(mut card: Card, new_uid: impl FnOnce() -> String, unnamed: &str) -> Card {
    let v21 = card.version().starts_with('2');
    for line in &mut card.lines {
        let qp = line.param("ENCODING").is_some_and(|e| e.eq_ignore_ascii_case("QUOTED-PRINTABLE"));
        let charset = line.param("CHARSET").map(str::to_string);
        if qp || charset.is_some() {
            let bytes = if qp { qp_decode(&line.value) } else { line.value.clone().into_bytes() };
            line.value = decode_charset(bytes, charset.as_deref());
        }
        line.params.retain(|(k, v)| {
            k != "CHARSET" && !(k == "ENCODING" && (v.eq_ignore_ascii_case("QUOTED-PRINTABLE") || v.contains("BIT")))
        });
        for (k, v) in &mut line.params {
            if k == "ENCODING" && v.eq_ignore_ascii_case("BASE64") {
                *v = "b".into();
            }
        }
        if line.param("ENCODING") == Some("b") {
            line.value.retain(|c| !c.is_whitespace());
        }
        if v21 {
            // In vCard 2.1, commas are not escaped; semicolons only separate structured values.
            if STRUCTURED.contains(&line.name.as_str()) {
                let parts: Vec<String> =
                    split_unquoted(&line.value, ';').into_iter().map(|p| escape(&p.replace("\\;", ";"))).collect();
                line.value = parts.join(";");
            } else if line.name == "CATEGORIES" {
                // Commas separate the categories
                let parts: Vec<String> = line.value.split(',').map(|p| escape(&p.replace("\\;", ";"))).collect();
                line.value = parts.join(",");
            } else if TEXT.contains(&line.name.as_str()) {
                line.value = escape(&line.value.replace("\\;", ";").replace("\\n", "\n").replace("\\N", "\n"));
            }
            // Merge TYPE values: TEL;TYPE=CELL;TYPE=PREF → TEL;TYPE=CELL,PREF
            let types: Vec<String> = line.params.iter().filter(|(k, _)| k == "TYPE").map(|(_, v)| v.clone()).collect();
            if types.len() > 1 {
                line.params.retain(|(k, _)| k != "TYPE");
                line.params.push(("TYPE".into(), types.join(",")));
            }
        }
    }
    if v21 {
        card.set("VERSION", Some("3.0".into()));
    }
    if card.get("VERSION").is_none() {
        card.lines.insert(0, Line::new("VERSION", "3.0"));
    }
    if card.uid().is_none() {
        card.set("UID", Some(new_uid()));
    }
    let data = extract(&card);
    if card.text("FN").trim().is_empty() {
        let name = if data.full_name.is_empty() { unnamed.to_string() } else { data.full_name.clone() };
        card.set("FN", Some(escape(&name)));
    }
    if card.get("N").is_none() && !card.version().starts_with('4') {
        card.set("N", Some(";;;;".into()));
    }
    card
}
