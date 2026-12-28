//! Видео чата частями (55.4 D-06, T-55.4-03): права проверяются на каждый запрос с `Range`,
//! и по HTTP, и в схеме `trackly-att` десктопа. Вложения карточек проверяет
//! `attachments_http`; здесь права даёт членство в беседе. Имена вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use tower::ServiceExt;

use trackly_app::attachments_protocol::{serve, serve_range};
use trackly_app::context::AppCtx;
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;

mod im_support;
use im_support::http::{app, post};
use im_support::{build_ctx, cookie, ident, seed_room, seed_user};

const MIB: usize = 1024 * 1024;

/// MP4, у которого каждый байт тела зависит от места: сдвиг куска виден.
fn mp4(len: usize) -> Vec<u8> {
    let mut v = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00mp42isom".to_vec();
    v.extend(((len - 24) as u32).to_be_bytes());
    v.extend(b"mdat");
    v.extend((v.len()..len).map(|i| (i % 251) as u8));
    v
}

/// Отправляет в беседу сообщение с видео; возвращает (сообщение, вложение).
async fn send_video(ctx: &AppCtx, author: i64, conv: i64, cid: &str, data: &[u8]) -> (i64, i64) {
    let who = ident(author, Role::Employee);
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    let svc = &ctx.attachments;
    svc.authorize_attach(&who, parent).await.expect("authorize");
    let limit = svc.receive_limit(parent.kind).await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    assert!(staged.write_chunk(data, limit).is_ok(), "chunk");
    let out = svc.ingest(&who, parent, "запись.mp4", staged).await;
    let att = out.expect("ingest").attachment.expect("принято").id;
    let node = json!({ "type": "attachment", "attrs": { "attachmentId": att } });
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [node] } }).to_string();
    let ck = cookie(ctx, author, Role::Employee).await;
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "doc": doc });
    let (st, r) = post(ctx, "im_send", &ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    (r["message"]["id"].as_i64().expect("id сообщения"), att)
}

struct Part {
    status: u16,
    range: Option<String>,
    mime: String,
    body: Vec<u8>,
}

impl Part {
    /// Отказ не выдаёт ни байтов, ни размера файла.
    fn assert_refused(&self, what: &str) {
        assert!(matches!(self.status, 403 | 404), "{what}: {}", self.status);
        assert_eq!(self.range, None, "{what}: размер файла в отказе");
        assert!(!self.mime.starts_with("video/"), "{what}: {}", self.mime);
        assert!(self.body.len() < 1024, "{what}: тело {}", self.body.len());
    }
}

fn head(h: &axum::http::HeaderMap, name: &str) -> Option<String> {
    h.get(name).map(|v| v.to_str().unwrap().to_string())
}

async fn lan(ctx: &AppCtx, ck: Option<&str>, att: i64, range: Option<&str>) -> Part {
    let mut req = Request::builder().uri(format!("/api/v1/attachments/{att}/file"));
    for (name, value) in [("cookie", ck), ("range", range)] {
        if let Some(v) = value {
            req = req.header(name, v);
        }
    }
    let res = app(ctx)
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    Part {
        status: res.status().as_u16(),
        range: head(res.headers(), "content-range"),
        mime: head(res.headers(), "content-type").unwrap_or_default(),
        body: axum::body::to_bytes(res.into_body(), 64 * MIB)
            .await
            .unwrap()
            .to_vec(),
    }
}

async fn desktop(ctx: &AppCtx, att: i64, range: Option<&str>) -> Part {
    let path = format!("/{att}/file");
    let res = match range {
        Some(_) => serve_range(ctx, &path, range).await,
        None => serve(ctx, &path).await,
    };
    Part {
        status: res.status().as_u16(),
        range: head(res.headers(), "content-range"),
        mime: head(res.headers(), "content-type").unwrap_or_default(),
        body: res.into_body(),
    }
}

