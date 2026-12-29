//! Личное в беседе заявки: черновики (D-20) и обращения - упоминание, ответ, реакция
//! (D-10) - без строк `im_members` (Фаза 56-10, RCH-01, RCH-13). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::seed_request;
use im_support::http::post;
use im_support::{cookie, seed_room};
use request_chat_support::{react, request_conv, send, sent, set_status, world, World};

async fn exec(ctx: &AppCtx, sql: String) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(&sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

fn number(ctx: &AppCtx, sql: &str) -> i64 {
    ctx.readers
        .acquire()
        .query_row(sql, [], |r| r.get(0))
        .expect("число")
}

async fn ok(w: &World, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}: {r}");
    r
}

// ---- Черновики (D-20) ----

async fn put_draft(w: &World, ck: &str, conv: i64, body: &str) {
    ok(
        w,
        "im_draft_put",
        ck,
        json!({ "conversationId": conv, "body": body }),
    )
    .await;
}

/// Черновик из `request_chat_open`; `null` - нет.
async fn open_draft(w: &World, ck: &str, request: i64) -> Value {
    ok(w, "request_chat_open", ck, json!({ "requestId": request })).await["draft"].clone()
}

async fn listed(w: &World, ck: &str) -> Vec<Value> {
    ok(w, "im_draft_list", ck, json!({})).await["drafts"]
        .as_array()
        .expect("drafts")
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn drafts_of_two_requests_are_separate_and_seen_by_another_session() {
    let w = world().await;
    let other = seed_request(&w.ctx, w.author.id, "repair", "open").await;
    let other_conv = request_conv(&w.ctx, other).await;
    let dialog = ok(
        &w,
        "im_open_dialog",
        &w.author.ck,
        json!({ "peerUserId": w.manager.id }),
    )
    .await["id"]
        .as_i64()
        .expect("диалог");
    put_draft(&w, &w.author.ck, w.conv, "первая заявка").await;
    put_draft(&w, &w.author.ck, other_conv, "вторая заявка").await;
    put_draft(&w, &w.author.ck, dialog, "диалог").await;

    let second = cookie(&w.ctx, w.author.id, Role::Employee).await;
    assert_ne!(second, w.author.ck, "другой сеанс");
    for ck in [&w.author.ck, &second] {
        let a = open_draft(&w, ck, w.request).await;
        assert_eq!(
            (&a["body"], &a["conversationId"]),
            (&json!("первая заявка"), &json!(w.conv))
        );
        let b = open_draft(&w, ck, other).await;
        assert_eq!(
            (&b["body"], &b["conversationId"]),
            (&json!("вторая заявка"), &json!(other_conv))
        );
        let list = listed(&w, ck).await;
        assert_eq!(list.len(), 1, "{list:?}");
        assert_eq!(list[0]["conversationId"], dialog);
    }

    // Отправка стирает черновик только этой заявки.
    sent(&w.ctx, &w.author.ck, w.conv, "dr-0001", "готово").await;
    assert_eq!(open_draft(&w, &second, w.request).await, Value::Null);
    assert_eq!(
        open_draft(&w, &second, other).await["body"],
        "вторая заявка"
    );
    // Пустое тело - это «черновика нет».
    put_draft(&w, &second, other_conv, "").await;
    assert_eq!(open_draft(&w, &w.author.ck, other).await, Value::Null);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_draft_is_served_to_nobody() {
    let w = world().await;
    let secret = "никому не показывать";
    put_draft(&w, &w.author.ck, w.conv, secret).await;
    put_draft(&w, &w.manager.ck, w.conv, "от Менеджера").await;
    ok(
        &w,
        "chatmod_mode_set",
        &w.admin.ck,
        json!({ "enabled": true }),
    )
    .await;
    for p in [&w.admin, &w.system, &w.manager, &w.manager2, &w.participant] {
        for (name, body) in [
            ("request_chat_open", json!({ "requestId": w.request })),
            ("im_draft_list", json!({})),
            ("im_sync", json!({ "conversationIds": [w.conv] })),
            ("im_history", json!({ "conversationId": w.conv })),
        ] {
            let r = ok(&w, name, &p.ck, body).await;
            assert!(!r.to_string().contains(secret), "{name}, {}: {r}", p.name);
        }
    }
    // Расследование черновиков тоже не показывает.
    for name in ["chatmod_conversation_open", "chatmod_history"] {
        let r = ok(&w, name, &w.admin.ck, json!({ "conversationId": w.conv })).await;
        assert!(!r.to_string().contains(secret), "{name}: {r}");
    }
    assert_eq!(
        open_draft(&w, &w.manager.ck, w.request).await["body"],
        "от Менеджера"
    );
    assert_eq!(
        open_draft(&w, &w.author.ck, w.request).await["body"],
        secret
    );
    w.ctx.shutdown.cancel();
}

// ---- Обращения (D-10) ----

fn mention(id: i64) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": [{"type": "paragraph", "content": [
        {"type": "mention", "attrs": {"kind": "user", "userId": id, "label": "имя"}}]}]}})
    .to_string()
}

