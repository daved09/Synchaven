use super::*;

#[test]
fn folds_after_75_octets_without_splitting_characters() {
    let mut out = String::new();
    fold(&"a".repeat(80), &mut out);
    assert_eq!(out, format!("{}\r\n {}\r\n", "a".repeat(75), "a".repeat(5)));
    let mut out = String::new();
    fold(&format!("{}ä", "a".repeat(74)), &mut out);
    assert_eq!(out, format!("{}\r\n ä\r\n", "a".repeat(74)), "ä needs two octets");
}

#[test]
fn escaping_round_trips() {
    let text = "Raum 1; Etage 2, links\\rechts\r\nzweite Zeile";
    assert_eq!(escape(text), "Raum 1\\; Etage 2\\, links\\\\rechts\\nzweite Zeile");
    assert_eq!(unescape(&escape(text)), text.replace("\r\n", "\n"));
    assert_eq!(unescape("a\\Nb\\"), "a\nb");
}

#[test]
fn splits_outside_quotes() {
    assert_eq!(split_unquoted(r#"TEL;TYPE="a;b";X=1"#, ';'), ["TEL", r#"TYPE="a;b""#, "X=1"]);
    assert_eq!(split_unquoted("", ';'), [""]);
}
