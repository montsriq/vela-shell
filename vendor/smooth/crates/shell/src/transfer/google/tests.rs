use super::*;
use serde_json::json;

#[test]
fn callback_checks_state_and_rejects_ambiguous_values() {
    let parse = |s: &str| auth::callback(s, "random");
    assert_eq!(parse("/?code=4%2Fabc&state=random&scope=other"), Some(Ok("4%2Fabc".into())));
    assert_eq!(parse("/?state=random&error=access_denied"), Some(Err(Error::Cancelled)));
    for bad in ["/?state=other&code=ok", "/?code=ok", "/favicon.ico?state=random&code=x",
                "/?state=random&code=", "/?state=random&code=x&code=y", "/?state=random&state=a&code=x",
                "/?code=x&state=random&error=denied", "/?state=random&code=bad%xy"] {
        assert_eq!(parse(bad), None, "{bad}");
    }
}

#[test]
fn loopback_only_accepts_its_own_host_and_method() {
    use std::io::Write;
    use std::net::{TcpListener, TcpStream};
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = server.local_addr().unwrap();
    let host = addr.to_string();
    let send = |method: &str, name: &str| {
        let mut client = TcpStream::connect(addr).unwrap();
        write!(client, "{method} /?state=s&code=ok HTTP/1.1\r\nHost: {name}\r\n\r\n").unwrap();
        let (mut socket, _) = server.accept().unwrap();
        auth::receive(&mut socket, &host, "s")
    };
    assert_eq!(send("GET", &host), Some(Ok("ok".into())));
    assert_eq!(send("GET", "example.com"), None);
    assert_eq!(send("GET", &format!("example.com\r\nHost: {host}")), None);
    assert_eq!(send("POST", &host), None);
}

#[test]
fn desktop_client_only() {
    assert!(auth::desktop(&json!({"web": {"client_id": "web.apps.googleusercontent.com"}})).is_err());
    assert!(auth::desktop(&json!({"installed": {"client_id": "id&scope=more"}})).is_err());
    assert!(auth::desktop(&json!({"installed": {"client_id": "123-client.apps.googleusercontent.com", "client_secret":"example"}})).is_ok());
}

#[test]
fn pkce_matches_rfc_7636_appendix_b() {
    assert_eq!(auth::challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
               "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
}

#[test]
fn synthetic_refresh_token_round_trips_only_for_its_client() {
    let protected = auth::protect(b"example", b"client", true).unwrap();
    assert_ne!(protected, b"example");
    assert_eq!(auth::protect(&protected, b"client", false).unwrap(), b"example");
    assert!(auth::protect(&protected, b"other", false).is_err());
}

#[test]
fn no_blind_overwrite_or_duplicate_creation() {
    let file = json!({"id":"1_a-b", "etag":"\"v1\"", "sha256Checksum":format!("{:x}", Sha256::digest(b"abc"))});
    let meta = metadata(&json!({"items":[file]})).unwrap().unwrap();
    assert_eq!(meta.id, "1_a-b");
    assert_eq!(meta.etag, "\"v1\"");
    assert!(meta.matches(b"abc"));
    assert!(!meta.matches(b"changed"));
    assert!(metadata(&json!({"items":[]})).unwrap().is_none());
    let mut other = file.clone();
    other["id"] = json!("2-another");
    for pair in [json!([file, other]), json!([other, file])] {
        assert_eq!(metadata(&json!({"items":pair})).unwrap().unwrap().id, "1_a-b");
    }
    assert!(!written(b"abc", "different", &meta));
    assert!(!written(b"xyz", "1_a-b", &meta));
    assert!(written(b"abc", "1_a-b", &meta));
    assert!(metadata(&json!({"items":[], "nextPageToken":"x"})).is_err());
    assert!(metadata(&json!({})).is_err());
    for (field, bad) in [("id","../bad"), ("etag","*"), ("etag","\"x\"\r\nX: \"y\""), ("etag",""), ("sha256Checksum","abc")] {
        let mut item = file.clone();
        item[field] = json!(bad);
        assert!(metadata(&json!({"items":[item]})).is_err());
    }
}

#[test]
fn refused_writes_and_redirects_do_not_look_like_success() {
    assert_eq!(http::status(412), Err(Error::Conflict));
    assert_eq!(http::status(401), Err(Error::Auth));
    assert_eq!(http::status(307), Err(Error::Network));
    assert_eq!(http::status(200), Ok(()));
}