async fn send_mention(w: &World, ck: &str, cid: &str, id: i64) -> i64 {
    ok(
        w,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "doc": mention(id) }),
    )
    .await["message"]["id"]
        .as_i64()
        .expect("id")
}

async fn edit_mention(w: &World, ck: &str, mid: i64, id: i64) {
    ok(
        w,
        "im_edit",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid, "doc": mention(id) }),
    )
    .await;
}

/// Сводка беседы заявки глазами читателя.
async fn summary(w: &World, ck: &str) -> Value {
    ok(w, "im_sync", ck, json!({ "conversationIds": [w.conv] })).await["conversations"][0]
        ["conversation"]
        .clone()
}

async fn mentions(w: &World, ck: &str) -> i64 {
    summary(w, ck).await["unreadMentionCount"]
        .as_i64()
        .expect("unreadMentionCount")
}

async fn read_all(w: &World, ck: &str) {
    let last = summary(w, ck).await["lastSeq"].clone();
    ok(
        w,
        "im_mark_read",
        ck,
        json!({ "conversationId": w.conv, "upToSeq": last }),
    )
    .await;
}

async fn mentions_seen(w: &World, ck: &str) {
    ok(
        w,
        "im_mentions_seen",
        ck,
        json!({ "conversationId": w.conv }),
    )
    .await;
}

