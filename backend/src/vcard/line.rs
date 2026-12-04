//! Content lines of a vCard: parsing, folding and escaping of values (RFC 6350, section 3).

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub group: Option<String>,
    /// Upper case, e.g. `TEL`
    pub name: String,
    /// Parameter name in upper case, value without quotes
    pub params: Vec<(String, String)>,
    /// Raw (escaped) value
    pub value: String,
}

impl Line {
    pub fn new(name: &str, value: impl Into<String>) -> Self {
        Self { group: None, name: name.to_string(), params: vec![], value: value.into() }
    }

    pub(super) fn with_types(mut self, types: &[&str]) -> Self {
        if !types.is_empty() {
            self.params.push(("TYPE".into(), types.join(",")));
        }
        self
    }

    pub fn param(&self, key: &str) -> Option<&str> {
        self.params.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    /// All TYPE values, lower case (`TYPE=work,voice;TYPE=pref` → work, voice, pref).
    pub fn types(&self) -> Vec<String> {
        self.params
            .iter()
            .filter(|(k, _)| k == "TYPE")
            .flat_map(|(_, v)| v.split(','))
            .map(|t| t.trim().trim_matches('"').to_lowercase())
            .filter(|t| !t.is_empty())
            .collect()
    }

    pub(super) fn serialize(&self, out: &mut String) {
        let mut s = String::new();
        if let Some(g) = &self.group {
            s.push_str(g);
            s.push('.');
        }
        s.push_str(&self.name);
        for (k, v) in &self.params {
            s.push(';');
            s.push_str(k);
            s.push('=');
            if v.contains([':', ';']) {
                s.push('"');
                s.push_str(&v.replace('"', "'"));
                s.push('"');
            } else {
                s.push_str(v);
            }
        }
        s.push(':');
        s.push_str(&self.value);
        fold(&s, out);
    }
}

/// Fold lines after 75 octets without splitting UTF-8 characters.
pub(super) fn fold(line: &str, out: &mut String) {
    let mut len = 0;
    for ch in line.chars() {
        let w = ch.len_utf8();
        if len + w > 75 {
            out.push_str("\r\n ");
            len = 1;
        }
        out.push(ch);
        len += w;
    }
    out.push_str("\r\n");
}

fn is_qp(head: &str) -> bool {
    head.to_ascii_uppercase().contains("QUOTED-PRINTABLE")
}

/// Unfold continuation lines. vCard 2.1 additionally folds quoted-printable values
/// with `=` at the end of the line ("soft line break"); the next line then starts without a space.
pub(super) fn unfold(text: &str) -> Vec<String> {
    let text = text.trim_start_matches('\u{feff}');
    let raw: Vec<&str> = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let mut lines: Vec<String> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let line = raw[i];
        i += 1;
        if line.starts_with([' ', '\t']) {
            if let Some(last) = lines.last_mut() {
                last.push_str(&line[1..]);
                continue;
            }
        }
        if line.trim().is_empty() {
            continue;
        }
        let mut cur = line.to_string();
        let head_is_qp = cur.split_once(':').is_some_and(|(h, _)| is_qp(h));
        while head_is_qp && cur.ends_with('=') && i < raw.len() {
            cur.pop();
            cur.push_str(raw[i]);
            i += 1;
        }
        lines.push(cur);
    }
    lines
}

/// Splits at `sep`, ignoring separators inside quotes.
pub(super) fn split_unquoted(s: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_quotes = false;
    let mut last = 0;
    for (i, c) in s.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c == sep && !in_quotes {
            parts.push(&s[last..i]);
            last = i + c.len_utf8();
        }
    }
    parts.push(&s[last..]);
    parts
}

pub(super) fn parse_line(line: &str) -> Option<Line> {
    let mut in_quotes = false;
    let colon = line.char_indices().find_map(|(i, c)| {
        if c == '"' {
            in_quotes = !in_quotes;
        }
        (c == ':' && !in_quotes).then_some(i)
    })?;
    let (head, value) = (&line[..colon], &line[colon + 1..]);
    let mut segs = split_unquoted(head, ';').into_iter();
    let full_name = segs.next()?.trim();
    let (group, name) = match full_name.rsplit_once('.') {
        Some((g, n)) => (Some(g.to_string()), n),
        None => (None, full_name),
    };
    if name.is_empty() {
        return None;
    }
    let params = segs
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_uppercase(), v.trim().trim_matches('"').to_string()),
            // vCard 2.1: parameters without a name, e.g. `TEL;CELL;PREF:` or `;QUOTED-PRINTABLE`
            None => {
                let v = p.trim().to_uppercase();
                let key = match v.as_str() {
                    "QUOTED-PRINTABLE" | "BASE64" | "8BIT" | "7BIT" | "B" => "ENCODING",
                    _ => "TYPE",
                };
                (key.to_string(), v)
            }
        })
        .collect();
    Some(Line { group, name: name.to_uppercase(), params, value: value.to_string() })
}

// ---------- Escaping ----------

pub fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// Split a structured value (N, ADR, ORG) at unescaped `;` and unescape it.
pub(super) fn components(value: &str) -> Vec<String> {
    split_escaped(value, ';')
}

/// Split a value at unescaped separators and unescape the parts.
pub(super) fn split_escaped(value: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                cur.push(c);
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            c if c == sep => parts.push(unescape(&std::mem::take(&mut cur))),
            _ => cur.push(c),
        }
    }
    parts.push(unescape(&cur));
    parts
}

pub(super) fn join_components(parts: &[&str]) -> String {
    parts.iter().map(|p| escape(p.trim())).collect::<Vec<_>>().join(";")
}
