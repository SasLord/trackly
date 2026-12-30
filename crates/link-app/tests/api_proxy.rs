//! Прокси link_api / link_upload / link_avatar_upload на мок-сервере: allowlist, details,
//! 401/403, multipart.

mod common;

use common::{bytes_response, ident, json, pin_of, spawn, Handler};
use link_app::api_proxy::{
    api_name_allowed, proxy_avatar_upload, proxy_call, proxy_upload, UPLOAD_TIMEOUT,
};
use link_app::att_protocol::{
    build_response, clamp_range, fetch, parse_avatar_uri, save_to, serve_avatar, Kind,
};
use link_app::commands::{window_may_invoke, COMMAND_NAMES, NOTIFY_WINDOW_COMMANDS};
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
        "attachments_purge",
        "requests_feed",
        "avatar_snapshot",
        "avatar_notice_take",
    ] {
        assert!(api_name_allowed(ok), "{ok}");
    }
    for bad in [
        "requests_transition",
        "attachments_set_limit",
        "attachments_set_video_limit",
        "attachments_report",
        "link_invites_create",
        "link_prefs_x",
        "users_list",
        "im_list/../x",
        "IM_LIST",
        "",
        "im-list",
        "im_list ",
        "avatar_upload",
        "avatar_heic_convert",
        "avatar_unknown",
        "avatar_",
        "avatars",
        "settings_get_avatars",
        "settings_set_avatars",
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
    for name in ["attachments_set_limit", "requests_transition"] {
        let e = proxy_call(&http, name, serde_json::json!({}))
            .await
            .unwrap_err();
        assert_eq!(e.code, "FORBIDDEN", "{name}");
    }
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

const AVATAR_PARAMS: &str = "user_id=7&cx=0.5&cy=0.25&size=0.8&rotation=90&view_w=480&view_h=320";

#[tokio::test]
async fn avatar_save_sends_multipart_and_exact_query() {
    let h: Handler = Arc::new(|_| json(200, r#"{"rejectCode":null,"rev":3,"version":"v"}"#));
    let (srv, http) = setup(h).await;
    let v = proxy_avatar_upload(&http, "save", AVATAR_PARAMS, b"photo-bytes")
        .await
        .unwrap();
    assert_eq!(v["rev"], 3);
    let r = srv
        .last(&format!("/api/v1/avatar_upload?{AVATAR_PARAMS}"))
        .expect("точная строка запроса");
    assert_eq!(r.method, "POST");
    assert!(r.head.contains("multipart/form-data"));
    assert!(r.body.contains("filename=\"avatar\""));
    assert!(r.body.contains("photo-bytes"));
}

#[tokio::test]
async fn avatar_heic_uses_its_own_route() {
    let h: Handler = Arc::new(|_| json(200, r#"{"rejectCode":null,"jpegBase64":"AA=="}"#));
    let (srv, http) = setup(h).await;
    let v = proxy_avatar_upload(&http, "heic", "", b"heic-bytes")
        .await
        .unwrap();
    assert_eq!(v["jpegBase64"], "AA==");
    let r = srv
        .log
        .lock()
        .unwrap()
        .first()
        .cloned()
        .expect("запрос перевода");
    assert_eq!(r.path.trim_end_matches('?'), "/api/v1/avatar_heic_convert");
    assert!(r.body.contains("heic-bytes"));
}

#[tokio::test]
async fn bad_avatar_requests_never_reach_network() {
    let h: Handler = Arc::new(|_| json(200, "{}"));
    let (srv, http) = setup(h).await;
    for (op, params) in [
        ("save", ""),
        ("save", "cx=NaN"),
        ("save", "cx=1e5"),
        ("save", "cx=0.5&cx=0.6"),
        ("save", "cx=0.5&extra=1"),
        ("heic", AVATAR_PARAMS),
        ("", AVATAR_PARAMS),
        ("delete", AVATAR_PARAMS),
        ("../avatar_delete", AVATAR_PARAMS),
    ] {
        let e = proxy_avatar_upload(&http, op, params, b"x")
            .await
            .unwrap_err();
        assert_eq!(e.code, "VALIDATION", "{op:?} {params:?}");
    }
    let big = vec![0u8; 20 * 1024 * 1024 + 64 * 1024 + 1];
    for (op, params) in [("save", AVATAR_PARAMS), ("heic", "")] {
        let v = proxy_avatar_upload(&http, op, params, &big).await.unwrap();
        assert_eq!(v["rejectCode"], "too_large", "{op}");
    }
    assert_eq!(srv.requests(), 0);
}

#[tokio::test]
async fn avatar_upload_status_becomes_code() {
    let h: Handler = Arc::new(|_| json(403, "{}"));
    let (_srv, http) = setup(h).await;
    let e = proxy_avatar_upload(&http, "save", AVATAR_PARAMS, b"x")
        .await
        .unwrap_err();
    assert_eq!(e.code, "FORBIDDEN");
}

/// Картинка для webview: путь к серверу собран из разобранных частей, а тело отдаётся,
/// только если это `200 image/jpeg` в пределах 8 МиБ.
#[tokio::test]
async fn avatar_picture_reaches_webview_only_as_jpeg() {
    const LIMIT: usize = 8 * 1024 * 1024;
    let h: Handler = Arc::new(|r| match r.path.split('/').nth(4) {
        Some("1") => bytes_response(200, "image/jpeg", vec![7; 3]),
        Some("2") => bytes_response(200, "text/html", b"<script></script>".to_vec()),
        Some("3") => bytes_response(200, "image/jpeg", vec![0; LIMIT]),
        Some("4") => bytes_response(200, "image/jpeg", vec![0; LIMIT + 1]),
        Some("5") => json(403, "{}"),
        _ => json(404, "{}"),
    });
    let (srv, http) = setup(h).await;
    for (id, status, len) in [
        (1, 200, 3),
        (2, 500, 0),
        (3, 200, LIMIT),
        (4, 500, 0),
        (5, 403, 0),
        (6, 404, 0),
    ] {
        let path = format!("/avatar/{id}/0123456789abcdef0123456789abcdef/small");
        let avatar = parse_avatar_uri(&path).expect("разбор адреса");
        let r = serve_avatar(&http, avatar, None).await;
        assert_eq!(r.status().as_u16(), status, "{id}");
        assert_eq!(r.body().len(), len, "{id}");
    }
    let r = srv
        .last("/api/v1/avatars/1/0123456789abcdef0123456789abcdef/small")
        .expect("адрес сервера");
    assert_eq!(r.method, "GET");
    assert!(!r.head.contains("\r\nrange:"));
}

#[test]
fn only_main_window_may_upload_avatar() {
    const CMD: &str = "link_avatar_upload";
    assert!(COMMAND_NAMES.contains(&CMD));
    assert!(!NOTIFY_WINDOW_COMMANDS.contains(&CMD));
    assert!(window_may_invoke("main", CMD));
    for label in ["notify", "announce-0", "other", ""] {
        assert!(!window_may_invoke(label, CMD), "{label:?}");
    }
}

#[test]
fn proxy_source_has_no_tracing() {
    assert!(!include_str!("../src/api_proxy.rs").contains("tracing::"));
}

/// 55.4, T-55.4-16 и IN-04: проигрыватель получает части не больше 4 МиБ, отказ 416 несёт
/// размер файла, а тело сверх предела не читается.
#[tokio::test]
async fn media_parts_are_bounded_and_416_keeps_the_size() {
    const PART: usize = 4 * 1024 * 1024;
    let h: Handler = Arc::new(|r| match r.path.split('/').nth(4) {
        Some("1") => {
            assert!(r.head.contains("range: bytes=-4194304\r\n"), "{}", r.head);
            bytes_response(
                206,
                "video/mp4\r\nContent-Range: bytes 5-4194308/4194309",
                vec![1; PART],
            )
        }
        Some("2") => bytes_response(
            416,
            "text/plain\r\nContent-Range: bytes */10",
            b"no".to_vec(),
        ),
        _ => bytes_response(206, "video/mp4", vec![1; PART + 1]),
    });
    let (_srv, http) = setup(h).await;
    let f = fetch(&http, 1, Kind::File, Some("bytes=-99999999"))
        .await
        .expect("хвост файла");
    let r = build_response(f, false, None);
    assert_eq!((r.status().as_u16(), r.body().len()), (206, PART));
    assert_eq!(r.headers()["content-range"], "bytes 5-4194308/4194309");

    let f = fetch(&http, 2, Kind::File, Some("bytes=50-"))
        .await
        .expect("416 не ошибка канала");
    let r = build_response(f, false, None);
    assert_eq!((r.status().as_u16(), r.body().len()), (416, 0));
    assert_eq!(r.headers()["content-range"], "bytes */10");

    assert!(fetch(&http, 3, Kind::File, Some("bytes=0-")).await.is_err());

    assert_eq!(clamp_range("bytes=-5"), "bytes=-5");
    assert_eq!(clamp_range("bytes=-x"), "bytes=-x");
    assert_eq!(clamp_range("bytes=-"), "bytes=-");
}

/// «Скачать»: файл пишется сразу на диск; сбой не портит прежний файл и не оставляет обрывков.
#[tokio::test]
async fn download_goes_to_disk_and_failure_leaves_nothing() {
    let h: Handler = Arc::new(|r| match r.path.split('/').nth(4) {
        Some("1") => bytes_response(200, "video/mp4", vec![7; 300_000]),
        _ => json(404, "{}"),
    });
    let (srv, http) = setup(h).await;
    let dir = tempfile::tempdir().unwrap();
    let dest = dir.path().join("запись.mp4");
    std::fs::write(&dest, b"old").unwrap();
    assert!(save_to(&http, 2, &dest).await.is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"old");
    save_to(&http, 1, &dest).await.expect("сохранение");
    assert_eq!(std::fs::read(&dest).unwrap(), vec![7; 300_000]);
    // Самое длинное имя, которое ещё принимает файловая система (255 байт).
    let long = dir.path().join("a".repeat(255));
    save_to(&http, 1, &long).await.expect("длинное имя");
    std::fs::remove_file(&long).unwrap();
    assert!(save_to(&http, 1, &dir.path().join("нет/файл"))
        .await
        .is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(srv.count_path("/api/v1/attachments/1/file"), 3);
}

/// Последняя запись может не удаться (кончилось место): `save_to` узнаёт об этом до замены
/// прежнего файла. Диск здесь не заполнить, поэтому порядок держит проверка исходника.
#[test]
fn save_flushes_before_replacing_the_file() {
    let src = include_str!("../src/att_protocol.rs");
    let body = &src[src.find("pub async fn save_to").expect("save_to")..];
    let at = |s: &str| body.find(s).unwrap_or_else(|| panic!("нет {s}"));
    let flush = at("file.flush().await.map_err(disk)?");
    let sync = at("file.sync_all().await.map_err(disk)?");
    assert!(at("write_all") < flush && flush < sync && sync < at("fs::rename"));
}
