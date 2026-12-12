//! Text syntax shared by iCalendar (RFC 5545) and vCard (RFC 6350): folding of long content lines, escaping of
//! text values and splitting at separators outside of quoted parameter values. Unfolding differs between the two
//! formats (vCard 2.1 also folds quoted-printable values) and stays with each of them.

/// Fold lines after 75 octets without splitting UTF-8 characters.
pub fn fold(line: &str, out: &mut String) {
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

/// Escapes a text value: backslash, `;`, `,` and line breaks.
pub fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\\n")
        .replace('\n', "\\n")
        .replace('\r', "")
}

/// Reverses [`escape`]: `\n` and `\N` become line breaks, any other escaped character stands for itself.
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

/// Splits at `sep`, ignoring separators inside quotes.
pub fn split_unquoted(s: &str, sep: char) -> Vec<&str> {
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

#[cfg(test)]
#[path = "../test/content_line.rs"]
mod tests;