/// Прочтение поимённо, выше курсора: так его оставляют перенос и объединение заявок.
async fn read_by_name(w: &World, mid: i64, user: i64) {
    exec(
        &w.ctx,
        format!("INSERT INTO im_message_reads (message_id, user_id, at_utc) VALUES ({mid}, {user}, NULL)"),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_and_reply_count_in_a_muted_request() {
    let w = world().await;
    let me = &w.participant;
    let own = sent(&w.ctx, &me.ck, w.conv, "mm-0001", "моё").await;
    ok(
        &w,
        "im_mute",
        &me.ck,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    sent(&w.ctx, &w.author.ck, w.conv, "mm-0002", "без обращения").await;
    assert_eq!(mentions(&w, &me.ck).await, 0);

    send_mention(&w, &w.author.ck, "mm-0003", me.id).await;
    let s = summary(&w, &me.ck).await;
    assert_eq!(
        (&s["muted"], &s["unreadMentionCount"]),
        (&json!(true), &json!(1)),
        "{s}"
    );
    let reply = json!({ "conversationId": w.conv, "clientMsgId": "mm-0004", "text": "ответ",
                        "replyToId": own });
    ok(&w, "im_send", &w.manager.ck, reply).await;
    let s = summary(&w, &me.ck).await;
    assert_eq!(
        (&s["unreadCount"], &s["unreadMentionCount"]),
        (&json!(3), &json!(2)),
        "{s}"
    );

    // Обращение личное: у остальных его нет.
    for p in [&w.author, &w.manager, &w.manager2, &w.admin, &w.system] {
        assert_eq!(mentions(&w, &p.ck).await, 0, "{}", p.name);
    }
    read_all(&w, &me.ck).await;
    assert_eq!(mentions(&w, &me.ck).await, 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_added_by_edit_counts_once() {
    let w = world().await;
    let (read, unread) = (&w.participant, &w.manager2);
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "me-0001", "без обращения").await;
    read_all(&w, &read.ck).await;

    edit_mention(&w, &w.author.ck, mid, read.id).await;
    assert_eq!(mentions(&w, &read.ck).await, 1, "прочитал до правки");
    read_all(&w, &read.ck).await;
    assert_eq!(mentions(&w, &read.ck).await, 1, "до просмотра остаётся");
    mentions_seen(&w, &read.ck).await;
    assert_eq!(mentions(&w, &read.ck).await, 0);

    // Не читавший видит обращение один раз, и чтение его гасит.
    edit_mention(&w, &w.author.ck, mid, unread.id).await;
    assert_eq!(mentions(&w, &unread.ck).await, 1, "не читал до правки");
    read_all(&w, &unread.ck).await;
    assert_eq!(mentions(&w, &unread.ck).await, 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn message_read_by_name_is_read_for_mentions() {
    let w = world().await;
    let me = &w.participant;
    let first = send_mention(&w, &w.author.ck, "mn-0001", me.id).await;
    let second = sent(&w.ctx, &w.author.ck, w.conv, "mn-0002", "без обращения").await;
    assert_eq!(mentions(&w, &me.ck).await, 1);
    read_by_name(&w, first, me.id).await;
    read_by_name(&w, second, me.id).await;
    assert_eq!(
        summary(&w, &me.ck).await["lastReadSeq"],
        0,
        "курсор на месте"
    );
    assert_eq!(mentions(&w, &me.ck).await, 0, "прочитано поимённо");

    // Обращение, добавленное правкой прочитанного поимённо.
    edit_mention(&w, &w.author.ck, second, me.id).await;
    assert_eq!(mentions(&w, &me.ck).await, 1);
    read_all(&w, &me.ck).await;
    assert_eq!(mentions(&w, &me.ck).await, 1, "курсор обогнал: счёт тот же");
    mentions_seen(&w, &me.ck).await;
    assert_eq!(mentions(&w, &me.ck).await, 0);
    w.ctx.shutdown.cancel();
}

async fn reactions(w: &World, ck: &str, body: Value) -> Vec<Value> {
    ok(w, "im_reactions_unread", ck, body).await["items"]
        .as_array()
        .expect("items")
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reaction_is_personal_and_absent_from_the_common_list() {
    let w = world().await;
    let by_id = json!({ "conversationId": w.conv });
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "re-0001", "квитанция").await;
    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    // Такая же реакция в комнате: общий список не пуст сам по себе.
    let room = seed_room(&w.ctx, w.author.id, "Склад", &[w.manager.id]).await;
    let in_room = sent(&w.ctx, &w.author.ck, room, "re-0002", "в комнате").await;
    let (st, r) = react(&w.ctx, &w.manager.ck, room, in_room, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");

    assert_eq!(summary(&w, &w.author.ck).await["unreadReactionCount"], 1);
    let got = reactions(&w, &w.author.ck, by_id.clone()).await;
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0]["messageId"], mid);
    assert_eq!(got[0]["reactorFullName"], w.manager.name);
    assert_eq!(got[0]["messagePreview"], "квитанция");
    // Link и раздел «Чат» спрашивают без беседы: значок без беседы не появится.
    let common = reactions(&w, &w.author.ck, json!({})).await;
    assert_eq!(common.len(), 1, "{common:?}");
    assert_eq!(common[0]["conversationId"], room);
    let list = ok(&w, "im_list", &w.author.ck, json!({})).await;
    let ids: Vec<&Value> = list["conversations"]
        .as_array()
        .expect("conversations")
        .iter()
        .map(|c| &c["id"])
        .collect();
    assert_eq!(ids, [&json!(room)]);

    for p in [&w.manager, &w.participant, &w.admin, &w.outsider] {
        let r = reactions(&w, &p.ck, by_id.clone()).await;
        assert!(r.is_empty(), "{}: {r:?}", p.name);
    }

    // Просмотр - не запись в беседу: он работает и в закрытой заявке.
    set_status(&w.ctx, w.request, "completed").await;
    assert_eq!(reactions(&w, &w.author.ck, by_id.clone()).await.len(), 1);
    ok(
        &w,
        "im_reactions_seen",
        &w.author.ck,
        json!({ "conversationId": w.conv, "messageIds": [mid] }),
    )
    .await;
    assert!(reactions(&w, &w.author.ck, by_id).await.is_empty());
    assert_eq!(summary(&w, &w.author.ck).await["unreadReactionCount"], 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_participant_gets_no_personal_signs() {
    let w = world().await;
    let me = &w.participant;
    let by_id = json!({ "conversationId": w.conv });
    let mid = sent(&w.ctx, &me.ck, w.conv, "rp-0001", "моё").await;
    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(reactions(&w, &me.ck, by_id.clone()).await.len(), 1);

    exec(
        &w.ctx,
        format!("DELETE FROM request_participants WHERE user_id = {}", me.id),
    )
    .await;
    assert!(reactions(&w, &me.ck, by_id).await.is_empty(), "прежняя");
    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "🔥", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(
        number(&w.ctx, "SELECT COUNT(*) FROM im_reaction_unread"),
        1,
        "новая реакция ему не заводится"
    );
    let (st, _) = send(&w.ctx, &me.ck, w.conv, "rp-0002", "ещё").await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    w.ctx.shutdown.cancel();
}
