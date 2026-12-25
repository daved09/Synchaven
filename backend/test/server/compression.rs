//! Gzip compression of responses.

use super::support::TestApp;

#[tokio::test]
async fn responses_are_compressed_on_request() {
    let app = TestApp::start().await;
    let text = "a".repeat(1000);
    app.static_file("big.txt", Some(&text));
    app.static_file("font.woff2", Some(&text));
    let gzip = [("accept-encoding", "gzip")];

    let r = app.send("GET", "/big.txt", &gzip, "").await;
    assert_eq!(r.header("content-encoding"), Some("gzip"));
    let r = app.send("GET", "/big.txt", &[], "").await;
    assert_eq!(r.header("content-encoding"), None);
    assert_eq!(r.body, text);
    let r = app.send("GET", "/font.woff2", &gzip, "").await;
    assert_eq!((r.status.as_u16(), r.header("content-encoding")), (200, None));
    let r = app.send("GET", "/api/openapi.json", &gzip, "").await;
    assert_eq!(r.header("content-encoding"), Some("gzip"));
}

#[tokio::test]
async fn compressed_cards_keep_their_etag() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let r = app.api(&user, "POST", "/addressbooks", serde_json::json!({ "name": "B" })).await;
    let book = r.json()["id"].as_str().unwrap().to_string();
    let path = format!("/dav/addressbooks/{}/{book}/a.vcf", user.id);
    let card = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:a\r\nFN:Anna\r\nNOTE:{}\r\nEND:VCARD\r\n", "x".repeat(500));
    let put = app.dav(&user, "PUT", &path, &[], &card).await;
    assert_eq!(put.status, 201, "{}", put.body);
    let etag = put.header("etag").unwrap().to_string();

    let r = app.dav(&user, "GET", &path, &[("accept-encoding", "gzip")], "").await;
    assert_eq!((r.header("content-encoding"), r.header("etag")), (Some("gzip"), Some(etag.as_str())));
    let r = app.dav(&user, "PUT", &path, &[("if-match", etag.as_str())], &card).await;
    assert_eq!(r.status, 204, "{}", r.body);
}
