//! CardDAV as DAVx⁵, Thunderbird and iOS use it: discovery, sync via ctag/etag, conditional writes, UID conflicts.

use serde_json::json;

use super::support::{TestApp, TestUser};

const CARD: &str = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:anna-1\r\nFN:Anna Muster\r\nN:Muster;Anna;;;\r\n\
TEL;TYPE=CELL:+49 170 1234567\r\nitem1.EMAIL:anna@example.org\r\nitem1.X-ABLabel:Verein\r\n\
X-CUSTOM-FIELD;X-PARAM=1:kept as is\r\nPHOTO;ENCODING=b;TYPE=JPEG:QUJDRA==\r\nEND:VCARD\r\n";

const PROPS: &str = r#"<?xml version="1.0"?><d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/" xmlns:card="urn:ietf:params:xml:ns:carddav"><d:prop><d:resourcetype/><d:displayname/><d:getetag/><cs:getctag/><d:current-user-principal/><card:addressbook-home-set/><d:unknown-prop/></d:prop></d:propfind>"#;

async fn default_book(app: &TestApp, user: &TestUser) -> String {
    let books = app.api(user, "GET", "/addressbooks", serde_json::Value::Null).await.json();
    books[0]["id"].as_str().unwrap().to_string()
}

async fn ctag(app: &TestApp, user: &TestUser, book: &str) -> String {
    let body = r#"<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><cs:getctag/></d:prop></d:propfind>"#;
    let r = app.dav(user, "PROPFIND", &format!("/dav/addressbooks/{}/{book}/", user.id), &[("depth", "0")], body).await;
    let start = r.body.find("<CS:getctag>").unwrap() + "<CS:getctag>".len();
    r.body[start..start + r.body[start..].find('<').unwrap()].to_string()
}

#[tokio::test]
async fn options_well_known_and_sign_in() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;

    let r = app.send("OPTIONS", "/dav/", &[], "").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.header("dav"), Some("1, 3, addressbook"));
    assert!(r.header("allow").unwrap().contains("PROPFIND"));

    let r = app.send("GET", "/.well-known/carddav", &[], "").await;
    assert_eq!(r.status, 301);
    assert_eq!(r.header("location"), Some("/dav/"));

    let r = app.send("PROPFIND", "/dav/", &[], "").await;
    assert_eq!(r.status, 401);
    assert!(r.header("www-authenticate").unwrap().starts_with("Basic realm=\"Synchaven\""));

    let r = app.send("PROPFIND", "/dav/", &[("authorization", "Basic YW5uYUBleGFtcGxlLm9yZzp3cm9uZw==")], "").await;
    assert_eq!(r.status, 401);

    let r = app.dav(&user, "PROPFIND", "/dav/", &[("depth", "0")], PROPS).await;
    assert_eq!(r.status, 207);
    assert!(r.header("content-type").unwrap().starts_with("application/xml"));
    let principal = format!("<D:current-user-principal><D:href>/dav/principals/{}/</D:href>", user.id);
    assert!(r.body.contains(&principal), "{}", r.body);
    assert!(r.body.contains(&format!("<C:addressbook-home-set><D:href>/dav/addressbooks/{}/</D:href>", user.id)));
    assert!(r.body.contains("<D:displayname>Synchaven</D:displayname>"));
    // Unknown properties are listed with 404
    assert!(r.body.contains("<D:unknown-prop/></D:prop><D:status>HTTP/1.1 404 Not Found</D:status>"));
}

#[tokio::test]
async fn foreign_and_unknown_paths() {
    let app = TestApp::start().await;
    let anna = app.user("anna@example.org").await;
    let ben = app.user("ben@example.org").await;
    let r = app.dav(&anna, "PROPFIND", &format!("/dav/addressbooks/{}/", ben.id), &[], "").await;
    assert_eq!(r.status, 403);
    let r = app.dav(&anna, "PROPFIND", "/dav/somewhere/else/entirely/x/y", &[], "").await;
    assert_eq!(r.status, 404);
    let r = app.dav(&anna, "REPORT", "/dav/", &[], "<x/>").await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("<D:supported-report/>"));
}

