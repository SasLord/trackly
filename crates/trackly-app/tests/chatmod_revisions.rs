//! История правок чужого сообщения (Фаза 52-13, ADM-05; D-06, D-08): дедупликация по
//! `edited_at_utc`, вложения версий, «Убрано при правке», журнал `revisions_open`.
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

async fn revisions(w: &World, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_revisions",
        &w.ck_admin,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

async fn edit(w: &World, mid: i64, body: Value) {
    let mut p = json!({ "conversationId": w.conv, "messageId": mid });
    p.as_object_mut()
        .unwrap()
        .extend(body.as_object().unwrap().clone());
    let (st, r) = post(&w.ctx, "im_edit", &w.ck_author, p).await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

/// Правки в одну секунду схлопнулись бы по `edited_at_utc`; разводим время явно.
async fn stamp_edit(w: &World, mid: i64, at: i64) {
    exec(
        w,
        "UPDATE im_messages SET edited_at_utc = ?2 WHERE id = ?1",
        vec![mid, at],
    )
    .await;
}

async fn react(w: &World, mid: i64) {
    let (st, r) = post(
        &w.ctx,
        "im_react",
        &w.ck_peer,
        json!({ "conversationId": w.conv, "messageId": mid, "emoji": "👍", "present": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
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
    let bytes = attachments_support::png_sized(8 + n, 9);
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_two_edits_and_a_reaction_make_three_versions() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "r-0001", "исходный текст", None).await["id"]
            .as_i64()
            .unwrap();
        edit(&w, mid, json!({ "text": "первая правка" })).await;
        stamp_edit(&w, mid, 1_700_000_100).await;
        react(&w, mid).await;
        edit(&w, mid, json!({ "text": "вторая правка" })).await;
        stamp_edit(&w, mid, 1_700_000_200).await;
        mode_on(&w).await;
        let (st, r) = revisions(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let v = r["revisions"].as_array().unwrap();
        assert_eq!(v.len(), 3, "3 версии, не 4 и не 5: {r}");
        assert_eq!(v[0]["bodyText"], json!("вторая правка"));
        assert_eq!(v[0]["atUtc"], json!(1_700_000_200));
        assert_eq!(v[0]["original"], json!(false));
        assert_eq!(v[1]["bodyText"], json!("первая правка"));
        assert_eq!(v[2]["bodyText"], json!("исходный текст"));
        assert_eq!(v[2]["original"], json!(true));
        let created = sql_i64(
            &w,
            "SELECT created_at_utc FROM im_messages WHERE id = ?1",
            vec![mid],
        )
        .await;
        assert_eq!(
            v[2]["atUtc"],
            json!(created),
            "время исходного = created_at"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_file_removed_by_edit_is_marked_in_older_version() {
    timed!(async {
        let w = world().await;
        let who = ident(w.author, Role::Employee);
        let a = put_file(&w, &who, w.conv, 61).await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_author,
            json!({ "conversationId": w.conv, "clientMsgId": "m-0001",
                    "doc": media_doc(a, "с файлом").to_string() }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        edit(
            &w,
            mid,
            json!({ "doc": plain_doc("без файла").to_string() }),
        )
        .await;
        stamp_edit(&w, mid, 1_700_000_100).await;
        mode_on(&w).await;
        let (st, r) = revisions(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let v = r["revisions"].as_array().unwrap();
        assert_eq!(v.len(), 2, "{r}");
        assert!(v[0]["attachments"].as_array().unwrap().is_empty(), "{r}");
        let old = v[1]["attachments"].as_array().unwrap();
        assert_eq!(old.len(), 1, "{r}");
        assert_eq!(old[0]["name"], json!(FILE_NAME), "{r}");
        assert_eq!(old[0]["removedByEdit"], json!(true), "{r}");
        assert_eq!(old[0]["unavailable"], json!(false), "{r}");
        // Файла на диске уже нет: unavailable.
        let hash = sql_string(
            &w,
            "SELECT content_hash FROM attachments WHERE id = ?1",
            vec![a],
        )
        .await;
        w.ctx.chatmod.store.remove_blob(&hash).expect("remove");
        let (_, r) = revisions(&w, w.conv, mid).await;
        assert_eq!(
            r["revisions"][1]["attachments"][0]["unavailable"],
            json!(true),
            "{r}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_without_mode_is_409_and_leaves_no_trace() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "n-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        let before = log_count(&w).await;
        let (st, r) = revisions(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert_eq!(r["code"], json!("INVESTIGATION_OFF"), "{r}");
        assert!(!r.to_string().contains(SECRET), "{r}");
        assert_eq!(log_count(&w).await, before, "отказ не пишет журнал");
        assert!(log_rows(&w, "revisions_open").await.is_empty());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_writes_one_journal_row_per_open_without_text() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "j-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        edit(&w, mid, json!({ "text": "правка с секретом" })).await;
        mode_on(&w).await;
        assert!(log_rows(&w, "revisions_open").await.is_empty());
        for n in 1..=2usize {
            let (st, r) = revisions(&w, w.conv, mid).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert_eq!(log_rows(&w, "revisions_open").await.len(), n);
        }
        let rows = log_rows(&w, "revisions_open").await;
        let (conv, mode_id, via, detail) = &rows[0];
        assert_eq!(*conv, Some(w.conv));
        assert!(mode_id.is_some(), "запись привязана к режиму");
        assert_eq!(via, "browser");
        let d: Value = serde_json::from_str(detail).unwrap();
        assert!(d["msg_created_at"].as_i64().unwrap() > 0, "{d}");
        assert_eq!(d["msg_author_user_id"], json!(w.author), "{d}");
        assert!(
            !detail.contains(SECRET) && !detail.contains("правка"),
            "в журнале нет текста: {detail}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_revisions_other_conversation_and_purged_are_not_found() {
    timed!(async {
        let w = world().await;
        let mid = send(&w, &w.ck_author, w.conv, "x-0001", SECRET, None).await["id"]
            .as_i64()
            .unwrap();
        mode_on(&w).await;
        let (st, r) = revisions(&w, w.conv + 999, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        author_delete(&w, w.conv, mid).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = revisions(&w, w.conv, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert!(!r.to_string().contains(SECRET), "{r}");
        assert!(log_rows(&w, "revisions_open").await.is_empty());
    })
}
