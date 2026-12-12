//! The structured contact data of the web UI and how it is read from a card.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{
    card::Card,
    edit::KNOWN_TEL,
    line::{components, split_escaped, unescape, Line},
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct TypedValue {
    /// e.g. `mobile`, `home`, `work`, `other` or a custom label
    #[serde(rename = "type")]
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct Address {
    #[serde(rename = "type")]
    pub kind: String,
    pub po_box: String,
    pub extended: String,
    pub street: String,
    pub locality: String,
    pub region: String,
    pub postal_code: String,
    pub country: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema)]
#[serde(default)]
pub struct ContactData {
    pub full_name: String,
    pub prefix: String,
    pub given_name: String,
    pub additional_names: String,
    pub family_name: String,
    pub suffix: String,
    pub nickname: String,
    pub organization: String,
    pub department: String,
    pub title: String,
    pub phones: Vec<TypedValue>,
    pub emails: Vec<TypedValue>,
    pub addresses: Vec<Address>,
    pub urls: Vec<TypedValue>,
    /// `YYYY-MM-DD` or `--MM-DD` (without year)
    pub birthday: String,
    pub note: String,
    /// Categories (`CATEGORIES`), e.g. "Family", "Work"
    pub categories: Vec<String>,
}

/// Clean up categories: trim whitespace, remove empty ones and duplicates (case-insensitive).
pub fn clean_categories<S: AsRef<str>>(list: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in list {
        let c = c.as_ref().split_whitespace().collect::<Vec<_>>().join(" ");
        if !c.is_empty() && !out.iter().any(|x| x.to_lowercase() == c.to_lowercase()) {
            out.push(c);
        }
    }
    out
}

