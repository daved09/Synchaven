//! Address books and contacts through the REST API: CRUD, moving, categories, vCard import and export.

use serde_json::{Value, json};

use super::support::{Reply, TestApp, TestUser};

async fn book(app: &TestApp, user: &TestUser, name: &str) -> String {
    let r = app.api(user, "POST", "/addressbooks", json!({ "name": name })).await;
    assert_eq!(r.status, 201, "{}", r.body);
    r.json()["id"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn create_update_move_and_delete() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = book(&app, &user, "Privat").await;
    let work = book(&app, &user, "Arbeit").await;
    assert_eq!(app.api(&user, "POST", "/addressbooks", json!({ "name": "  " })).await.status, 400);

    let r = app
        .api(
            &user,
            "POST",
            "/contacts",
            json!({ "addressbook_id": home, "given_name": " Ben ", "family_name": "Beispiel",
                    "phones": [{ "type": "mobile", "value": "0170 1" }, { "type": "Boot", "value": "0170 2" }],
                    "birthday": "--04-01", "categories": ["Familie", "familie", " Freunde "] }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let c = r.json();
    assert_eq!(c["full_name"], "Ben Beispiel");
    assert_eq!(c["categories"], json!(["Familie", "Freunde"]));
    assert_eq!(c["phones"][1], json!({ "type": "Boot", "value": "0170 2" }));
    assert_eq!(c["birthday"], "--04-01");
    let id = c["id"].as_str().unwrap().to_string();

    let r = app
        .api(&user, "POST", "/contacts", json!({ "addressbook_id": home, "birthday": "2020-02-30", "given_name": "X" }))
        .await;
    assert_eq!(r.status, 400);
    let r = app.api(&user, "POST", "/contacts", json!({ "addressbook_id": home })).await;
    assert_eq!(r.status, 400, "a name is needed");

    // Search over name, phone digits and categories
    let found = app.api(&user, "GET", "/contacts?q=01701", Value::Null).await.json();
    assert_eq!(found.as_array().unwrap().len(), 1);
    let found = app.api(&user, "GET", "/contacts?q=freunde", Value::Null).await.json();
    assert_eq!(found.as_array().unwrap().len(), 1);

    // Moving to another address book; a second contact with the same UID there is a conflict
    let mut input = c.clone();
    input["addressbook_id"] = json!(work);
    let r = app.api(&user, "PUT", &format!("/contacts/{id}"), input).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["addressbook_id"], work.as_str());
    let books = app.api(&user, "GET", "/addressbooks", Value::Null).await.json();
    let count = |id: &str| books.as_array().unwrap().iter().find(|b| b["id"] == id).unwrap()["contact_count"].clone();
    assert_eq!((count(&home), count(&work)), (json!(0), json!(1)));

    let uid = c["uid"].as_str().unwrap();
    let card = format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:Doppelt\r\nEND:VCARD\r\n");
    assert_eq!(app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), &card).await.status, 200);
    let mut input = app.api(&user, "GET", &format!("/contacts/{id}"), Value::Null).await.json();
    input["addressbook_id"] = json!(home);
    assert_eq!(app.api(&user, "PUT", &format!("/contacts/{id}"), input).await.status, 409);

    assert_eq!(app.api(&user, "DELETE", &format!("/contacts/{id}"), Value::Null).await.status, 204);
    assert_eq!(app.api(&user, "GET", &format!("/contacts/{id}"), Value::Null).await.status, 404);
    assert_eq!(app.api(&user, "DELETE", &format!("/addressbooks/{home}"), Value::Null).await.status, 204);
}

#[tokio::test]
async fn photo_is_validated_and_kept() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = book(&app, &user, "Privat").await;
    let r = app
        .api(
            &user,
            "POST",
            "/contacts",
            json!({ "addressbook_id": home, "given_name": "P", "photo": "data:image/png;base64,iVBORw0K" }),
        )
        .await;
    assert_eq!(r.status, 201);
    let c = r.json();
    assert_eq!(c["photo"], "data:image/png;base64,iVBORw0K");
    let id = c["id"].as_str().unwrap();
    // Without a photo field the photo stays; listings only say that there is one
    let mut input = c.clone();
    input.as_object_mut().unwrap().remove("photo");
    input["given_name"] = json!("Q");
    let r = app.api(&user, "PUT", &format!("/contacts/{id}"), input).await.json();
    assert_eq!(r["photo"], "data:image/png;base64,iVBORw0K");
    let list = app.api(&user, "GET", "/contacts", Value::Null).await.json();
    assert_eq!((list[0]["has_photo"].clone(), list[0].get("photo")), (json!(true), None));
    let r = app
        .api(
            &user,
            "PUT",
            &format!("/contacts/{id}"),
            json!({ "addressbook_id": home, "given_name": "Q", "photo": "nonsense" }),
        )
        .await;
    assert_eq!(r.status, 400);
    let r = app
        .api(
            &user,
            "PUT",
            &format!("/contacts/{id}"),
            json!({ "addressbook_id": home, "given_name": "Q", "photo": "" }),
        )
        .await;
    assert_eq!(r.json()["has_photo"], false);
}

