//! Файлы черновика чата заявки в сервисе вложений (Phase 41.5 Plan 04; с Фазы 56 - черновик
//! беседы `im_draft`): без аудита и сигнала, пакет с запрещённым типом, признак
//! `from_message`, строки `message_draft`, оставшиеся от прежнего чата. Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use rusqlite::params;
use serde_json::json;

use trackly_app::context::AppCtx;
use trackly_app::dto::im::ImSendRequestDto;
use trackly_app::dto::printer::WsEvent;
use trackly_app::services::attachment_service::{ParentRef, ReadKind};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::attachments_sqlite::{AttachmentNew, SqliteAttachmentRepository};

#[path = "entities_support/fixture.rs"]
#[allow(dead_code)]
mod fixture;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{count, ident, upload};
use im_support::http::post;
use request_chat_support::{migrate_seeded, set_status, world, World};

fn draft(w: &World) -> ParentRef {
    ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    }
}

fn req(id: i64) -> ParentRef {
    ParentRef {
        kind: ParentKind::Request,
        id,
    }
}

fn author(w: &World) -> Identity {
    ident(w.author.id, Role::Employee)
}

async fn audit_count(ctx: &AppCtx) -> i64 {
    count(ctx, "SELECT COUNT(*) FROM audit_log").await
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(60), $body)
            .await
            .expect("timeout")
    };
}

/// Загружать может каждый с доступом в любом открытом статусе; посторонний не отличает
/// заявку от отсутствующей ни в одном, закрытая отказывает и своим, у `ad_register` чата нет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_draft_upload_roles_and_status() {
    timed!(async {
        let w = world().await;
        let ctx = &w.ctx;
        let png = attachments_support::tiny_png();
        let put = |who: Identity, id: i64| {
            let png = png.clone();
            let kind = ParentKind::ImDraft;
            async move { upload(ctx, &who, ParentRef { kind, id }, "фото.png", &png).await }
        };
        let insiders = [
            ident(w.author.id, Role::Employee),
            ident(w.participant.id, Role::Employee),
            ident(w.manager.id, Role::Manager),
            ident(w.admin.id, Role::Admin),
        ];
        let statuses = [
            ("open", true),
            ("in_progress", true),
            ("in_repair", true),
            ("completed", false),
            ("rejected", false),
            ("cancelled", false),
        ];
        for (status, open) in statuses {
            set_status(ctx, w.request, status).await;
            for who in &insiders {
                let out = put(who.clone(), w.conv).await;
                if open {
                    let out = out.expect("загрузка");
                    assert!(out.attachment.is_some(), "{status}, {who:?}");
                } else {
                    assert!(matches!(out, Err(AppError::Forbidden)), "{status}, {who:?}");
                }
            }
            let stranger = put(ident(w.outsider.id, Role::Employee), w.conv).await;
            assert!(
                matches!(stranger, Err(AppError::NotFound { .. })),
                "{status}: {stranger:?}"
            );
        }

        let ad = chat_support::seed_request(ctx, w.author.id, "ad_register", "open").await;
        let conv = im_support::create_request_conversation(ctx, ad, w.author.id).await;
        for who in insiders {
            let out = put(who, conv).await;
            assert!(matches!(out, Err(AppError::NotFound { .. })), "{out:?}");
        }
        ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_draft_no_audit_and_no_event() {
    timed!(async {
        let w = world().await;
        let ctx = &w.ctx;
        let mut rx = ctx.ws_broadcast.subscribe();
        fixture::drain(&mut rx);
        let before = audit_count(ctx).await;

        let png = attachments_support::tiny_png();
        let out = upload(ctx, &author(&w), draft(&w), "фото.png", &png)
            .await
            .unwrap();
        assert!(out.attachment.is_some());
        assert_eq!(audit_count(ctx).await, before);
        assert!(fixture::collect_events(&mut rx)
            .iter()
            .all(|e| !matches!(e, WsEvent::AttachmentsChanged { .. })));

        // Контроль: обычная загрузка в заявку пишет аудит и сигналит.
        let pdf = attachments_support::tiny_pdf();
        upload(ctx, &author(&w), req(w.request), "скан.pdf", &pdf)
            .await
            .unwrap();
        assert!(audit_count(ctx).await > before);
        assert!(fixture::collect_events(&mut rx)
            .iter()
            .any(|e| matches!(e, WsEvent::AttachmentsChanged { .. })));
        ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_draft_from_message_flag() {
    timed!(async {
        let w = world().await;
        let ctx = &w.ctx;
        let (r, by) = (w.request, w.author.id);
        let pdf = attachments_support::tiny_pdf();
        let plain = upload(ctx, &author(&w), req(r), "скан.pdf", &pdf)
            .await
            .unwrap()
            .attachment
            .unwrap();
        assert!(!plain.from_message);

        // Файл сообщения прежнего чата: строка заявки с `message_id`.
        let mid = chat_support::message(ctx, r, Some(by), "x", 1_700_000_000, None).await;
        ctx.writer
            .execute(move |conn| {
                SqliteAttachmentRepository.insert_on(
                    conn,
                    &AttachmentNew {
                        parent_kind: ParentKind::Request.as_str(),
                        parent_id: r,
                        original_name: "из-чата.pdf",
                        mime: "application/pdf",
                        size_bytes: 4,
                        content_hash: &"ab".repeat(32),
                        uploaded_by_user_id: Some(by),
                        created_at_utc: 1_700_000_000,
                        message_id: Some(mid),
                    },
                )
            })
            .await
            .expect("seed message file");
        let l = ctx.attachments.list(req(r), &author(&w)).await.unwrap();
        assert_eq!(l.items.len(), 2);
        assert_eq!(l.items.iter().filter(|a| a.from_message).count(), 1);
        ctx.shutdown.cancel();
    })
}

/// Nyquist 41.5 G1 (MSG-01, UAT п.7): пакет «фото + .exe» в черновик сообщения.
/// `.exe` отклоняется кодом `type_not_allowed` и не оставляет строки; фото
/// принимается, уходит в сообщение, а в сообщении ровно один файл.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_draft_rejects_forbidden_type_in_batch() {
    const DRAFTS: &str = "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_draft'";
    timed!(async {
        let w = world().await;
        let ctx = &w.ctx;
        let who = author(&w);
        let png = attachments_support::tiny_png();
        let photo = upload(ctx, &who, draft(&w), "фото.png", &png)
            .await
            .expect("photo upload");
        assert!(photo.reject_code.is_none());
        let photo_id = photo.attachment.expect("photo accepted").id;

        // Имя картинки программу не прячет.
        for name in ["setup.exe", "фото2.png"] {
            let exe = attachments_support::pe_stub();
            let out = upload(ctx, &who, draft(&w), name, &exe)
                .await
                .expect("отказ, а не ошибка");
            assert!(out.attachment.is_none(), "{name}");
            assert_eq!(
                out.reject_code.as_deref(),
                Some("type_not_allowed"),
                "{name}"
            );
        }
        assert_eq!(count(ctx, DRAFTS).await, 1, "в черновике только фото");

        let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
            { "type": "image", "attrs": { "attachmentId": photo_id } },
            { "type": "paragraph", "content": [{ "type": "text", "text": "фото принтера" }] }
        ] } });
        let send = ImSendRequestDto {
            conversation_id: w.conv,
            client_msg_id: "ad-0001".into(),
            text: None,
            doc: Some(doc.to_string()),
            reply_to_id: None,
        };
        let sent = ctx.im.send_request(&who, &send).await.expect("отправка");
        let files: Vec<i64> = sent.message.attachments.iter().map(|a| a.id).collect();
        assert_eq!(files, [photo_id], "в сообщении ровно принятый файл");
        let messages = "SELECT COUNT(*) FROM im_messages WHERE kind = 'text'";
        assert_eq!(count(ctx, messages).await, 1);
        assert_eq!(count(ctx, DRAFTS).await, 0, "черновик стал файлом");
        ctx.shutdown.cancel();
    })
}

