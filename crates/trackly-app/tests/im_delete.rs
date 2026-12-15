//! Удаление сообщения im_delete (Фаза 50-06, MOP-02, D-05..D-11, D-30).
//! Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, seed_room, seed_user};

use axum::body::Body;
use axum::http::Request;
use tower::ServiceExt;

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ivanov: i64,
    petrov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sa_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sa_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        conv,
    }
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

async fn send(w: &World, ck: &str, cid: &str, text: &str, reply: Option<i64>) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "text": text, "replyToId": reply }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

async fn delete(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_delete",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn history(w: &World, ck: &str) -> Vec<Value> {
    let (st, r) = post(
        &w.ctx,
        "im_history",
        ck,
        json!({ "conversationId": w.conv, "limit": 200 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["messages"].as_array().cloned().unwrap_or_default()
}

async fn sql_count(w: &World, sql: &'static str, id: i64) -> i64 {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(sql, [id], |r| r.get(0))
                .map_err(map_rusqlite)
        })
        .await
        .expect("sql")
}

async fn fts_hits(w: &World, word: &'static str) -> i64 {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM im_messages_fts WHERE im_messages_fts MATCH ?1",
                [word],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("fts")
}

/// Файл в черновике беседы от имени пользователя; возвращает id вложения.
async fn draft_file(w: &World, user: i64, name: &str) -> i64 {
    let name = name.to_string();
    let conv = w.conv;
    let hash = format!("{:02x}", name.len() % 200).repeat(32);
    let path = w.ctx.attachments.store().blob_path(&hash).unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"file-bytes").unwrap();
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, \
                 size_bytes, content_hash, uploaded_by_user_id, created_at_utc) \
                 VALUES ('im_draft', ?1, ?2, 'image/png', 10, ?4, ?3, 1700000000)",
                rusqlite::params![conv, name, user, hash],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("draft file")
}

fn media_doc(ids: &[i64]) -> String {
    let nodes: Vec<Value> = ids
        .iter()
        .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
        .collect();
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
}

