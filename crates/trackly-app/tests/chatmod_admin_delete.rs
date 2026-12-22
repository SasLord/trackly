//! Удаление чужого сообщения администратором в режиме расследования
//! (Фаза 52-07, ADM-03; D-06, D-08, D-12). Данные вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::{create_conversation, drain};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

const SECRET: &str = "секретная закупочная фраза";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_admin_delete_requires_mode_then_soft_deletes_foreign_message() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_author, w.conv, "a-0001", SECRET, None).await;
        let mid = m["id"].as_i64().unwrap();

        // Без режима: 409, сообщение живо, журнал пуст.
        let (st, body) = admin_delete(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["code"], json!("INVESTIGATION_OFF"), "{body}");
        assert_eq!(log_rows(&w, "message_delete").await.len(), 0);

        mode_on(&w).await;
        let mut rx = w.ctx.im_hub.subscribe(w.peer);
        let mut rx_admin = w.ctx.im_hub.subscribe(w.admin);
        let (st, body) = admin_delete(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{body}");

        // Обычное мягкое удаление: удалил администратор, а не автор.
        let by = sql_i64(
            &w,
            "SELECT deleted_by_user_id FROM im_messages WHERE id = ?1",
            vec![mid],
        )
        .await;
        assert_eq!(by, w.admin);
        assert_ne!(by, w.author);
        // Участники видят «удалено», текста нет.
        let msgs = history(&w, &w.ck_peer, w.conv).await;
        let row = msgs
            .iter()
            .find(|x| x["id"] == json!(mid))
            .expect("в ленте");
        assert_eq!(row["deleted"], json!(true), "{row}");
        assert!(!row.to_string().contains(SECRET), "{row}");
        // Попало в выборку «удалённых» (не стёртых): запрос уровня infra.
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 \
                 AND deleted_at_utc IS NOT NULL AND purged_at_utc IS NULL AND id = ?2",
                vec![w.conv, mid]
            )
            .await,
            1
        );
        // Сигнал членам; администратор-неучастник сигнала не получает.
        assert_eq!(
            drain(&mut rx).len(),
            1,
            "участник получает ровно один сигнал"
        );
        assert!(drain(&mut rx_admin).is_empty());

        // Журнал: той же транзакцией, с режимом, без текста.
        let rows = log_rows(&w, "message_delete").await;
        assert_eq!(rows.len(), 1);
        let (conv, mode_id, via, detail) = &rows[0];
        assert_eq!(*conv, Some(w.conv));
        assert!(mode_id.is_some());
        assert_eq!(via, "browser");
        let d: Value = serde_json::from_str(detail).unwrap();
        assert!(d["msg_created_at"].as_i64().unwrap() > 0, "{d}");
        assert_eq!(d["msg_author_user_id"], json!(w.author), "{d}");
        assert!(!detail.contains(SECRET), "{detail}");

        // Повтор по уже удалённому - отказ без записи.
        let (st, _) = admin_delete(&w, &w.ck_admin, w.conv, mid).await;
        assert!(st.is_client_error());
        assert_eq!(log_rows(&w, "message_delete").await.len(), 1);
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_admin_delete_works_in_archived_room() {
    timed!(async {
        let w = world().await;
        let m = send(&w, &w.ck_author, w.conv, "a-0002", SECRET, None).await;
        let mid = m["id"].as_i64().unwrap();
        exec(
            &w,
            "UPDATE im_conversations SET archived_at_utc = 1700000100 WHERE id = ?1",
            vec![w.conv],
        )
        .await;
        mode_on(&w).await;
        let (st, body) = admin_delete(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{body}");
        assert_eq!(
            sql_i64(
                &w,
                "SELECT deleted_by_user_id FROM im_messages WHERE id = ?1",
                vec![mid]
            )
            .await,
            w.admin
        );
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_admin_delete_works_in_dialog_with_disabled_peer() {
    timed!(async {
        let w = world().await;
        let dlg = create_conversation(&w.ctx, w.author, "dialog", None, &[w.peer])
            .await
            .unwrap();
        let m = send(&w, &w.ck_author, dlg, "a-0003", SECRET, None).await;
        let mid = m["id"].as_i64().unwrap();
        exec(
            &w,
            "UPDATE users SET is_active = 0 WHERE id = ?1",
            vec![w.peer],
        )
        .await;
        mode_on(&w).await;
        let (st, body) = admin_delete(&w, &w.ck_admin, dlg, mid).await;
        assert_eq!(st, StatusCode::OK, "{body}");
        assert_eq!(
            sql_i64(
                &w,
                "SELECT deleted_by_user_id FROM im_messages WHERE id = ?1",
                vec![mid]
            )
            .await,
            w.admin
        );
        w.ctx.shutdown.cancel();
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_admin_delete_rejects_foreign_conversation_id_and_non_admin() {
    timed!(async {
        let w = world().await;
        let other = im_support::seed_room(&w.ctx, w.author, "Склад", &[w.peer]).await;
        let m = send(&w, &w.ck_author, w.conv, "a-0004", "текст", None).await;
        let mid = m["id"].as_i64().unwrap();
        mode_on(&w).await;
        let (st, _) = admin_delete(&w, &w.ck_admin, other, mid).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "IDOR по id сообщения");
        for ck in [&w.ck_author, &w.ck_peer] {
            let (st, _) = admin_delete(&w, ck, w.conv, mid).await;
            assert_eq!(st, StatusCode::FORBIDDEN);
        }
        assert_eq!(
            sql_i64(
                &w,
                "SELECT COUNT(*) FROM im_messages WHERE id = ?1 AND deleted_at_utc IS NULL",
                vec![mid]
            )
            .await,
            1
        );
        assert!(log_rows(&w, "message_delete").await.is_empty());
        w.ctx.shutdown.cancel();
    })
}
