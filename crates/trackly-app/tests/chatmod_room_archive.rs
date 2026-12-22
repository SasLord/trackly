//! Архив и возврат комнаты по HTTP (Фаза 52-17, ADM-06, D-16), список комнат.
//! Данные вымышленные: «Иванов И.И.» - администратор, «Петров П.П.» - Автор,
//! «Сидорова А.В.» - участница, «Образцов О.О.» - кандидат в Автора.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;
use im_support::{seed_user, system_messages};

async fn archive(w: &World, conv: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_room_archive",
        &w.ck_admin,
        json!({ "conversationId": conv }),
    )
    .await
}

async fn unarchive(w: &World, conv: i64, author: Option<i64>) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_room_unarchive",
        &w.ck_admin,
        json!({ "conversationId": conv, "authorUserId": author }),
    )
    .await
}

async fn is_archived(w: &World, conv: i64) -> bool {
    sql_i64(
        w,
        "SELECT archived_at_utc IS NOT NULL FROM im_conversations WHERE id = ?1",
        vec![conv],
    )
    .await
        == 1
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn archive_moves_room_and_repeat_is_a_state_conflict() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        send(
            &w,
            &w.ck_author,
            w.conv,
            "a-0001",
            "рабочее сообщение",
            None,
        )
        .await;
        let (st, r) = archive(&w, w.conv).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(is_archived(&w, w.conv).await);
        let t = system_messages(&w.ctx, w.conv).await;
        assert_eq!(t.last().unwrap().1, "Комната перенесена в архив");
        let rows = log_rows(&w, "room_archive").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert_eq!(rows[0].0, Some(w.conv));
        let n = system_messages(&w.ctx, w.conv).await.len();
        let (st, r) = archive(&w, w.conv).await;
        assert_eq!(st, StatusCode::CONFLICT, "{r}");
        assert_eq!(system_messages(&w.ctx, w.conv).await.len(), n);
        assert_eq!(log_rows(&w, "room_archive").await.len(), 1);
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unarchive_with_author_present_needs_no_choice() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let (st, r) = unarchive(&w, w.conv, None).await;
        assert_eq!(st, StatusCode::CONFLICT, "не в архиве: {st} {r}");
        archive(&w, w.conv).await;
        let (st, r) = unarchive(&w, w.conv, None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(!is_archived(&w, w.conv).await);
        let t = system_messages(&w.ctx, w.conv).await;
        assert_eq!(t.last().unwrap().1, "Комната возвращена из архива");
        let rows = log_rows(&w, "room_unarchive").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Комната без действующего Автора в архиве: Автор вышел.
async fn ownerless_archived(w: &World) {
    archive(w, w.conv).await;
    exec(
        w,
        "UPDATE im_members SET left_at_utc = 1700000100 WHERE conversation_id = ?1 AND user_id = ?2",
        vec![w.conv, w.author],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unarchive_ownerless_requires_author_and_changes_nothing() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        ownerless_archived(&w).await;
        let n = system_messages(&w.ctx, w.conv).await.len();
        let (st, r) = unarchive(&w, w.conv, None).await;
        assert!(st.is_client_error(), "{st} {r}");
        assert!(r.to_string().contains("AUTHOR_REQUIRED"), "{r}");
        assert!(is_archived(&w, w.conv).await, "комната осталась в архиве");
        assert_eq!(system_messages(&w.ctx, w.conv).await.len(), n);
        assert!(log_rows(&w, "room_unarchive").await.is_empty());

        // С Автором: архив снят и Автор назначен одной операцией, журнал с целью.
        let cand = seed_user(&w.ctx, "cm_cand", "Образцов О.О.", "employee").await;
        let (st, r) = unarchive(&w, w.conv, Some(cand)).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(!is_archived(&w, w.conv).await);
        let authors = sql_i64(
            &w,
            "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND role = 'creator' \
             AND left_at_utc IS NULL AND user_id = ?2",
            vec![w.conv, cand],
        )
        .await;
        assert_eq!(authors, 1);
        let rows = log_rows(&w, "room_unarchive").await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        let d: Value = serde_json::from_str(&rows[0].3).unwrap();
        assert_eq!(d["target_user_id"], json!(cand));
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn unarchive_race_author_left_after_display_gives_the_same_code() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        archive(&w, w.conv).await;
        // Экран показал «Автор есть» и ушёл без authorUserId; пока администратор думал, Автор вышел.
        exec(
            &w,
            "UPDATE im_members SET left_at_utc = 1700000100 WHERE conversation_id = ?1 AND user_id = ?2",
            vec![w.conv, w.author],
        )
        .await;
        let (st, r) = unarchive(&w, w.conv, None).await;
        assert!(st.is_client_error(), "{st} {r}");
        assert_ne!(st, StatusCode::INTERNAL_SERVER_ERROR, "{r}");
        assert!(r.to_string().contains("AUTHOR_REQUIRED"), "{r}");
        assert!(is_archived(&w, w.conv).await);
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rooms_list_orders_active_first_filters_state_and_shows_author() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        // Комнаты: «Отдел снабжения» (активна), «Архив закупок» (в архиве), «Бухгалтерия» (активна).
        let b = im_support::seed_room(&w.ctx, w.author, "Бухгалтерия", &[w.peer]).await;
        let z = im_support::seed_room(&w.ctx, w.author, "Архив закупок", &[w.peer]).await;
        archive(&w, z).await;
        let (st, r) = post(&w.ctx, "chatmod_rooms_list", &w.ck_admin, json!({})).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let titles: Vec<String> = r["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["title"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            titles,
            vec!["Бухгалтерия", "Отдел снабжения", "Архив закупок"],
            "{r}"
        );
        assert_eq!(r["total"], json!(3));
        let first = &r["rows"][0];
        assert_eq!(first["conversationId"], json!(b));
        assert_eq!(first["authorName"], json!("Петров П.П."));
        assert_eq!(first["noAuthor"], json!(false));
        assert_eq!(first["activeMembers"], json!(2));
        assert_eq!(first["archived"], json!(false));
        assert_eq!(r["rows"][2]["archived"], json!(true));

        let (_, r) = post(
            &w.ctx,
            "chatmod_rooms_list",
            &w.ck_admin,
            json!({ "state": "archived" }),
        )
        .await;
        assert_eq!(r["total"], json!(1), "{r}");
        assert_eq!(r["rows"][0]["title"], json!("Архив закупок"));
        let (_, r) = post(
            &w.ctx,
            "chatmod_rooms_list",
            &w.ck_admin,
            json!({ "state": "active" }),
        )
        .await;
        assert_eq!(r["total"], json!(2), "{r}");
        // Поиск по названию без учёта регистра; режим расследования не включался.
        let (_, r) = post(
            &w.ctx,
            "chatmod_rooms_list",
            &w.ck_admin,
            json!({ "query": "БУХГ" }),
        )
        .await;
        assert_eq!(r["total"], json!(1), "{r}");
        // Комната без действующего Автора помечена noAuthor.
        exec(
            &w,
            "UPDATE im_members SET left_at_utc = 1700000100 WHERE conversation_id = ?1 AND role = 'creator'",
            vec![b],
        )
        .await;
        let (_, r) = post(
            &w.ctx,
            "chatmod_rooms_list",
            &w.ck_admin,
            json!({ "query": "бухг" }),
        )
        .await;
        assert_eq!(r["rows"][0]["noAuthor"], json!(true), "{r}");
        assert!(r["rows"][0]["authorName"].is_null(), "{r}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}
