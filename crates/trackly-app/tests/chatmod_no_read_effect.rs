//! Чтение чужих бесед не оставляет следа в прочтениях и «Информации» (Фаза 52-11, ADM-04;
//! D-01, D-04, D-05). Данные вымышленные: «Иванов И.И.» - администратор, не участник;
//! «Петров П.П.» и «Сидорова А.В.» - участники комнаты.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::dto::chat_moderation::ChatModMessageDto;

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

/// Снимок всего, что просмотр обязан оставить нетронутым.
async fn snapshot(w: &World) -> String {
    w.ctx
        .writer
        .execute(|conn| {
            let one = |sql: &str| -> Result<String, trackly_core::error::AppError> {
                conn.query_row(sql, [], |r| r.get::<_, Option<String>>(0))
                    .map(Option::unwrap_or_default)
                    .map_err(trackly_infra::error_conversions::map_rusqlite)
            };
            Ok([
                one("SELECT group_concat(conversation_id || ':' || user_id || ':' || last_read_seq \
                     || ':' || visible_from_seq || ':' || COALESCE(left_at_utc, 'n'), ',') \
                     FROM (SELECT * FROM im_members ORDER BY conversation_id, user_id)")?,
                one("SELECT group_concat(conversation_id || ':' || user_id || ':' || up_to_seq \
                     || ':' || COALESCE(at_utc, 'n'), ',') \
                     FROM (SELECT * FROM im_read_advances ORDER BY rowid)")?,
                one("SELECT group_concat(id || ':' || last_seq, ',') FROM im_conversations")?,
                one("SELECT group_concat(user_id || ':' || conversation_id, ',') FROM im_pins")?,
                one("SELECT group_concat(user_id || ':' || conversation_id || ':' || body, ',') \
                     FROM im_drafts")?,
            ]
            .join("|"))
        })
        .await
        .expect("snapshot")
}

async fn unread(w: &World, ck: &str, conv: i64) -> i64 {
    let (st, r) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_i64() == Some(conv))
        .map_or(-1, |c| c["unreadCount"].as_i64().unwrap_or(-1))
}

