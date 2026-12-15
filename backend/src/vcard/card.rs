//! A vCard as a list of content lines: reading a .vcf file, accessing properties and writing it back.
//!
//! Lines are kept as they are, so properties Synchaven does not know survive a round trip unchanged.

use super::line::{Line, fold, parse_line, unescape, unfold};

#[derive(Debug, Clone, Default)]
pub struct Card {
    /// Content between BEGIN:VCARD and END:VCARD
    pub lines: Vec<Line>,
}

/// Reads all vCards from a text (a .vcf file may contain any number of them).
pub fn parse_cards(text: &str) -> Vec<Card> {
    let mut cards = Vec::new();
    let mut current: Option<Card> = None;
    let mut depth = 0usize; // AGENT cards in vCard 2.1 can be nested
    for raw in unfold(text) {
        let Some(line) = parse_line(&raw) else { continue };
        let is_vcard = line.value.trim().eq_ignore_ascii_case("VCARD");
        match line.name.as_str() {
            "BEGIN" if is_vcard => {
                if current.is_none() {
                    current = Some(Card::default());
                    depth = 0;
                } else {
                    depth += 1;
                }
            }
            "END" if is_vcard => {
                if depth > 0 {
                    depth -= 1;
                } else if let Some(c) = current.take() {
                    cards.push(c);
                }
            }
            _ => {
                if let (Some(c), 0) = (current.as_mut(), depth) {
                    c.lines.push(line);
                }
            }
        }
    }
    cards
}

impl Card {
    pub fn get(&self, name: &str) -> Option<&Line> {
        self.lines.iter().find(|l| l.name == name)
    }

    pub fn text(&self, name: &str) -> String {
        self.get(name).map(|l| unescape(&l.value)).unwrap_or_default()
    }

    pub fn version(&self) -> &str {
        self.get("VERSION").map_or("3.0", |l| l.value.trim())
    }

    pub fn uid(&self) -> Option<String> {
        self.get("UID").map(|l| l.value.trim().to_string()).filter(|u| !u.is_empty())
    }

    pub fn kind(&self) -> String {
        self.get("KIND")
            .or_else(|| self.get("X-ADDRESSBOOKSERVER-KIND"))
            .map(|l| l.value.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .unwrap_or_else(|| "individual".into())
    }

    pub fn serialize(&self) -> String {
        let mut out = String::new();
        fold("BEGIN:VCARD", &mut out);
        // VERSION must directly follow BEGIN
        if let Some(v) = self.get("VERSION") {
            v.serialize(&mut out);
        }
        for l in self.lines.iter().filter(|l| l.name != "VERSION") {
            l.serialize(&mut out);
        }
        fold("END:VCARD", &mut out);
        out
    }

    /// Replaces all lines with one of the names at the position of the first of them.
    pub(super) fn replace(&mut self, names: &[&str], new_lines: Vec<Line>) {
        let pos = self.lines.iter().position(|l| names.contains(&l.name.as_str())).unwrap_or(self.lines.len());
        let before = self.lines[..pos].len();
        let removed_before = self.lines[..pos].iter().filter(|l| names.contains(&l.name.as_str())).count();
        self.lines.retain(|l| !names.contains(&l.name.as_str()));
        let at = before - removed_before;
        for (i, l) in new_lines.into_iter().enumerate() {
            self.lines.insert(at + i, l);
        }
    }

    pub(super) fn set(&mut self, name: &str, value: Option<String>) {
        self.replace(&[name], value.map(|v| Line::new(name, v)).into_iter().collect());
    }

    /// Remove group lines such as `item1.X-ABLabel` whose actual property is gone.
    pub(super) fn drop_orphan_groups(&mut self) {
        let used: std::collections::HashSet<String> =
            self.lines.iter().filter(|l| !l.name.starts_with("X-")).filter_map(|l| l.group.clone()).collect();
        self.lines.retain(|l| match &l.group {
            Some(g) if l.name.starts_with("X-") => used.contains(g),
            _ => true,
        });
    }

    /// Free group name `itemN` that occurs neither in the card nor in `extra`.
    pub(super) fn free_group(&self, extra: &[Line]) -> String {
        let taken = |g: &str| {
            self.lines.iter().chain(extra).any(|l| l.group.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(g)))
        };
        #[expect(clippy::maybe_infinite_iter, reason = "only finitely many names are taken, so `find` ends")]
        (1..).map(|n| format!("item{n}")).find(|g| !taken(g)).expect("only finitely many groups are taken")
    }

    /// Custom label of a grouped property (`itemN.X-ABLabel`).
    pub(super) fn label_of(&self, line: &Line) -> Option<String> {
        let g = line.group.as_ref()?;
        self.lines
            .iter()
            .find(|l| l.name == "X-ABLABEL" && l.group.as_ref().is_some_and(|x| x.eq_ignore_ascii_case(g)))
            .map(|l| unescape(&l.value))
    }
}
