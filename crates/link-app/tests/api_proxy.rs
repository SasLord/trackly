//! Прокси link_api / link_upload на мок-сервере: allowlist, details, 401/403, multipart.

mod common;

use common::{ident, json, pin_of, spawn, Handler};
use link_app::api_proxy::{api_name_allowed, proxy_call, proxy_upload, UPLOAD_TIMEOUT};
use link_app::http_client::LinkHttp;
use std::sync::Arc;
use std::time::Duration;

#[test]
fn allowlist_table() {
    for ok in [
        "im_list",
        "link_prefs_get",
        "link_prefs_set",
        "attachments_list",
        "attachments_upload",
        "attachments_get_limit",
    ] {
        assert!(api_name_allowed(ok), "{ok}");
    }
    for bad in [
        "attachments_purge",
        "attachments_set_limit",
        "attachments_report",
        "link_invites_create",
        "link_prefs_x",
        "users_list",
        "im_list/../x",
        "IM_LIST",
        "",
        "im-list",
        "im_list ",
    ] {
        assert!(!api_name_allowed(bad), "{bad}");
    }
}

#[test]
fn upload_timeout_is_separate() {
    assert!(UPLOAD_TIMEOUT > Duration::from_secs(10));
}

async fn setup(h: Handler) -> (common::MockSrv, LinkHttp) {
    let id = ident("localhost");
    let srv = spawn(&id, h).await;
    let http = LinkHttp::new("127.0.0.1", srv.port, pin_of(&id), None).unwrap();
    (srv, http)
}

#[tokio::test]
async fn ok_returns_body_as_is() {
    let h: Handler = Arc::new(|_| json(200, r#"{"items":[1,2]}"#));
    let (srv, http) = setup(h).await;
    let v = proxy_call(&http, "im_list", serde_json::json!({"a":1}))
        .await
        .unwrap();
    assert_eq!(v, serde_json::json!({"items":[1,2]}));
    assert_eq!(srv.count_path("/api/v1/im_list"), 1);
}

#[tokio::test]
async fn forbidden_name_never_reaches_network() {
    let h: Handler = Arc::new(|_| json(200, "{}"));
    let (srv, http) = setup(h).await;
    let e = proxy_call(&http, "attachments_purge", serde_json::json!({}))
        .await
        .unwrap_err();
    assert_eq!(e.code, "FORBIDDEN");
    assert_eq!(srv.requests(), 0);
}

#[tokio::test]
async fn error_details_pass_through() {
    let h: Handler = Arc::new(|_| {
        json(
            400,
            r#"{"code":"VALIDATION","message":"вымышленное","details":{"field":"text"}}"#,
        )
    });
    let (_srv, http) = setup(h).await;
    let e = proxy_call(&http, "im_send", serde_json::json!({}))
        .await
        .unwrap_err();
    assert_eq!(e.code, "VALIDATION");
    assert_eq!(e.message, "вымышленное");
    assert_eq!(e.details, Some(serde_json::json!({"field":"text"})));
}

#[tokio::test]
async fn status_401_403_map_to_codes() {
    let h: Handler = Arc::new(|r| {
        if r.path.ends_with("im_a") {
            json(401, r#"{"code":"X","message":"m"}"#)
        } else {
            json(403, "{}")
        }
    });
    let (_srv, http) = setup(h).await;
    let e = proxy_call(&http, "im_a", serde_json::json!({}))
        .await
        .unwrap_err();
    assert_eq!(e.code, "UNAUTHORIZED");
    let e = proxy_call(&http, "im_b", serde_json::json!({}))
        .await
        .unwrap_err();
    assert_eq!(e.code, "FORBIDDEN");
}

#[tokio::test]
async fn network_failure_is_network() {
    let id = ident("localhost");
    let http = LinkHttp::new("127.0.0.1", 1, pin_of(&id), None).unwrap();
    let e = proxy_call(&http, "im_list", serde_json::json!({}))
        .await
        .unwrap_err();
    assert_eq!(e.code, "NETWORK_ERROR");
}

#[tokio::test]
async fn multipart_upload_reaches_server() {
    let h: Handler = Arc::new(|_| json(200, r#"{"attachment":null,"rejectCode":"empty"}"#));
    let (srv, http) = setup(h).await;
    let v = proxy_upload(&http, "request", "7", "файл.txt", b"hello".to_vec())
        .await
        .unwrap();
    assert_eq!(v["rejectCode"], "empty");
    let r = srv
        .log
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.path.starts_with("/api/v1/attachments_upload"))
        .cloned()
        .expect("запрос загрузки");
    assert!(r.path.contains("parent_kind=request"));
    assert!(r.path.contains("parent_id=7"));
    assert!(r.head.contains("multipart/form-data"));
    assert!(r.body.contains("hello"));
}

#[test]
fn proxy_source_has_no_tracing() {
    assert!(!include_str!("../src/api_proxy.rs").contains("tracing::"));
}