#[tokio::test]
async fn home_lists_the_default_address_book() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let r = app.dav(&user, "PROPFIND", &format!("/dav/addressbooks/{}/", user.id), &[("depth", "1")], PROPS).await;
    assert_eq!(r.status, 207);
    let book = default_book(&app, &user).await;
    assert!(r.body.contains(&format!("<D:href>/dav/addressbooks/{}/{book}/</D:href>", user.id)));
    assert!(r.body.contains("<D:resourcetype><D:collection/><C:addressbook/></D:resourcetype>"));
    assert!(r.body.contains(&format!("<CS:getctag>{book}-0</CS:getctag>")));
}

#[tokio::test]
async fn put_get_and_conditional_requests() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book = default_book(&app, &user).await;
    let url = format!("/dav/addressbooks/{}/{book}/anna-1.vcf", user.id);
    let ctag0 = ctag(&app, &user, &book).await;

    let r = app.dav(&user, "PUT", &url, &[("if-none-match", "*")], CARD).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let etag = r.header("etag").unwrap().to_string();
    assert!(etag.starts_with('"') && etag.len() == 34, "{etag}");
    let ctag1 = ctag(&app, &user, &book).await;
    assert_ne!(ctag0, ctag1);

    let r = app.dav(&user, "GET", &url, &[], "").await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body, CARD, "stored byte for byte");
    assert_eq!(r.header("etag"), Some(etag.as_str()));
    assert_eq!(r.header("content-type"), Some("text/vcard; charset=utf-8"));
    assert!(r.header("last-modified").unwrap().ends_with(" GMT"));

    // Creating it again and writing with an outdated ETag fail
    assert_eq!(app.dav(&user, "PUT", &url, &[("if-none-match", "*")], CARD).await.status, 412);
    assert_eq!(app.dav(&user, "PUT", &url, &[("if-match", "\"outdated\"")], CARD).await.status, 412);

    let changed = CARD.replace("FN:Anna Muster", "FN:Anna M.");
    let r = app.dav(&user, "PUT", &url, &[("if-match", &etag)], &changed).await;
    assert_eq!(r.status, 204);
    let etag2 = r.header("etag").unwrap().to_string();
    assert_ne!(etag, etag2);
    assert_ne!(ctag(&app, &user, &book).await, ctag1);

    // The book lists the contact with its ETag
    let body = r#"<d:propfind xmlns:d="DAV:"><d:prop><d:getetag/><d:getcontenttype/></d:prop></d:propfind>"#;
    let r =
        app.dav(&user, "PROPFIND", &format!("/dav/addressbooks/{}/{book}/", user.id), &[("depth", "1")], body).await;
    assert!(r.body.contains(&format!("<D:href>/dav/addressbooks/{}/{book}/anna-1.vcf</D:href>", user.id)));
    assert!(r.body.contains(&format!("<D:getetag>{}</D:getetag>", etag2.replace('"', "&quot;"))), "{}", r.body);

    // GET of the book: all cards
    let r = app.dav(&user, "GET", &format!("/dav/addressbooks/{}/{book}/", user.id), &[], "").await;
    assert_eq!(r.status, 200);
    assert!(r.body.contains("FN:Anna M."));

    // Deleting needs the current ETag
    assert_eq!(app.dav(&user, "DELETE", &url, &[("if-match", &etag)], "").await.status, 412);
    assert_eq!(app.dav(&user, "DELETE", &url, &[("if-match", &etag2)], "").await.status, 204);
    assert_eq!(app.dav(&user, "GET", &url, &[], "").await.status, 404);
    assert_eq!(app.dav(&user, "DELETE", &url, &[], "").await.status, 404);
}

