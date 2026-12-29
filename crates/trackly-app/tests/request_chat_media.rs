//! Аудио и видео в чате заявки (Фаза 56-13, D-13): загрузка по HTTP в черновик беседы, пределы,
//! отдача кусками в браузере и в схеме `trackly-att` десктопа. Имена вымышленные.

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::attachments_protocol::serve_range;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::soft_delete_request;
use im_support::http::{app, post};
use request_chat_support::{delete, set_status, world, Person, World};

const MIB: usize = 1024 * 1024;
const BOUNDARY: &str = "----trackly-media";

/// Тело зависит от места: сдвиг куска виден.
fn padded(head: &[u8], len: usize) -> Vec<u8> {
    let mut v = head.to_vec();
    v.extend((v.len()..len).map(|i| (i % 251) as u8));
    v
}

fn mp4(len: usize) -> Vec<u8> {
    let mut head = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom".to_vec();
    head.extend(((len - 24) as u32).to_be_bytes());
    head.extend(b"mdat");
    padded(&head, len)
}

fn mp3(len: usize) -> Vec<u8> {
    padded(b"ID3\x04\x00\x00\x00\x00\x00\x00", len)
}

fn avi(len: usize) -> Vec<u8> {
    padded(b"RIFF\x00\x00\x00\x00AVI LIST", len)
}

/// Загрузка тем же маршрутом, что у браузера.
async fn upload_to(
    w: &World,
    p: &Person,
    kind: &str,
    id: i64,
    name: &str,
    data: &[u8],
) -> (StatusCode, Value) {
    let mut body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
         filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/v1/attachments_upload?parent_kind={kind}&parent_id={id}"
        ))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .header("content-length", body.len().to_string())
        .header("cookie", &p.ck)
        .body(Body::from(body))
        .unwrap();
    let res = app(&w.ctx).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 8 * MIB)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).expect("JSON"))
}

async fn upload(w: &World, p: &Person, name: &str, data: &[u8]) -> (StatusCode, Value) {
    upload_to(w, p, "im_draft", w.conv, name, data).await
}

/// Принятый файл: `(id, mime)`.
async fn accepted(w: &World, p: &Person, name: &str, data: &[u8]) -> (i64, String) {
    let (st, r) = upload(w, p, name, data).await;
    assert_eq!(st, StatusCode::OK, "{}, {name}: {r}", p.name);
    let a = &r["attachment"];
    assert_eq!(a["viewable"], true, "{}, {name}: {r}", p.name);
    (
        a["id"].as_i64().expect("id"),
        a["mime"].as_str().unwrap().to_string(),
    )
}

/// Отправляет сообщение из одного файла; возвращает id сообщения.
async fn send_file(w: &World, p: &Person, att: i64) -> i64 {
    let node = json!({ "type": "attachment", "attrs": { "attachmentId": att } });
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [node] } }).to_string();
    let body = json!({ "conversationId": w.conv, "clientMsgId": format!("md-{att:05}"),
                       "doc": doc });
    let (st, r) = post(&w.ctx, "im_send", &p.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{}: {r}", p.name);
    assert_eq!(r["message"]["attachments"][0]["id"], att, "{r}");
    r["message"]["id"].as_i64().expect("id сообщения")
}

struct Part {
    status: StatusCode,
    range: Option<String>,
    mime: String,
    body: Vec<u8>,
}

fn part(status: StatusCode, h: &HeaderMap, body: Vec<u8>) -> Part {
    let get = |name: &str| h.get(name).map(|v| v.to_str().unwrap().to_string());
    Part {
        status,
        range: get("content-range"),
        mime: get("content-type").unwrap_or_default(),
        body,
    }
}

/// Кусок файла в браузере.
async fn browser(w: &World, p: &Person, att: i64, range: &str) -> Part {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{att}/file"))
        .header("cookie", &p.ck)
        .header("range", range)
        .body(Body::empty())
        .unwrap();
    let res = app(&w.ctx).oneshot(req).await.unwrap();
    let (head, body) = res.into_parts();
    let body = axum::body::to_bytes(body, 8 * MIB).await.unwrap().to_vec();
    part(head.status, &head.headers, body)
}

