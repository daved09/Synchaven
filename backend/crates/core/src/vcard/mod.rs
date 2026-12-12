//! Reading and writing vCards (RFC 2426 / RFC 6350), incl. import of vCard 2.1.
//!
//! Contacts are stored as complete vCard text. Changes from the web UI
//! only replace the properties they actually change – everything else (photos, groups,
//! fields of other programs) is kept unchanged, so DAVx⁵ & co. don't lose anything.
//!
//! - [`line`]: syntax of a content line (parameters, folding, escaping)
//! - [`card`]: a card as a list of lines, parsing and serializing
//! - [`contact`]: the structured data of the web UI ([`ContactData`]) and how it is read from a card
//! - [`edit`]: applying changed [`ContactData`] to a card, new cards
//! - [`import`]: normalizing imported cards (vCard 2.1, missing UID/FN/N)

mod card;
mod contact;
mod edit;
mod import;
mod line;

pub use card::{parse_cards, Card};
pub use contact::{clean_categories, extract, photo, search_text, ContactData};
pub use edit::{apply, create, set_photo, touch};
pub use import::normalize_import;

#[cfg(test)]
#[path = "../../test/vcard.rs"]
mod tests;