impl ContactData {
    /// Name from the name parts (prefix, first name, additional names, last name, suffix).
    pub fn parts_name(&self) -> String {
        [&self.prefix, &self.given_name, &self.additional_names, &self.family_name, &self.suffix]
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Own name: the nickname, if set, otherwise the name from the name parts.
    pub fn own_name(&self) -> String {
        let nickname = self.nickname.trim();
        if nickname.is_empty() {
            self.parts_name()
        } else {
            nickname.to_string()
        }
    }

    /// Derive the display name from nickname, name parts, company, email or phone.
    pub fn derived_name(&self) -> String {
        let name = self.own_name();
        let found = [name.as_str(), self.organization.trim()]
            .into_iter()
            .chain(self.emails.iter().map(|e| e.value.trim()))
            .chain(self.phones.iter().map(|e| e.value.trim()))
            .find(|s| !s.is_empty())
            .unwrap_or("")
            .to_string();
        found
    }

    pub fn normalize(&mut self) {
        for s in [
            &mut self.full_name,
            &mut self.prefix,
            &mut self.given_name,
            &mut self.additional_names,
            &mut self.family_name,
            &mut self.suffix,
            &mut self.nickname,
            &mut self.organization,
            &mut self.department,
            &mut self.title,
            &mut self.birthday,
        ] {
            *s = s.trim().to_string();
        }
        self.note = self.note.trim_end().to_string();
        self.categories = clean_categories(&self.categories);
        for list in [&mut self.phones, &mut self.emails, &mut self.urls] {
            list.retain(|t| !t.value.trim().is_empty());
            for t in list.iter_mut() {
                t.value = t.value.trim().to_string();
                t.kind = normalize_kind(&t.kind);
            }
        }
        self.addresses.retain(|a| {
            [&a.po_box, &a.extended, &a.street, &a.locality, &a.region, &a.postal_code, &a.country]
                .iter()
                .any(|s| !s.trim().is_empty())
        });
        for a in &mut self.addresses {
            a.kind = normalize_kind(&a.kind);
        }
        self.update_full_name();
    }

    /// Set the display name: a nickname takes precedence, otherwise it is built from the name parts (no
    /// custom display name). Only without either is an existing name kept (e.g. `FN` of an imported card),
    /// otherwise company, email or phone.
    pub fn update_full_name(&mut self) {
        let name = self.own_name();
        if !name.is_empty() {
            self.full_name = name;
        } else if self.full_name.trim().is_empty() {
            self.full_name = self.derived_name();
        }
    }
}

/// Lower-case known types, leave custom labels unchanged.
fn normalize_kind(kind: &str) -> String {
    let lower = kind.trim().to_lowercase();
    if lower.is_empty() || KNOWN_TEL.contains(&lower.as_str()) {
        lower
    } else {
        kind.trim().to_string()
    }
}

/// Map Apple labels such as `_$!<Mobile>!$_` to our types.
fn label_type(label: &str) -> String {
    let inner = label.trim().trim_start_matches("_$!<").trim_end_matches(">!$_");
    match inner.to_lowercase().as_str() {
        "mobile" | "iphone" | "cell" => "mobile".into(),
        "home" => "home".into(),
        "work" => "work".into(),
        "homefax" | "workfax" | "otherfax" | "fax" => "fax".into(),
        "pager" => "pager".into(),
        "other" => "other".into(),
        "homepage" => "home".into(),
        _ => label.trim().to_string(),
    }
}

fn entry_type(card: &Card, line: &Line) -> String {
    if let Some(label) = card.label_of(line) {
        return label_type(&label);
    }
    let types = line.types();
    let has = |t: &str| types.iter().any(|x| x == t);
    if line.name == "TEL" {
        if has("cell") {
            return "mobile".into();
        }
        if has("fax") {
            return "fax".into();
        }
        if has("pager") {
            return "pager".into();
        }
    }
    if has("work") {
        "work".into()
    } else if has("home") {
        "home".into()
    } else {
        "other".into()
    }
}

pub(super) fn typed_value(card: &Card, line: &Line) -> TypedValue {
    let mut value = unescape(line.value.trim());
    if line.name == "TEL" {
        value = value.strip_prefix("tel:").unwrap_or(&value).to_string();
    }
    if line.name == "EMAIL" {
        value = value.strip_prefix("mailto:").unwrap_or(&value).to_string();
    }
    TypedValue { kind: entry_type(card, line), value: value.trim().to_string() }
}

pub(super) fn address(card: &Card, line: &Line) -> Address {
    let c = components(&line.value);
    let part = |i: usize| c.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
    Address {
        kind: entry_type(card, line),
        po_box: part(0),
        extended: part(1),
        street: part(2),
        locality: part(3),
        region: part(4),
        postal_code: part(5),
        country: part(6),
    }
}

/// Convert a birthday to `YYYY-MM-DD` or `--MM-DD`.
fn normalize_bday(line: &Line) -> String {
    let v = line.value.trim();
    let v = v.split('T').next().unwrap_or(v);
    let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
    let omit_year = line.param("X-APPLE-OMIT-YEAR").is_some();
    if v.starts_with("--") && digits.len() == 4 {
        return format!("--{}-{}", &digits[..2], &digits[2..]);
    }
    if digits.len() == 8 {
        let (y, m, d) = (&digits[..4], &digits[4..6], &digits[6..]);
        return if omit_year || y == "1604" { format!("--{m}-{d}") } else { format!("{y}-{m}-{d}") };
    }
    v.to_string()
}

/// Read structured data from a card.
pub fn extract(card: &Card) -> ContactData {
    let n = card.get("N").map(|l| components(&l.value)).unwrap_or_default();
    let n_part = |i: usize| n.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
    let org = card.get("ORG").map(|l| components(&l.value)).unwrap_or_default();
    let all = |name: &'static str| card.lines.iter().filter(move |l| l.name == name);

    let mut data = ContactData {
        full_name: card.text("FN").trim().to_string(),
        family_name: n_part(0),
        given_name: n_part(1),
        additional_names: n_part(2),
        prefix: n_part(3),
        suffix: n_part(4),
        nickname: card.text("NICKNAME").trim().to_string(),
        organization: org.first().map(|s| s.trim().to_string()).unwrap_or_default(),
        department: org.get(1).map(|s| s.trim().to_string()).unwrap_or_default(),
        title: card.text("TITLE").trim().to_string(),
        phones: all("TEL").map(|l| typed_value(card, l)).collect(),
        emails: all("EMAIL").map(|l| typed_value(card, l)).collect(),
        addresses: all("ADR").map(|l| address(card, l)).collect(),
        urls: all("URL").map(|l| typed_value(card, l)).collect(),
        birthday: card.get("BDAY").map(normalize_bday).unwrap_or_default(),
        note: all("NOTE").map(|l| unescape(&l.value)).collect::<Vec<_>>().join("\n").trim_end().to_string(),
        categories: clean_categories(&all("CATEGORIES").flat_map(|l| split_escaped(&l.value, ',')).collect::<Vec<_>>()),
    };
    data.phones.retain(|t| !t.value.is_empty());
    data.emails.retain(|t| !t.value.is_empty());
    data.urls.retain(|t| !t.value.is_empty());
    data.update_full_name();
    data
}

/// Photo as a data: URL (for display in the web UI).
pub fn photo(card: &Card) -> Option<String> {
    let line = card.get("PHOTO")?;
    let v = line.value.trim();
    if v.starts_with("data:") || v.starts_with("http://") || v.starts_with("https://") {
        return Some(v.to_string());
    }
    let enc = line.param("ENCODING").unwrap_or("").to_lowercase();
    if enc == "b" || enc == "base64" {
        let ty = line
            .types()
            .into_iter()
            .find(|t| !t.is_empty())
            .map(|t| t.trim_start_matches("image/").to_string())
            .unwrap_or_else(|| "jpeg".into());
        let data: String = v.chars().filter(|c| !c.is_whitespace()).collect();
        return Some(format!("data:image/{ty};base64,{data}"));
    }
    None
}

/// Text for searching (lower case).
pub fn search_text(d: &ContactData) -> String {
    let mut parts =
        vec![d.full_name.clone(), d.nickname.clone(), d.organization.clone(), d.department.clone(), d.title.clone()];
    parts.extend(d.emails.iter().map(|e| e.value.clone()));
    parts.extend(d.phones.iter().map(|e| e.value.clone()));
    parts.extend(d.phones.iter().map(|e| e.value.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect()));
    parts.extend(d.addresses.iter().map(|a| format!("{} {} {}", a.street, a.postal_code, a.locality)));
    parts.extend(d.categories.iter().cloned());
    parts.join(" ").to_lowercase()
}
