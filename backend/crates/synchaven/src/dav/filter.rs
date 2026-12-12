//! The filter of an addressbook-query REPORT (RFC 6352, section 10.5): which cards it returns.
//!
//! Supported are prop-filter (with `test`, is-not-defined, text-match and param-filter), text-match with every
//! match type, `negate-condition` and the collations `i;unicode-casemap` (the default), `i;ascii-casemap` and
//! `i;octet`. As in other servers, a text-match or param-filter matches if any instance of the property does.

use super::xml::{El, NS_CARD};
use synchaven_core::{content_line::unescape, vcard::Card};

/// A parsed `<C:filter>`; without one, every card matches.
#[derive(Debug, Default)]
pub(super) struct Filter {
    all_of: bool,
    props: Vec<PropFilter>,
}

#[derive(Debug)]
struct PropFilter {
    /// Upper case, e.g. `EMAIL`
    name: String,
    all_of: bool,
    not_defined: bool,
    texts: Vec<TextMatch>,
    params: Vec<ParamFilter>,
}

#[derive(Debug)]
struct ParamFilter {
    name: String,
    not_defined: bool,
    text: Option<TextMatch>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum MatchType {
    Equals,
    Contains,
    StartsWith,
    EndsWith,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Collation {
    UnicodeCasemap,
    AsciiCasemap,
    Octet,
}

impl Collation {
    fn fold(self, s: &str) -> String {
        match self {
            Collation::UnicodeCasemap => s.to_lowercase(),
            Collation::AsciiCasemap => s.to_ascii_lowercase(),
            Collation::Octet => s.to_string(),
        }
    }
}

#[derive(Debug)]
struct TextMatch {
    /// Already folded with the collation
    text: String,
    collation: Collation,
    match_type: MatchType,
    negate: bool,
}

/// Why a filter cannot be evaluated: the CardDAV precondition to report (with status 403).
pub(super) const UNSUPPORTED_COLLATION: &str = "<C:supported-collation/>";
pub(super) const UNSUPPORTED_FILTER: &str = "<C:supported-filter/>";

fn all_of(el: &El) -> Result<bool, &'static str> {
    match el.attr("test").map(str::trim) {
        None | Some("anyof") => Ok(false),
        Some("allof") => Ok(true),
        Some(_) => Err(UNSUPPORTED_FILTER),
    }
}

impl Filter {
    pub(super) fn parse(el: Option<&El>) -> Result<Filter, &'static str> {
        let Some(el) = el else { return Ok(Filter::default()) };
        let props = el.children.iter().filter(|c| c.is(NS_CARD, "prop-filter")).map(PropFilter::parse);
        Ok(Filter { all_of: all_of(el)?, props: props.collect::<Result<_, _>>()? })
    }

    /// Does every card match (no prop-filter)? Then the cards need not be read.
    pub(super) fn is_empty(&self) -> bool {
        self.props.is_empty()
    }

    pub(super) fn matches(&self, card: &Card) -> bool {
        if self.props.is_empty() {
            return true;
        }
        let mut results = self.props.iter().map(|p| p.matches(card));
        if self.all_of {
            results.all(|r| r)
        } else {
            results.any(|r| r)
        }
    }
}

impl PropFilter {
    fn parse(el: &El) -> Result<PropFilter, &'static str> {
        let name = el.attr("name").map(|n| n.trim().to_uppercase()).filter(|n| !n.is_empty());
        Ok(PropFilter {
            name: name.ok_or(UNSUPPORTED_FILTER)?,
            all_of: all_of(el)?,
            not_defined: el.child(NS_CARD, "is-not-defined").is_some(),
            texts: el
                .children
                .iter()
                .filter(|c| c.is(NS_CARD, "text-match"))
                .map(TextMatch::parse)
                .collect::<Result<_, _>>()?,
            params: el
                .children
                .iter()
                .filter(|c| c.is(NS_CARD, "param-filter"))
                .map(ParamFilter::parse)
                .collect::<Result<_, _>>()?,
        })
    }

    fn matches(&self, card: &Card) -> bool {
        let lines: Vec<_> = card.lines.iter().filter(|l| l.name == self.name).collect();
        if self.not_defined {
            return lines.is_empty();
        }
        if lines.is_empty() {
            return false;
        }
        let texts = self.texts.iter().map(|t| lines.iter().any(|l| t.matches(&unescape(&l.value))));
        let params = self.params.iter().map(|p| lines.iter().any(|l| p.matches(&l.params)));
        let mut results = texts.chain(params).peekable();
        if results.peek().is_none() {
            return true;
        }
        if self.all_of {
            results.all(|r| r)
        } else {
            results.any(|r| r)
        }
    }
}

impl ParamFilter {
    fn parse(el: &El) -> Result<ParamFilter, &'static str> {
        let name = el.attr("name").map(|n| n.trim().to_uppercase()).filter(|n| !n.is_empty());
        Ok(ParamFilter {
            name: name.ok_or(UNSUPPORTED_FILTER)?,
            not_defined: el.child(NS_CARD, "is-not-defined").is_some(),
            text: el.child(NS_CARD, "text-match").map(TextMatch::parse).transpose()?,
        })
    }

    fn matches(&self, params: &[(String, String)]) -> bool {
        // `TYPE=work,voice;TYPE=pref` holds the values work, voice and pref
        let mut values = params
            .iter()
            .filter(|(k, _)| *k == self.name)
            .flat_map(|(_, v)| v.split(','))
            .map(|v| v.trim().trim_matches('"'))
            .peekable();
        if self.not_defined {
            return values.peek().is_none();
        }
        match &self.text {
            None => values.peek().is_some(),
            Some(t) => values.any(|v| t.matches(v)),
        }
    }
}

impl TextMatch {
    fn parse(el: &El) -> Result<TextMatch, &'static str> {
        let collation = match el.attr("collation").map(str::trim) {
            None | Some("i;unicode-casemap") => Collation::UnicodeCasemap,
            Some("i;ascii-casemap") => Collation::AsciiCasemap,
            Some("i;octet") => Collation::Octet,
            Some(_) => return Err(UNSUPPORTED_COLLATION),
        };
        let match_type = match el.attr("match-type").map(str::trim) {
            None | Some("contains") => MatchType::Contains,
            Some("equals") => MatchType::Equals,
            Some("starts-with") => MatchType::StartsWith,
            Some("ends-with") => MatchType::EndsWith,
            Some(_) => return Err(UNSUPPORTED_FILTER),
        };
        let negate = el.attr("negate-condition").is_some_and(|v| v.trim() == "yes");
        Ok(TextMatch { text: collation.fold(&el.text), collation, match_type, negate })
    }

    fn matches(&self, value: &str) -> bool {
        let value = self.collation.fold(value);
        let hit = match self.match_type {
            MatchType::Equals => value == self.text,
            MatchType::Contains => value.contains(&self.text),
            MatchType::StartsWith => value.starts_with(&self.text),
            MatchType::EndsWith => value.ends_with(&self.text),
        };
        hit != self.negate
    }
}
