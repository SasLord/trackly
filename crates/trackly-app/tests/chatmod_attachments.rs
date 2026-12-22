//! Выдача файлов чужих бесед администратору в режиме (Фаза 52-37, ADM-04; D-06, D-08, Q4):
//! `/file` и `/thumb`, роли, заголовки, десктопная ветка, журнал скачивания, продление
//! срока режима. Данные вымышленные.

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use serde_json::{json, Value};
use time::OffsetDateTime;
use tower::ServiceExt;

use trackly_app::attachments_protocol::open_for_read_or_moderation;
use trackly_app::services::attachment_service::{ParentRef, ReadKind};
use trackly_app::services::im_moderation_service::{ImModerationService, ModKey};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;

mod attachments_support;
mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::{app, post};
use im_support::{cookie, ident, seed_user};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

const FILE_NAME: &str = "приложение-к-закупке.png";

struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::from_unix_timestamp(self.0.load(Ordering::SeqCst)).unwrap()
    }
}

async fn get(w: &World, ck: &str, path: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let res = app(&w.ctx)
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(path)
                .header("cookie", ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = axum::body::to_bytes(res.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap();
    (status, headers, bytes.to_vec())
}

async fn put_file(w: &World, who: &Identity, conv: i64, n: u32) -> i64 {
    let svc = &w.ctx.attachments;
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    svc.authorize_attach(who, parent).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(40 + n, 30);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let out = svc
        .ingest(who, parent, FILE_NAME, staged)
        .await
        .expect("ingest");
    out.attachment.expect("принят").id
}

fn plain_doc(text: &str) -> Value {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]}
    ]}})
}

fn media_doc(att: i64, text: &str) -> Value {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]},
        {"type": "image", "attrs": {"attachmentId": att}}
    ]}})
}

