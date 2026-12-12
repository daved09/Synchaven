use super::*;

#[test]
fn names_are_trimmed_and_limited() {
    assert_eq!(name("  Arbeit ").unwrap(), "Arbeit");
    assert!(name("   ").is_err());
    assert!(name(&"ä".repeat(MAX_NAME_CHARS)).is_ok());
    assert!(name(&"ä".repeat(MAX_NAME_CHARS + 1)).is_err());
}

#[test]
fn colors_are_upper_case_hex() {
    assert_eq!(color(None).unwrap(), None);
    assert_eq!(color(Some(" ")).unwrap(), None);
    assert_eq!(color(Some("#1a73e8")).unwrap().as_deref(), Some("#1A73E8"));
    assert!(color(Some("1A73E8")).is_err());
    assert!(color(Some("#12345G")).is_err());
    assert!(color(Some("#ÄÄÄ")).is_err());
}

#[test]
fn like_patterns_escape_wildcards() {
    assert_eq!(like_pattern("50%_a\\b"), "%50\\%\\_a\\\\b%");
}