#[tokio::test]
async fn categories_are_renamed_and_removed_everywhere() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = book(&app, &user, "Privat").await;
    for (name, cats) in [("A", json!(["Familie", "Sport"])), ("B", json!(["familie"])), ("C", json!(["Arbeit"]))] {
        let r = app
            .api(&user, "POST", "/contacts", json!({ "addressbook_id": home, "given_name": name, "categories": cats }))
            .await;
        assert_eq!(r.status, 201);
    }
    let r = app
        .api(&user, "POST", "/contact-categories/rename", json!({ "name": "FAMILIE", "new_name": "Verwandte" }))
        .await;
    assert_eq!(r.json(), json!({ "updated": 2 }));
    let r = app.api(&user, "POST", "/contact-categories/rename", json!({ "name": "Sport", "new_name": " " })).await;
    assert_eq!(r.status, 400);
    let r = app.api(&user, "POST", "/contact-categories/delete", json!({ "name": "sport" })).await;
    assert_eq!(r.json(), json!({ "updated": 1 }));
    let list = app.api(&user, "GET", "/contacts", Value::Null).await.json();
    let cats: Vec<_> = list.as_array().unwrap().iter().map(|c| c["categories"].clone()).collect();
    assert_eq!(cats, [json!(["Verwandte"]), json!(["Verwandte"]), json!(["Arbeit"])]);
}

