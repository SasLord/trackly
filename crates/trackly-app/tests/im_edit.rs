//! Правка сообщения im_edit (Фаза 50-04, MOP-01, D-01, D-02, D-04, D-07, D-11).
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

async fn edit(w: &World, ck: &str, conv: i64, mid: i64, text: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_edit",
        ck,
        json!({ "conversationId": conv, "messageId": mid, "text": text }),
    )
    .await
}

async fn edit_doc(w: &World, mid: i64, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_edit",
        &w.ck_i,
        json!({ "conversationId": w.conv, "messageId": mid, "doc": doc }),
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
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, \
                 size_bytes, content_hash, uploaded_by_user_id, created_at_utc) \
                 VALUES ('im_draft', ?1, ?2, 'image/png', 10, 'h', ?3, 1700000000)",
                rusqlite::params![conv, name, user],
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_author_changes_text_and_snapshot_is_kept() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0001", "старый текст", None).await;
        let mid = m["id"].as_i64().unwrap();
        let rev0 = m["rev"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "новый текст").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["bodyText"], json!("новый текст"));
        assert!(r["editedAtUtc"].is_i64(), "{r}");
        assert!(r["rev"].as_i64().unwrap() > rev0, "{r}");
        let snaps = sql_count(
            &w,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1 \
             AND body_text = 'старый текст'",
            mid,
        )
        .await;
        assert_eq!(snaps, 1);
        // Участник видит текущий текст с пометкой правки.
        let seen = history(&w, &w.ck_p).await;
        let one = seen.iter().find(|x| x["id"] == json!(mid)).unwrap();
        assert_eq!(one["bodyText"], json!("новый текст"));
        assert!(one["editedAtUtc"].is_i64());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_foreign_message_is_forbidden() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0002", "чужое", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_p, w.conv, mid, "взлом").await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "{st} {r}"
        );
        let after = history(&w, &w.ck_i).await;
        let one = after.iter().find(|x| x["id"] == json!(mid)).unwrap();
        assert_eq!(one["bodyText"], json!("чужое"));
        assert!(one["editedAtUtc"].is_null());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_identical_edit_does_not_bump_rev() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0003", "без изменений", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "без изменений").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["rev"], m["rev"]);
        assert!(r["editedAtUtc"].is_null(), "{r}");
        let snaps = sql_count(
            &w,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
            mid,
        )
        .await;
        assert_eq!(snaps, 0);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_has_no_time_limit() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0004", "давнее", None).await;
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
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "поправлено через год").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["bodyText"], json!("поправлено через год"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_reply_quote_shows_new_text_and_sync_skips_reply_row() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "e-0005", "исходная мысль", None).await;
        let oid = orig["id"].as_i64().unwrap();
        let reply = send(&w, &w.ck_p, "e-0006", "согласен", Some(oid)).await;
        let rid = reply["id"].as_i64().unwrap();
        let cursor = reply["rev"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, oid, "уточнённая мысль").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let seen = history(&w, &w.ck_p).await;
        let quoted = seen.iter().find(|x| x["id"] == json!(rid)).unwrap();
        assert_eq!(quoted["replyTo"]["preview"], json!("уточнённая мысль"));
        // sync читателя: изменённый оригинал с новым rev, строки ответа нет.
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
            .any(|m| m["id"] == json!(oid) && m["bodyText"] == json!("уточнённая мысль")));
        assert!(!msgs.iter().any(|m| m["id"] == json!(rid)), "{s}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_updates_fts() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0007", "рыбалка завтра", None).await;
        let mid = m["id"].as_i64().unwrap();
        assert_eq!(fts_hits(&w, "рыбалка").await, 1);
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "охота завтра").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(fts_hits(&w, "охота").await, 1);
        assert_eq!(fts_hits(&w, "рыбалка").await, 0);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_read_only_conversation_is_rejected() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_p, "e-0008", "моё", None).await;
        let mid = m["id"].as_i64().unwrap();
        // Вышедший участник.
        w.ctx
            .im
            .leave(&ident(w.petrov, Role::Employee), w.conv)
            .await
            .unwrap();
        let (st, r) = edit(&w, &w.ck_p, w.conv, mid, "после выхода").await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
        // Архив у автора, оставшегося в беседе.
        let m2 = send(&w, &w.ck_i, "e-0009", "тоже моё", None).await;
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
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid2, "в архиве").await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_spoofed_conversation_id_is_rejected() {
    timed!(async {
        let w = world().await;
        let other = seed_room(&w.ctx, w.ivanov, "Другая", &[w.petrov]).await;
        let m = send(&w, &w.ck_i, "e-0010", "в общей", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, other, mid, "подмена").await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        let seen = history(&w, &w.ck_i).await;
        let one = seen.iter().find(|x| x["id"] == json!(mid)).unwrap();
        assert_eq!(one["bodyText"], json!("в общей"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_deleted_and_system_messages_are_not_editable() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0011", "будет удалено", None).await;
        let mid = m["id"].as_i64().unwrap();
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_messages SET deleted_at_utc = 1700000100 WHERE id = ?1",
                    [mid],
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "воскрешение").await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        let sys = sql_count(
            &w,
            "SELECT id FROM im_messages WHERE conversation_id = ?1 AND kind <> 'text' LIMIT 1",
            w.conv,
        )
        .await;
        let (st, r) = edit(&w, &w.ck_i, w.conv, sys, "системное").await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "{st} {r}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_swaps_attachments() {
    timed!(async {
        let w = world().await;
        let a1 = draft_file(&w, w.ivanov, "первый.png").await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({ "conversationId": w.conv, "clientMsgId": "e-0012", "doc": media_doc(&[a1]) }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let a2 = draft_file(&w, w.ivanov, "второй.png").await;
        let (st, r) = edit_doc(&w, mid, &media_doc(&[a2])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let atts = r["attachments"].as_array().unwrap();
        assert_eq!(atts.len(), 1, "{r}");
        assert_eq!(atts[0]["id"], json!(a2));
        let gone = sql_count(
            &w,
            "SELECT deleted_at_utc IS NOT NULL FROM attachments WHERE id = ?1",
            a1,
        )
        .await;
        assert_eq!(gone, 1);
        // Чужой черновик отклоняется целиком, правка не применяется.
        let foreign = draft_file(&w, w.petrov, "чужой.png").await;
        let (st, r) = edit_doc(&w, mid, &media_doc(&[foreign])).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        let kept = sql_count(
            &w,
            "SELECT COUNT(*) FROM attachments WHERE parent_kind='im_message' AND parent_id = ?1 \
             AND deleted_at_utc IS NULL",
            mid,
        )
        .await;
        assert_eq!(kept, 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_attachment_limit_is_ten() {
    timed!(async {
        let w = world().await;
        let first = draft_file(&w, w.ivanov, "ф0.png").await;
        let (_, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({ "conversationId": w.conv, "clientMsgId": "e-0013", "doc": media_doc(&[first]) }),
        )
        .await;
        let mid = r["message"]["id"].as_i64().unwrap();
        let mut ids = vec![first];
        for n in 1..11 {
            ids.push(draft_file(&w, w.ivanov, &format!("ф{n}.png")).await);
        }
        let (st, r) = edit_doc(&w, mid, &media_doc(&ids)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        let (st, r) = edit_doc(&w, mid, &media_doc(&ids[..10])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["attachments"].as_array().unwrap().len(), 10);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_empty_result_is_validation_error() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "e-0014", "не пустое", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, mid, "   ").await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        let empty = json!({"v": 1, "doc": {"type": "doc", "content": []}}).to_string();
        let (st, r) = edit_doc(&w, mid, &empty).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    })
}

/// S-CR-03, D-33: пересланную копию править нельзя (подпись «Переслано · автор: X»
/// не может стоять над чужим текстом); удалить её переславший может.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_edit_forwarded_copy_is_forbidden_but_delete_allowed() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_p, "e-0031", "текст Петрова", None).await;
        let oid = orig["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_forward",
            &w.ck_i,
            json!({ "sourceConversationId": w.conv, "messageId": oid,
                    "targets": [{ "conversationId": w.conv, "clientMsgId": "e-f031" }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let copy = &r["results"][0]["message"];
        assert!(copy["forwardedFrom"].is_object(), "{r}");
        let cid = copy["id"].as_i64().unwrap();
        let rev0 = copy["rev"].as_i64().unwrap();
        let (st, r) = edit(&w, &w.ck_i, w.conv, cid, "Всем срочно сдать пароли").await;
        assert_eq!(st, StatusCode::FORBIDDEN, "правка копии: {r}");
        let seen = history(&w, &w.ck_p).await;
        let one = seen.iter().find(|x| x["id"] == json!(cid)).unwrap();
        assert_eq!(one["bodyText"], json!("текст Петрова"));
        assert_eq!(one["rev"], json!(rev0));
        assert!(one["editedAtUtc"].is_null());
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": cid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "удаление копии разрешено: {r}");
        assert_eq!(r["deleted"], json!(true), "{r}");
    })
}
