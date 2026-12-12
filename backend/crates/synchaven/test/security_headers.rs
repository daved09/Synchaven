use super::*;

#[test]
fn sets_all_headers() {
    let mut headers = HeaderMap::new();
    apply(&mut headers);
    assert_eq!(headers["x-frame-options"], "DENY");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    assert!(headers["content-security-policy"].to_str().unwrap().contains("frame-ancestors 'none'"));
    assert!(headers.contains_key("referrer-policy"));
    assert!(headers.contains_key("permissions-policy"));
}

#[test]
fn keeps_headers_set_by_the_handler() {
    let mut headers = HeaderMap::new();
    headers.insert("x-frame-options", HeaderValue::from_static("SAMEORIGIN"));
    apply(&mut headers);
    assert_eq!(headers["x-frame-options"], "SAMEORIGIN");
    assert_eq!(headers.get_all("x-frame-options").iter().count(), 1);
}

#[test]
fn csp_has_no_line_breaks_or_double_spaces() {
    assert!(!CSP.contains('\n') && !CSP.contains("  "), "{CSP}");
}
