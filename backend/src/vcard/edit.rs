//! Writing changes from the web UI into a card. Only properties whose value changed are replaced; unchanged
//! entries keep their original line with all parameters and group labels.

use chrono::{DateTime, Utc};

use super::{
    card::Card,
    contact::{ContactData, address, typed_value},
    line::{Line, escape, join_components},
};

pub(super) const KNOWN_TEL: [&str; 6] = ["mobile", "home", "work", "fax", "pager", "other"];
const KNOWN_OTHER: [&str; 3] = ["home", "work", "other"];

fn type_params(name: &str, kind: &str) -> Vec<&'static str> {
    match (name, kind) {
        ("TEL", "mobile") => vec!["CELL"],
        ("TEL", "fax") => vec!["FAX"],
        ("TEL", "pager") => vec!["PAGER"],
        (_, "home") => vec!["HOME"],
        (_, "work") => vec!["WORK"],
        _ => vec![],
    }
}

fn is_known(name: &str, kind: &str) -> bool {
    kind.is_empty() || if name == "TEL" { KNOWN_TEL.contains(&kind) } else { KNOWN_OTHER.contains(&kind) }
}

/// Replaces the lines of a multi-valued property (TEL, EMAIL, URL, ADR). Unchanged entries
/// keep their original line including parameters and group labels.
fn replace_multi<T: PartialEq>(
    card: &mut Card,
    name: &str,
    new: &[T],
    read: impl Fn(&Card, &Line) -> T,
    write: impl Fn(&T) -> (String, String),
) {
    let old: Vec<(Line, T)> =
        card.lines.iter().filter(|l| l.name == name).map(|l| (l.clone(), read(card, l))).collect();
    let mut used = vec![false; old.len()];
    let mut lines = Vec::new();
    let mut labels = Vec::new();
    for entry in new {
        if let Some(i) = old.iter().enumerate().position(|(i, (_, e))| !used[i] && e == entry) {
            used[i] = true;
            lines.push(old[i].0.clone());
            continue;
        }
        let (kind, value) = write(entry);
        let mut line = Line::new(name, value);
        if is_known(name, &kind) {
            line = line.with_types(&type_params(name, &kind));
        } else {
            // Custom label as with Apple/DAVx⁵: itemN.TEL + itemN.X-ABLabel
            let g = card.free_group(&labels);
            line.group = Some(g.clone());
            labels.push(Line { group: Some(g), ..Line::new("X-ABLABEL", escape(&kind)) });
        }
        lines.push(line);
    }
    lines.extend(labels);
    card.replace(&[name], lines);
}