/// Перенос не прошёл, и в базе осталась строка `message_draft` (T-56-31-02). Вложения заявки
/// читаются, сама строка по id не находится ни у кого, проверка целостности её файл
/// не трогает, а удавшийся перенос строку убирает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn old_draft_row_does_not_break_reading() {
    timed!(async {
        let w = world().await;
        let ctx = &w.ctx;
        let (who, admin) = (author(&w), ident(w.admin.id, Role::Admin));
        let pdf = attachments_support::tiny_pdf();
        let live = upload(ctx, &who, req(w.request), "скан.pdf", &pdf).await;
        let live = live.unwrap().attachment.unwrap().id;
        let png = attachments_support::tiny_png();
        let old = upload(ctx, &who, req(w.request), "старый.png", &png).await;
        let old = old.unwrap().attachment.unwrap().id;
        let hash: String = ctx
            .writer
            .execute(move |conn| {
                let sql = "UPDATE attachments SET parent_kind = 'message_draft', \
                           created_at_utc = 1 WHERE id = ?1 RETURNING content_hash";
                conn.query_row(sql, params![old], |r| r.get(0))
                    .map_err(map_rusqlite)
            })
            .await
            .expect("старая строка");
        let svc = &ctx.attachments;

        for p in [&w.author, &w.participant, &w.manager, &w.admin] {
            let body = json!({ "parentKind": "request", "parentId": w.request });
            for cmd in ["attachments_list", "attachments_history"] {
                let (st, r) = post(ctx, cmd, &p.ck, body.clone()).await;
                assert_eq!(st, StatusCode::OK, "{cmd}, {}: {r}", p.name);
            }
        }
        let l = svc.list(req(w.request), &admin).await.unwrap();
        let ids: Vec<i64> = l.items.iter().map(|a| a.id).collect();
        assert_eq!((ids, l.deleted.len()), (vec![live], 0));

        for caller in [&who, &admin] {
            let by_id = [
                svc.open_for_read(old, caller, ReadKind::File).await.err(),
                svc.open_for_read(old, caller, ReadKind::Thumb).await.err(),
                svc.delete(caller, old).await.err(),
                svc.restore(caller, old).await.err(),
                svc.purge(caller, old).await.err(),
            ];
            for (i, err) in by_id.into_iter().enumerate() {
                assert!(
                    matches!(err, Some(AppError::NotFound { entity: "attachment", id }) if id == old),
                    "{:?}, {i}: {err:?}",
                    caller.role
                );
            }
        }

        let report = svc.run_integrity_scan().await.expect("проверка");
        assert_eq!((report.files, report.lost), (2, 0));
        assert!(svc.store().blob_exists(&hash), "файл на месте");

        migrate_seeded(ctx).await;
        const OLD: &str = "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'message_draft'";
        assert_eq!(count(ctx, OLD).await, 0);
        assert_eq!(count(ctx, "SELECT COUNT(*) FROM attachments").await, 1);
        ctx.shutdown.cancel();
    })
}