async fn file_status(w: &World, ck: &str, att: i64) -> StatusCode {
    im_support::http::app(&w.ctx)
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/attachments/{att}/file"))
                .header("cookie", ck)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

async fn find(msgs: &[Value], mid: i64) -> Value {
    msgs.iter()
        .find(|x| x["id"] == json!(mid))
        .cloned()
        .expect("message in history")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_author_wipes_message_without_time_limit() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "d-0001", "давнее сообщение", None).await;
        let mid = m["id"].as_i64().unwrap();
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_messages SET created_at_utc = created_at_utc - 86400 * 400 \
                     WHERE id = ?1",
                    [mid],
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["deleted"], json!(true));
        assert_eq!(r["bodyText"], json!(""));
        assert!(r["rev"].as_i64().unwrap() > m["rev"].as_i64().unwrap());
        let seen = find(&history(&w, &w.ck_p).await, mid).await;
        assert_eq!(seen["deleted"], json!(true));
        assert_eq!(seen["bodyText"], json!(""));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_foreign_message_is_forbidden() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "d-0002", "чужое", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = delete(&w, &w.ck_p, w.conv, mid).await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "{st} {r}"
        );
        let one = find(&history(&w, &w.ck_i).await, mid).await;
        assert_eq!(one["deleted"], json!(false));
        assert_eq!(one["bodyText"], json!("чужое"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_read_only_conversation_is_rejected() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_p, "d-0003", "моё", None).await;
        let mid = m["id"].as_i64().unwrap();
        w.ctx
            .im
            .leave(&ident(w.petrov, Role::Employee), w.conv)
            .await
            .unwrap();
        let (st, r) = delete(&w, &w.ck_p, w.conv, mid).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
        let m2 = send(&w, &w.ck_i, "d-0004", "тоже моё", None).await;
        let mid2 = m2["id"].as_i64().unwrap();
        let conv = w.conv;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_conversations SET archived_at_utc = 1700000100 WHERE id = ?1",
                    [conv],
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, mid2).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_is_idempotent_and_signals_once() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "d-0005", "один раз", None).await;
        let mid = m["id"].as_i64().unwrap();
        let mut rx = w.ctx.im_hub.subscribe(w.petrov);
        let _ = im_support::drain(&mut rx);
        let (st, first) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{first}");
        let (st, second) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{second}");
        assert_eq!(first["rev"], second["rev"]);
        let revs = sql_count(
            &w,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
            mid,
        )
        .await;
        assert_eq!(revs, 1);
        let sigs = im_support::drain(&mut rx);
        assert_eq!(sigs.len(), 1, "{sigs:?}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_wipes_row_fts_and_reactions_but_keeps_original_in_revisions() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "d-0006", "уникальноеслово здесь", None).await;
        let mid = m["id"].as_i64().unwrap();
        assert_eq!(fts_hits(&w, "уникальноеслово").await, 1);
        let petrov = w.petrov;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc) \
                     VALUES (?1, ?2, '👍', 1, 1700000000)",
                    rusqlite::params![mid, petrov],
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(fts_hits(&w, "уникальноеслово").await, 0);
        assert_eq!(
            sql_count(
                &w,
                "SELECT COUNT(*) FROM im_reactions WHERE message_id = ?1",
                mid
            )
            .await,
            0
        );
        assert_eq!(
            sql_count(
                &w,
                "SELECT COUNT(*) FROM im_messages WHERE id = ?1 AND body_text = '' \
                 AND body_json = '{\"v\":1,\"doc\":{\"type\":\"doc\",\"content\":[]}}' \
                 AND deleted_at_utc IS NOT NULL",
                mid
            )
            .await,
            1
        );
        assert_eq!(
            sql_count(
                &w,
                "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1 \
                 AND body_text = 'уникальноеслово здесь'",
                mid
            )
            .await,
            1
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_clears_pin_of_deleted_message_only() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "d-0007", "закреплённое", None).await;
        let mid = m["id"].as_i64().unwrap();
        let other = send(&w, &w.ck_i, "d-0008", "другое", None).await;
        let oid = other["id"].as_i64().unwrap();
        let (conv, ivanov) = (w.conv, w.ivanov);
        let pin = move |id: i64| {
            move |conn: &mut rusqlite::Connection| {
                conn.execute(
                    "UPDATE im_conversations SET pinned_message_id = ?2, pinned_by_user_id = ?3, \
                     pinned_at_utc = 1700000000 WHERE id = ?1",
                    rusqlite::params![conv, id, ivanov],
                )
                .map_err(map_rusqlite)
            }
        };
        w.ctx.writer.execute(pin(oid)).await.unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let still = sql_count(
            &w,
            "SELECT COUNT(*) FROM im_conversations WHERE id = ?1 AND pinned_message_id IS NOT NULL",
            conv,
        )
        .await;
        assert_eq!(still, 1, "закреп другого сообщения не снимается");
        w.ctx.writer.execute(pin(mid)).await.unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, oid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Закреплено было `mid`, оно уже удалено; удаление `oid` его не трогает.
        let (st, r) = {
            let m3 = send(&w, &w.ck_i, "d-0009", "ещё", None).await;
            let id3 = m3["id"].as_i64().unwrap();
            w.ctx.writer.execute(pin(id3)).await.unwrap();
            delete(&w, &w.ck_i, w.conv, id3).await
        };
        assert_eq!(st, StatusCode::OK, "{r}");
        let cleared = sql_count(
            &w,
            "SELECT COUNT(*) FROM im_conversations WHERE id = ?1 AND pinned_message_id IS NULL \
             AND pinned_by_user_id IS NULL AND pinned_at_utc IS NULL",
            conv,
        )
        .await;
        assert_eq!(cleared, 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_keeps_attachment_rows_but_file_is_not_served() {
    timed!(async {
        let w = world().await;
        let a1 = draft_file(&w, w.ivanov, "секрет.png").await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({ "conversationId": w.conv, "clientMsgId": "d-0010", "doc": media_doc(&[a1]) }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        assert_eq!(file_status(&w, &w.ck_p, a1).await, StatusCode::OK);
        let (st, r) = delete(&w, &w.ck_i, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["attachments"].as_array().unwrap().len(), 0, "{r}");
        for ck in [&w.ck_i, &w.ck_p] {
            assert_eq!(file_status(&w, ck, a1).await, StatusCode::FORBIDDEN);
        }
        let kept = sql_count(
            &w,
            "SELECT COUNT(*) FROM attachments WHERE id = ?1 AND deleted_at_utc IS NULL",
            a1,
        )
        .await;
        assert_eq!(kept, 1, "строка вложения остаётся на сервере (D-08)");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_reply_quote_becomes_deleted_and_sync_skips_reply_row() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "d-0011", "исходная мысль", None).await;
        let oid = orig["id"].as_i64().unwrap();
        let reply = send(&w, &w.ck_p, "d-0012", "согласен", Some(oid)).await;
        let rid = reply["id"].as_i64().unwrap();
        let cursor = reply["rev"].as_i64().unwrap();
        let (st, r) = delete(&w, &w.ck_i, w.conv, oid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let quoted = find(&history(&w, &w.ck_p).await, rid).await;
        assert_eq!(quoted["replyTo"]["deleted"], json!(true), "{quoted}");
        assert!(quoted["replyTo"]["preview"].is_null(), "{quoted}");
        let (st, s) = post(
            &w.ctx,
            "im_sync",
            &w.ck_p,
            json!({ "cursors": [{ "conversationId": w.conv, "rev": cursor }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{s}");
        let msgs: Vec<&Value> = s["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c["messages"].as_array().unwrap().iter())
            .collect();
        assert!(msgs
            .iter()
            .any(|m| m["id"] == json!(oid) && m["deleted"] == json!(true)));
        assert!(!msgs.iter().any(|m| m["id"] == json!(rid)), "{s}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_spoofed_conversation_id_is_rejected() {
    timed!(async {
        let w = world().await;
        let other = seed_room(&w.ctx, w.ivanov, "Другая", &[w.petrov]).await;
        let m = send(&w, &w.ck_i, "d-0013", "в общей", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = delete(&w, &w.ck_i, other, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        let one = find(&history(&w, &w.ck_i).await, mid).await;
        assert_eq!(one["deleted"], json!(false));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_system_message_is_not_deletable() {
    timed!(async {
        let w = world().await;
        let sys = sql_count(
            &w,
            "SELECT id FROM im_messages WHERE conversation_id = ?1 AND kind <> 'text' LIMIT 1",
            w.conv,
        )
        .await;
        let (st, r) = delete(&w, &w.ck_i, w.conv, sys).await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "{st} {r}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_delete_left_member_still_sees_text_attachment_and_quote_as_of_leaving() {
    timed!(async {
        let w = world().await;
        let sidorov = seed_user(&w.ctx, "sa_sidorov", "Сидоров С.С.", "employee").await;
        w.ctx
            .im
            .members_add(&ident(w.ivanov, Role::Employee), w.conv, &[sidorov])
            .await
            .expect("add member");
        let ck_s = cookie(&w.ctx, sidorov, Role::Employee).await;
        let a1 = draft_file(&w, w.ivanov, "до-выхода.png").await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({
                "conversationId": w.conv, "clientMsgId": "d-0014",
                "doc": json!({"v": 1, "doc": {"type": "doc", "content": [
                    {"type": "paragraph", "content": [{"type": "text", "text": "текст на момент выхода"}]},
                    {"type": "image", "attrs": {"attachmentId": a1}}
                ]}}).to_string()
            }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let oid = r["message"]["id"].as_i64().unwrap();
        let reply = send(&w, &w.ck_p, "d-0015", "ответ", Some(oid)).await;
        let rid = reply["id"].as_i64().unwrap();
        w.ctx
            .im
            .leave(&ident(sidorov, Role::Employee), w.conv)
            .await
            .expect("leave");
        let (st, r) = delete(&w, &w.ck_i, w.conv, oid).await;
        assert_eq!(st, StatusCode::OK, "{r}");

        // Вышедший: снимок на left_seq.
        let left = history(&w, &ck_s).await;
        let o = find(&left, oid).await;
        assert_eq!(o["deleted"], json!(false), "{o}");
        assert!(o["bodyText"]
            .as_str()
            .unwrap()
            .contains("текст на момент выхода"));
        assert_eq!(o["attachments"].as_array().unwrap().len(), 1, "{o}");
        assert_eq!(file_status(&w, &ck_s, a1).await, StatusCode::OK);
        let q = find(&left, rid).await;
        assert_eq!(q["replyTo"]["available"], json!(true), "{q}");
        assert_eq!(q["replyTo"]["deleted"], json!(false), "{q}");
        assert!(q["replyTo"]["preview"]
            .as_str()
            .unwrap()
            .contains("текст на момент выхода"));

        // Текущий участник: надгробие, файл не выдаётся.
        let cur = history(&w, &w.ck_p).await;
        assert_eq!(find(&cur, oid).await["deleted"], json!(true));
        assert_eq!(find(&cur, rid).await["replyTo"]["deleted"], json!(true));
        assert_eq!(file_status(&w, &w.ck_p, a1).await, StatusCode::FORBIDDEN);
    })
}
