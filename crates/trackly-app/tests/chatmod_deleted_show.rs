//! Список удалённых и «Показать» (Фаза 52-09, ADM-03; D-04, D-06, D-08, D-09).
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
use im_support::ident;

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
async fn send_with_file(w: &World, cid: &str, n: u32) -> (i64, i64, String) {
    let who = ident(w.author, Role::Employee);
    let a = put_file(w, &who, w.conv, n).await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_author,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "doc": media_doc(a, SECRET).to_string() }),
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

async fn mode_off(w: &World) {
    let (st, r) = post(
        &w.ctx,
        "chatmod_mode_set",
        &w.ck_admin,
        json!({ "enabled": false }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

async fn show(w: &World, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_deleted_show",
        &w.ck_admin,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn list(w: &World, body: Value) -> Value {
    let (st, r) = post(&w.ctx, "chatmod_deleted_list", &w.ck_admin, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_purge_needs_no_mode_but_show_does() {
    timed!(async {
        let w = world().await;
        let a = send(&w, &w.ck_author, w.conv, "d-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        let b = send(&w, &w.ck_author, w.conv, "d-0002", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        author_delete(&w, w.conv, a).await;
        author_delete(&w, w.conv, b).await;
        // Режим выключен: стирание проходит, «Показать» - нет.
        let (st, r) = purge(&w, &w.ck_admin, w.conv, a).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = show(&w, w.conv, b).await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert_eq!(r["code"], json!("INVESTIGATION_OFF"), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_list_is_visible_without_mode() {
    timed!(async {
        let w = world().await;
        let (by_author, ..) = send_with_file(&w, "l-0001", 41).await;
        author_delete(&w, w.conv, by_author).await;
        let foreign = send(&w, &w.ck_peer, w.conv, "l-0002", "чужое сообщение", None).await["id"]
            .as_i64()
            .unwrap();
        mode_on(&w).await;
        let (st, r) = admin_delete(&w, &w.ck_admin, w.conv, foreign).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        mode_off(&w).await;

        let r = list(&w, json!({})).await;
        let rows = r["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2, "{r}");
        let own = rows.iter().find(|x| x["messageId"] == json!(by_author));
        let own = own.expect("удалённое автором");
        assert_eq!(own["attachmentCount"], json!(1), "{own}");
        assert_eq!(own["deletedByAdmin"], json!(false), "{own}");
        assert_eq!(own["authorName"], json!("Петров П.П."), "{own}");
        assert_eq!(own["conversationTitle"], json!("Отдел снабжения"), "{own}");
        let adm = rows.iter().find(|x| x["messageId"] == json!(foreign));
        let adm = adm.expect("удалённое администратором");
        assert_eq!(adm["deletedByAdmin"], json!(true), "{adm}");
        // В списке нет ни текста, ни имён файлов.
        let raw = r.to_string();
        assert!(
            !raw.contains(SECRET) && !raw.contains("чужое сообщение"),
            "{raw}"
        );
        assert!(!raw.contains(FILE_NAME), "{raw}");
        // Фильтр «Беседа или автор» и страницы по одной строке.
        let f = list(&w, json!({ "query": "СНАБЖЕНИЯ" })).await;
        assert_eq!(f["rows"].as_array().unwrap().len(), 2, "{f}");
        let f = list(&w, json!({ "query": "никого такого" })).await;
        assert!(f["rows"].as_array().unwrap().is_empty(), "{f}");
        let p1 = list(&w, json!({ "limit": 1 })).await;
        assert_eq!(p1["rows"].as_array().unwrap().len(), 1, "{p1}");
        let cursor = p1["nextBeforeId"].as_i64().expect("курсор");
        let p2 = list(&w, json!({ "limit": 1, "beforeId": cursor })).await;
        assert_eq!(p2["rows"].as_array().unwrap().len(), 1, "{p2}");
        assert_ne!(p1["rows"][0]["messageId"], p2["rows"][0]["messageId"]);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_without_mode_gives_no_text() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "n-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        author_delete(&w, w.conv, mid).await;
        let before = log_count(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert_eq!(r["code"], json!("INVESTIGATION_OFF"), "{r}");
        assert!(!r.to_string().contains(SECRET), "{r}");
        assert_eq!(log_count(&w).await, before, "отказ не пишет журнал");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_returns_last_live_version() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "v-0001", "первая версия", None).await["id"]
            .as_i64()
            .unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_author,
            json!({ "conversationId": w.conv, "messageId": mid, "text": "вторая версия" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        author_delete(&w, w.conv, mid).await;
        mode_on(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["bodyText"], json!("вторая версия"), "{r}");
        assert!(r["bodyJson"].as_str().unwrap().contains("вторая версия"));
        assert!(!r.to_string().contains("первая версия"), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_attachments_include_removed_and_unavailable() {
    timed!(async {
        let w = world().await;
        let (mid, a, hash) = send_with_file(&w, "f-0001", 51).await;
        author_delete(&w, w.conv, mid).await;
        mode_on(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let atts = r["attachments"].as_array().unwrap();
        assert_eq!(atts.len(), 1, "{r}");
        assert_eq!(atts[0]["name"], json!(FILE_NAME), "{r}");
        assert_eq!(atts[0]["unavailable"], json!(false), "{r}");
        assert_eq!(atts[0]["removedByEdit"], json!(false), "{r}");

        // Файл убран правкой: строка помечена удалённой, документ снимка на него ссылается.
        exec(
            &w,
            "UPDATE attachments SET deleted_at_utc = 1 WHERE id = ?1",
            vec![a],
        )
        .await;
        let (_, r) = show(&w, w.conv, mid).await;
        assert_eq!(r["attachments"][0]["removedByEdit"], json!(true), "{r}");

        // Файла на диске уже нет.
        w.ctx.chatmod.store.remove_blob(&hash).expect("remove");
        let (_, r) = show(&w, w.conv, mid).await;
        assert_eq!(r["attachments"][0]["unavailable"], json!(true), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_writes_one_journal_row_per_press_without_text() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "j-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        author_delete(&w, w.conv, mid).await;
        mode_on(&w).await;
        assert!(log_rows(&w, "deleted_show").await.is_empty());
        for n in 1..=2usize {
            let (st, r) = show(&w, w.conv, mid).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert_eq!(log_rows(&w, "deleted_show").await.len(), n);
        }
        let rows = log_rows(&w, "deleted_show").await;
        let (conv, mode_id, via, detail) = &rows[0];
        assert_eq!(*conv, Some(w.conv));
        assert!(mode_id.is_some(), "запись привязана к режиму");
        assert_eq!(via, "browser");
        let d: Value = serde_json::from_str(detail).unwrap();
        assert!(d["msg_created_at"].as_i64().unwrap() > 0, "{d}");
        assert_eq!(d["msg_author_user_id"], json!(w.author), "{d}");
        assert!(!detail.contains(SECRET), "в журнале нет текста: {detail}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_purged_is_absent_and_not_found() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "g-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        author_delete(&w, w.conv, mid).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let r = list(&w, json!({})).await;
        assert!(r["rows"].as_array().unwrap().is_empty(), "{r}");
        mode_on(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert!(!r.to_string().contains(SECRET), "{r}");
        assert!(log_rows(&w, "deleted_show").await.is_empty());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_deleted_show_after_mode_off_is_conflict_again() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "o-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        author_delete(&w, w.conv, mid).await;
        mode_on(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        mode_off(&w).await;
        let (st, r) = show(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert_eq!(r["code"], json!("INVESTIGATION_OFF"), "{r}");
        // Чужая беседа и живое сообщение неотличимы от несуществующих.
        mode_on(&w).await;
        let live = send(&w, &w.ck_author, w.conv, "o-0002", "живое", None).await["id"]
            .as_i64()
            .unwrap();
        let (st, _) = show(&w, w.conv, live).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
        let (st, _) = show(&w, w.conv + 999, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    })
}