/// Applies the changed fields (`new` compared to `old`) to the card.
pub fn apply(card: &mut Card, old: &ContactData, new: &ContactData) {
    let v4 = card.version().starts_with('4');
    let opt = |s: &str| (!s.trim().is_empty()).then(|| escape(s.trim()));

    // Compare with the card's FN: an outdated FN is corrected on the next edit.
    if card.text("FN").trim() != new.full_name {
        card.set("FN", Some(escape(&new.full_name)));
    }
    let n_new = [&new.family_name, &new.given_name, &new.additional_names, &new.prefix, &new.suffix];
    let n_old = [&old.family_name, &old.given_name, &old.additional_names, &old.prefix, &old.suffix];
    if n_new != n_old || card.get("N").is_none() {
        let parts: Vec<&str> = n_new.iter().map(|s| s.as_str()).collect();
        card.set("N", Some(join_components(&parts)));
    }
    if new.nickname != old.nickname {
        card.set("NICKNAME", opt(&new.nickname));
    }
    if (&new.organization, &new.department) != (&old.organization, &old.department) {
        let org = if new.department.is_empty() {
            opt(&new.organization)
        } else {
            Some(join_components(&[&new.organization, &new.department]))
        };
        card.set("ORG", org);
    }
    if new.title != old.title {
        card.set("TITLE", opt(&new.title));
    }
    if new.note != old.note {
        card.set("NOTE", (!new.note.trim().is_empty()).then(|| escape(&new.note)));
    }
    if new.categories != old.categories {
        let value = new.categories.iter().map(|c| escape(c)).collect::<Vec<_>>().join(",");
        card.set("CATEGORIES", (!value.is_empty()).then_some(value));
    }
    if new.birthday != old.birthday {
        let b = new.birthday.trim();
        let line = match b.strip_prefix("--") {
            Some(md) if v4 => Some(Line::new("BDAY", format!("--{}", md.replace('-', "")))),
            // vCard 3.0 has no date without a year: Apple convention, which DAVx⁵ also understands
            Some(md) => Some(Line {
                params: vec![("X-APPLE-OMIT-YEAR".into(), "1604".into())],
                ..Line::new("BDAY", format!("1604-{md}"))
            }),
            None if b.is_empty() => None,
            None => Some(Line::new("BDAY", b)),
        };
        card.replace(&["BDAY"], line.into_iter().collect());
    }

    if new.phones != old.phones {
        replace_multi(card, "TEL", &new.phones, typed_value, |t| (t.kind.clone(), escape(&t.value)));
    }
    if new.emails != old.emails {
        replace_multi(card, "EMAIL", &new.emails, typed_value, |t| (t.kind.clone(), escape(&t.value)));
    }
    if new.urls != old.urls {
        replace_multi(card, "URL", &new.urls, typed_value, |t| (t.kind.clone(), t.value.clone()));
    }
    if new.addresses != old.addresses {
        replace_multi(card, "ADR", &new.addresses, address, |a| {
            let parts = [&a.po_box, &a.extended, &a.street, &a.locality, &a.region, &a.postal_code, &a.country];
            (a.kind.clone(), join_components(&parts.map(std::string::String::as_str)))
        });
    }
    card.drop_orphan_groups();
}

fn rev_value(now: DateTime<Utc>) -> String {
    now.format("%Y%m%dT%H%M%SZ").to_string()
}

/// Sets REV (time of the last change) to `now`.
pub fn touch(card: &mut Card, now: DateTime<Utc>) {
    card.lines.retain(|l| l.name != "REV");
    card.lines.push(Line::new("REV", rev_value(now)));
}

/// New card (vCard 3.0) from the form data.
pub fn create(uid: &str, data: &ContactData, now: DateTime<Utc>) -> Card {
    let mut card = Card {
        lines: vec![
            Line::new("VERSION", "3.0"),
            Line::new("PRODID", "-//Synchaven//Synchaven//DE"),
            Line::new("UID", uid),
        ],
    };
    apply(&mut card, &ContactData::default(), data);
    card.set("REV", Some(rev_value(now)));
    card
}

/// Sets or removes the photo. `data_url` is a data: URL (`data:image/jpeg;base64,…`) or empty
/// to remove it. Returns `false` if the URL is not usable.
pub fn set_photo(card: &mut Card, data_url: &str) -> bool {
    let data_url = data_url.trim();
    if data_url.is_empty() {
        card.replace(&["PHOTO"], vec![]);
        return true;
    }
    let Some((head, data)) = data_url.strip_prefix("data:").and_then(|r| r.split_once(',')) else {
        return false;
    };
    let Some(mime) = head.strip_suffix(";base64") else { return false };
    let ty = mime.trim().trim_start_matches("image/").to_uppercase();
    if ty.is_empty() || !ty.chars().all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-') {
        return false;
    }
    let data: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    let valid = !data.is_empty() && data.chars().all(|c| c.is_ascii_alphanumeric() || "+/=".contains(c));
    if !valid {
        return false;
    }
    let line = if card.version().starts_with('4') {
        Line::new("PHOTO", format!("data:{};base64,{data}", mime.trim()))
    } else {
        Line { params: vec![("ENCODING".into(), "b".into()), ("TYPE".into(), ty)], ..Line::new("PHOTO", data) }
    };
    card.replace(&["PHOTO"], vec![line]);
    true
}
