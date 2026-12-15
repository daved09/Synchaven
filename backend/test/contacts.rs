use super::*;
use crate::contacts::ContactInput;

#[test]
fn etags_and_resource_names() {
    assert_eq!(etag_of("BEGIN:VCARD").len(), 32);
    assert_ne!(etag_of("a"), etag_of("b"));
    assert_eq!(href_for("abc-1@host"), "abc-1@host.vcf");
    // UIDs that are no safe file name get a random one
    let other = href_for("a/b c");
    #[expect(clippy::case_sensitive_file_extension_comparisons, reason = "the server generates the lowercase name")]
    let is_vcf = other.ends_with(".vcf");
    assert!(is_vcf, "the random name ends with .vcf");
    assert_eq!(other.len(), 40);
}

#[test]
fn stable_uid_depends_on_the_content_only() {
    let card = |fn_: &str| vcard::parse_cards(&format!("BEGIN:VCARD\r\nFN:{fn_}\r\nEND:VCARD\r\n")).remove(0);
    assert_eq!(stable_uid(&card("A")), stable_uid(&card("A")));
    assert_ne!(stable_uid(&card("A")), stable_uid(&card("B")));
    assert_eq!(stable_uid(&card("A")).len(), 36);
}

#[test]
fn contacts_need_a_name_and_a_real_birthday() {
    let data =
        |given: &str, bday: &str| ContactData { given_name: given.into(), birthday: bday.into(), ..Default::default() };
    assert_eq!(validate_contact(data(" Ben ", "")).unwrap().full_name, "Ben");
    assert!(validate_contact(data("", "")).is_err());
    assert!(validate_contact(data("Ben", "1990-02-28")).is_ok());
    assert!(validate_contact(data("Ben", "--02-29")).is_ok());
    assert!(validate_contact(data("Ben", "1990-02-30")).is_err());
    assert!(validate_contact(data("Ben", "--13-01")).is_err());
}

#[test]
fn categories_are_renamed_case_insensitively() {
    let cats = vec!["Familie".to_string(), "Sport".into()];
    assert_eq!(rename_category(&cats, "familie", Some("Verwandte")).unwrap(), ["Verwandte", "Sport"]);
    assert_eq!(rename_category(&cats, "sport", None).unwrap(), ["Familie"]);
    // Renaming onto an existing category merges them
    assert_eq!(rename_category(&cats, "sport", Some("familie")).unwrap(), ["Familie"]);
    assert_eq!(rename_category(&cats, "arbeit", Some("x")), None);
}

#[test]
fn photos_are_checked() {
    let mut card = Card::default();
    assert!(apply_photo(&mut card, None).is_ok());
    assert!(apply_photo(&mut card, Some("data:image/png;base64,iVBO")).is_ok());
    assert!(card.get("PHOTO").is_some());
    assert!(apply_photo(&mut card, Some("http://example.org/x.png")).is_err());
    assert!(apply_photo(&mut card, Some(&"A".repeat(5_000_001))).is_err());
    assert!(apply_photo(&mut card, Some("")).is_ok());
    assert!(card.get("PHOTO").is_none());
}

#[test]
fn missing_categories_keep_old_ones() {
    let old = vec!["Familie".to_string()];
    let input: ContactInput = serde_json::from_str(r#"{"addressbook_id":"b","given_name":"A"}"#).unwrap();
    assert_eq!(input.data(&old).categories, old);
    let input: ContactInput =
        serde_json::from_str(r#"{"addressbook_id":"b","given_name":"A","categories":["Arbeit"]}"#).unwrap();
    let data = input.data(&old);
    assert_eq!((data.categories, data.given_name.as_str()), (vec!["Arbeit".to_string()], "A"));
    let input: ContactInput = serde_json::from_str(r#"{"addressbook_id":"b","categories":[]}"#).unwrap();
    assert_eq!(input.data(&old).categories, Vec::<String>::new());
}