async fn info(w: &World, ck: &str, conv: i64, mid: i64) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_message_info",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_view_leaves_reads_info_and_counters_unchanged() {
    timed!(async {
        let w = world().await;
        let m1 = send(&w, &w.ck_author, w.conv, "n-1", "первое сообщение", None).await;
        let m2 = send(&w, &w.ck_author, w.conv, "n-2", "второе сообщение", None).await;
        let (mid1, seq1) = (m1["id"].as_i64().unwrap(), m1["seq"].as_i64().unwrap());
        let mid2 = m2["id"].as_i64().unwrap();
        // Сидорова прочла первое: в «Информации» автора она уже есть, у второго - нет.
        let (st, r) = post(
            &w.ctx,
            "im_mark_read",
            &w.ck_peer,
            json!({ "conversationId": w.conv, "upToSeq": seq1 }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        mode_on(&w).await;

        let before = snapshot(&w).await;
        let unread_before = unread(&w, &w.ck_peer, w.conv).await;
        let info_before = info(&w, &w.ck_author, w.conv, mid1).await;
        let mut rx = w.ctx.im_hub.subscribe(w.peer);
        let mut rx_author = w.ctx.im_hub.subscribe(w.author);

        let (st, open) = post(
            &w.ctx,
            "chatmod_conversation_open",
            &w.ck_admin,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{open}");
        assert_eq!(open["conversation"]["foreign"], json!(true), "{open}");
        for before_seq in [None, Some(open["messages"][0]["seq"].as_i64().unwrap() + 1)] {
            let (st, h) = post(
                &w.ctx,
                "chatmod_history",
                &w.ck_admin,
                json!({ "conversationId": w.conv, "limit": 1, "beforeSeq": before_seq }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{h}");
        }
        for mid in [mid1, mid2] {
            let (st, i) = post(
                &w.ctx,
                "chatmod_message_info",
                &w.ck_admin,
                json!({ "conversationId": w.conv, "messageId": mid }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{i}");
            assert!(
                !i.to_string().contains("Иванов"),
                "администратора нет в сведениях: {i}"
            );
        }
        let (st, l) = post(&w.ctx, "chatmod_conversations_list", &w.ck_admin, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{l}");

        assert_eq!(snapshot(&w).await, before, "прочтения/закрепы/черновики");
        assert_eq!(unread(&w, &w.ck_peer, w.conv).await, unread_before);
        assert!(
            unread_before >= 1,
            "второе сообщение у Сидоровой не прочитано"
        );
        let info_after = info(&w, &w.ck_author, w.conv, mid1).await;
        assert_eq!(info_after, info_before, "«Информация» автора не изменилась");
        assert!(
            !info_after.to_string().contains("Иванов"),
            "администратора нет в «Информации» автора: {info_after}"
        );
        assert!(
            im_support::drain(&mut rx).is_empty() && im_support::drain(&mut rx_author).is_empty(),
            "участники не получают im_changed от просмотра"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_read_without_mode_is_409_for_all_four_and_leaves_no_trace() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_author, w.conv, "o-1", "сообщение", None).await;
        let mid = m["id"].as_i64().unwrap();
        let before = snapshot(&w).await;
        let logged = log_count(&w).await;
        for (name, body) in [
            ("chatmod_conversations_list", json!({})),
            (
                "chatmod_conversation_open",
                json!({ "conversationId": w.conv }),
            ),
            ("chatmod_history", json!({ "conversationId": w.conv })),
            (
                "chatmod_message_info",
                json!({ "conversationId": w.conv, "messageId": mid }),
            ),
        ] {
            let (st, r) = post(&w.ctx, name, &w.ck_admin, body).await;
            assert_eq!(st, StatusCode::CONFLICT, "{name}: {r}");
            assert_eq!(r["code"], json!("INVESTIGATION_OFF"), "{name}: {r}");
            assert!(!r.to_string().contains("сообщение"), "{name}: текста нет");
        }
        assert_eq!(log_count(&w).await, logged, "отказ журнал не пополняет");
        assert_eq!(snapshot(&w).await, before);
    })
}

/// D-01: список срок не продлевает, чтение содержимого продлевает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_list_does_not_extend_mode_but_history_does() {
    timed!(async {
        let w = world().await;
        send(&w, &w.ck_author, w.conv, "p-1", "сообщение", None).await;
        mode_on(&w).await;
        let expiry = |w: &World| {
            let ck = w.ck_admin.clone();
            let ctx = w.ctx.clone();
            async move {
                let (_, s) = post(&ctx, "chatmod_mode_get", &ck, json!({})).await;
                s["expiresAtUtc"].as_i64().expect("expiresAtUtc")
            }
        };
        let e0 = expiry(&w).await;
        tokio::time::sleep(Duration::from_millis(2100)).await;
        let (st, _) = post(&w.ctx, "chatmod_conversations_list", &w.ck_admin, json!({})).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(expiry(&w).await, e0, "список срок не продлевает");
        let (st, _) = post(
            &w.ctx,
            "chatmod_history",
            &w.ck_admin,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(expiry(&w).await > e0, "история срок продлевает");
    })
}

/// D-04: удалённые приходят телом живого снимка; стёртые навсегда отсутствуют; свой DTO.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_foreign_feed_shows_deleted_snapshot_and_hides_purged() {
    timed!(async {
        let w = world().await;
        let live = send(&w, &w.ck_author, w.conv, "q-1", "живое сообщение", None).await;
        let del = send(&w, &w.ck_author, w.conv, "q-2", "удалённое автором", None).await;
        let del_admin = send(
            &w,
            &w.ck_peer,
            w.conv,
            "q-3",
            "удалено администратором",
            None,
        )
        .await;
        let purged = send(&w, &w.ck_author, w.conv, "q-4", "стёртое навсегда", None).await;
        mode_on(&w).await;
        author_delete(&w, w.conv, del["id"].as_i64().unwrap()).await;
        let (st, r) =
            admin_delete(&w, &w.ck_admin, w.conv, del_admin["id"].as_i64().unwrap()).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        author_delete(&w, w.conv, purged["id"].as_i64().unwrap()).await;
        let (st, r) = purge(&w, &w.ck_admin, w.conv, purged["id"].as_i64().unwrap()).await;
        assert_eq!(st, StatusCode::OK, "{r}");

        let (st, h) = post(
            &w.ctx,
            "chatmod_history",
            &w.ck_admin,
            json!({ "conversationId": w.conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{h}");
        let msgs: Vec<ChatModMessageDto> =
            serde_json::from_value(h["messages"].clone()).expect("ChatModMessageDto");
        let texts: Vec<(&str, bool, bool)> = msgs
            .iter()
            .filter(|m| m.kind == "text")
            .map(|m| (m.body_text.as_str(), m.deleted, m.deleted_by_admin))
            .collect();
        assert_eq!(
            texts,
            vec![
                ("живое сообщение", false, false),
                ("удалённое автором", true, false),
                ("удалено администратором", true, true),
            ],
            "стёртого навсегда нет, удалённые - телом снимка"
        );
        assert!(msgs
            .iter()
            .filter(|m| m.deleted)
            .all(|m| m.deleted_at_utc.is_some()));
        assert!(msgs.iter().any(|m| json!(m.id) == live["id"] && !m.deleted));
        // Обычная лента зачищает удалённое - у обычного пути поведение прежнее.
        let ordinary = history(&w, &w.ck_author, w.conv).await;
        assert!(
            ordinary
                .iter()
                .filter(|m| m["deleted"] == json!(true))
                .all(|m| m["bodyText"] == json!("")),
            "to_dto мессенджера не менялся"
        );
    })
}

/// Golden-фикстура клиентских гейтов разбирается тем же DTO, что отдаёт сервер.
#[test]
fn chatmod_foreign_feed_fixture_matches_dto() {
    let raw = include_str!("../../../ui/scripts/fixtures/chat-moderation/foreign-feed.json");
    let v: Value = serde_json::from_str(raw).expect("json");
    let msgs: Vec<ChatModMessageDto> =
        serde_json::from_value(v["messages"].clone()).expect("ChatModMessageDto");
    assert_eq!(msgs.len(), 6);
    assert!(msgs.iter().any(|m| m.deleted && m.deleted_by_admin));
    assert!(msgs.iter().any(|m| m.deleted && !m.deleted_by_admin));
    let back = serde_json::to_value(&msgs).unwrap();
    assert_eq!(back, v["messages"], "поля фикстуры совпадают с DTO сервера");
}
