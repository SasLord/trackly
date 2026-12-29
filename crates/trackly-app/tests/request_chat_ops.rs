//! Операции в беседе заявки: закреп и упоминания (Фаза 56-05, D-12, D-14, D-30), доступ на
//! каждом маршруте, закрытая заявка (D-17), перенесённые сообщения (D-28, Фаза 56-10).
//! Сюда перенесён смысл проверок прежнего чата: доступ, отправка, повтор, HTTP.
//! Имена вымышленные.

use std::collections::BTreeSet;

use axum::http::StatusCode;
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::dto::im::ImMessagePinRequestDto;
use trackly_core::auth::Role;
use trackly_core::domain::im::IM_MAX_TEXT_CHARS;
use trackly_core::error::AppError;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::ident;
use chat_support::{message, seed_request, soft_delete_request};
use im_support::http::post;
use im_support::{
    build_ctx, cookie, count_messages, create_request_conversation, seed_room, seed_user,
};
use request_chat_support::{
    delete, edit, migrate_seeded, react, ready, request_conv, send, sent, set_status, world,
    Person, World,
};

async fn pin(w: &World, ck: &str, mid: Option<i64>) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_message_pin",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await
}

/// (id закреплённого, кто закрепил) из базы.
fn pinned(ctx: &AppCtx, conv: i64) -> (Option<i64>, Option<i64>) {
    ctx.readers
        .acquire()
        .query_row(
            "SELECT pinned_message_id, pinned_by_user_id FROM im_conversations WHERE id = ?1",
            [conv],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .expect("закреп")
        .expect("беседа")
}

fn mention(attrs: Value) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "mention", "attrs": attrs}]}]}})
    .to_string()
}

fn mention_user(id: i64, label: &str) -> String {
    mention(json!({ "kind": "user", "userId": id, "label": label }))
}

fn mention_all() -> String {
    mention(json!({ "kind": "all", "label": "все" }))
}

async fn send_doc(w: &World, ck: &str, cid: &str, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "doc": doc }),
    )
    .await
}

async fn edit_doc(w: &World, ck: &str, mid: i64, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_edit",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid, "doc": doc }),
    )
    .await
}

/// Документ отклонён и при отправке, и при правке; в беседе ничего не изменилось.
async fn assert_doc_rejected(w: &World, ck: &str, tag: &str, doc: &str) -> [String; 2] {
    let mid = sent(&w.ctx, ck, w.conv, &format!("{tag}-own"), "исходный").await;
    let before = count_messages(&w.ctx, w.conv).await;
    let (sst, sr) = send_doc(w, ck, &format!("{tag}-doc"), doc).await;
    let (est, er) = edit_doc(w, ck, mid, doc).await;
    for (name, st, r) in [("send", sst, &sr), ("edit", est, &er)] {
        assert_eq!(st, StatusCode::BAD_REQUEST, "{tag} {name}: {r}");
        assert_eq!(r["details"]["field"], json!("doc"), "{tag} {name}: {r}");
    }
    assert_eq!(count_messages(&w.ctx, w.conv).await, before, "{tag}");
    let body: String = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT body_text FROM im_messages WHERE id = ?1",
            [mid],
            |r| r.get(0),
        )
        .expect("текст");
    assert_eq!(body, "исходный", "{tag}: правка не прошла");
    [sr.to_string(), er.to_string()]
}