/// Диапазоны, которыми пробуют обойти отказ: начало, хвост, за концом файла.
const PROBES: [Option<&str>; 4] = [
    None,
    Some("bytes=0-9"),
    Some("bytes=-10"),
    Some("bytes=999999999-"),
];

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_video_range_over_http_follows_membership() {
    let (ctx, _dir) = build_ctx().await;
    let author = seed_user(&ctx, "mr_ivanov", "Иванов И.И.", "employee").await;
    let member = seed_user(&ctx, "mr_petrov", "Петров П.П.", "employee").await;
    let left = seed_user(&ctx, "mr_sidorov", "Сидоров С.С.", "employee").await;
    let outsider = seed_user(&ctx, "mr_belov", "Белов Б.Б.", "employee").await;
    let conv = seed_room(&ctx, author, "Общая", &[member, left]).await;
    let ck_member = cookie(&ctx, member, Role::Employee).await;
    let ck_left = cookie(&ctx, left, Role::Employee).await;
    let ck_out = cookie(&ctx, outsider, Role::Employee).await;
    let (st, r) = post(
        &ctx,
        "im_leave",
        &ck_left,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");

    let data = mp4(100_000);
    let (msg, att) = send_video(&ctx, author, conv, "mr-0001", &data).await;

    let p = lan(&ctx, Some(&ck_member), att, Some("bytes=70000-70099")).await;
    assert_eq!(p.status, 206);
    assert_eq!(p.range.as_deref(), Some("bytes 70000-70099/100000"));
    assert_eq!(p.mime, "video/mp4");
    assert_eq!(p.body, &data[70_000..70_100]);
    let p = lan(&ctx, Some(&ck_member), att, Some("bytes=100000-")).await;
    assert_eq!(p.status, 416);
    assert_eq!(p.range.as_deref(), Some("bytes */100000"));

    for range in PROBES {
        for (who, ck) in [("посторонний", &ck_out), ("вышел до сообщения", &ck_left)]
        {
            let p = lan(&ctx, Some(ck), att, range).await;
            p.assert_refused(&format!("{who}, {range:?}"));
        }
        let p = lan(&ctx, None, att, range).await;
        assert_eq!(p.status, 401, "без входа, {range:?}");
        assert_eq!(p.range, None, "без входа, {range:?}");
    }

    // Право пропало посреди просмотра: следующая часть уже не отдаётся.
    let ck = cookie(&ctx, author, Role::Employee).await;
    let body = json!({ "conversationId": conv, "messageId": msg });
    let (st, r) = post(&ctx, "im_delete", &ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for range in PROBES {
        let p = lan(&ctx, Some(&ck_member), att, range).await;
        p.assert_refused(&format!("сообщение удалено, {range:?}"));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_scheme_serves_chat_video_in_bounded_parts() {
    const CAP: usize = 4 * MIB;
    let (ctx, _dir) = build_ctx().await;
    // Вход на десктоп включён, администратор один: окно действует от его имени.
    let admin = seed_user(&ctx, "mr_admin", "Админов А.А.", "admin").await;
    let author = seed_user(&ctx, "mr_ivanov", "Иванов И.И.", "employee").await;
    ctx.auth
        .set_desktop_lock_enabled(true, &Identity::trusted_admin())
        .await
        .expect("desktop lock");
    let conv = seed_room(&ctx, author, "Общая", &[admin]).await;
    let len = 9 * MIB + 7;
    let data = mp4(len);
    let (msg, att) = send_video(&ctx, author, conv, "mr-0002", &data).await;

    for (range, start, end) in [
        ("bytes=0-", 0, CAP),
        ("bytes=5-", 5, CAP + 5),
        ("bytes=0-9999999", 0, CAP),
        ("bytes=8388608-", 2 * CAP, len),
        ("bytes=-100", len - 100, len),
        ("bytes=4194300-4194310", CAP - 4, CAP + 7),
    ] {
        let p = desktop(&ctx, att, Some(range)).await;
        assert_eq!(p.status, 206, "{range}");
        let want = format!("bytes {start}-{}/{len}", end - 1);
        assert_eq!(p.range.as_deref(), Some(want.as_str()), "{range}");
        assert_eq!(p.mime, "video/mp4", "{range}");
        assert!(p.body == data[start..end], "{range}: не те байты");
    }
    let p = desktop(&ctx, att, Some(&format!("bytes={len}-"))).await;
    assert_eq!(p.status, 416);
    assert_eq!(p.range, Some(format!("bytes */{len}")));
    assert!(p.body.is_empty());
    let p = desktop(&ctx, att, None).await;
    assert_eq!((p.status, p.range), (200, None));
    assert!(p.body == data, "без Range отдаётся весь файл");

    let ck = cookie(&ctx, author, Role::Employee).await;
    let body = json!({ "conversationId": conv, "messageId": msg });
    let (st, r) = post(&ctx, "im_delete", &ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for range in PROBES {
        let p = desktop(&ctx, att, range).await;
        p.assert_refused(&format!("сообщение удалено, {range:?}"));
    }
}

/// Без входа на десктоп окно действует от имени системного администратора: в чужой беседе он
/// не участник, и файл открывает только режим расследования.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_scheme_refuses_ranges_of_a_foreign_chat() {
    use trackly_app::services::im_moderation_service::ModKey;
    let (ctx, _dir) = build_ctx().await;
    let author = seed_user(&ctx, "mr_ivanov", "Иванов И.И.", "employee").await;
    let peer = seed_user(&ctx, "mr_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, author, "Общая", &[peer]).await;
    let data = mp4(1000);
    let (_, att) = send_video(&ctx, author, conv, "mr-0003", &data).await;
    for range in PROBES {
        let p = desktop(&ctx, att, range).await;
        p.assert_refused(&format!("чужая беседа, {range:?}"));
    }
    let admin = ctx.auth.system_admin_identity().await.expect("админ");
    ctx.chatmod
        .mode_enable(&admin, ModKey::Desktop)
        .await
        .expect("режим");
    let p = desktop(&ctx, att, Some("bytes=100-199")).await;
    assert_eq!(p.status, 206);
    assert_eq!(p.range.as_deref(), Some("bytes 100-199/1000"));
    assert_eq!(p.body, &data[100..200]);
}
