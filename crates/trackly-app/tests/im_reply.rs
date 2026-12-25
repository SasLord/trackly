//! replyTo и превью без текста (Фаза 49-06, RTE-06, D-06): окно видимости читателя
//! не пропускает текст до вступления. Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, remove_member, seed_room, seed_user, table_doc};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_s: String,
    sidorov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sa_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sa_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(&ctx, "sa_sidorov", "Сидоров С.С.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov, sidorov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_s: cookie(&ctx, sidorov, Role::Employee).await,
        ctx,
        _dir: dir,
        sidorov,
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

/// Делает сообщение «только файлы»: пустой текст и вложения указанных типов.
async fn make_media_only(w: &World, mid: i64, files: &[(&str, &str)]) {
    let files: Vec<(String, String)> = files
        .iter()
        .map(|(m, n)| (m.to_string(), n.to_string()))
        .collect();
    w.ctx
        .writer
        .execute(move |conn| {
            // Как после настоящей отправки: файлы сообщения - ровно узлы его документа
            // (набор вложений вышедшего берётся из документа снимка, S-CR-01).
            let mut nodes = Vec::new();
            for (mime, name) in &files {
                conn.execute(
                    "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, \
                     size_bytes, content_hash, uploaded_by_user_id, created_at_utc) \
                     VALUES ('im_message', ?1, ?2, ?3, 10, 'h', NULL, 1700000000)",
                    rusqlite::params![mid, name, mime],
                )
                .map_err(map_rusqlite)?;
                let kind = if mime.starts_with("image/") {
                    "image"
                } else {
                    "attachment"
                };
                nodes.push(
                    json!({"type": kind, "attrs": {"attachmentId": conn.last_insert_rowid()}}),
                );
            }
            let doc = json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string();
            conn.execute(
                "UPDATE im_messages SET body_text = '', body_json = ?2 WHERE id = ?1",
                rusqlite::params![mid, doc],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .expect("media");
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

fn by_id(msgs: &[Value], id: i64) -> &Value {
    msgs.iter()
        .find(|m| m["id"] == json!(id))
        .expect("сообщение в истории")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_to_visible_message_carries_author_and_preview() {
    timed!(async {
        let w = world().await;
        let orig = send(
            &w,
            &w.ck_i,
            "m-0001",
            "Принтер в кабинете 5 не печатает",
            None,
        )
        .await;
        let rep = send(&w, &w.ck_i, "m-0002", "Проверю", orig["id"].as_i64()).await;
        assert_eq!(rep["replyTo"]["available"], json!(true), "{rep}");
        let msgs = history(&w, &w.ck_s).await;
        let m = by_id(&msgs, rep["id"].as_i64().unwrap());
        assert_eq!(m["replyTo"]["available"], json!(true));
        assert_eq!(m["replyTo"]["authorFullName"], json!("Иванов И.И."));
        assert_eq!(
            m["replyTo"]["preview"],
            json!("Принтер в кабинете 5 не печатает")
        );
        assert_eq!(m["replyTo"]["seq"], orig["seq"]);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_to_message_before_reader_window_leaks_nothing() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "m-0001", "Секретный текст до вступления", None).await;
        let rep = send(&w, &w.ck_i, "m-0002", "Ответ", orig["id"].as_i64()).await;
        let (conv, s, from) = (w.conv, w.sidorov, rep["seq"].as_i64().unwrap());
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_members SET visible_from_seq = ?3 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    rusqlite::params![conv, s, from],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("window");
        let msgs = history(&w, &w.ck_s).await;
        let m = by_id(&msgs, rep["id"].as_i64().unwrap());
        assert_eq!(m["replyTo"]["available"], json!(false), "{m}");
        assert!(m["replyTo"]["authorFullName"].is_null(), "{m}");
        assert!(m["replyTo"]["preview"].is_null(), "{m}");
        assert!(!m.to_string().contains("Секретный"), "утечка: {m}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_preview_without_text_follows_d06() {
    timed!(async {
        let w = world().await;
        let img = send(&w, &w.ck_i, "m-0001", "x", None).await;
        let two = send(&w, &w.ck_i, "m-0002", "y", None).await;
        let img_id = img["id"].as_i64().unwrap();
        let two_id = two["id"].as_i64().unwrap();
        make_media_only(&w, img_id, &[("image/png", "схема.png")]).await;
        make_media_only(
            &w,
            two_id,
            &[("application/pdf", "отчёт.pdf"), ("image/png", "фото.png")],
        )
        .await;
        let r1 = send(&w, &w.ck_i, "m-0003", "к картинке", Some(img_id)).await;
        let r2 = send(&w, &w.ck_i, "m-0004", "к файлам", Some(two_id)).await;
        let msgs = history(&w, &w.ck_s).await;
        let m1 = by_id(&msgs, r1["id"].as_i64().unwrap());
        let m2 = by_id(&msgs, r2["id"].as_i64().unwrap());
        assert_eq!(m1["replyTo"]["preview"], json!("Изображение"));
        assert_eq!(m2["replyTo"]["preview"], json!("2 файла"));
        // attachments[] самого оригинала несут метаданные.
        let orig = by_id(&msgs, two_id);
        let atts = orig["attachments"].as_array().unwrap();
        assert_eq!(atts.len(), 2, "{orig}");
        assert_eq!(atts[0]["name"], json!("отчёт.pdf"));
        assert_eq!(atts[0]["hasThumb"], json!(false));
        assert_eq!(atts[1]["hasThumb"], json!(true));
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_to_other_conversation_is_rejected() {
    timed!(async {
        let w = world().await;
        let other = seed_room(&w.ctx, w.sidorov, "Вторая", &[]).await;
        let (st, o) = post(
            &w.ctx,
            "im_send",
            &w.ck_s,
            json!({ "conversationId": other, "clientMsgId": "o-0001", "text": "чужое" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{o}");
        let foreign = o["message"]["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({ "conversationId": w.conv, "clientMsgId": "m-0001", "text": "ответ",
                    "replyToId": foreign }),
        )
        .await;
        assert_ne!(st, StatusCode::OK, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sidebar_preview_for_file_only_message_uses_media_preview() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "m-0001", "x", None).await;
        make_media_only(
            &w,
            m["id"].as_i64().unwrap(),
            &[("application/pdf", "отчёт.pdf")],
        )
        .await;
        let (st, list) = post(&w.ctx, "im_list", &w.ck_s, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{list}");
        let c = list["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == json!(w.conv))
            .expect("беседа");
        assert_eq!(
            c["lastMessage"]["bodyText"],
            json!("Файл: отчёт.pdf"),
            "{c}"
        );
    })
}

/// Помечает сообщение удалённым как это делает мутатор: снимок прежнего состояния,
/// затем пометка и подъём rev выше любого left_seq.
async fn mark_deleted(w: &World, mid: i64) {
    w.ctx
        .writer
        .execute(move |conn| {
            use trackly_infra::repos::im_sqlite::SqliteImRepository;
            SqliteImRepository.snapshot_message_revision_on(conn, mid, 1_700_000_050)?;
            conn.execute(
                "UPDATE im_messages SET deleted_at_utc = 1700000100, rev = 1000 + id WHERE id = ?1",
                [mid],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .expect("delete");
}

const EMPTY_DOC: &str = r#"{"v":1,"doc":{"type":"doc","content":[]}}"#;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_message_is_empty_wrap_without_attachments() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "m-0001", "Секретная формулировка", None).await;
        let id = m["id"].as_i64().unwrap();
        make_media_only(&w, id, &[("image/png", "схема.png")]).await;
        mark_deleted(&w, id).await;
        let msgs = history(&w, &w.ck_s).await;
        let d = by_id(&msgs, id);
        assert_eq!(d["deleted"], json!(true), "{d}");
        assert_eq!(d["bodyJson"], json!(EMPTY_DOC));
        assert_eq!(d["bodyText"], json!(""));
        assert_eq!(d["attachments"], json!([]));
        assert_eq!(d["reactions"], json!([]));
        assert!(!d.to_string().contains("Секретная"), "утечка: {d}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_quote_of_deleted_original_is_marked_deleted() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "m-0001", "Удаляемое сообщение", None).await;
        let oid = orig["id"].as_i64().unwrap();
        let rep = send(&w, &w.ck_i, "m-0002", "Ответ", Some(oid)).await;
        mark_deleted(&w, oid).await;
        let msgs = history(&w, &w.ck_s).await;
        let m = by_id(&msgs, rep["id"].as_i64().unwrap());
        assert_eq!(m["replyTo"]["deleted"], json!(true), "{m}");
        assert_eq!(m["replyTo"]["available"], json!(false), "{m}");
        assert!(m["replyTo"]["authorFullName"].is_null(), "{m}");
        assert!(m["replyTo"]["preview"].is_null(), "{m}");
        assert!(!m.to_string().contains("Удаляемое"), "утечка: {m}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reply_to_deleted_message_is_rejected() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "m-0001", "Будет удалено", None).await;
        let oid = orig["id"].as_i64().unwrap();
        mark_deleted(&w, oid).await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_s,
            json!({ "conversationId": w.conv, "clientMsgId": "m-0002", "text": "ответ",
                    "replyToId": oid }),
        )
        .await;
        assert_ne!(st, StatusCode::OK, "{r}");
        assert!(r.to_string().contains("не найдено"), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn sidebar_preview_of_deleted_last_message_is_empty() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "m-0001", "Последнее", None).await;
        mark_deleted(&w, m["id"].as_i64().unwrap()).await;
        let (st, list) = post(&w.ctx, "im_list", &w.ck_s, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{list}");
        let c = list["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["id"] == json!(w.conv))
            .expect("беседа");
        assert_eq!(c["lastMessage"]["deleted"], json!(true), "{c}");
        assert_eq!(c["lastMessage"]["bodyText"], json!(""), "{c}");
    })
}

/// D-30: вышедший не видит удаления, случившегося после выхода; вложения и цитата
/// остаются как на момент выхода.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_reader_keeps_attachments_and_quote_after_later_delete() {
    timed!(async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "m-0001", "x", None).await;
        let oid = orig["id"].as_i64().unwrap();
        make_media_only(&w, oid, &[("image/png", "схема.png")]).await;
        let rep = send(&w, &w.ck_i, "m-0002", "Ответ", Some(oid)).await;
        // Сидоров выходит из комнаты; дальше оригинал удаляется.
        let (conv, s) = (w.conv, w.sidorov);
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
                    "UPDATE im_members SET left_at_utc = 1700000020, left_seq = ?3 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    rusqlite::params![conv, s, last],
                )
                .map_err(map_rusqlite)?;
                Ok(())
            })
            .await
            .expect("leave");
        mark_deleted(&w, oid).await;
        let msgs = history(&w, &w.ck_s).await;
        let o = by_id(&msgs, oid);
        assert_eq!(o["deleted"], json!(false), "{o}");
        assert_eq!(o["attachments"].as_array().map(Vec::len), Some(1), "{o}");
        let m = by_id(&msgs, rep["id"].as_i64().unwrap());
        assert_eq!(m["replyTo"]["available"], json!(true), "{m}");
        assert_eq!(m["replyTo"]["deleted"], json!(false), "{m}");
        assert_eq!(m["replyTo"]["preview"], json!("Изображение"), "{m}");
    })
}

async fn send_doc(w: &World, cid: &str, doc: String, reply: Option<i64>) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_i,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "doc": doc, "replyToId": reply }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

/// Последнее сообщение комнаты в сайдбаре читателя.
async fn sidebar_text(w: &World, ck: &str) -> Value {
    let (st, r) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == json!(w.conv))
        .expect("беседа")["lastMessage"]["bodyText"]
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn table_message_preview_in_sidebar_and_quote() {
    timed!(async {
        let w = world().await;
        let doc = table_doc(&[&["Картридж", "Кабинет"], &["CE285A", "Кабинет 101"]]);
        let orig = send_doc(&w, "t-0001", doc, None).await;
        // body_text остаётся проекцией с табами: превью его не подменяет в самом сообщении.
        assert_eq!(
            orig["bodyText"],
            json!("Картридж\tКабинет\nCE285A\tКабинет 101")
        );
        let cells = json!("Картридж · Кабинет · CE285A · Кабинет 101");
        assert_eq!(sidebar_text(&w, &w.ck_s).await, cells);
        let rep = send(&w, &w.ck_i, "t-0002", "Принято", orig["id"].as_i64()).await;
        let msgs = history(&w, &w.ck_s).await;
        let m = by_id(&msgs, rep["id"].as_i64().unwrap());
        assert_eq!(m["replyTo"]["preview"], cells, "{m}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn table_preview_of_left_member_uses_snapshot() {
    timed!(async {
        let w = world().await;
        let orig = send_doc(&w, "t-0001", table_doc(&[&["до", "выхода"]]), None).await;
        remove_member(&w.ctx, w.conv, w.sidorov).await.unwrap();
        let before = sidebar_text(&w, &w.ck_s).await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": orig["id"],
                    "doc": table_doc(&[&["после", "правки"]]) }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let after = sidebar_text(&w, &w.ck_s).await;
        assert_eq!(before, after, "правка после выхода не видна");
        assert!(!after.to_string().contains("правки"), "утечка: {after}");
        assert_eq!(sidebar_text(&w, &w.ck_i).await, json!("после · правки"));
    })
}