// ---- Закреп (D-14) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_manager_ok() {
    let w = world().await;
    let first = sent(&w.ctx, &w.author.ck, w.conv, "pm-0001", "первое").await;
    let second = sent(&w.ctx, &w.participant.ck, w.conv, "pm-0002", "второе").await;

    let (st, r) = pin(&w, &w.manager.ck, Some(first)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(first), Some(w.manager.id)));

    // Второй закреп заменяет первый: он в беседе один.
    let (st, r) = pin(&w, &w.admin.ck, Some(second)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(second), Some(w.admin.id)));

    // Открепляет не только тот, кто закрепил.
    let (st, r) = pin(&w, &w.manager2.ck, None).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));

    // Системный «Администратор» десктопа (D-30).
    let (st, r) = pin(&w, &w.system.ck, Some(first)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(first), Some(w.system.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_employee_403() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "pe-0001", "своё").await;
    for p in [&w.author, &w.participant] {
        let (st, r) = pin(&w, &p.ck, Some(mid)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{}: {r}", p.name);
    }
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));

    let (st, _) = pin(&w, &w.manager.ck, Some(mid)).await;
    assert_eq!(st, StatusCode::OK);
    for p in [&w.author, &w.participant] {
        let (st, r) = pin(&w, &p.ck, None).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "открепить, {}: {r}", p.name);
    }
    assert_eq!(pinned(&w.ctx, w.conv), (Some(mid), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

/// Роль берётся из базы, а не из личности вызывающего.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_uses_role_from_db() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "pr-0001", "текст").await;
    let req = ImMessagePinRequestDto {
        conversation_id: w.conv,
        message_id: Some(mid),
    };
    let res = w
        .ctx
        .im
        .message_pin(&ident(w.author.id, Role::Admin), &req)
        .await;
    assert!(matches!(res, Err(AppError::Forbidden)), "{res:?}");
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));
    w.ctx
        .im
        .message_pin(&ident(w.manager.id, Role::Employee), &req)
        .await
        .expect("Менеджер по базе");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(mid), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_closed_403() {
    let w = world().await;
    let kept = sent(&w.ctx, &w.author.ck, w.conv, "pc-0001", "закреплено").await;
    let other = sent(&w.ctx, &w.author.ck, w.conv, "pc-0002", "другое").await;
    let (st, _) = pin(&w, &w.manager.ck, Some(kept)).await;
    assert_eq!(st, StatusCode::OK);
    for status in ["completed", "rejected", "cancelled"] {
        set_status(&w.ctx, w.request, status).await;
        for p in [&w.manager, &w.admin, &w.system] {
            for mid in [Some(other), None] {
                let (st, r) = pin(&w, &p.ck, mid).await;
                assert_eq!(st, StatusCode::FORBIDDEN, "{status}/{}: {r}", p.name);
            }
        }
    }
    assert_eq!(pinned(&w.ctx, w.conv), (Some(kept), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_outsider_404() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "po-0001", "текст").await;
    for m in [Some(mid), None] {
        let (st, r) = pin(&w, &w.outsider.ck, m).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    }
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));
    w.ctx.shutdown.cancel();
}

