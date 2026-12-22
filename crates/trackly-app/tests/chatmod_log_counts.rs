//! «Одно нажатие = одна запись»: счёт журнала при чтении чужих бесед (Фаза 52-11, D-05,
//! D-06, D-08). Данные вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::json;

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

async fn open(w: &World, conv: i64) -> serde_json::Value {
    let (st, r) = post(
        &w.ctx,
        "chatmod_conversation_open",
        &w.ck_admin,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_open_writes_exactly_one_record_and_scrolling_writes_none() {
    timed!(async {
        let w = world().await;
        let secret = "лазурная закупочная фраза";
        for i in 0..5 {
            send(&w, &w.ck_author, w.conv, &format!("l-{i}"), secret, None).await;
        }
        mode_on(&w).await;
        assert!(log_rows(&w, "conv_open").await.is_empty());

        let r = open(&w, w.conv).await;
        let rows = log_rows(&w, "conv_open").await;
        assert_eq!(rows.len(), 1, "одно нажатие - одна запись");
        assert_eq!(rows[0].0, Some(w.conv));
        assert!(rows[0].1.is_some(), "запись связана с режимом");
        assert_eq!(rows[0].2, "browser");
        assert!(
            !rows[0].3.contains(secret),
            "в журнале нет текста: {}",
            rows[0].3
        );
        let texts = r["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["kind"] == json!("text"))
            .count();
        assert_eq!(texts, 5);

        let total = log_count(&w).await;
        for _ in 0..4 {
            // Догрузка, прокрутка и «Обновить» - только история.
            let (st, h) = post(
                &w.ctx,
                "chatmod_history",
                &w.ck_admin,
                json!({ "conversationId": w.conv, "limit": 2, "beforeSeq": 4 }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{h}");
            let (st, l) = post(&w.ctx, "chatmod_conversations_list", &w.ck_admin, json!({})).await;
            assert_eq!(st, StatusCode::OK, "{l}");
        }
        let mid = r["messages"]
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["kind"] == json!("text"))
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        let (st, i) = post(
            &w.ctx,
            "chatmod_message_info",
            &w.ck_admin,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{i}");
        assert_eq!(
            log_count(&w).await,
            total,
            "история, список и сведения журнал не пополняют"
        );
        assert_eq!(log_rows(&w, "conv_open").await.len(), 1);

        // Повторное нажатие - новая запись.
        open(&w, w.conv).await;
        assert_eq!(log_rows(&w, "conv_open").await.len(), 2);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_own_conversation_is_not_foreign_and_unknown_id_is_404() {
    timed!(async {
        let w = world().await;
        // Администратор состоит в комнате: «своя» беседа.
        let own = im_support::seed_room(&w.ctx, w.admin, "Совещание", &[w.peer]).await;
        mode_on(&w).await;
        let r = open(&w, own).await;
        assert_eq!(r["conversation"]["foreign"], json!(false), "{r}");
        let r = open(&w, w.conv).await;
        assert_eq!(r["conversation"]["foreign"], json!(true), "{r}");
        let (st, l) = post(&w.ctx, "chatmod_conversations_list", &w.ck_admin, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{l}");
        let flags: Vec<(i64, bool)> = l["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c["id"].as_i64().unwrap(), c["foreign"].as_bool().unwrap()))
            .collect();
        assert!(
            flags.contains(&(own, false)) && flags.contains(&(w.conv, true)),
            "{flags:?}"
        );

        // Несуществующая беседа: 404 и без записи в журнал.
        let n = log_rows(&w, "conv_open").await.len();
        let (st, r) = post(
            &w.ctx,
            "chatmod_conversation_open",
            &w.ck_admin,
            json!({ "conversationId": 999_999 }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert_eq!(log_rows(&w, "conv_open").await.len(), n);
    })
}
