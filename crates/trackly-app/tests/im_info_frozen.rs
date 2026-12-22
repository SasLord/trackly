//! Признак frozen в «Информации о сообщении» (Фаза 52-22): у вышедшего участника данные
//! заморожены на момент выхода. Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, remove_member, seed_room, seed_user};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_info_frozen_false_for_active_true_for_left_member() {
    timed!(async {
        let (ctx, _dir) = build_ctx().await;
        let ivanov = seed_user(&ctx, "fz_ivanov", "Иванов И.И.", "employee").await;
        let petrov = seed_user(&ctx, "fz_petrov", "Петров П.П.", "employee").await;
        let sidorov = seed_user(&ctx, "fz_sidorov", "Сидоров С.С.", "employee").await;
        let conv = seed_room(&ctx, ivanov, "Общая", &[petrov, sidorov]).await;
        let ck_i = cookie(&ctx, ivanov, Role::Employee).await;
        let ck_p = cookie(&ctx, petrov, Role::Employee).await;
        let ck_s = cookie(&ctx, sidorov, Role::Employee).await;

        let (st, r) = post(
            &ctx,
            "im_send",
            &ck_i,
            json!({ "conversationId": conv, "clientMsgId": "fz-0001", "text": "Заменить тонер" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (mid, seq) = (r["message"]["id"].clone(), r["message"]["seq"].clone());
        let mark = |ck: String| {
            let ctx = &ctx;
            let seq = seq.clone();
            async move {
                let (st, r) = post(
                    ctx,
                    "im_mark_read",
                    &ck,
                    json!({ "conversationId": conv, "upToSeq": seq }),
                )
                .await;
                assert_eq!(st, StatusCode::OK, "{r}");
            }
        };
        mark(ck_p.clone()).await;

        let info = |ck: String| {
            let ctx = &ctx;
            let mid = mid.clone();
            async move {
                let (st, r): (StatusCode, Value) = post(
                    ctx,
                    "im_message_info",
                    &ck,
                    json!({ "conversationId": conv, "messageId": mid }),
                )
                .await;
                assert_eq!(st, StatusCode::OK, "{r}");
                r
            }
        };

        // Активный участник: frozen=false.
        let r = info(ck_i.clone()).await;
        assert_eq!(r["frozen"], json!(false), "{r}");
        let r = info(ck_p.clone()).await;
        assert_eq!(r["frozen"], json!(false), "{r}");

        // Петров выходит; Сидоров прочитывает уже после выхода.
        remove_member(&ctx, conv, petrov).await.unwrap();
        mark(ck_s.clone()).await;
        // Время: Петров прочитал до выхода, Сидоров - после.
        ctx.writer
            .execute(move |c| {
                for (sql, uid) in [
                    (
                        "UPDATE im_members SET left_at_utc = 1700002000 \
                         WHERE conversation_id = ?1 AND user_id = ?2",
                        petrov,
                    ),
                    (
                        "UPDATE im_read_advances SET at_utc = 1700001000 \
                         WHERE conversation_id = ?1 AND user_id = ?2",
                        petrov,
                    ),
                    (
                        "UPDATE im_read_advances SET at_utc = 1700003000 \
                         WHERE conversation_id = ?1 AND user_id = ?2",
                        sidorov,
                    ),
                ] {
                    c.execute(sql, rusqlite::params![conv, uid])
                        .map_err(map_rusqlite)?;
                }
                Ok(())
            })
            .await
            .unwrap();

        let r = info(ck_p.clone()).await;
        assert_eq!(r["frozen"], json!(true), "{r}");
        let names: Vec<&str> = r["readers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["fullName"].as_str().unwrap())
            .collect();
        assert_eq!(names, vec!["Петров П.П."], "{r}");
        assert!(
            !names.contains(&"Сидоров С.С."),
            "прочтение после выхода не видно: {r}"
        );
        assert!(r["unread"].as_array().unwrap().is_empty(), "{r}");
        // Активный участник по-прежнему frozen=false.
        let r = info(ck_i).await;
        assert_eq!(r["frozen"], json!(false), "{r}");
    })
}