// ---- Упоминания (D-12, D-30) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_insiders_ok() {
    let w = world().await;
    let targets = [&w.admin, &w.manager, &w.manager2, &w.author, &w.participant];
    for (n, p) in targets.into_iter().enumerate() {
        // Подпись клиента не доверяется: в сообщение попадает имя из базы.
        let doc = mention_user(p.id, "Подмена");
        let (st, r) = send_doc(&w, &w.author.ck, &format!("mi-{n:04}"), &doc).await;
        assert_eq!(st, StatusCode::OK, "{}: {r}", p.name);
        let body = r["message"]["bodyText"].as_str().expect("текст");
        assert!(body.contains(p.name), "{body}");
        assert!(!body.contains("Подмена"), "{body}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_all_rejected() {
    let w = world().await;
    for (tag, p) in [
        ("ma-adm", &w.admin),
        ("ma-mgr", &w.manager),
        ("ma-aut", &w.author),
        ("ma-sys", &w.system),
    ] {
        assert_doc_rejected(&w, &p.ck, tag, &mention_all()).await;
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_system_rejected() {
    let w = world().await;
    let doc = mention_user(w.system.id, w.system.name);
    assert_doc_rejected(&w, &w.author.ck, "ms-aut", &doc).await;
    assert_doc_rejected(&w, &w.admin.ck, "ms-adm", &doc).await;
    w.ctx.shutdown.cancel();
}

/// Посторонний, системный и несуществующий получают один и тот же отказ.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_outsider_rejected() {
    let w = world().await;
    let outsider = mention_user(w.outsider.id, w.outsider.name);
    let missing = mention_user(987_654, "Никто");
    let system = mention_user(w.system.id, w.system.name);
    let a = assert_doc_rejected(&w, &w.manager.ck, "mo-out", &outsider).await;
    let b = assert_doc_rejected(&w, &w.manager.ck, "mo-mis", &missing).await;
    let c = assert_doc_rejected(&w, &w.manager.ck, "mo-sys", &system).await;
    assert_eq!(a, b, "по ответу виден посторонний");
    assert_eq!(a, c, "по ответу виден системный");
    w.ctx.shutdown.cancel();
}

/// Текст и упоминания по порядку.
fn text_with_mentions(text: &str, ids: &[i64]) -> String {
    let mut content = vec![json!({ "type": "text", "text": text })];
    content.extend(ids.iter().map(|id| {
        json!({ "type": "mention", "attrs": { "kind": "user", "userId": id, "label": "имя" } })
    }));
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": content}]}})
    .to_string()
}

/// Строки упоминаний сообщения: (таблица, кому, rev).
fn mention_rows(w: &World, mid: i64) -> Vec<(String, i64, i64)> {
    let conn = w.ctx.readers.acquire();
    let mut st = conn
        .prepare(
            "SELECT 'есть', user_id, rev FROM im_mentions WHERE message_id = ?1 \
             UNION ALL SELECT 'правкой', user_id, rev FROM im_mention_unread WHERE message_id = ?1 \
             UNION ALL SELECT 'нет в беседе', user_id, 0 FROM im_mention_absent \
                        WHERE message_id = ?1 ORDER BY 1, 2",
        )
        .unwrap();
    let rows = st
        .query_map([mid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap();
    rows.collect::<Result<_, _>>().unwrap()
}

/// BE-WR-03: упомянутый потерял доступ к заявке или отключён - автор всё равно правит своё
/// сообщение, повторного уведомления нет. Новые упоминания проверяются как прежде.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_keeps_mention_of_someone_who_lost_access() {
    for lost in [
        "DELETE FROM request_participants WHERE user_id = ?1",
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        "UPDATE users SET is_active = 0, deleted_at_utc = 5 WHERE id = ?1",
    ] {
        let w = world().await;
        let (kept, fresh) = (w.participant.id, w.manager.id);
        let doc = text_with_mentions("опечатак ", &[kept]);
        let (st, r) = send_doc(&w, &w.author.ck, "ek-0001", &doc).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let before = mention_rows(&w, mid);
        assert_eq!(before.len(), 1, "{before:?}");
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(lost, [kept])
                    .map_err(trackly_infra::error_conversions::map_rusqlite)
            })
            .await
            .expect("доступ снят");

        let fixed = text_with_mentions("опечатка ", &[kept]);
        let (st, r) = edit_doc(&w, &w.author.ck, mid, &fixed).await;
        assert_eq!(st, StatusCode::OK, "{lost}: {r}");
        let body = r["bodyText"].as_str().expect("текст");
        assert!(body.contains("опечатка") && body.contains(w.participant.name));
        assert_eq!(
            mention_rows(&w, mid),
            before,
            "{lost}: повторное уведомление"
        );

        // Подменённый номер, которого в сохранённой версии нет: отказ тот же, что при отправке.
        let [_, refused] = assert_doc_rejected(
            &w,
            &w.author.ck,
            "ek-0002",
            &text_with_mentions("новое ", &[w.outsider.id]),
        )
        .await;
        for ids in [
            vec![w.outsider.id],
            vec![kept, w.outsider.id],
            vec![kept, w.system.id],
            vec![kept, 987_654],
        ] {
            let (st, r) = edit_doc(&w, &w.author.ck, mid, &text_with_mentions("ещё ", &ids)).await;
            assert_eq!(
                (st, r.to_string()),
                (StatusCode::BAD_REQUEST, refused.clone()),
                "{ids:?}"
            );
        }
        // Чужое сообщение и чужая беседа сохранённых упоминаний не дают.
        let doc = text_with_mentions("от Менеджера ", &[w.admin.id]);
        let (_, r) = send_doc(&w, &w.manager.ck, "ek-0003", &doc).await;
        let foreign = r["message"]["id"].as_i64().unwrap();
        let (st, _) = edit_doc(&w, &w.author.ck, foreign, &doc).await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        // Новое упоминание рядом с сохранённым доходит только новому.
        let both = text_with_mentions("опечатка ", &[kept, fresh]);
        let (st, r) = edit_doc(&w, &w.author.ck, mid, &both).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let rows = mention_rows(&w, mid);
        assert!(
            rows.contains(&before[0]) && rows.iter().any(|r| r.1 == fresh),
            "{rows:?}"
        );

        // Снятое правкой упоминание вернуть уже нельзя: в сохранённой версии его нет.
        let (st, r) = edit_doc(&w, &w.author.ck, mid, &text_with_mentions("без имени", &[])).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = edit_doc(&w, &w.author.ck, mid, &fixed).await;
        assert_eq!(
            (st, r.to_string()),
            (StatusCode::BAD_REQUEST, refused.clone()),
            "{lost}"
        );
        w.ctx.shutdown.cancel();
    }
}

/// В комнате правило прежнее: упоминание вышедшего и отключённого отклоняется и при правке.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn room_edit_still_rejects_mention_of_disabled_leaver() {
    let w = world().await;
    let kept = w.participant.id;
    let room = seed_room(&w.ctx, w.author.id, "Склад", &[kept]).await;
    let doc = text_with_mentions("текст ", &[kept]);
    let body = json!({ "conversationId": room, "clientMsgId": "rk-0001", "doc": doc });
    let (st, r) = post(&w.ctx, "im_send", &w.author.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mid = r["message"]["id"].as_i64().unwrap();
    w.ctx
        .writer
        .execute(move |conn| {
            let map = trackly_infra::error_conversions::map_rusqlite;
            conn.execute(
                "UPDATE im_members SET left_at_utc = 5, left_seq = 1 WHERE user_id = ?1",
                [kept],
            )
            .map_err(map)?;
            conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [kept])
                .map_err(map)
        })
        .await
        .expect("отключён");
    let doc = text_with_mentions("правка ", &[kept]);
    let body = json!({ "conversationId": room, "messageId": mid, "doc": doc });
    let (st, r) = post(&w.ctx, "im_edit", &w.author.ck, body).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    w.ctx.shutdown.cancel();
}

// ---- Основа тестов ----

