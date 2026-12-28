//! Вложения в отправке (Фаза 49-04): WR-03 (привязка id внутри писателя), перенос
//! файлов черновика в сообщение (D-03), лимит 10 (D-02), уборка при выходе (D-04).
//! Имена вымышленные.

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::attachments_protocol::open_for_read_or_moderation;
use trackly_app::context::AppCtx;
use trackly_app::services::attachment_service::{ParentRef, ReadKind};
use trackly_app::services::im_moderation_service::{ModKey, Touch};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
use chat_support::seed_request;
use im_support::http::post;
use im_support::{
    build_ctx, cookie, create_announcement_conversation, create_request_conversation, ident,
    seed_room, seed_user,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ivanov: i64,
    petrov: i64,
    ck_i: String,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sa_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sa_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        conv,
    }
}

/// Загрузка файла в черновик беседы; возвращает id вложения.
async fn put_file(ctx: &AppCtx, who: &Identity, conv: i64, n: u32) -> i64 {
    let svc = &ctx.attachments;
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
        .ingest(who, parent, "фото.png", staged)
        .await
        .expect("ingest");
    out.attachment.expect("принят").id
}

fn media_doc(ids: &[i64]) -> String {
    let nodes: Vec<Value> = ids
        .iter()
        .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
        .collect();
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
}

async fn send_doc(w: &World, ck: &str, conv: i64, cid: &str, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "doc": doc }),
    )
    .await
}

/// (parent_kind, parent_id, deleted?) вложения.
async fn state(ctx: &AppCtx, id: i64) -> (String, i64, bool) {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT parent_kind, parent_id, deleted_at_utc IS NOT NULL \
                 FROM attachments WHERE id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("state")
}

