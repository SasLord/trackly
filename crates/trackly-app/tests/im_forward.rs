//! Пересылка сообщений im_forward (Фаза 50-12, MOP-06, D-18..D-23). Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::services::attachment_service::{Intent, ParentRef};
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, create_conversation, drain, ident, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ivanov: i64,
    petrov: i64,
    /// Исходная комната: Иванов (Автор), Петров.
    src: i64,
    /// Целевая комната: Петров (Автор), Иванов.
    dst: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "fw_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "fw_petrov", "Петров П.П.", "employee").await;
    let src = seed_room(&ctx, ivanov, "Исходная", &[petrov]).await;
    let dst = seed_room(&ctx, petrov, "Целевая", &[ivanov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        src,
        dst,
    }
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

async fn send_to(w: &World, conv: i64, ck: &str, cid: &str, text: &str) -> i64 {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().unwrap()
}

async fn send_doc(w: &World, conv: i64, ck: &str, cid: &str, doc: Value) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "doc": doc.to_string() }),
    )
    .await
}

async fn fwd(
    w: &World,
    ck: &str,
    src: i64,
    mid: i64,
    targets: &[(i64, &str)],
) -> (StatusCode, Value) {
    let t: Vec<Value> = targets
        .iter()
        .map(|(c, id)| json!({ "conversationId": c, "clientMsgId": id }))
        .collect();
    post(
        &w.ctx,
        "im_forward",
        ck,
        json!({ "sourceConversationId": src, "messageId": mid, "targets": t }),
    )
    .await
}

async fn exec(w: &World, sql: &'static str, params: Vec<i64>) {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(params))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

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

fn media_doc(ids: &[i64]) -> Value {
    let nodes: Vec<Value> = ids
        .iter()
        .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
        .collect();
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}})
}

async fn text_count(ctx: &AppCtx, conv: i64) -> i64 {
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
        .unwrap()
}

