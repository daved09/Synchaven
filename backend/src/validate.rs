//! Checks of user input shared by several kinds of data (calendars, task lists, address books, categories).

use crate::{
    error::{AppError, AppResult},
    i18n::tr,
};

/// Longest name of a calendar, task list, address book or category (in characters)
pub const MAX_NAME_CHARS: usize = 100;

/// A name without surrounding whitespace, 1 to [`MAX_NAME_CHARS`] characters long.
pub fn name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(AppError::BadRequest(tr!("validation.name_length")));
    }
    Ok(name.to_string())
}

/// A client-chosen ID for an idempotent create: `None` if missing, else a valid UUID in canonical form.
pub fn client_id(id: Option<&str>) -> AppResult<Option<String>> {
    id.map(|s| {
        uuid::Uuid::parse_str(s.trim())
            .map(|u| u.to_string())
            .map_err(|_| AppError::BadRequest(tr!("validation.invalid_id")))
    })
    .transpose()
}

/// Color in the format `#RRGGBB` (upper case); `None` if missing or empty.
pub fn color(color: Option<&str>) -> AppResult<Option<String>> {
    match color.map(str::trim) {
        None | Some("") => Ok(None),
        Some(c) if c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()) => {
            Ok(Some(c.to_uppercase()))
        }
        Some(_) => Err(AppError::BadRequest(tr!("validation.color_format"))),
    }
}

/// Pattern for `LIKE ? ESCAPE '\'` that finds `term` anywhere in the text (`%` and `_` in it match literally).
pub fn like_pattern(term: &str) -> String {
    format!("%{}%", term.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

#[cfg(test)]
#[path = "../test/validate.rs"]
mod tests;