async fn message_count(ctx: &AppCtx, conv: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 AND kind = 'text'",
                [conv],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("count")
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_moves_draft_file_into_message_and_clears_draft() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 1).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0001", &media_doc(&[aid])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().expect("id сообщения");
        let (kind, parent, deleted) = state(&w.ctx, aid).await;
        assert_eq!(kind, "im_message");
        assert_eq!(parent, mid);
        assert!(!deleted);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_draft_file_is_rejected_and_untouched() {
    timed!(async {
        let w = world().await;
        let petrov = ident(w.petrov, Role::Employee);
        let foreign = put_file(&w.ctx, &petrov, w.conv, 2).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0002", &media_doc(&[foreign])).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert_eq!(message_count(&w.ctx, w.conv).await, 0, "откат сообщения");
        let (kind, parent, _) = state(&w.ctx, foreign).await;
        assert_eq!((kind.as_str(), parent), ("im_draft", w.conv));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_from_other_conversation_is_rejected() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let other = seed_room(&w.ctx, w.ivanov, "Вторая", &[w.petrov]).await;
        let aid = put_file(&w.ctx, &who, other, 3).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0003", &media_doc(&[aid])).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert_eq!(message_count(&w.ctx, w.conv).await, 0);
        assert_eq!(state(&w.ctx, aid).await.0, "im_draft");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn missing_and_deleted_ids_are_rejected() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let (st, _) = send_doc(&w, &w.ck_i, w.conv, "m-0004", &media_doc(&[987_654])).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        let aid = put_file(&w.ctx, &who, w.conv, 4).await;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE attachments SET deleted_at_utc = 1700000100 WHERE id = ?1",
                    [aid],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("delete");
        let (st, _) = send_doc(&w, &w.ck_i, w.conv, "m-0005", &media_doc(&[aid])).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        assert_eq!(message_count(&w.ctx, w.conv).await, 0);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repeated_image_of_same_file_is_accepted_and_claimed_once() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 5).await;
        let doc = media_doc(&[aid, aid, aid]);
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0006", &doc).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().expect("id сообщения");
        let (kind, parent, deleted) = state(&w.ctx, aid).await;
        assert_eq!((kind.as_str(), parent, deleted), ("im_message", mid, false));
        assert_eq!(
            r["message"]["attachments"].as_array().map(Vec::len),
            Some(1),
            "одно вложение: {r}"
        );
        // Тело сохраняет все три узла image.
        let msg = r["message"].to_string();
        assert_eq!(msg.matches("attachmentId").count(), 3, "{msg}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repeated_foreign_file_is_still_rejected() {
    timed!(async {
        let w = world().await;
        let petrov = ident(w.petrov, Role::Employee);
        let foreign = put_file(&w.ctx, &petrov, w.conv, 21).await;
        let doc = media_doc(&[foreign, foreign]);
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0021", &doc).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert_eq!(message_count(&w.ctx, w.conv).await, 0);
        let (kind, parent, _) = state(&w.ctx, foreign).await;
        assert_eq!((kind.as_str(), parent), ("im_draft", w.conv));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unique_limit_counts_files_not_nodes() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let mut ids = Vec::new();
        for n in 0..10 {
            ids.push(put_file(&w.ctx, &who, w.conv, 30 + n).await);
        }
        let doubled: Vec<i64> = ids.iter().flat_map(|i| [*i, *i]).collect();
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0022", &media_doc(&doubled)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        for id in ids {
            assert_eq!(state(&w.ctx, id).await.0, "im_message");
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn media_nodes_over_cap_rejected() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 50).await;
        let over = vec![aid; 51];
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0023", &media_doc(&over)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert_eq!(message_count(&w.ctx, w.conv).await, 0);
        assert_eq!(state(&w.ctx, aid).await.0, "im_draft");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn replay_keeps_message_and_moved_id_cannot_be_reused() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 6).await;
        let doc = media_doc(&[aid]);
        let (st, r1) = send_doc(&w, &w.ck_i, w.conv, "m-0007", &doc).await;
        assert_eq!(st, StatusCode::OK, "{r1}");
        let (st, r2) = send_doc(&w, &w.ck_i, w.conv, "m-0007", &doc).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        assert_eq!(r2["replay"], json!(true));
        assert_eq!(r2["message"]["id"], r1["message"]["id"]);
        assert_eq!(message_count(&w.ctx, w.conv).await, 1);
        // Тот же файл уже перенесён: новая отправка с другим clientMsgId отклоняется.
        let (st, _) = send_doc(&w, &w.ck_i, w.conv, "m-0008", &doc).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        assert_eq!(message_count(&w.ctx, w.conv).await, 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_media_pass_eleven_fail() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let mut ids = Vec::new();
        for n in 0..10 {
            ids.push(put_file(&w.ctx, &who, w.conv, 10 + n).await);
        }
        let mut eleven = ids.clone();
        eleven.push(ids[0] + 100_000);
        let (st, _) = send_doc(&w, &w.ck_i, w.conv, "m-0009", &media_doc(&eleven)).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "11 медиа");
        assert_eq!(message_count(&w.ctx, w.conv).await, 0);
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0010", &media_doc(&ids)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        for id in ids {
            assert_eq!(state(&w.ctx, id).await.0, "im_message");
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn leaving_room_discards_only_own_draft_files() {
    timed!(async {
        let w = world().await;
        let ck_p = cookie(&w.ctx, w.petrov, Role::Employee).await;
        let own = put_file(&w.ctx, &ident(w.petrov, Role::Employee), w.conv, 30).await;
        let other = put_file(&w.ctx, &ident(w.ivanov, Role::Employee), w.conv, 31).await;
        let (st, r) = post(
            &w.ctx,
            "im_leave",
            &ck_p,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let left: i64 = w
            .ctx
            .readers
            .acquire()
            .query_row(
                "SELECT COUNT(*) FROM attachments WHERE id = ?1",
                [own],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(left, 0, "файлы вышедшего убраны совсем (55.4)");
        assert!(!state(&w.ctx, other).await.2, "чужие файлы нетронуты");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn empty_doc_draft_keeps_draft_files() {
    timed!(async {
        let w = world().await;
        let aid = put_file(&w.ctx, &ident(w.ivanov, Role::Employee), w.conv, 40).await;
        let blank = json!({"v": 1, "doc": {"type": "doc", "content": [
            {"type": "paragraph", "content": [{"type": "text", "text": " "}]}
        ]}})
        .to_string();
        let (st, r) = post(
            &w.ctx,
            "im_draft_put",
            &w.ck_i,
            json!({ "conversationId": w.conv, "body": blank, "format": "doc" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(!state(&w.ctx, aid).await.2, "файл черновика жив (D-04)");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn history_and_send_outcome_carry_attachment_metadata() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 6).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0007", &media_doc(&[aid])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let sent = &r["message"]["attachments"][0];
        assert_eq!(sent["id"], json!(aid), "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let ck_p = cookie(&w.ctx, w.petrov, Role::Employee).await;
        let (st, h) = post(
            &w.ctx,
            "im_history",
            &ck_p,
            json!({ "conversationId": w.conv, "limit": 50 }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{h}");
        let m = h["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == json!(mid))
            .expect("сообщение");
        let a = &m["attachments"][0];
        assert_eq!(a["id"], json!(aid));
        assert_eq!(a["name"], json!("фото.png"));
        assert_eq!(a["mime"], json!("image/png"));
        assert!(a["size"].as_i64().unwrap() > 0);
        assert_eq!(a["hasThumb"], json!(true));
        // sync несёт то же.
        let (st, s) = post(
            &w.ctx,
            "im_sync",
            &ck_p,
            json!({ "cursors": [{ "conversationId": w.conv, "rev": 0 }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{s}");
        assert!(s.to_string().contains("\"attachments\":[{"), "{s}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reader_outside_window_gets_neither_message_nor_attachments() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let aid = put_file(&w.ctx, &who, w.conv, 7).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0008", &media_doc(&[aid])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let from = r["message"]["seq"].as_i64().unwrap() + 1;
        let (conv, p) = (w.conv, w.petrov);
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_members SET visible_from_seq = ?3 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    rusqlite::params![conv, p, from],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("window");
        let ck_p = cookie(&w.ctx, w.petrov, Role::Employee).await;
        let (st, h) = post(
            &w.ctx,
            "im_history",
            &ck_p,
            json!({ "conversationId": w.conv, "limit": 50 }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{h}");
        assert!(!h.to_string().contains("фото.png"), "утечка: {h}");
        assert!(h["messages"].as_array().unwrap().is_empty(), "{h}");
    })
}

/// D-08/D-30: файл удалённого сообщения недоступен участникам, а вышедший до
/// удаления получает его; удалённое до выхода недоступно и вышедшему.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_message_file_is_denied_but_left_reader_keeps_it() {
    use trackly_app::services::attachment_service::Intent;
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let petrov = ident(w.petrov, Role::Employee);
        let a1 = put_file(&w.ctx, &who, w.conv, 11).await;
        let (_, r1) = send_doc(&w, &w.ck_i, w.conv, "m-0011", &media_doc(&[a1])).await;
        let m1 = r1["message"]["id"].as_i64().unwrap();
        let a2 = put_file(&w.ctx, &who, w.conv, 12).await;
        let (_, r2) = send_doc(&w, &w.ck_i, w.conv, "m-0012", &media_doc(&[a2])).await;
        let m2 = r2["message"]["id"].as_i64().unwrap();
        let read = |id: i64| ParentRef {
            kind: ParentKind::ImMessage,
            id,
        };
        // Пока живо: автор и участник читают.
        for u in [&who, &petrov] {
            w.ctx
                .attachments
                .authorize(read(m1), u, Intent::Read)
                .await
                .expect("живое доступно");
        }
        // Второе сообщение удаляется до выхода Петрова, затем он выходит, затем удаляется первое.
        let (conv, p) = (w.conv, w.petrov);
        // До выхода: удаление не выше left_seq (rev остаётся в окне, снимок не нужен).
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_messages SET deleted_at_utc = 1700000040 WHERE id = ?1",
                    [m2],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("delete before leave");
        w.ctx
            .writer
            .execute(move |conn| {
                let last: i64 = conn
                    .query_row(
                        "SELECT last_seq FROM im_conversations WHERE id = ?1",
                        [conv],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                conn.execute(
                    "UPDATE im_members SET left_at_utc = 1700000060, left_seq = ?3 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    rusqlite::params![conv, p, last],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("leave");
        // После выхода: снимок прежнего состояния и подъём rev выше left_seq.
        w.ctx
            .writer
            .execute(move |conn| {
                use trackly_infra::repos::im_sqlite::SqliteImRepository;
                SqliteImRepository.snapshot_message_revision_on(conn, m1, 1_700_000_070)?;
                conn.execute(
                    "UPDATE im_messages SET deleted_at_utc = 1700000100, rev = 1000 + id \
                     WHERE id = ?1",
                    [m1],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("delete after leave");
        // Текущему участнику (автору) файл удалённого недоступен.
        for m in [m1, m2] {
            let e = w
                .ctx
                .attachments
                .authorize(read(m), &who, Intent::Read)
                .await;
            assert!(e.is_err(), "удалённое недоступно участнику: {m}");
        }
        // Вышедший: удалённое после выхода (m1) доступно, удалённое до выхода (m2) - нет.
        w.ctx
            .attachments
            .authorize(read(m1), &petrov, Intent::Read)
            .await
            .expect("D-30: удаление после выхода не видно");
        assert!(w
            .ctx
            .attachments
            .authorize(read(m2), &petrov, Intent::Read)
            .await
            .is_err());
        // Строка вложения остаётся на сервере.
        assert!(!state(&w.ctx, a1).await.2, "строка вложения жива");
    })
}

/// Первый объект сообщения с `id == mid` в произвольном JSON-ответе.
fn find_msg(v: &Value, mid: i64) -> Option<Value> {
    match v {
        Value::Object(o) => {
            if o.get("id") == Some(&json!(mid)) && o.contains_key("attachments") {
                return Some(v.clone());
            }
            o.values().find_map(|x| find_msg(x, mid))
        }
        Value::Array(a) => a.iter().find_map(|x| find_msg(x, mid)),
        _ => None,
    }
}

/// Id вложений сообщения `mid` в ответе `im_history` для владельца куки.
async fn history_att_ids(ctx: &AppCtx, ck: &str, conv: i64, mid: i64) -> Vec<i64> {
    let (st, h) = post(
        ctx,
        "im_history",
        ck,
        json!({ "conversationId": conv, "limit": 50 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{h}");
    let m = h["messages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == json!(mid))
        .cloned()
        .expect("сообщение в истории");
    m["attachments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| a["id"].as_i64().unwrap())
        .collect()
}

/// S-CR-01 (D-10/D-30): правка после выхода участника меняет файлы сообщения. Вышедший
/// видит набор файлов на момент выхода: добавленного правкой нет ни в DTO, ни в списке,
/// ни по прямому адресу; убранный правкой ему по-прежнему виден и выдаётся.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_member_sees_files_as_of_leaving_after_edit() {
    use trackly_app::services::attachment_service::ReadKind;
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let petrov = ident(w.petrov, Role::Employee);
        let ck_p = cookie(&w.ctx, w.petrov, Role::Employee).await;
        let old = put_file(&w.ctx, &who, w.conv, 41).await;
        let (st, r) = send_doc(&w, &w.ck_i, w.conv, "m-0041", &media_doc(&[old])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_leave",
            &ck_p,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Правка после выхода: старый файл убран, новый добавлен.
        let new = put_file(&w.ctx, &who, w.conv, 42).await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid, "doc": media_doc(&[new]) }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Текущий участник видит новую версию.
        assert_eq!(
            history_att_ids(&w.ctx, &w.ck_i, w.conv, mid).await,
            vec![new]
        );
        // Вышедший: лента (history и sync) - только файл на момент выхода.
        assert_eq!(
            history_att_ids(&w.ctx, &ck_p, w.conv, mid).await,
            vec![old],
            "утечка нового файла или потеря старого в ленте вышедшего"
        );
        let (st, s) = post(
            &w.ctx,
            "im_sync",
            &ck_p,
            json!({ "cursors": [{ "conversationId": w.conv, "rev": 0 }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{s}");
        let synced: Vec<i64> = find_msg(&s, mid).expect("сообщение в sync")["attachments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["id"].as_i64().unwrap())
            .collect();
        assert!(!synced.contains(&new), "sync отдал новый файл: {s}");
        assert!(synced.contains(&old), "sync потерял старый файл: {s}");
        // Список вложений сообщения.
        let parent = ParentRef {
            kind: ParentKind::ImMessage,
            id: mid,
        };
        let list = w
            .ctx
            .attachments
            .list(parent, &petrov)
            .await
            .expect("список");
        let ids: Vec<i64> = list.items.iter().map(|a| a.id).collect();
        assert_eq!(ids, vec![old], "список вложений вышедшего");
        assert!(list.deleted.is_empty());
        // Прямой адрес.
        assert!(
            w.ctx
                .attachments
                .open_for_read(new, &petrov, ReadKind::File)
                .await
                .is_err(),
            "файл, добавленный после выхода, выдан вышедшему"
        );
        w.ctx
            .attachments
            .open_for_read(old, &petrov, ReadKind::File)
            .await
            .expect("файл из замороженной ленты выдаётся (D-30)");
        // Текущему участнику убранный правкой файл не выдаётся, новый - выдаётся.
        assert!(w
            .ctx
            .attachments
            .open_for_read(old, &who, ReadKind::File)
            .await
            .is_err());
        w.ctx
            .attachments
            .open_for_read(new, &who, ReadKind::File)
            .await
            .expect("новый файл участнику");
    })
}

// ---------------------------------------------------------------------------
// Фаза 55-07: вложения бесед заявки и объявления (D-04, D-07).
// ---------------------------------------------------------------------------

const MISSING: i64 = 987_654;

struct KindWorld {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    admin: i64,
    manager: i64,
    author: i64,
    outsider: i64,
    request: i64,
    conv: i64,
    message: i64,
    /// Файл черновика автора и файл сообщения беседы заявки.
    draft_att: i64,
    msg_att: i64,
    room: i64,
}

async fn kind_world() -> KindWorld {
    let (ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "ka_admin", "Иванов И.И.", "admin").await;
    let manager = seed_user(&ctx, "ka_manager", "Петров П.П.", "manager").await;
    let author = seed_user(&ctx, "ka_author", "Сидоров С.С.", "employee").await;
    let outsider = seed_user(&ctx, "ka_out", "Белов Б.Б.", "employee").await;
    let request = seed_request(&ctx, author, "repair", "open").await;
    let conv = create_request_conversation(&ctx, request, author).await;
    let who = ident(author, Role::Employee);
    let msg_att = put_file(&ctx, &who, conv, 60).await;
    let ck = cookie(&ctx, author, Role::Employee).await;
    let (st, r) = post(
        &ctx,
        "im_send",
        &ck,
        json!({ "conversationId": conv, "clientMsgId": "k-0001", "doc": media_doc(&[msg_att]) }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let message = r["message"]["id"].as_i64().expect("id сообщения");
    let draft_att = put_file(&ctx, &who, conv, 61).await;
    let room = seed_room(&ctx, author, "Общая", &[manager]).await;
    KindWorld {
        ctx,
        _dir: dir,
        admin,
        manager,
        author,
        outsider,
        request,
        conv,
        message,
        draft_att,
        msg_att,
        room,
    }
}

/// Строка участника, которой у беседы без членства быть не должно: доступ она не даёт.
async fn stray_member(ctx: &AppCtx, conv: i64, user: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, \
                 visible_from_seq) VALUES (?1, ?2, 'member', 1700000000, 0)",
                [conv, user],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("stray member");
}

async fn http(ctx: &AppCtx, req: Request<Body>) -> (StatusCode, Value) {
    let res = im_support::http::app(ctx).oneshot(req).await.expect("http");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn get_file(ctx: &AppCtx, ck: &str, att: i64, tail: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .uri(format!("/api/v1/attachments/{att}/{tail}"))
        .header("cookie", ck)
        .body(Body::empty())
        .expect("request");
    http(ctx, req).await
}

async fn upload_http(ctx: &AppCtx, ck: &str, conv: i64) -> (StatusCode, Value) {
    let mut body = b"--B\r\nContent-Disposition: form-data; name=\"file\"; \
                     filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n"
        .to_vec();
    body.extend(attachments_support::png_sized(20, 9));
    body.extend_from_slice(b"\r\n--B--\r\n");
    let req = Request::builder()
        .method("POST")
        .uri(format!(
            "/api/v1/attachments_upload?parent_kind=im_draft&parent_id={conv}"
        ))
        .header("content-type", "multipart/form-data; boundary=B")
        .header("cookie", ck)
        .body(Body::from(body))
        .expect("request");
    http(ctx, req).await
}

/// Все пути вложений по id вложения, беседы и сообщения: (имя, статус, тело).
async fn attachment_answers(
    ctx: &AppCtx,
    ck: &str,
    atts: [i64; 2],
    conv: i64,
    message: i64,
) -> Vec<(String, StatusCode, String)> {
    let mut out = Vec::new();
    let mut push = |name: String, id: i64, (st, body): (StatusCode, Value)| {
        out.push((name, st, body.to_string().replace(&id.to_string(), "ID")));
    };
    for (i, att) in atts.into_iter().enumerate() {
        for tail in ["file", "thumb"] {
            let r = get_file(ctx, ck, att, tail).await;
            push(format!("{tail}[{i}]"), att, r);
        }
        for cmd in [
            "attachments_delete",
            "attachments_restore",
            "attachments_purge",
        ] {
            let r = post(ctx, cmd, ck, json!({ "id": att })).await;
            push(format!("{cmd}[{i}]"), att, r);
        }
    }
    for (cmd, kind, id) in [
        ("attachments_list", "im_draft", conv),
        ("attachments_history", "im_draft", conv),
        ("attachments_list", "im_message", message),
        ("attachments_history", "im_message", message),
    ] {
        let r = post(ctx, cmd, ck, json!({ "parentKind": kind, "parentId": id })).await;
        push(format!("{cmd}:{kind}"), id, r);
    }
    push("upload".to_string(), conv, upload_http(ctx, ck, conv).await);
    out
}

async fn assert_all_missing(
    ctx: &AppCtx,
    ck: &str,
    atts: [i64; 2],
    conv: i64,
    message: i64,
    who: &str,
) {
    let real = attachment_answers(ctx, ck, atts, conv, message).await;
    let missing = attachment_answers(ctx, ck, [MISSING, MISSING + 1], MISSING, MISSING).await;
    for ((name, st, body), (_, mst, mbody)) in real.into_iter().zip(missing) {
        assert_eq!(st, StatusCode::NOT_FOUND, "{who} {name}: {body}");
        assert_eq!((st, body), (mst, mbody), "{who} {name}");
    }
}

async fn protocol(ctx: &AppCtx, who: &Identity, att: i64) -> Result<(), AppError> {
    open_for_read_or_moderation(ctx, who, ModKey::Desktop, att, ReadKind::File)
        .await
        .map(|_| ())
}

fn assert_no_attachment(res: Result<(), AppError>, att: i64) {
    match res {
        Err(AppError::NotFound { entity, id }) => assert_eq!((entity, id), ("attachment", att)),
        other => panic!("ожидался NotFound attachment, получено {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_attachments_equal_missing_for_outsider() {
    timed!(async {
        let w = kind_world().await;
        stray_member(&w.ctx, w.conv, w.outsider).await;
        let ck = cookie(&w.ctx, w.outsider, Role::Employee).await;
        let atts = [w.draft_att, w.msg_att];
        assert_all_missing(&w.ctx, &ck, atts, w.conv, w.message, "посторонний").await;
        for att in atts {
            let who = ident(w.outsider, Role::Employee);
            assert_no_attachment(protocol(&w.ctx, &who, att).await, att);
        }
        assert!(
            !state(&w.ctx, w.msg_att).await.2,
            "посторонний ничего не удалил"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_attachments_follow_request_access_and_status() {
    timed!(async {
        let w = kind_world().await;
        let ck = cookie(&w.ctx, w.author, Role::Employee).await;
        let ck_m = cookie(&w.ctx, w.manager, Role::Manager).await;
        let draft = json!({ "parentKind": "im_draft", "parentId": w.conv });
        let message = json!({ "parentKind": "im_message", "parentId": w.message });

        let (st, r) = upload_http(&w.ctx, &ck, w.conv).await;
        assert_eq!(st, StatusCode::OK, "открытая заявка: {r}");
        let (st, r) = post(&w.ctx, "attachments_list", &ck, draft.clone()).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        for c in [&ck, &ck_m] {
            let (st, r) = post(&w.ctx, "attachments_list", c, message.clone()).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert_eq!(
                get_file(&w.ctx, c, w.msg_att, "file").await.0,
                StatusCode::OK
            );
        }
        for cmd in ["attachments_restore", "attachments_purge"] {
            for att in [w.draft_att, w.msg_att] {
                let (st, r) = post(&w.ctx, cmd, &ck, json!({ "id": att })).await;
                assert_eq!(st, StatusCode::FORBIDDEN, "{cmd}: {r}");
            }
        }

        let request = w.request;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE requests SET status = 'completed' WHERE id = ?1",
                    [request],
                )
                .map_err(map_rusqlite)
            })
            .await
            .expect("close");
        let (st, r) = upload_http(&w.ctx, &ck, w.conv).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "закрытая заявка: {r}");
        let (st, r) = post(&w.ctx, "attachments_list", &ck, draft).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
        assert_eq!(
            get_file(&w.ctx, &ck, w.msg_att, "file").await.0,
            StatusCode::OK,
            "файл сообщения читается и после закрытия"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn announcement_attachments_are_closed_to_everyone() {
    timed!(async {
        let w = kind_world().await;
        let ann = create_announcement_conversation(&w.ctx, w.author).await;
        let (conv, message, draft_att, msg_att) = (w.conv, w.message, w.draft_att, w.msg_att);
        // Беседа с файлами становится объявлением: сервисного пути записи в него нет.
        w.ctx
            .writer
            .execute(move |c| {
                c.execute(
                    "UPDATE im_messages SET conversation_id = ?1, seq = 1000 WHERE id = ?2",
                    [ann, message],
                )
                .map_err(map_rusqlite)?;
                c.execute(
                    "UPDATE attachments SET parent_id = ?1 WHERE id = ?2 AND parent_id = ?3",
                    [ann, draft_att, conv],
                )
                .map_err(map_rusqlite)
            })
            .await
            .expect("move");
        let atts = [draft_att, msg_att];
        for (user, role, who) in [
            (w.admin, Role::Admin, "Администратор"),
            (w.manager, Role::Manager, "Менеджер"),
            (w.author, Role::Employee, "автор"),
        ] {
            stray_member(&w.ctx, ann, user).await;
            let ck = cookie(&w.ctx, user, role).await;
            assert_all_missing(&w.ctx, &ck, atts, ann, message, who).await;
        }
        let admin = ident(w.admin, Role::Admin);
        w.ctx
            .chatmod
            .mode_enable(&admin, ModKey::Desktop)
            .await
            .expect("mode");
        for att in atts {
            assert_no_attachment(protocol(&w.ctx, &admin, att).await, att);
            let mode = w
                .ctx
                .chatmod
                .require_mode(&admin, &ModKey::Desktop, Touch::No)
                .expect("mode state");
            let direct = w
                .ctx
                .attachments
                .open_for_moderation(&admin, &mode, att, ReadKind::File)
                .await
                .map(|_| ());
            assert_no_attachment(direct, att);
        }
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn room_attachments_still_refuse_outsider_with_forbidden() {
    timed!(async {
        let w = kind_world().await;
        let who = ident(w.author, Role::Employee);
        let draft = put_file(&w.ctx, &who, w.room, 62).await;
        let ck = cookie(&w.ctx, w.outsider, Role::Employee).await;
        let (st, r) = get_file(&w.ctx, &ck, draft, "file").await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
        for cmd in [
            "attachments_delete",
            "attachments_restore",
            "attachments_purge",
        ] {
            let (st, r) = post(&w.ctx, cmd, &ck, json!({ "id": draft })).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{cmd}: {r}");
        }
        let (st, r) = upload_http(&w.ctx, &ck, w.room).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    })
}