fn first(r: &Value) -> &Value {
    &r["results"][0]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_copy_author_is_forwarder_and_original_author_kept() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0001", "текст для пересылки").await;
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-t001")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let f = first(&r);
        assert_eq!(f["ok"], json!(true), "{r}");
        assert_eq!(f["replay"], json!(false));
        let m = &f["message"];
        assert_eq!(
            m["authorUserId"],
            json!(w.petrov),
            "автор копии - переславший"
        );
        assert_eq!(m["bodyText"], json!("текст для пересылки"));
        assert_eq!(m["forwardedFrom"]["authorUserId"], json!(w.ivanov));
        assert_eq!(m["forwardedFrom"]["authorName"], json!("Иванов И.И."));
        assert_ne!(m["id"], json!(mid), "новая строка");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_of_a_copy_keeps_the_original_author() {
    timed!(async {
        let w = world().await;
        let third = create_conversation(&w.ctx, w.ivanov, "room", Some("Третья"), &[w.petrov])
            .await
            .unwrap();
        let mid = send_to(&w, w.src, &w.ck_i, "f-0002", "первоисточник").await;
        let (_, r1) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-t002")]).await;
        let copy = first(&r1)["message"]["id"].as_i64().unwrap();
        // Иванов пересылает копию (автор копии - Петров) дальше.
        let (st, r2) = fwd(&w, &w.ck_i, w.dst, copy, &[(third, "f-t003")]).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        let m = &first(&r2)["message"];
        assert_eq!(m["authorUserId"], json!(w.ivanov));
        assert_eq!(m["forwardedFrom"]["authorUserId"], json!(w.ivanov));
        assert_eq!(m["forwardedFrom"]["authorName"], json!("Иванов И.И."));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_up_to_ten_targets_ok_eleven_rejected_duplicates_collapsed() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0003", "массово").await;
        let mut convs = Vec::new();
        for i in 0..11 {
            let c = create_conversation(
                &w.ctx,
                w.ivanov,
                "room",
                Some(&format!("Комната {i}")),
                &[w.petrov],
            )
            .await
            .unwrap();
            convs.push(c);
        }
        let ids: Vec<String> = (0..11).map(|i| format!("f-m{i:03}")).collect();
        let eleven: Vec<(i64, &str)> = convs
            .iter()
            .zip(&ids)
            .map(|(c, i)| (*c, i.as_str()))
            .collect();
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &eleven).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        for c in &convs {
            assert_eq!(text_count(&w.ctx, *c).await, 0, "ничего не записано");
        }
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &eleven[..10]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["results"].as_array().unwrap().len(), 10);
        assert!(r["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["ok"] == json!(true)));
        // Дубликаты схлопываются: одна беседа дважды - одно сообщение.
        let (st, r) = fwd(
            &w,
            &w.ck_p,
            w.src,
            mid,
            &[(w.dst, "f-d001"), (w.dst, "f-d002")],
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["results"].as_array().unwrap().len(), 1, "{r}");
        assert_eq!(text_count(&w.ctx, w.dst).await, 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_empty_targets_is_validation() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0004", "текст").await;
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[]).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_failed_target_does_not_roll_back_the_others() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0005", "текст").await;
        let archived = seed_room(&w.ctx, w.petrov, "Архив", &[w.ivanov]).await;
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = 1 WHERE id = ?1",
            vec![archived],
        )
        .await;
        let stranger = seed_user(&w.ctx, "fw_stranger", "Громов Г.Г.", "employee").await;
        let foreign = seed_room(&w.ctx, stranger, "Чужая", &[]).await;
        let (st, r) = fwd(
            &w,
            &w.ck_p,
            w.src,
            mid,
            &[(archived, "f-e001"), (w.dst, "f-e002"), (foreign, "f-e003")],
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let res = r["results"].as_array().unwrap();
        assert_eq!(res[0]["ok"], json!(false), "{r}");
        assert!(res[0]["error"].is_string() && res[0]["message"].is_null());
        assert_eq!(res[1]["ok"], json!(true), "{r}");
        assert_eq!(res[2]["ok"], json!(false), "не участник: {r}");
        assert_eq!(text_count(&w.ctx, archived).await, 0);
        assert_eq!(text_count(&w.ctx, foreign).await, 0);
        assert_eq!(text_count(&w.ctx, w.dst).await, 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_replay_by_client_msg_id_writes_nothing_and_sends_no_signal() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0006", "текст").await;
        let (_, r1) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-r001")]).await;
        let id1 = first(&r1)["message"]["id"].as_i64().unwrap();
        let mut rx = w.ctx.im_hub.subscribe(w.ivanov);
        let (st, r2) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-r001")]).await;
        assert_eq!(st, StatusCode::OK, "{r2}");
        assert_eq!(first(&r2)["replay"], json!(true));
        assert_eq!(first(&r2)["message"]["id"], json!(id1));
        assert_eq!(text_count(&w.ctx, w.dst).await, 1);
        assert!(drain(&mut rx).is_empty(), "replay без сигнала");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_attachments_copied_and_survive_original_delete() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let a = put_file(&w.ctx, &who, w.src, 21).await;
        let (st, r) = send_doc(&w, w.src, &w.ck_i, "f-0007", media_doc(&[a])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-a001")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let copy = &first(&r)["message"];
        let copy_id = copy["id"].as_i64().unwrap();
        let new_att = copy["attachments"][0]["id"]
            .as_i64()
            .expect("вложение копии");
        assert_ne!(new_att, a, "новая строка attachments");
        assert!(copy["bodyJson"]
            .as_str()
            .unwrap()
            .contains(&new_att.to_string()));
        let hashes: (String, String) = w
            .ctx
            .writer
            .execute(move |conn| {
                let q = |id: i64| -> Result<String, trackly_core::error::AppError> {
                    conn.query_row(
                        "SELECT content_hash FROM attachments WHERE id = ?1",
                        [id],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)
                };
                Ok((q(a)?, q(new_att)?))
            })
            .await
            .unwrap();
        assert_eq!(hashes.0, hashes.1, "тот же content_hash");
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.src, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Копия и её файл живы: читать может участник целевой беседы.
        w.ctx
            .attachments
            .authorize(
                ParentRef {
                    kind: ParentKind::ImMessage,
                    id: copy_id,
                },
                &ident(w.petrov, Role::Employee),
                Intent::Read,
            )
            .await
            .expect("файл копии доступен после удаления оригинала");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_mentions_all_are_inert_for_a_regular_member() {
    timed!(async {
        let w = world().await;
        let doc = json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[
            {"type":"mention","attrs":{"kind":"all","label":"все"}}]}]}});
        // Автор комнаты вправе звать всех; обычный участник - нет.
        let (st, r) = send_doc(&w, w.src, &w.ck_i, "f-0008", doc).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-i001")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let f = first(&r);
        assert_eq!(
            f["ok"],
            json!(true),
            "без права @все пересылка не отказывает: {r}"
        );
        assert!(f["message"]["bodyJson"]
            .as_str()
            .unwrap()
            .contains("\"all\""));
        assert!(
            f["message"]["forwardedFrom"].is_object(),
            "признак инертности"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_from_read_only_source_allowed_deleted_and_system_rejected() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0009", "из архива").await;
        let gone = send_to(&w, w.src, &w.ck_i, "f-0010", "будет удалено").await;
        let (st, _) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.src, "messageId": gone }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = 1 WHERE id = ?1",
            vec![w.src],
        )
        .await;
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-o001")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(
            first(&r)["ok"],
            json!(true),
            "D-23: источник только чтения: {r}"
        );
        let (st, r) = fwd(&w, &w.ck_p, w.src, gone, &[(w.dst, "f-o002")]).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "удалённое: {r}");
        let pm = send_to(&w, w.dst, &w.ck_p, "f-0015", "для закрепа").await;
        let (st, r) = post(
            &w.ctx,
            "im_message_pin",
            &w.ck_p,
            json!({ "conversationId": w.dst, "messageId": pm }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let sys: i64 = w
            .ctx
            .writer
            .execute(move |conn| {
                conn.query_row(
                    "SELECT id FROM im_messages WHERE kind = 'system' LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        let (st, r) = fwd(&w, &w.ck_p, w.dst, sys, &[(w.src, "f-o003")]).await;
        assert!(
            st == StatusCode::FORBIDDEN || st == StatusCode::NOT_FOUND,
            "системное: {st} {r}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_left_member_forwards_text_as_of_leaving() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0011", "версия до выхода").await;
        let (st, r) = post(
            &w.ctx,
            "im_leave",
            &w.ck_p,
            json!({ "conversationId": w.src }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.src, "messageId": mid, "text": "версия после выхода" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-l001")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(
            first(&r)["message"]["bodyText"],
            json!("версия до выхода"),
            "{r}"
        );
        assert!(!r.to_string().contains("после выхода"));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_edit_of_original_does_not_change_the_copy() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0012", "до правки").await;
        let (_, r) = fwd(&w, &w.ck_p, w.src, mid, &[(w.dst, "f-c001")]).await;
        let copy = first(&r)["message"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.src, "messageId": mid, "text": "после правки" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, h) = post(
            &w.ctx,
            "im_history",
            &w.ck_p,
            json!({ "conversationId": w.dst, "limit": 50 }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{h}");
        let m = h["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["id"] == json!(copy))
            .expect("копия в истории");
        assert_eq!(m["bodyText"], json!("до правки"));
        assert_eq!(m["deleted"], json!(false));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_requires_membership_in_source() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0013", "секрет").await;
        let out = seed_user(&w.ctx, "fw_out", "Громов Г.Г.", "employee").await;
        let own = seed_room(&w.ctx, out, "Своя", &[]).await;
        let ck = cookie(&w.ctx, out, Role::Employee).await;
        let (st, r) = fwd(&w, &ck, w.src, mid, &[(own, "f-x001")]).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert_eq!(text_count(&w.ctx, own).await, 0);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_signals_each_successful_target_after_commit() {
    timed!(async {
        let w = world().await;
        let mid = send_to(&w, w.src, &w.ck_i, "f-0014", "текст").await;
        let dlg = create_conversation(&w.ctx, w.petrov, "dialog", None, &[w.ivanov])
            .await
            .unwrap();
        let mut rx = w.ctx.im_hub.subscribe(w.ivanov);
        let (st, r) = fwd(
            &w,
            &w.ck_p,
            w.src,
            mid,
            &[(w.dst, "f-s001"), (dlg, "f-s002")],
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let sigs = drain(&mut rx);
        let changed = sigs
            .iter()
            .filter(|s| format!("{s:?}").contains("Changed"))
            .count();
        assert_eq!(changed, 2, "{sigs:?}");
    })
}

/// content_hash вложений копии `copy_id` (по id).
async fn copy_hashes(w: &World, copy_id: i64) -> Vec<String> {
    w.ctx
        .writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(
                    "SELECT content_hash FROM attachments WHERE parent_kind = 'im_message' \
                     AND parent_id = ?1 ORDER BY id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([copy_id], |r| r.get(0))
                .map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<String>, _>>()
                .map_err(map_rusqlite)
        })
        .await
        .expect("hashes")
}

async fn hash_of(w: &World, id: i64) -> String {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT content_hash FROM attachments WHERE id = ?1",
                [id],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("hash")
}

/// S-CR-02 (D-30): вышедший пересылает сообщение, отредактированное после его выхода.
/// В копию попадают ровно файлы снимка на момент выхода: добавленный правкой файл не
/// утекает, убранный правкой файл копируется (пересылка не отклоняется).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_left_member_copies_only_files_as_of_leaving() {
    timed!(async {
        let w = world().await;
        let who = ident(w.ivanov, Role::Employee);
        let a = put_file(&w.ctx, &who, w.src, 31).await;
        let (st, r) = send_doc(&w, w.src, &w.ck_i, "f-0031", media_doc(&[a])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let kept = r["message"]["id"].as_i64().unwrap();
        let c = put_file(&w.ctx, &who, w.src, 33).await;
        let (st, r) = send_doc(&w, w.src, &w.ck_i, "f-0032", media_doc(&[c])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let swapped = r["message"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_leave",
            &w.ck_p,
            json!({ "conversationId": w.src }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // После выхода: в первое добавлен файл B (A сохранён), во втором C заменён на D.
        let b = put_file(&w.ctx, &who, w.src, 32).await;
        let d = put_file(&w.ctx, &who, w.src, 34).await;
        for (mid, doc) in [(kept, media_doc(&[a, b])), (swapped, media_doc(&[d]))] {
            let (st, r) = post(
                &w.ctx,
                "im_edit",
                &w.ck_i,
                json!({ "conversationId": w.src, "messageId": mid, "doc": doc.to_string() }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let (st, r) = fwd(&w, &w.ck_p, w.src, kept, &[(w.dst, "f-x031")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(first(&r)["ok"], json!(true), "{r}");
        let copy = first(&r)["message"]["id"].as_i64().unwrap();
        assert_eq!(
            copy_hashes(&w, copy).await,
            vec![hash_of(&w, a).await],
            "в копию утёк файл, добавленный после выхода"
        );
        let (st, r) = fwd(&w, &w.ck_p, w.src, swapped, &[(w.dst, "f-x032")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(
            first(&r)["ok"],
            json!(true),
            "D-30: снимок пересылается: {r}"
        );
        let copy = first(&r)["message"]["id"].as_i64().unwrap();
        assert_eq!(copy_hashes(&w, copy).await, vec![hash_of(&w, c).await]);
    })
}

/// S-WR-04: повтор по `client_msg_id` - только копия того же источника. Совпадение id
/// с обычным сообщением или с пересылкой другого источника - отказ цели, а не
/// ложный `replay: true` с чужим сообщением; честный повтор по-прежнему replay.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_forward_replay_requires_copy_of_the_same_source() {
    timed!(async {
        let w = world().await;
        let a = send_to(&w, w.src, &w.ck_i, "f-0041", "первый источник").await;
        let b = send_to(&w, w.src, &w.ck_i, "f-0042", "второй источник").await;
        // Обычное сообщение Петрова в целевой беседе с тем же id, что у пересылки.
        send_to(&w, w.dst, &w.ck_p, "f-d041", "своё сообщение").await;
        let (st, r) = fwd(&w, &w.ck_p, w.src, a, &[(w.dst, "f-d041")]).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(
            first(&r)["ok"],
            json!(false),
            "чужое сообщение выдано за повтор: {r}"
        );
        assert!(first(&r)["message"].is_null(), "{r}");
        // Пересылка A, затем B с тем же id - отказ; повтор A - честный replay.
        let (_, r) = fwd(&w, &w.ck_p, w.src, a, &[(w.dst, "f-d042")]).await;
        assert_eq!(first(&r)["ok"], json!(true), "{r}");
        let copy_a = first(&r)["message"]["id"].as_i64().unwrap();
        let (_, r) = fwd(&w, &w.ck_p, w.src, b, &[(w.dst, "f-d042")]).await;
        assert_eq!(
            first(&r)["ok"],
            json!(false),
            "копия другого источника: {r}"
        );
        let (_, r) = fwd(&w, &w.ck_p, w.src, a, &[(w.dst, "f-d042")]).await;
        assert_eq!(first(&r)["ok"], json!(true), "{r}");
        assert_eq!(first(&r)["replay"], json!(true), "{r}");
        assert_eq!(first(&r)["message"]["id"], json!(copy_a), "{r}");
        assert_eq!(text_count(&w.ctx, w.dst).await, 2);
    })
}

// ---- Фаза 56: беседа заявки (D-15) ----

/// Комната постороннего к заявке человека и пересылающего `who`.
async fn room_with_outsider(rw: &request_chat_support::World, who: i64) -> i64 {
    seed_room(&rw.ctx, who, "Целевая", &[rw.outsider.id]).await
}

async fn forward_in(
    ctx: &AppCtx,
    ck: &str,
    src: i64,
    mid: i64,
    target: i64,
    cid: &str,
) -> (StatusCode, Value) {
    post(
        ctx,
        "im_forward",
        ck,
        json!({
            "sourceConversationId": src,
            "messageId": mid,
            "targets": [{ "conversationId": target, "clientMsgId": cid }],
        }),
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn from_request_ok() {
    timed!(async {
        let rw = request_chat_support::world().await;
        let mid =
            request_chat_support::sent(&rw.ctx, &rw.author.ck, rw.conv, "rf-0001", "из заявки")
                .await;
        let source_before = text_count(&rw.ctx, rw.conv).await;
        let mut n = 0;
        // Открытая, затем закрытая: пересылка требует права читать, а не писать.
        for status in ["open", "completed"] {
            request_chat_support::set_status(&rw.ctx, rw.request, status).await;
            for who in [&rw.participant, &rw.manager, &rw.admin, &rw.author] {
                n += 1;
                let room = room_with_outsider(&rw, who.id).await;
                let cid = format!("rf-c{n:03}");
                let (st, r) = forward_in(&rw.ctx, &who.ck, rw.conv, mid, room, &cid).await;
                assert_eq!(st, StatusCode::OK, "{status}/{}: {r}", who.name);
                let f = first(&r);
                assert_eq!(f["ok"], json!(true), "{status}/{}: {r}", who.name);
                assert_eq!(f["message"]["bodyText"], json!("из заявки"));
                assert_eq!(f["message"]["authorUserId"], json!(who.id));
                assert_eq!(
                    f["message"]["forwardedFrom"]["authorUserId"],
                    json!(rw.author.id)
                );
                assert_eq!(text_count(&rw.ctx, room).await, 1);
            }
        }
        assert_eq!(text_count(&rw.ctx, rw.conv).await, source_before);
        // Постороннему источник неотличим от отсутствующего.
        let own = room_with_outsider(&rw, rw.author.id).await;
        let (st, r) = forward_in(&rw.ctx, &rw.outsider.ck, rw.conv, mid, own, "rf-o001").await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert_eq!(text_count(&rw.ctx, own).await, 0);
        rw.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn to_request_rejected() {
    timed!(async {
        let rw = request_chat_support::world().await;
        let second = chat_support::seed_request(&rw.ctx, rw.author.id, "free_form", "open").await;
        let second = request_chat_support::request_conv(&rw.ctx, second).await;
        let mid =
            request_chat_support::sent(&rw.ctx, &rw.author.ck, rw.conv, "rt-0001", "в заявке")
                .await;
        let before = text_count(&rw.ctx, rw.conv).await;
        for (n, who) in [&rw.author, &rw.manager, &rw.admin].into_iter().enumerate() {
            let room = room_with_outsider(&rw, who.id).await;
            let from_room =
                request_chat_support::sent(&rw.ctx, &who.ck, room, &format!("rt-r{n:03}"), "чат")
                    .await;
            // Из комнаты в заявку и из одной заявки в другую.
            for (src, m, target) in [(room, from_room, rw.conv), (rw.conv, mid, second)] {
                let cid = format!("rt-c{n}{src}");
                let (st, r) = forward_in(&rw.ctx, &who.ck, src, m, target, &cid).await;
                assert_eq!(st, StatusCode::OK, "{r}");
                assert_eq!(first(&r)["ok"], json!(false), "{}: {r}", who.name);
                assert_eq!(
                    first(&r)["error"],
                    json!("В эту беседу нельзя писать"),
                    "{}: {r}",
                    who.name
                );
            }
        }
        assert_eq!(text_count(&rw.ctx, rw.conv).await, before);
        assert_eq!(text_count(&rw.ctx, second).await, 0);
        rw.ctx.shutdown.cancel();
    })
}