#[tokio::test]
async fn uid_conflicts_and_invalid_data() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book = default_book(&app, &user).await;
    let base = format!("/dav/addressbooks/{}/{book}/", user.id);
    assert_eq!(app.dav(&user, "PUT", &format!("{base}anna-1.vcf"), &[], CARD).await.status, 201);

    let r = app.dav(&user, "PUT", &format!("{base}other-name.vcf"), &[], CARD).await;
    assert_eq!(r.status, 409);
    assert!(r.body.contains(&format!("<C:no-uid-conflict><D:href>{base}anna-1.vcf</D:href></C:no-uid-conflict>")));

    let r = app.dav(&user, "PUT", &format!("{base}x.vcf"), &[], "no vcard at all").await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("<C:valid-address-data/>"));

    // A card without UID gets the file name
    let r = app
        .dav(&user, "PUT", &format!("{base}no%20uid.vcf"), &[], "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:X\r\nEND:VCARD\r\n")
        .await;
    assert_eq!(r.status, 201);
    let uid: String = sqlx::query_scalar("SELECT uid FROM contacts WHERE href = 'no%20uid.vcf'")
        .fetch_one(app.state.db.pool())
        .await
        .unwrap();
    assert_eq!(uid, "no uid");
    // Percent-encoded and decoded names find the same resource
    assert_eq!(app.dav(&user, "GET", &format!("{base}no%20uid.vcf"), &[], "").await.status, 200);
}

#[tokio::test]
async fn reports() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book = default_book(&app, &user).await;
    let base = format!("/dav/addressbooks/{}/{book}/", user.id);
    assert_eq!(app.dav(&user, "PUT", &format!("{base}anna-1.vcf"), &[], CARD).await.status, 201);

    let multiget = format!(
        r#"<C:addressbook-multiget xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><D:prop><D:getetag/><C:address-data/></D:prop><D:href>{base}anna-1.vcf</D:href><D:href>http://host{base}missing.vcf</D:href></C:addressbook-multiget>"#
    );
    let r = app.dav(&user, "REPORT", &base, &[("depth", "1")], &multiget).await;
    assert_eq!(r.status, 207);
    assert!(r.body.contains("<C:address-data>BEGIN:VCARD\r\nVERSION:3.0\r\nUID:anna-1"), "{}", r.body);
    assert!(r.body.contains(&format!(
        "<D:response><D:href>http://host{base}missing.vcf</D:href><D:status>HTTP/1.1 404 Not Found</D:status></D:response>"
    )));

    let query = r#"<C:addressbook-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><D:prop><D:getetag/></D:prop></C:addressbook-query>"#;
    let r = app.dav(&user, "REPORT", &base, &[], query).await;
    assert_eq!(r.status, 207);
    assert!(r.body.contains(&format!("{base}anna-1.vcf")));
    assert!(!r.body.contains("address-data"));

    let r = app.dav(&user, "REPORT", &base, &[], "<D:sync-collection xmlns:D=\"DAV:\"/>").await;
    assert_eq!(r.status, 403);
    assert_eq!(app.dav(&user, "REPORT", &base, &[], "not xml <").await.status, 400);
}

