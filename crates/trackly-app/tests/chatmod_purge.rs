//! Стирание сообщения навсегда (Фаза 52-07, ADM-03; D-06, D-09, D-10, D-13, D-14).
//! Данные вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;

mod attachments_support;
mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;
use im_support::{ident, seed_room};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

const SECRET: &str = "секретная закупочная фраза";
const FILE_NAME: &str = "приложение-к-закупке.png";

async fn put_file(w: &World, who: &Identity, conv: i64, n: u32) -> i64 {
    let svc = &w.ctx.attachments;
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: conv,
    };
    svc.authorize_attach(who, parent).await.expect("authorize");
    let limit = svc.effective_limit().await.expect("limit");
    let mut staged = svc.begin_staging().expect("staging");
    let bytes = attachments_support::png_sized(8 + n, 9);
    assert!(staged.write_chunk(&bytes, limit).is_ok(), "chunk");
    let out = svc
        .ingest(who, parent, FILE_NAME, staged)
        .await
        .expect("ingest");
    out.attachment.expect("принят").id
}

fn media_doc(att: i64, text: &str) -> Value {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": text}]},
        {"type": "image", "attrs": {"attachmentId": att}}
    ]}})
}

/// Сообщение автора с файлом; возвращает (id сообщения, id вложения, хеш).
async fn send_with_file(w: &World, conv: i64, cid: &str, n: u32) -> (i64, i64, String) {
    let who = ident(w.author, Role::Employee);
    let a = put_file(w, &who, conv, n).await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_author,
        json!({ "conversationId": conv, "clientMsgId": cid, "doc": media_doc(a, SECRET).to_string() }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mid = r["message"]["id"].as_i64().unwrap();
    let hash = sql_string(
        w,
        "SELECT content_hash FROM attachments WHERE id = ?1",
        vec![a],
    )
    .await;
    (mid, a, hash)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_works_with_mode_off_and_erases_every_carrier() {
    timed!(async {
        let w = world().await;
        let (mid, _a, hash) = send_with_file(&w, w.conv, "p-0001", 31).await;
        assert!(w.ctx.chatmod.store.blob_exists(&hash), "файл до стирания");
        author_delete(&w, w.conv, mid).await;

        // D-09: режим выключен, стирание всё равно проходит и режим не включается.
        let before = log_count(&w).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (_, mode) = post(&w.ctx, "chatmod_mode_get", &w.ck_admin, json!({})).await;
        assert_eq!(mode["active"], json!(false), "{mode}");
        assert_eq!(log_count(&w).await, before + 1, "ровно одна запись журнала");
        assert!(log_rows(&w, "mode_on").await.is_empty());
        assert!(log_rows(&w, "mode_off").await.is_empty());

        // Носители: тело, версии, поиск, строки вложений, файл на диске.
        let m = vec![mid];
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
                m.clone()
            )
            .await,
            0
        );
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_messages_fts WHERE rowid = ?1",
                m.clone()
            )
            .await,
            0
        );
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1",
                m.clone()
            )
            .await,
            0
        );
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_messages WHERE id = ?1 AND purged_at_utc IS NOT NULL",
                m.clone()
            )
            .await,
            1,
            "строка остаётся надгробием"
        );
        let body = sql_string(
            &w,
            "SELECT body_json || body_text FROM im_messages WHERE id = ?1",
            m,
        )
        .await;
        assert!(!body.contains(SECRET), "текст остался: {body}");
        assert!(!w.ctx.chatmod.store.blob_exists(&hash), "файл не удалён");

        // Журнал: метаданные есть, текста и имени файла нет (D-08).
        let rows = log_rows(&w, "message_purge").await;
        assert_eq!(rows.len(), 1);
        let (conv, mode_id, via, detail) = &rows[0];
        assert_eq!(*conv, Some(w.conv));
        assert!(mode_id.is_none(), "стирание не привязано к режиму");
        assert_eq!(via, "browser");
        let d: Value = serde_json::from_str(detail).unwrap();
        assert!(d["msg_created_at"].as_i64().unwrap() > 0, "{d}");
        assert_eq!(d["msg_author_user_id"], json!(w.author), "{d}");
        assert!(
            !detail.contains(SECRET) && !detail.contains(FILE_NAME),
            "{detail}"
        );

        // Повтор по уже стёртому - отказ без новых записей.
        let (st, _) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert!(st.is_client_error(), "повтор: {st}");
        assert_eq!(log_rows(&w, "message_purge").await.len(), 1);
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_keeps_forwarded_copy_and_shared_blob() {
    timed!(async {
        let w = world().await;
        let dst = seed_room(&w.ctx, w.author, "Склад", &[w.peer]).await;
        let (mid, _a, hash) = send_with_file(&w, w.conv, "p-0002", 32).await;
        let (st, r) = post(
            &w.ctx,
            "im_forward",
            &w.ck_author,
            json!({ "sourceConversationId": w.conv, "messageId": mid,
                    "targets": [{ "conversationId": dst, "clientMsgId": "p-fw01" }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let copy_id = r["results"][0]["message"]["id"].as_i64().expect("копия");
        author_delete(&w, w.conv, mid).await;

        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // D-13: копия цела, общий blob на диске, строка вложения копии на месте.
        assert!(
            w.ctx.chatmod.store.blob_exists(&hash),
            "общий файл удалён вместе с оригиналом"
        );
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1",
                vec![copy_id]
            )
            .await,
            1
        );
        assert_eq!(
            sql_i64(&w, "SELECT COUNT(*) FROM im_messages WHERE id = ?1 AND deleted_at_utc IS NULL AND purged_at_utc IS NULL", vec![copy_id]).await,
            1,
            "копия не затронута"
        );

        // Последняя ссылка: стирание копии убирает и файл.
        author_delete(&w, dst, copy_id).await;
        let (st, r) = purge(&w, &w.ck_admin, dst, copy_id).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(
            !w.ctx.chatmod.store.blob_exists(&hash),
            "файл без ссылок остался на диске"
        );
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_reply_quote_of_purged_is_deleted_and_tombstone_not_in_history() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_author, w.conv, "p-0003", SECRET, None).await;
        let oid = orig["id"].as_i64().unwrap();
        let reply = send(&w, &w.ck_peer, w.conv, "p-0004", "согласна", Some(oid)).await;
        let rid = reply["id"].as_i64().unwrap();
        author_delete(&w, w.conv, oid).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, oid).await;
        assert_eq!(st, StatusCode::OK, "{r}");

        let msgs = history(&w, &w.ck_peer, w.conv).await;
        assert!(
            msgs.iter().all(|m| m["id"] != json!(oid)),
            "надгробие в истории"
        );
        let q = msgs.iter().find(|m| m["id"] == json!(rid)).expect("ответ");
        assert_eq!(q["replyTo"]["deleted"], json!(true), "{q}");
        assert!(q["replyTo"]["preview"].is_null(), "{q}");
        assert!(q["replyTo"]["authorFullName"].is_null(), "{q}");
        assert!(!q.to_string().contains(SECRET), "{q}");
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_rejects_live_message_foreign_conversation_and_non_admin() {
    timed!(async {
        let w = world().await;
        let other = seed_room(&w.ctx, w.author, "Склад", &[w.peer]).await;
        let m = send(&w, &w.ck_author, w.conv, "p-0005", "живое", None).await;
        let mid = m["id"].as_i64().unwrap();

        let (st, _) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert!(
            st.is_client_error() && st != StatusCode::FORBIDDEN,
            "живое: {st}"
        );
        author_delete(&w, w.conv, mid).await;
        // чужая беседа неотличима от несуществующей
        let (st, _) = purge(&w, &w.ck_admin, other, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        for ck in [&w.ck_author, &w.ck_peer] {
            let (st, _) = purge(&w, ck, w.conv, mid).await;
            assert_eq!(st, StatusCode::FORBIDDEN);
        }
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_messages WHERE id = ?1 AND purged_at_utc IS NULL",
                vec![mid]
            )
            .await,
            1,
            "отказы ничего не стёрли"
        );
        assert!(log_rows(&w, "message_purge").await.is_empty());
        w.ctx.shutdown.cancel();
    })
}