#[tokio::test]
async fn import_and_export_vcards() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = book(&app, &user, "Privat Buch").await;
    let file = "BEGIN:VCARD\r\nVERSION:2.1\r\nN;CHARSET=ISO-8859-1;ENCODING=QUOTED-PRINTABLE:M=FCller;J=FCrgen\r\n\
TEL;CELL;PREF:0170\r\nEND:VCARD\r\nBEGIN:VCARD\r\nVERSION:3.0\r\nUID:x-1\r\nFN:Xaver\r\nX-OTHER:1\r\nEND:VCARD\r\n";
    let r = app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), file).await;
    assert_eq!(r.json(), json!({ "imported": 2, "created": 2, "updated": 0, "unchanged": 0, "skipped": [] }));
    // Importing the same file again: the card without UID got a stable one
    let r = app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), file).await;
    assert_eq!(r.json(), json!({ "imported": 2, "created": 0, "updated": 0, "unchanged": 2, "skipped": [] }));
    let r = app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), "nothing").await;
    assert_eq!(r.status, 400);

    let list = app.api(&user, "GET", "/contacts", Value::Null).await.json();
    let names: Vec<_> = list.as_array().unwrap().iter().map(|c| c["full_name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, ["Jürgen Müller", "Xaver"]);
    assert_eq!(list[0]["phones"], json!([{ "type": "mobile", "value": "0170" }]));

    let r = app.api(&user, "GET", &format!("/addressbooks/{home}/export"), Value::Null).await;
    assert_eq!(r.header("content-type"), Some("text/vcard; charset=utf-8"));
    assert_eq!(r.header("content-disposition"), Some("attachment; filename=\"Privat_Buch.vcf\""));
    assert!(r.body.contains("VERSION:3.0\r\n") && !r.body.contains("VERSION:2.1"));
    assert!(r.body.contains("X-OTHER:1\r\n"));
    assert_eq!(r.body.matches("BEGIN:VCARD").count(), 2);
}

#[tokio::test]
async fn imported_cards_without_name_are_named_in_the_users_language() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let home = book(&app, &user, "Privat").await;
    let card = |uid: &str| format!("BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nNOTE:only a note\r\nEND:VCARD\r\n");
    let names = || async {
        let list = app.api(&user, "GET", "/contacts", Value::Null).await.json();
        list.as_array().unwrap().iter().map(|c| c["full_name"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let set_lang = |lang: &'static str| {
        sqlx::query("UPDATE users SET language = ? WHERE id = ?").bind(lang).bind(&user.id).execute(app.state.db.pool())
    };
    set_lang("en").await.unwrap();
    assert_eq!(app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), &card("a")).await.status, 200);
    assert_eq!(names().await, ["(No name)"]);
    set_lang("de").await.unwrap();
    assert_eq!(app.api_raw(&user, "POST", &format!("/addressbooks/{home}/import"), &card("b")).await.status, 200);
    assert_eq!(names().await, ["(No name)", "(Ohne Namen)"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_first_access_creates_one_default_book() {
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let db = app.state.db.clone();
    for _ in 0..20 {
        sqlx::query("DELETE FROM addressbooks WHERE user_id = ?").bind(&user.id).execute(db.pool()).await.unwrap();
        let tasks: Vec<_> = (0..8)
            .map(|_| {
                let (db, id) = (db.clone(), user.id.clone());
                tokio::spawn(async move { crate::contacts::ensure_default_book(&db, &id).await })
            })
            .collect();
        for t in tasks {
            t.await.unwrap().unwrap();
        }
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM addressbooks WHERE user_id = ?")
            .bind(&user.id)
            .fetch_one(db.pool())
            .await
            .unwrap();
        assert_eq!(n, 1);
    }
}

#[tokio::test]
async fn create_with_client_id_is_idempotent() {
    let app = TestApp::start().await;
    let (user, ben) = (app.user("anna@example.org").await, app.user("ben@example.org").await);
    let home = book(&app, &user, "Privat").await;
    let id = "3f1c2b9e-7a44-4c55-9b0d-1d2e3f4a5b6c";
    for _ in 0..2 {
        let r =
            app.api(&user, "POST", "/contacts", json!({ "id": id, "addressbook_id": home, "given_name": "A" })).await;
        assert_eq!(r.status, 201, "{}", r.body);
        assert_eq!(r.json()["id"], id);
    }
    let all = app.api(&user, "GET", "/contacts", Value::Null).await.json();
    assert_eq!(all.as_array().unwrap().len(), 1);

    let theirs = book(&app, &ben, "B").await;
    let r = app.api(&ben, "POST", "/contacts", json!({ "id": id, "addressbook_id": theirs, "given_name": "X" })).await;
    assert_eq!(r.status, 409, "{}", r.body);
    let r =
        app.api(&user, "POST", "/contacts", json!({ "id": "nope", "addressbook_id": home, "given_name": "X" })).await;
    assert_eq!(r.status, 400);
}

#[tokio::test]
async fn large_photos_are_stored_scaled_down() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let app = TestApp::start().await;
    let user = app.user("anna@example.org").await;
    let book_id = book(&app, &user, "B").await;
    let mut png = Vec::new();
    image::RgbImage::from_fn(1000, 1000, |x, y| {
        image::Rgb([(x * y).to_le_bytes()[0], x.to_le_bytes()[0], y.to_le_bytes()[0]])
    })
    .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
    .unwrap();
    let data = STANDARD.encode(png);
    let photo = format!("data:image/png;base64,{data}");
    let side = |r: &Reply| {
        let url = r.json()["photo"].as_str().unwrap().to_string();
        image::load_from_memory(&STANDARD.decode(url.split_once(',').unwrap().1).unwrap()).unwrap().width()
    };

    // REST: create and change
    let input = json!({ "addressbook_id": book_id, "given_name": "Rest", "photo": photo });
    let r = app.api(&user, "POST", "/contacts", input.clone()).await;
    assert_eq!((r.status.as_u16(), side(&r)), (201, 720), "{}", r.body);
    let id = r.json()["id"].as_str().unwrap().to_string();
    let r = app.api(&user, "PUT", &format!("/contacts/{id}"), input).await;
    assert_eq!((r.status.as_u16(), side(&r)), (200, 720), "{}", r.body);
    let too_large = json!({ "addressbook_id": book_id, "given_name": "X", "photo": "A".repeat(5_000_001) });
    assert_eq!(app.api(&user, "POST", "/contacts", too_large).await.status, 400);

    // Import; the same file again changes nothing
    let card = |uid: &str| {
        format!(
            "BEGIN:VCARD\r\nVERSION:3.0\r\nUID:{uid}\r\nFN:{uid}\r\nX-KEEP:1\r\nPHOTO;ENCODING=b;TYPE=PNG:{data}\r\nEND:VCARD\r\n"
        )
    };
    let import = format!("/addressbooks/{book_id}/import");
    assert_eq!(app.api_raw(&user, "POST", &import, &card("imported")).await.json()["created"], 1);
    assert_eq!(app.api_raw(&user, "POST", &import, &card("imported")).await.json()["unchanged"], 1);

    // CardDAV: no ETag, as the card is not stored as sent
    let url = format!("/dav/addressbooks/{}/{book_id}/dav.vcf", user.id);
    let r = app.dav(&user, "PUT", &url, &[], &card("dav")).await;
    assert_eq!((r.status.as_u16(), r.header("etag")), (201, None), "{}", r.body);
    let stored = app.dav(&user, "GET", &url, &[], "").await;
    assert!(stored.header("etag").is_some());
    assert!(stored.body.contains("X-KEEP:1") && stored.body.len() < data.len() / 2);

    let list = app.api(&user, "GET", "/contacts", Value::Null).await.json();
    assert_eq!(list.as_array().unwrap().len(), 3);
    assert!(list.as_array().unwrap().iter().all(|c| c["has_photo"] == json!(true)));
}