#[tokio::test]
async fn mkcol_proppatch_and_delete_book() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = format!("/dav/addressbooks/{}/", user.id);
    let mkcol = r#"<D:mkcol xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><D:set><D:prop><D:resourcetype><D:collection/><C:addressbook/></D:resourcetype><D:displayname>Work</D:displayname><C:addressbook-description>Colleagues</C:addressbook-description></D:prop></D:set></D:mkcol>"#;
    assert_eq!(app.dav(&user, "MKCOL", &format!("{home}work/"), &[], mkcol).await.status, 201);
    assert_eq!(app.dav(&user, "MKCOL", &format!("{home}work/"), &[], mkcol).await.status, 405);
    assert_eq!(app.dav(&user, "MKCOL", &format!("{home}bad%20id/"), &[], "").await.status, 403);
    let calendar = r#"<D:mkcol xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav"><D:set><D:prop><D:resourcetype><D:collection/><C:calendar/></D:resourcetype></D:prop></D:set></D:mkcol>"#;
    let r = app.dav(&user, "MKCOL", &format!("{home}cal/"), &[], calendar).await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("<D:valid-resourcetype/>"));

    let books = app.api(&user, "GET", "/addressbooks", serde_json::Value::Null).await.json();
    let work = books.as_array().unwrap().iter().find(|b| b["id"] == "work").unwrap();
    assert_eq!((work["name"].as_str(), work["description"].as_str()), (Some("Work"), Some("Colleagues")));

    let patch = r#"<D:propertyupdate xmlns:D="DAV:" xmlns:A="http://apple.com/ns/ical/"><D:set><D:prop><D:displayname>Office</D:displayname><A:addressbook-color>#FF0000</A:addressbook-color></D:prop></D:set></D:propertyupdate>"#;
    let r = app.dav(&user, "PROPPATCH", &format!("{home}work/"), &[], patch).await;
    assert_eq!(r.status, 207);
    assert!(r.body.contains("<D:displayname/>"));
    assert!(r.body.contains("HTTP/1.1 200 OK"));
    let rejected = r#"<D:propertyupdate xmlns:D="DAV:"><D:set><D:prop><D:displayname>X</D:displayname><D:getetag>1</D:getetag></D:prop></D:set></D:propertyupdate>"#;
    let r = app.dav(&user, "PROPPATCH", &format!("{home}work/"), &[], rejected).await;
    assert!(r.body.contains("<D:getetag/></D:prop><D:status>HTTP/1.1 403 Forbidden"), "{}", r.body);
    assert!(r.body.contains("<D:displayname/></D:prop><D:status>HTTP/1.1 424 Failed Dependency"));
    let books = app.api(&user, "GET", "/addressbooks", serde_json::Value::Null).await.json();
    assert!(books.as_array().unwrap().iter().any(|b| b["name"] == "Office"));

    assert_eq!(app.dav(&user, "DELETE", &format!("{home}work/"), &[], "").await.status, 204);
    assert_eq!(app.dav(&user, "PROPFIND", &format!("{home}work/"), &[], "").await.status, 404);
}

/// Editing in the web UI only replaces the changed properties: fields of other programs survive.
#[tokio::test]
async fn web_edit_keeps_unknown_vcard_properties() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book = default_book(&app, &user).await;
    let url = format!("/dav/addressbooks/{}/{book}/anna-1.vcf", user.id);
    assert_eq!(app.dav(&user, "PUT", &url, &[], CARD).await.status, 201);

    let contacts = app.api(&user, "GET", "/contacts", serde_json::Value::Null).await.json();
    let contact = &contacts[0];
    assert_eq!(contact["emails"], json!([{ "type": "Verein", "value": "anna@example.org" }]));
    assert_eq!(contact["has_photo"], true);
    let id = contact["id"].as_str().unwrap();
    let mut input = contact.clone();
    input["given_name"] = json!("Anne");
    input["note"] = json!("Neu");
    let r = app.api(&user, "PUT", &format!("/contacts/{id}"), input).await;
    assert_eq!(r.status, 200, "{}", r.body);

    let card = app.dav(&user, "GET", &url, &[], "").await.body;
    for kept in [
        "UID:anna-1",
        "TEL;TYPE=CELL:+49 170 1234567",
        "item1.EMAIL:anna@example.org",
        "item1.X-ABLABEL:Verein",
        "X-CUSTOM-FIELD;X-PARAM=1:kept as is",
        "PHOTO;ENCODING=b;TYPE=JPEG:QUJDRA==",
    ] {
        assert!(card.contains(kept), "{kept} lost:\n{card}");
    }
    assert!(card.contains("N:Muster;Anne;;;"));
    assert!(card.contains("FN:Anne Muster"));
    assert!(card.contains("NOTE:Neu"));
    assert!(card.contains("\r\nREV:"));
}