/// Запуск уже перенёс переписку, а обычные операции идут через общие маршруты.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn support_world_is_ready() {
    let w = world().await;
    ready(&w.ctx).await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "sw-0001", "текст").await;
    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = edit(&w.ctx, &w.author.ck, w.conv, mid, "правка").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = send(&w.ctx, &w.outsider.ck, w.conv, "sw-0002", "чужое").await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    w.ctx.shutdown.cancel();
}

// ---- Обычные операции (RCH-01) ----

fn text_of(r: &Value) -> &str {
    r["message"]["bodyText"].as_str().expect("bodyText")
}

/// Сообщение глазами читателя.
async fn seen_message(w: &World, ck: &str, mid: i64) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_history",
        ck,
        json!({ "conversationId": w.conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .find(|m| m["id"] == mid)
        .unwrap_or_else(|| panic!("нет сообщения {mid}: {r}"))
        .clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn insiders_run_every_message_operation() {
    let w = world().await;
    for (n, p) in [&w.author, &w.participant, &w.manager, &w.admin, &w.system]
        .into_iter()
        .enumerate()
    {
        let rich = json!({"v": 1, "doc": {"type": "doc", "content": [
            {"type": "paragraph", "content": [
                {"type": "text", "text": "важно", "marks": [{"type": "bold"}]}]}]}})
        .to_string();
        let (st, r) = send_doc(&w, &p.ck, &format!("io-{n}-doc"), &rich).await;
        assert_eq!(st, StatusCode::OK, "{}: {r}", p.name);
        assert_eq!(text_of(&r), "важно");
        assert!(r.to_string().contains("bold"), "оформление на месте: {r}");
        let mid = r["message"]["id"].as_i64().expect("id");

        // Ответ виден второй стороне вместе с цитатой.
        let other = if p.id == w.manager.id {
            &w.author
        } else {
            &w.manager
        };
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &other.ck,
            json!({ "conversationId": w.conv, "clientMsgId": format!("io-{n}-rep"),
                    "text": "принято", "replyToId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let reply = seen_message(&w, &p.ck, r["message"]["id"].as_i64().unwrap()).await;
        assert_eq!(reply["replyTo"]["id"], mid, "{reply}");
        assert_eq!(reply["replyTo"]["preview"], "важно", "{reply}");

        // Не больше трёх реакций: четвёртая снимает самую старую.
        for e in ["👍", "🔥", "🎉", "✅"] {
            let (st, r) = react(&w.ctx, &p.ck, w.conv, mid, e, true).await;
            assert_eq!(st, StatusCode::OK, "{e}: {r}");
        }
        let got = seen_message(&w, &other.ck, mid).await["reactions"].to_string();
        assert!(!got.contains("👍"), "{got}");
        for e in ["🔥", "🎉", "✅"] {
            assert!(got.contains(e), "{e}: {got}");
        }

        let (st, r) = edit(&w.ctx, &p.ck, w.conv, mid, "исправлено").await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(
            seen_message(&w, &other.ck, mid).await["bodyText"],
            "исправлено"
        );
        let (st, r) = delete(&w.ctx, &p.ck, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let gone = seen_message(&w, &other.ck, mid).await;
        assert_eq!(
            (&gone["deleted"], &gone["bodyText"]),
            (&json!(true), &json!(""))
        );
    }
    w.ctx.shutdown.cancel();
}

/// Повтор с тем же `clientMsgId` - то же сообщение, даже если заявку успели закрыть.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repeated_client_id_is_the_same_message() {
    let w = world().await;
    let ck = &w.author.ck;
    let (st, first) = send(&w.ctx, ck, w.conv, "same-0001", "первое").await;
    assert_eq!(st, StatusCode::OK, "{first}");
    assert_eq!(first["replay"], false);
    let assert_replay = |r: &Value| {
        assert_eq!(r["replay"], true, "{r}");
        assert_eq!(r["message"]["id"], first["message"]["id"]);
        assert_eq!(r["message"]["clientMsgId"], "same-0001");
        assert_eq!(text_of(r), "первое", "текст повтора не берётся");
    };
    let (st, r) = send(&w.ctx, ck, w.conv, "same-0001", "другое").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_replay(&r);
    assert_eq!(count_messages(&w.ctx, w.conv).await, 1);

    // Id отправки видит только её автор.
    let mid = first["message"]["id"].as_i64().unwrap();
    for p in [&w.author, &w.participant, &w.manager, &w.admin] {
        let own = seen_message(&w, &p.ck, mid).await["clientMsgId"] == "same-0001";
        assert_eq!(own, p.id == w.author.id, "{}", p.name);
    }

    // Ключ - автор и беседа вместе с id.
    let other = seed_request(&w.ctx, w.author.id, "repair", "open").await;
    let other_conv = request_conv(&w.ctx, other).await;
    let a = sent(&w.ctx, &w.manager.ck, w.conv, "same-0001", "второе").await;
    let b = sent(&w.ctx, ck, other_conv, "same-0001", "третье").await;
    assert!(a != b && first["message"]["id"] != a && first["message"]["id"] != b);
    for bad in [&"x".repeat(65)[..], "a b"] {
        let (st, r) = send(&w.ctx, ck, w.conv, bad, "текст").await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    }
    assert_eq!(count_messages(&w.ctx, w.conv).await, 2);

    set_status(&w.ctx, w.request, "completed").await;
    let (st, r) = send(&w.ctx, ck, w.conv, "same-0001", "первое").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_replay(&r);
    let (st, r) = send(&w.ctx, ck, w.conv, "same-0002", "новое").await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{r}");
    assert_eq!(count_messages(&w.ctx, w.conv).await, 2);
    w.ctx.shutdown.cancel();
}

/// Обрезка пробелов, предел длины и пустое сообщение; одни файлы без текста отправить можно
/// (`request_chat_files`).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn text_is_trimmed_limited_and_not_empty() {
    let w = world().await;
    let ck = &w.author.ck;
    let (st, r) = send(&w.ctx, ck, w.conv, "tx-0001", "  привет \r\n мир  ").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(text_of(&r), "привет \n мир");

    let longest = "я".repeat(IM_MAX_TEXT_CHARS);
    let (st, r) = send(&w.ctx, ck, w.conv, "tx-0002", &format!(" {longest} ")).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(text_of(&r), longest);

    for (i, bad) in [format!("{longest}я"), String::new(), " \n\t ".into()]
        .iter()
        .enumerate()
    {
        let (st, r) = send(&w.ctx, ck, w.conv, &format!("tx-01{i:02}"), bad).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{i}: {r}");
    }
    assert_eq!(count_messages(&w.ctx, w.conv).await, 2);
    w.ctx.shutdown.cancel();
}

// ---- Доступ на каждом маршруте (T-56-10-01) ----

/// По запросу на каждый маршрут `im_*`, которому клиент называет беседу или сообщение.
fn addressed_routes(conv: i64, mid: i64, user: i64) -> Vec<(&'static str, Value)> {
    let c = || json!({ "conversationId": conv });
    let m = || json!({ "conversationId": conv, "messageId": mid });
    let u = || json!({ "conversationId": conv, "userId": user });
    vec![
        (
            "im_send",
            json!({ "conversationId": conv, "clientMsgId": format!("rt-{mid:06}"), "text": "текст" }),
        ),
        ("im_history", c()),
        (
            "im_members_add",
            json!({ "conversationId": conv, "userIds": [user] }),
        ),
        ("im_member_remove", u()),
        ("im_leave", c()),
        ("im_room_return", c()),
        ("im_room_open_to_all", c()),
        ("im_transfer_author", u()),
        ("im_members_list", c()),
        ("im_pin", json!({ "conversationId": conv, "pinned": true })),
        (
            "im_edit",
            json!({ "conversationId": conv, "messageId": mid, "text": "правка" }),
        ),
        (
            "im_react",
            json!({ "conversationId": conv, "messageId": mid, "emoji": "👍", "present": true }),
        ),
        (
            "im_reactions_seen",
            json!({ "conversationId": conv, "messageIds": [mid] }),
        ),
        ("im_mentions_seen", c()),
        ("im_mention_notices", c()),
        ("im_mention_notice_hide", m()),
        ("im_message_pin", m()),
        (
            "im_forward",
            json!({ "sourceConversationId": conv, "messageId": mid,
                    "targets": [{ "conversationId": conv, "clientMsgId": format!("rf-{mid:06}") }] }),
        ),
        ("im_message_info", m()),
        (
            "im_mark_read",
            json!({ "conversationId": conv, "upToSeq": 1 }),
        ),
        (
            "im_draft_put",
            json!({ "conversationId": conv, "body": "заготовка" }),
        ),
        ("im_hide", c()),
        ("im_mute", json!({ "conversationId": conv, "muted": true })),
        (
            "im_typing",
            // Повтор с того же места ограничитель отбрасывает раньше проверки доступа, поэтому
            // место у каждого запроса своё.
            json!({ "conversationId": conv, "state": "typing", "device": format!("d{mid}") }),
        ),
        ("im_delete", m()),
    ]
}

/// Списки с фильтром по беседе: недоступная заявка, как и несуществующая, в них просто
/// отсутствует. Отказ здесь отличал бы одну от другой.
fn filtered_lists(conv: i64) -> Vec<(&'static str, &'static str, Value)> {
    vec![
        (
            "im_sync",
            "conversations",
            json!({ "conversationIds": [conv], "cursors": [{ "conversationId": conv, "rev": 0 }] }),
        ),
        (
            "im_reactions_unread",
            "items",
            json!({ "conversationId": conv }),
        ),
    ]
}

/// Ни беседу, ни сообщение клиент этим маршрутам не называет.
const WITHOUT_ADDRESS: &[&str] = &[
    "im_people_search",
    "im_open_dialog",
    "im_room_create",
    "im_everyone_overview",
    "im_search",
    "im_list",
    "im_draft_list",
    "im_emoji_recent_list",
    "im_emoji_use",
    "im_presence_snapshot",
];

/// Маршруты `im_*` роутера, о которых тест не знает, и строки теста без маршрута.
fn route_gaps(router: &str) -> Vec<String> {
    let source: BTreeSet<&str> = router
        .split("\"/api/v1/")
        .skip(1)
        .filter_map(|p| p.split('"').next())
        .filter(|r| r.starts_with("im_"))
        .collect();
    let known: Vec<&str> = addressed_routes(1, 1, 1)
        .iter()
        .map(|(r, _)| *r)
        .chain(filtered_lists(1).iter().map(|(r, _, _)| *r))
        .chain(WITHOUT_ADDRESS.iter().copied())
        .collect();
    let set: BTreeSet<&str> = known.iter().copied().collect();
    let mut out: Vec<String> = source
        .symmetric_difference(&set)
        .map(ToString::to_string)
        .collect();
    if set.len() != known.len() {
        out.push("маршрут описан дважды".to_string());
    }
    out
}

const ROUTER: &str = include_str!("../src/http/im.rs");

#[test]
fn new_route_without_a_row_is_noticed() {
    assert_eq!(route_gaps(ROUTER), Vec::<String>::new());
    let added = format!("{ROUTER}\n.route(\n \"/api/v1/im_new_thing\",\n post(h))");
    assert_eq!(route_gaps(&added), ["im_new_thing"]);
    let lost = ROUTER.replace("\"/api/v1/im_mute\"", "\"/api/v1/other\"");
    assert_ne!(lost, ROUTER);
    assert_eq!(route_gaps(&lost), ["im_mute"]);
}

/// Ответы всех адресных маршрутов; каждый обязан быть 404.
async fn all_404(w: &World, p: &Person, conv: i64, mid: i64, what: &str) -> Vec<Value> {
    let mut out = Vec::new();
    for (name, body) in addressed_routes(conv, mid, w.manager2.id) {
        let (st, r) = post(&w.ctx, name, &p.ck, body).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{what}, {name}, {}: {r}", p.name);
        out.push(r);
    }
    for (name, key, body) in filtered_lists(conv) {
        let (st, r) = post(&w.ctx, name, &p.ck, body).await;
        assert_eq!(st, StatusCode::OK, "{what}, {name}: {r}");
        assert_eq!(r[key], json!([]), "{what}, {name}, {}: {r}", p.name);
    }
    out
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsider_404_every_route() {
    assert_eq!(route_gaps(ROUTER), Vec::<String>::new());
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ot-0001", "квитанция").await;
    let before = state(&w);
    let denied = all_404(&w, &w.outsider, w.conv, mid, "чужая").await;
    assert_eq!(state(&w), before, "посторонний ничего не изменил");

    // Те же запросы имеющего доступ доходят до беседы: 404 выше дал именно доступ.
    for n in 0..addressed_routes(1, 1, 1).len() {
        let own = sent(
            &w.ctx,
            &w.manager.ck,
            w.conv,
            &format!("ot-m-{n:04}"),
            "своё",
        )
        .await;
        let (name, body) = addressed_routes(w.conv, own, w.manager2.id).swap_remove(n);
        let (st, r) = post(&w.ctx, name, &w.manager.ck, body.clone()).await;
        // В заявке нет выхода, поэтому и возвращаться некуда никому.
        let expected_404 = name == "im_room_return";
        assert_eq!(st == StatusCode::NOT_FOUND, expected_404, "{name}: {r}");
        // Без сеанса - 401.
        let (st, r) = post(&w.ctx, name, "", body).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{name}: {r}");
    }

    // Чужая заявка неотличима от удалённой, а удалённая закрыта и для своих.
    soft_delete_request(&w.ctx, w.request).await;
    let missing = all_404(&w, &w.outsider, w.conv, mid, "удалённая").await;
    assert_eq!(denied, missing);
    for p in [&w.author, &w.manager, &w.admin, &w.system] {
        all_404(&w, p, w.conv, mid, "удалённая").await;
    }
    w.ctx.shutdown.cancel();
}

/// У регистрации в домене переписки нет ни для кого.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_has_no_chat() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ad-0001", "текст").await;
    let ad = seed_request(&w.ctx, w.author.id, "ad_register", "open").await;
    // Сама программа такой беседы не заводит; здесь она есть, и всё равно закрыта.
    let conv = create_request_conversation(&w.ctx, ad, w.author.id).await;
    for p in [&w.author, &w.manager, &w.admin, &w.system] {
        all_404(&w, p, conv, mid, "ad_register").await;
    }
    w.ctx.shutdown.cancel();
}

// ---- Закрытая заявка (D-17, T-56-10-02) ----

/// Всё, что операции меняют в беседах, одной строкой.
fn state(w: &World) -> String {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT (SELECT group_concat(id || ':' || last_seq || ':' || \
                            COALESCE(pinned_message_id, 0)) FROM im_conversations) \
                 || '|' || (SELECT group_concat(id || ':' || rev || ':' || body_text || ':' || \
                            COALESCE(deleted_at_utc, 0)) FROM im_messages) \
                 || '|' || (SELECT COUNT(*) FROM im_reactions) \
                 || '|' || (SELECT COUNT(*) FROM im_drafts) \
                 || '|' || (SELECT COUNT(*) FROM im_members) \
                 || '|' || (SELECT COUNT(*) FROM im_reader_state)",
            [],
            |r| r.get(0),
        )
        .expect("состояние")
}

/// Шесть операций записи человека `p` над его же сообщением `mid`.
fn six_writes(conv: i64, mid: i64) -> Vec<(&'static str, Value)> {
    let names = [
        "im_send",
        "im_edit",
        "im_delete",
        "im_react",
        "im_message_pin",
        "im_draft_put",
    ];
    // Удаление последним: в открытой заявке остальным нужно живое сообщение.
    let mut out: Vec<_> = addressed_routes(conv, mid, 1)
        .into_iter()
        .filter(|(r, _)| names.contains(r))
        .collect();
    out.sort_by_key(|(r, _)| *r == "im_delete");
    assert_eq!(out.len(), names.len());
    out
}

async fn assert_closed(status: &'static str) {
    let w = world().await;
    let mut own = Vec::new();
    for (n, p) in [&w.author, &w.participant, &w.manager, &w.admin, &w.system]
        .into_iter()
        .enumerate()
    {
        let mid = sent(&w.ctx, &p.ck, w.conv, &format!("cl-{n:04}"), "до закрытия").await;
        let (st, r) = react(&w.ctx, &p.ck, w.conv, mid, "🔥", true).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        own.push((p, mid));
    }
    set_status(&w.ctx, w.request, status).await;
    let before = state(&w);
    for (p, mid) in &own {
        for (name, body) in six_writes(w.conv, *mid) {
            let (st, r) = post(&w.ctx, name, &p.ck, body).await;
            assert_eq!(
                st,
                StatusCode::FORBIDDEN,
                "{status}, {name}, {}: {r}",
                p.name
            );
        }
        let (st, r) = react(&w.ctx, &p.ck, w.conv, *mid, "🔥", false).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{status}, снять реакцию: {r}");
        let (st, r) = pin(&w, &p.ck, None).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{status}, открепить: {r}");
    }
    assert_eq!(state(&w), before, "{status}: ничего не записано");

    // Читать, смотреть «Информацию» и пересылать наружу можно.
    for (p, mid) in &own {
        for name in ["im_history", "im_message_info"] {
            let body = json!({ "conversationId": w.conv, "messageId": mid });
            let (st, r) = post(&w.ctx, name, &p.ck, body).await;
            assert_eq!(st, StatusCode::OK, "{status}, {name}, {}: {r}", p.name);
        }
        // У системного «Администратора» раздела «Чат» и своих бесед нет (D-15).
        if p.id == w.system.id {
            continue;
        }
        let room = seed_room(&w.ctx, p.id, "Своя", &[w.outsider.id]).await;
        let (st, r) = post(
            &w.ctx,
            "im_forward",
            &p.ck,
            json!({ "sourceConversationId": w.conv, "messageId": mid,
                    "targets": [{ "conversationId": room, "clientMsgId": "cl-fwd-1" }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{status}, пересылка: {r}");
        assert_eq!(r["results"][0]["ok"], true, "{status}, {}: {r}", p.name);
        assert_eq!(text_of(&r["results"][0]), "до закрытия");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closed_completed_is_read_only() {
    assert_closed("completed").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closed_rejected_is_read_only() {
    assert_closed("rejected").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn closed_cancelled_is_read_only() {
    assert_closed("cancelled").await;
}

/// Те же шесть запросов проходят, пока заявка не закрыта.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn open_statuses_accept_the_same_writes() {
    let w = world().await;
    for status in ["open", "in_progress", "in_repair"] {
        set_status(&w.ctx, w.request, status).await;
        let mid = sent(
            &w.ctx,
            &w.manager.ck,
            w.conv,
            &format!("os-{status}"),
            "текст",
        )
        .await;
        for (name, body) in six_writes(w.conv, mid) {
            let (st, r) = post(&w.ctx, name, &w.manager.ck, body).await;
            assert_eq!(st, StatusCode::OK, "{status}, {name}: {r}");
        }
    }
    w.ctx.shutdown.cancel();
}

// ---- Перенесённые сообщения (D-28, RCH-04, T-56-10-03) ----

const OLD_TEXT: &str = "старая накладная";

/// Заявка со старой перепиской, прошедшей перенос: сообщение автора и сообщение без автора.
struct Moved {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    author: String,
    /// Все остальные с доступом: участник, Менеджер, Администратор, системный.
    others: Vec<(&'static str, String)>,
    request: i64,
    conv: i64,
    own: i64,
    nobody: i64,
}

async fn moved() -> Moved {
    let (ctx, dir) = build_ctx().await;
    let author = seed_user(&ctx, "mv_author", "Сидоров С.С.", "employee").await;
    let part = seed_user(&ctx, "mv_part", "Орлов О.О.", "employee").await;
    let manager = seed_user(&ctx, "mv_manager", "Петров П.П.", "manager").await;
    let admin = seed_user(&ctx, "mv_admin", "Иванов И.И.", "admin").await;
    let system = request_chat_support::system_user_id(&ctx);
    let request = seed_request(&ctx, author, "repair", "open").await;
    chat_support::add_participant(&ctx, request, part).await;
    let own = message(&ctx, request, Some(author), OLD_TEXT, 1_700_000_100, None).await;
    let nobody = message(&ctx, request, None, "без автора", 1_700_000_200, None).await;
    migrate_seeded(&ctx).await;
    let id_of = |legacy: i64| -> i64 {
        ctx.readers
            .acquire()
            .query_row(
                "SELECT id FROM im_messages WHERE legacy_chat_id = ?1",
                [legacy],
                |r| r.get(0),
            )
            .expect("перенесённое")
    };
    let (own, nobody) = (id_of(own), id_of(nobody));
    let conv = request_conv(&ctx, request).await;
    Moved {
        author: cookie(&ctx, author, Role::Employee).await,
        others: vec![
            ("участник", cookie(&ctx, part, Role::Employee).await),
            ("Менеджер", cookie(&ctx, manager, Role::Manager).await),
            ("Администратор", cookie(&ctx, admin, Role::Admin).await),
            ("системный", cookie(&ctx, system, Role::Admin).await),
        ],
        ctx,
        _dir: dir,
        request,
        conv,
        own,
        nobody,
    }
}

/// (текст, удалено ли) из базы.
fn stored(ctx: &AppCtx, mid: i64) -> (String, bool) {
    ctx.readers
        .acquire()
        .query_row(
            "SELECT body_text, deleted_at_utc IS NOT NULL FROM im_messages WHERE id = ?1",
            [mid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .expect("сообщение")
}

/// Находит ли поисковый индекс сообщение по слову.
fn indexed(ctx: &AppCtx, mid: i64, word: &str) -> bool {
    ctx.readers
        .acquire()
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM im_messages_fts \
              WHERE rowid = ?1 AND im_messages_fts MATCH ?2)",
            rusqlite::params![mid, format!("\"{word}\"")],
            |r| r.get(0),
        )
        .expect("индекс")
}

async fn assert_nobody_changes(m: &Moved, who: &str, ck: &str, mid: i64) {
    let before = stored(&m.ctx, mid);
    let (st, r) = edit(&m.ctx, ck, m.conv, mid, "подмена").await;
    assert_eq!(st, StatusCode::FORBIDDEN, "правка, {who}: {r}");
    let (st, r) = delete(&m.ctx, ck, m.conv, mid).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "удаление, {who}: {r}");
    assert_eq!(stored(&m.ctx, mid), before, "{who}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_own_edit_updates_fts() {
    let m = moved().await;
    assert!(indexed(&m.ctx, m.own, "накладная"));
    let (st, r) = edit(&m.ctx, &m.author, m.conv, m.own, "новая квитанция").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["id"], m.own);
    assert_eq!(
        stored(&m.ctx, m.own),
        ("новая квитанция".to_string(), false)
    );
    assert!(indexed(&m.ctx, m.own, "квитанция"), "новый текст найден");
    assert!(!indexed(&m.ctx, m.own, "накладная"), "старый текст забыт");
    m.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_own_delete_removes_text() {
    let m = moved().await;
    let (st, r) = delete(&m.ctx, &m.author, m.conv, m.own).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(stored(&m.ctx, m.own), (String::new(), true));
    assert!(!indexed(&m.ctx, m.own, "накладная"));
    m.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_foreign_403() {
    let m = moved().await;
    for (who, ck) in &m.others {
        assert_nobody_changes(&m, who, ck, m.own).await;
    }
    // Закрытие заявки отнимает право и у автора.
    set_status(&m.ctx, m.request, "completed").await;
    assert_nobody_changes(&m, "автор закрытой", &m.author, m.own).await;
    m.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn migrated_null_author_403_for_all() {
    let m = moved().await;
    assert_nobody_changes(&m, "автор заявки", &m.author, m.nobody).await;
    for (who, ck) in &m.others {
        assert_nobody_changes(&m, who, ck, m.nobody).await;
    }
    m.ctx.shutdown.cancel();
}
