use super::*;

#[test]
fn validate_endpoint_accepts_public_https_names() {
    assert!(validate_endpoint("https://fcm.googleapis.com/fcm/send/abc").is_ok());
}

#[test]
fn validate_endpoint_rejects_local_targets() {
    for e in [
        "http://push.example.net/x",
        "https://127.0.0.1/x",
        "https://[::1]/x",
        "https://localhost/x",
        "https://printer.local/x",
        "https://app.localhost/x",
        "not a url",
    ] {
        assert!(validate_endpoint(e).is_err(), "{e}");
    }
}