#[tokio::test]
async fn addressbook_query_evaluates_filters() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book = default_book(&app, &user).await;
    let base = format!("/dav/addressbooks/{}/{book}/", user.id);
    assert_eq!(app.dav(&user, "PUT", &format!("{base}anna-1.vcf"), &[], CARD).await.status, 201);
    let ben = "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:ben-1\r\nFN:Ben Beispiel\r\nN:Beispiel;Ben;;;\r\n\
EMAIL;TYPE=WORK:ben@work.example\r\nTEL;TYPE=WORK:0221 5\r\nEND:VCARD\r\n";
    assert_eq!(app.dav(&user, "PUT", &format!("{base}ben-1.vcf"), &[], ben).await.status, 201);

    let query = |filter: &str, extra: &str| {
        format!(
            r#"<C:addressbook-query xmlns:D="DAV:" xmlns:C="urn:ietf:params:xml:ns:carddav"><D:prop><D:getetag/></D:prop>{filter}{extra}</C:addressbook-query>"#
        )
    };
    let found = |body: &str| -> Vec<&str> {
        ["anna-1", "ben-1"].into_iter().filter(|n| body.contains(&format!("{base}{n}.vcf"))).collect()
    };
    let cases = [
        // Case-insensitive "contains" is the default
        (
            r#"<C:filter><C:prop-filter name="EMAIL"><C:text-match>ANNA@</C:text-match></C:prop-filter></C:filter>"#,
            vec!["anna-1"],
        ),
        (
            r#"<C:filter><C:prop-filter name="FN"><C:text-match match-type="starts-with" negate-condition="yes">ben</C:text-match></C:prop-filter></C:filter>"#,
            vec!["anna-1"],
        ),
        (
            r#"<C:filter><C:prop-filter name="FN"><C:text-match match-type="equals" collation="i;octet">ben beispiel</C:text-match></C:prop-filter></C:filter>"#,
            vec![],
        ),
        (r#"<C:filter><C:prop-filter name="PHOTO"><C:is-not-defined/></C:prop-filter></C:filter>"#, vec!["ben-1"]),
        (
            r#"<C:filter><C:prop-filter name="TEL"><C:param-filter name="TYPE"><C:text-match match-type="equals">cell</C:text-match></C:param-filter></C:prop-filter></C:filter>"#,
            vec!["anna-1"],
        ),
        // anyof (the default) and allof over several prop-filters
        (
            r#"<C:filter><C:prop-filter name="FN"><C:text-match>Muster</C:text-match></C:prop-filter><C:prop-filter name="EMAIL"><C:text-match match-type="ends-with">work.example</C:text-match></C:prop-filter></C:filter>"#,
            vec!["anna-1", "ben-1"],
        ),
        (
            r#"<C:filter test="allof"><C:prop-filter name="FN"><C:text-match>Muster</C:text-match></C:prop-filter><C:prop-filter name="EMAIL"><C:text-match match-type="ends-with">work.example</C:text-match></C:prop-filter></C:filter>"#,
            vec![],
        ),
        ("<C:filter/>", vec!["anna-1", "ben-1"]),
    ];
    for (filter, expected) in cases {
        let r = app.dav(&user, "REPORT", &base, &[], &query(filter, "")).await;
        assert_eq!(r.status, 207, "{filter}: {}", r.body);
        assert_eq!(found(&r.body), expected, "{filter}");
        assert!(!r.body.contains("address-data"), "only the requested properties");
    }

    // A limit truncates the result and says so
    let r = app
        .dav(&user, "REPORT", &base, &[], &query("<C:filter/>", "<C:limit><C:nresults>1</C:nresults></C:limit>"))
        .await;
    assert_eq!(found(&r.body).len(), 1);
    assert!(r.body.contains(&format!("<D:href>{base}</D:href><D:status>HTTP/1.1 507 Insufficient Storage</D:status>")));

    let filter = r#"<C:filter><C:prop-filter name="FN"><C:text-match collation="i;klingon">x</C:text-match></C:prop-filter></C:filter>"#;
    let r = app.dav(&user, "REPORT", &base, &[], &query(filter, "")).await;
    assert_eq!(r.status, 403);
    assert!(r.body.contains("<C:supported-collation/>"));
}

/// Deeply nested XML is refused; freeing such a tree recursively would overflow the stack and end the server.
#[tokio::test]
async fn deeply_nested_xml_is_refused() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let body = format!("{}{}", "<a>".repeat(60_000), "</a>".repeat(60_000));
    assert_eq!(app.dav(&user, "PROPFIND", "/dav/", &[], &body).await.status, 400);
}