/// Сообщение автора с одним файлом: (id вложения, id сообщения).
async fn send_with_file(w: &World, n: u32, cid: &str) -> (i64, i64) {
    let who = ident(w.author, Role::Employee);
    let a = put_file(w, &who, w.conv, n).await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_author,
        json!({ "conversationId": w.conv, "clientMsgId": cid,
                "doc": media_doc(a, "с файлом").to_string() }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    (a, r["message"]["id"].as_i64().unwrap())
}

fn file_path(a: i64) -> String {
    format!("/api/v1/attachments/{a}/file")
}

fn thumb_path(a: i64) -> String {
    format!("/api/v1/attachments/{a}/thumb")
}

/// Посторонние Manager и Employee (не участники беседы): (cookie менеджера, cookie сотрудника).
async fn outsiders(w: &World) -> (String, String) {
    let mgr = seed_user(&w.ctx, "cm_mgr", "Кузнецов К.К.", "manager").await;
    let emp = seed_user(&w.ctx, "cm_emp", "Орлова О.О.", "employee").await;
    (
        cookie(&w.ctx, mgr, Role::Manager).await,
        cookie(&w.ctx, emp, Role::Employee).await,
    )
}

const HEADERS: [&str; 5] = [
    "content-type",
    "x-content-type-options",
    "content-disposition",
    "cache-control",
    "x-frame-options",
];

fn assert_same_headers(a: &HeaderMap, b: &HeaderMap, what: &str) {
    for h in HEADERS {
        assert_eq!(a.get(h), b.get(h), "{what}: заголовок {h}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_admin_without_mode_is_refused_on_file_and_thumb() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 1, "f-0001").await;
        let (st, _, body) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "/file без режима");
        assert!(body.is_empty() || body.len() < 512, "тела файла нет");
        let (st, _, _) = get(&w, &w.ck_admin, &thumb_path(a)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "/thumb без режима");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_file_in_mode_matches_member_branch() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 2, "f-0002").await;
        let (mst, mh, mbody) = get(&w, &w.ck_peer, &file_path(a)).await;
        assert_eq!(mst, StatusCode::OK, "участник читает файл");
        mode_on(&w).await;
        let (st, h, body) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::OK, "/file в режиме");
        assert_eq!(body, mbody, "те же байты, что у участника");
        assert_same_headers(&h, &mh, "/file");
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert!(h.get("content-disposition").is_some());
        assert_eq!(h["x-frame-options"], "SAMEORIGIN");
        assert_eq!(h["cache-control"], "private, no-store");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_thumb_in_mode_headers_equal_member_branch() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 3, "f-0003").await;
        let (mst, mh, mbody) = get(&w, &w.ck_peer, &thumb_path(a)).await;
        assert_eq!(mst, StatusCode::OK, "участник читает эскиз");
        mode_on(&w).await;
        let (st, h, body) = get(&w, &w.ck_admin, &thumb_path(a)).await;
        assert_eq!(st, StatusCode::OK, "/thumb в режиме");
        assert_eq!(body, mbody);
        assert_same_headers(&h, &mh, "/thumb");
        assert_ne!(
            h.get("x-frame-options").map(|v| v.as_bytes()),
            Some(&b"SAMEORIGIN"[..]),
            "SAMEORIGIN только у /file"
        );
        assert_eq!(h["content-disposition"], "inline");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_deleted_message_file_is_served_in_mode_only() {
    timed!(async {
        let w = world().await;
        let (a, mid) = send_with_file(&w, 4, "f-0004").await;
        author_delete(&w, w.conv, mid).await;
        let (st, _, _) = get(&w, &w.ck_peer, &file_path(a)).await;
        assert_ne!(st, StatusCode::OK, "участнику файл удалённого не выдаётся");
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "без режима отказ");
        mode_on(&w).await;
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::OK, "в режиме файл удалённого сообщения");
        let (st, _, _) = get(&w, &w.ck_admin, &thumb_path(a)).await;
        assert_eq!(st, StatusCode::OK, "эскиз удалённого сообщения");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_file_removed_by_edit_is_served_in_mode() {
    timed!(async {
        let w = world().await;
        let (a, mid) = send_with_file(&w, 5, "f-0005").await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_author,
            json!({ "conversationId": w.conv, "messageId": mid,
                    "doc": plain_doc("без файла").to_string() }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "без режима отказ");
        mode_on(&w).await;
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::OK, "убранный правкой файл виден в режиме");
        let (st, _, _) = get(&w, &w.ck_admin, &thumb_path(a)).await;
        assert_eq!(st, StatusCode::OK);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_manager_and_employee_are_refused_on_file_and_thumb() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 6, "f-0006").await;
        let (mgr, emp) = outsiders(&w).await;
        mode_on(&w).await;
        for (who, ck) in [("manager", &mgr), ("employee", &emp)] {
            let (st, _, _) = get(&w, ck, &file_path(a)).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{who} /file");
            let (st, _, _) = get(&w, ck, &thumb_path(a)).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{who} /thumb");
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_purged_forever_is_404_on_file_and_thumb() {
    timed!(async {
        let w = world().await;
        let (a, mid) = send_with_file(&w, 7, "f-0007").await;
        author_delete(&w, w.conv, mid).await;
        mode_on(&w).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "/file стёртого навсегда");
        let (st, _, _) = get(&w, &w.ck_admin, &thumb_path(a)).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "/thumb стёртого навсегда");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_download_log_needs_mode_and_writes_no_file_name() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 8, "f-0008").await;
        let (st, r) = post(
            &w.ctx,
            "chatmod_file_download_log",
            &w.ck_admin,
            json!({ "attachmentId": a }),
        )
        .await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert!(log_rows(&w, "file_download").await.is_empty());
        mode_on(&w).await;
        let (st, r) = post(
            &w.ctx,
            "chatmod_file_download_log",
            &w.ck_admin,
            json!({ "attachmentId": a }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let rows = log_rows(&w, "file_download").await;
        assert_eq!(rows.len(), 1, "одна запись на вызов");
        assert_eq!(rows[0].0, Some(w.conv), "беседа в записи");
        let detail: Value = serde_json::from_str(&rows[0].3).unwrap();
        assert_eq!(detail["attachment_id"], json!(a));
        assert_eq!(detail["msg_author_user_id"], json!(w.author));
        assert!(
            !rows[0].3.contains("приложение"),
            "имени файла нет: {}",
            rows[0].3
        );
        assert!(!rows[0].3.contains(".png"), "расширения нет: {}", rows[0].3);
        // Файл не из чата: отказ без записи.
        let before = log_rows(&w, "file_download").await.len();
        let (st, _) = post(
            &w.ctx,
            "chatmod_file_download_log",
            &w.ck_admin,
            json!({ "attachmentId": 999_999 }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        assert_eq!(log_rows(&w, "file_download").await.len(), before);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_viewing_a_file_extends_mode_last_seen() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 9, "f-0009").await;
        const T0: i64 = 1_800_000_000;
        let clock = Arc::new(TestClock(AtomicI64::new(T0)));
        let svc = Arc::new(ImModerationService::new_with_clock(
            w.ctx.writer.clone(),
            w.ctx.readers.clone(),
            w.ctx.chatmod.store.clone(),
            clock.clone(),
            3600,
        ));
        let w = World {
            ctx: w.ctx.clone().with_chatmod(svc),
            ..w
        };
        mode_on(&w).await;
        let expires = |w: &World| {
            let ck = w.ck_admin.clone();
            let ctx = w.ctx.clone();
            async move {
                let (_, v) = post(&ctx, "chatmod_mode_get", &ck, json!({})).await;
                v["expiresAtUtc"].as_i64().unwrap()
            }
        };
        assert_eq!(expires(&w).await, T0 + 3600);
        clock.0.store(T0 + 1000, Ordering::SeqCst);
        assert_eq!(
            expires(&w).await,
            T0 + 3600,
            "проверка состояния не продлевает"
        );
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(
            expires(&w).await,
            T0 + 1000 + 3600,
            "просмотр файла продлевает срок"
        );
        // После часа без просмотров файл не выдаётся.
        clock.0.store(T0 + 1000 + 3601, Ordering::SeqCst);
        let (st, _, _) = get(&w, &w.ck_admin, &file_path(a)).await;
        assert_eq!(
            st,
            StatusCode::FORBIDDEN,
            "просроченный режим файла не открывает"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_attachments_desktop_branch_uses_desktop_key_only() {
    timed!(async {
        let w = world().await;
        let (a, _) = send_with_file(&w, 10, "f-0010").await;
        let admin = ident(w.admin, Role::Admin);
        // Режим сеанса браузера десктопный ключ не открывает.
        mode_on(&w).await;
        let r =
            open_for_read_or_moderation(&w.ctx, &admin, ModKey::Desktop, a, ReadKind::File).await;
        assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
        w.ctx
            .chatmod
            .mode_enable(&admin, ModKey::Desktop)
            .await
            .expect("mode desktop");
        let o = open_for_read_or_moderation(&w.ctx, &admin, ModKey::Desktop, a, ReadKind::File)
            .await
            .expect("файл в режиме десктопа");
        assert!(o.path.is_file());
        assert_eq!(o.original_name, FILE_NAME);
        let t = open_for_read_or_moderation(&w.ctx, &admin, ModKey::Desktop, a, ReadKind::Thumb)
            .await
            .expect("эскиз в режиме десктопа");
        assert_eq!(t.mime, "image/jpeg");
        // Не-администратор с чужим ключом получает прежний отказ.
        let mgr_id = seed_user(&w.ctx, "cm_mgr2", "Кузнецов К.К.", "manager").await;
        let mgr = ident(mgr_id, Role::Manager);
        let r = open_for_read_or_moderation(&w.ctx, &mgr, ModKey::Desktop, a, ReadKind::File).await;
        assert!(matches!(r, Err(AppError::Forbidden)), "{r:?}");
    })
}