/// Кусок файла в окне десктопа: оно действует от системной записи (D-30).
async fn desktop(w: &World, att: i64, range: &str) -> Part {
    let res = serve_range(&w.ctx, &format!("/{att}/file"), Some(range)).await;
    let (head, body) = res.into_parts();
    part(head.status, &head.headers, body)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn insiders_upload_and_send_audio_and_video() {
    let w = world().await;
    for (n, p) in [&w.author, &w.manager, &w.system].into_iter().enumerate() {
        for (name, data, mime) in [
            ("запись.mp4", mp4(4096 + n), "video/mp4"),
            ("голос.mp3", mp3(4096 + n), "audio/mpeg"),
        ] {
            let (id, got) = accepted(&w, p, name, &data).await;
            assert_eq!(got, mime, "{}, {name}", p.name);
            send_file(&w, p, id).await;
            let read = browser(&w, &w.participant, id, "bytes=0-9").await;
            assert_eq!(read.status, StatusCode::PARTIAL_CONTENT, "{name}");
            assert_eq!(read.mime, mime, "{}, {name}", p.name);
        }
    }
    // Все шесть файлов видны во «Вложениях» с облачком.
    let body = json!({ "parentKind": "request", "parentId": w.request });
    let (_, r) = post(&w.ctx, "attachments_list", &w.author.ck, body).await;
    let items = r["items"].as_array().expect("items");
    assert_eq!(items.len(), 6, "{r}");
    assert!(items.iter().all(|a| a["fromMessage"] == true), "{r}");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn video_plays_in_parts_in_browser_and_desktop() {
    let w = world().await;
    let data = mp4(100_000);
    let (id, _) = accepted(&w, &w.author, "запись.mp4", &data).await;
    let mid = send_file(&w, &w.author, id).await;
    let check = |what: &str, p: Part, start: usize, end: usize| {
        assert_eq!(p.status, StatusCode::PARTIAL_CONTENT, "{what}");
        let want = format!("bytes {start}-{end}/100000");
        assert_eq!(p.range.as_deref(), Some(want.as_str()), "{what}");
        assert_eq!(p.mime, "video/mp4", "{what}");
        assert_eq!(p.body.len(), end - start + 1, "{what}: длина куска");
        assert!(p.body == data[start..=end], "{what}: не те байты");
    };
    for (range, start, end) in [
        ("bytes=0-1023", 0, 1023),
        ("bytes=70000-70099", 70_000, 70_099),
    ] {
        for p in [&w.author, &w.participant, &w.manager, &w.admin] {
            check(p.name, browser(&w, p, id, range).await, start, end);
        }
        check("десктоп", desktop(&w, id, range).await, start, end);
        let p = browser(&w, &w.outsider, id, range).await;
        assert_eq!((p.status, p.range), (StatusCode::NOT_FOUND, None));
    }

    // D-18: удаление сообщения файла не прячет, удаление заявки прячет и посреди просмотра.
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let range = "bytes=0-1023";
    check(
        "удалено, браузер",
        browser(&w, &w.author, id, range).await,
        0,
        1023,
    );
    check("удалено, десктоп", desktop(&w, id, range).await, 0, 1023);
    soft_delete_request(&w.ctx, w.request).await;
    for p in [
        browser(&w, &w.author, id, range).await,
        desktop(&w, id, range).await,
    ] {
        assert_eq!((p.status, p.range), (StatusCode::NOT_FOUND, None));
        assert!(!p.mime.starts_with("video/"));
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn video_limit_and_type_are_enforced() {
    let w = world().await;
    let set = json!({ "bytes": MIB });
    let (st, r) = post(&w.ctx, "attachments_set_video_limit", &w.admin.ck, set).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (_, r) = upload(&w, &w.author, "большое.mp4", &mp4(MIB + 1)).await;
    assert_eq!(r["rejectCode"], "too_large", "{r}");
    accepted(&w, &w.author, "впору.mp4", &mp4(MIB)).await;
    // Имя тип не решает: AVI отклоняется и под чужим расширением.
    for name in ["старое.avi", "старое.mp4"] {
        let (_, r) = upload(&w, &w.author, name, &avi(300)).await;
        assert_eq!(r["rejectCode"], "type_not_allowed", "{name}: {r}");
    }
    w.ctx.shutdown.cancel();
}

/// Блок «Вложения» принимает прежние типы: видео в заявку идёт только сообщением.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_attachments_still_refuse_media() {
    let w = world().await;
    for p in [&w.author, &w.manager, &w.admin] {
        for (name, data) in [("запись.mp4", mp4(4096)), ("голос.mp3", mp3(4096))] {
            let (st, r) = upload_to(&w, p, "request", w.request, name, &data).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert_eq!(r["rejectCode"], "type_not_allowed", "{}: {r}", p.name);
        }
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upload_outsider_404() {
    let w = world().await;
    let (st, r) = upload(&w, &w.outsider, "запись.mp4", &mp4(4096)).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    // Статус заявки постороннему не выдаётся: ответ тот же.
    set_status(&w.ctx, w.request, "completed").await;
    let closed = upload(&w, &w.outsider, "запись.mp4", &mp4(4096)).await;
    assert_eq!(closed, (st, r));
    w.ctx.shutdown.cancel();
}

/// Родителя `message_draft` прежнего чата больше нет: загрузка отклоняется и строк не оставляет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn old_draft_parent_is_refused() {
    let w = world().await;
    let png = [&b"\x89PNG\r\n\x1a\n"[..], &[0; 64]].concat();
    for p in [&w.author, &w.admin] {
        let (st, r) = upload_to(&w, p, "message_draft", w.request, "фото.png", &png).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{}: {r}", p.name);
    }
    let rows: i64 = {
        let conn = w.ctx.readers.acquire();
        let sql = "SELECT COUNT(*) FROM attachments";
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    };
    assert_eq!(rows, 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn upload_closed_403() {
    let w = world().await;
    for status in ["completed", "rejected", "cancelled"] {
        set_status(&w.ctx, w.request, status).await;
        for p in [&w.author, &w.manager, &w.admin, &w.system] {
            let (st, r) = upload(&w, p, "запись.mp4", &mp4(4096)).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{status}, {}: {r}", p.name);
        }
    }
    w.ctx.shutdown.cancel();
}
