//! Назначение Автора администратором по HTTP (Фаза 52-17, D-15): состав, системные
//! строки, исключения, журнал, доставка сигнала, поиск людей. Данные вымышленные:
//! «Иванов И.И.» - администратор (не участник), «Петров П.П.» - Автор, «Сидорова А.В.» -
//! участница, «Образцов О.О.» - неучастник, «Сидоров С.С.» - отключён.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};
use trackly_app::services::im_hub::ImSignal;

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;
use im_support::{drain, seed_user, seed_user_with, system_messages};

async fn assign(w: &World, conv: i64, target: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_author_assign",
        &w.ck_admin,
        json!({ "conversationId": conv, "authorUserId": target }),
    )
    .await
}

async fn is_author(w: &World, conv: i64, user: i64) -> bool {
    sql_i64(
        w,
        "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND user_id = ?2 \
         AND role = 'creator' AND left_at_utc IS NULL",
        vec![conv, user],
    )
    .await
        == 1
}

async fn is_active_member(w: &World, conv: i64, user: i64) -> bool {
    sql_i64(
        w,
        "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND user_id = ?2 \
         AND left_at_utc IS NULL",
        vec![conv, user],
    )
    .await
        == 1
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn non_member_becomes_author_with_two_system_lines() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let outsider = seed_user(&w.ctx, "cm_outsider", "Образцов О.О.", "employee").await;
        let n0 = system_messages(&w.ctx, w.conv).await.len();
        let (st, r) = assign(&w, w.conv, outsider).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["changed"], json!(true));
        let t = system_messages(&w.ctx, w.conv).await;
        assert_eq!(t.len(), n0 + 2, "{t:?}");
        assert_eq!(t[n0].1, "В комнату добавлен участник: Образцов О.О.");
        assert_eq!(t[n0 + 1].1, "Администратор назначил Автора: Образцов О.О.");
        assert!(is_author(&w, w.conv, outsider).await);
        assert!(!is_author(&w, w.conv, w.author).await);
        assert!(
            is_active_member(&w, w.conv, w.author).await,
            "прежний Автор остаётся участником"
        );
        // Журнал: одна запись, в той же транзакции, без режима, канал браузера.
        let rows = log_rows(&w, "author_assign").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, Some(w.conv));
        assert_eq!(rows[0].1, None);
        assert_eq!(rows[0].2, "browser");
        let d: Value = serde_json::from_str(&rows[0].3).unwrap();
        assert_eq!(d["target_user_id"], json!(outsider));
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn member_becomes_author_with_one_system_line() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let n0 = system_messages(&w.ctx, w.conv).await.len();
        let (st, r) = assign(&w, w.conv, w.peer).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let t = system_messages(&w.ctx, w.conv).await;
        assert_eq!(t.len(), n0 + 1, "{t:?}");
        assert_eq!(t[n0].1, "Администратор назначил Автора: Сидорова А.В.");
        assert!(is_author(&w, w.conv, w.peer).await);
        assert!(is_active_member(&w, w.conv, w.author).await);
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn system_and_disabled_users_are_rejected_and_nothing_changes() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let sys = sql_i64(&w, "SELECT id FROM users WHERE is_system = 1", vec![]).await;
        let off = seed_user_with(&w.ctx, "cm_off", "Сидоров С.С.", "employee", false, false).await;
        let n0 = system_messages(&w.ctx, w.conv).await.len();
        for u in [sys, off] {
            let (st, r) = assign(&w, w.conv, u).await;
            assert!(st.is_client_error(), "{u}: {st} {r}");
        }
        assert!(is_author(&w, w.conv, w.author).await);
        assert_eq!(system_messages(&w.ctx, w.conv).await.len(), n0);
        assert!(log_rows(&w, "author_assign").await.is_empty());
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn members_get_signal_and_admin_does_not() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let outsider = seed_user(&w.ctx, "cm_outsider", "Образцов О.О.", "employee").await;
        let mut rx_author = w.ctx.im_hub.subscribe(w.author);
        let mut rx_peer = w.ctx.im_hub.subscribe(w.peer);
        let mut rx_new = w.ctx.im_hub.subscribe(outsider);
        let mut rx_admin = w.ctx.im_hub.subscribe(w.admin);
        let (st, r) = assign(&w, w.conv, outsider).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let conv = w.conv;
        for (who, rx) in [
            ("прежний Автор", &mut rx_author),
            ("участница", &mut rx_peer),
            ("новый Автор", &mut rx_new),
        ] {
            let got = drain(rx);
            assert!(
                got.iter().any(|s| matches!(
                    s,
                    ImSignal::Changed { conversation_id, .. } if *conversation_id == conv
                )),
                "{who}: нет im_changed: {got:?}"
            );
        }
        let got = drain(&mut rx_admin);
        assert!(got.is_empty(), "администратор-неучастник получил: {got:?}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn people_search_marks_members_and_applies_the_chat_rules() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let sys_id = sql_i64(&w, "SELECT id FROM users WHERE is_system = 1", vec![]).await;
        let _out = seed_user(&w.ctx, "cm_outsider", "Образцов О.О.", "employee").await;
        let _yo = seed_user(&w.ctx, "cm_yo", "Ёлкин Е.Е.", "employee").await;
        let _off = seed_user_with(&w.ctx, "cm_off", "Сидоров С.С.", "employee", false, false).await;
        let (st, r) = post(
            &w.ctx,
            "chatmod_people_search",
            &w.ck_admin,
            json!({ "conversationId": w.conv, "query": "" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let people = r["people"].as_array().unwrap().clone();
        let find = |name: &str| people.iter().find(|p| p["name"] == json!(name)).cloned();
        assert!(find("Петров П.П.").is_none(), "текущий Автор исключён: {r}");
        assert_eq!(find("Сидорова А.В.").unwrap()["isMember"], json!(true));
        assert_eq!(find("Образцов О.О.").unwrap()["isMember"], json!(false));
        assert!(
            people.iter().all(|p| p["userId"] != json!(sys_id)),
            "системный не выдаётся: {r}"
        );
        assert!(find("Сидоров С.С.").is_none(), "отключённый: {r}");
        // ё = е и регистр не различаются.
        let (st, r) = post(
            &w.ctx,
            "chatmod_people_search",
            &w.ck_admin,
            json!({ "conversationId": w.conv, "query": "ЕЛКИН" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["people"].as_array().unwrap().len(), 1, "{r}");
        assert_eq!(r["people"][0]["name"], json!("Ёлкин Е.Е."));
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}
