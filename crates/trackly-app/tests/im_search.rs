//! Поиск по сообщениям im_search (Фаза 50-16, MOP-08, D-27, D-29). Имена вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, remove_member, seed_room, seed_user, table_doc};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ck_s: String,
    petrov: i64,
    conv: i64,
}

/// Комната «Общая»: Иванов, Петров; Сидоров в ней не состоит.
async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sr_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sr_petrov", "Петров П.П.", "employee").await;
    let sidorov = seed_user(&ctx, "sr_sidorov", "Сидоров С.С.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ck_s: cookie(&ctx, sidorov, Role::Employee).await,
        ctx,
        _dir: dir,
        petrov,
        conv,
    }
}

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(120), $body)
            .await
            .expect("timeout")
    };
}

async fn send(w: &World, conv: i64, ck: &str, cid: &str, text: &str) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

async fn search(w: &World, ck: &str, q: &str, before: Option<i64>) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_search",
        ck,
        json!({ "query": q, "beforeId": before }),
    )
    .await
}

fn ids(r: &Value) -> Vec<i64> {
    r["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["messageId"].as_i64().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_response_carries_snippet_and_navigation_fields() {
    timed!(async {
        let w = world().await;
        let m = send(&w, w.conv, &w.ck_i, "sr-0001", "Заменить ТОНЕР в кабинете").await;
        let (st, r) = search(&w, &w.ck_p, "тонер", None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["hasMore"], json!(false));
        let it = &r["items"][0];
        assert_eq!(it["messageId"], m["id"]);
        assert_eq!(it["conversationId"], json!(w.conv));
        assert_eq!(it["seq"], m["seq"]);
        assert_eq!(it["authorFullName"], json!("Иванов И.И."));
        assert_eq!(it["conversationTitle"], json!("Общая"));
        assert_eq!(it["snippet"], json!("Заменить ТОНЕР в кабинете"));
        assert_eq!(
            (it["matchStart"].as_i64(), it["matchLen"].as_i64()),
            (Some(9), Some(5))
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_non_member_and_other_conversation_find_nothing() {
    timed!(async {
        let w = world().await;
        send(&w, w.conv, &w.ck_i, "sr-0002", "секретный тонер").await;
        let (st, r) = search(&w, &w.ck_s, "тонер", None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(ids(&r).is_empty(), "{r}");
        let (_, own) = search(&w, &w.ck_p, "тонер", None).await;
        assert_eq!(ids(&own).len(), 1);
    })
}

/// D-27/D-30, S-WR-01: вышедший ищет по версии на момент выхода. Сообщение, которое
/// после выхода правили или на которое отреагировали, находится по прежнему тексту
/// (сниппет - прежний), по новому тексту - нет; новое после выхода и удалённое не ищутся.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_left_member_does_not_see_edit_or_new_after_leaving() {
    timed!(async {
        let w = world().await;
        let before = send(&w, w.conv, &w.ck_i, "sr-0003", "тонер до выхода").await;
        let edited = send(&w, w.conv, &w.ck_i, "sr-0004", "тонер будет правиться").await;
        let deleted = send(&w, w.conv, &w.ck_i, "sr-0005", "тонер будет удалён").await;
        remove_member(&w.ctx, w.conv, w.petrov).await.unwrap();
        send(&w, w.conv, &w.ck_i, "sr-0006", "тонер после выхода").await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": edited["id"], "text": "тонер исправлен" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": deleted["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Реакция после выхода бампит rev сообщения - оно не должно пропасть из поиска.
        let (st, r) = post(
            &w.ctx,
            "im_react",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": before["id"], "emoji": "👍", "present": true }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (_, r) = search(&w, &w.ck_p, "тонер", None).await;
        assert_eq!(
            ids(&r),
            vec![
                edited["id"].as_i64().unwrap(),
                before["id"].as_i64().unwrap()
            ],
            "{r}"
        );
        let edited_item = &r["items"][0];
        assert!(
            edited_item["snippet"]
                .as_str()
                .unwrap()
                .contains("будет правиться"),
            "сниппет - версия на момент выхода: {r}"
        );
        assert!(!r.to_string().contains("исправлен"), "{r}");
        // По тексту правки после выхода вышедший не находит ничего (и коротким путём).
        for q in ["исправлен", "сп"] {
            let (_, r) = search(&w, &w.ck_p, q, None).await;
            assert!(ids(&r).is_empty(), "{q}: {r}");
        }
        // Короткий путь тоже ищет по снимку.
        let (_, r) = search(&w, &w.ck_p, "ав", None).await;
        assert_eq!(ids(&r), vec![edited["id"].as_i64().unwrap()], "{r}");
        // «Информация» о сообщении с реакцией после выхода вышедшему доступна.
        let (st, r) = post(
            &w.ctx,
            "im_message_info",
            &w.ck_p,
            json!({ "conversationId": w.conv, "messageId": before["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(r["reactions"].as_array().unwrap().is_empty(), "{r}");
        // действующий участник видит живые сообщения, без удалённого
        let (_, r) = search(&w, &w.ck_i, "тонер", None).await;
        assert_eq!(ids(&r).len(), 3, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_deleted_is_never_found_and_fts_row_is_gone() {
    timed!(async {
        let w = world().await;
        let m = send(&w, w.conv, &w.ck_i, "sr-0007", "удаляемый тонер").await;
        let (st, _) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": m["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        for q in ["тонер", "то"] {
            let (st, r) = search(&w, &w.ck_i, q, None).await;
            assert_eq!(st, StatusCode::OK, "{r}");
            assert!(ids(&r).is_empty(), "{q}: {r}");
        }
        let mid = m["id"].as_i64().unwrap();
        let n: i64 = w
            .ctx
            .writer
            .execute(move |conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM im_messages_fts WHERE rowid = ?1",
                    [mid],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)
            })
            .await
            .unwrap();
        assert_eq!(n, 0, "строка FTS удалённого сообщения осталась");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_edit_replaces_searchable_text() {
    timed!(async {
        let w = world().await;
        let m = send(&w, w.conv, &w.ck_i, "sr-0008", "старый картридж").await;
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": m["id"], "text": "новый барабан" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(ids(&search(&w, &w.ck_p, "картридж", None).await.1).is_empty());
        assert_eq!(ids(&search(&w, &w.ck_p, "барабан", None).await.1).len(), 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_two_chars_use_short_path_and_one_char_is_empty() {
    timed!(async {
        let w = world().await;
        let m = send(&w, w.conv, &w.ck_i, "sr-0009", "Мир во всём мире").await;
        let (st, r) = search(&w, &w.ck_p, "МИ", None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(ids(&r), vec![m["id"].as_i64().unwrap()]);
        let (st, r) = search(&w, &w.ck_p, "ВСЕ", None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(ids(&r).len(), 1, "ё=е: {r}");
        let (st, r) = search(&w, &w.ck_p, "м", None).await;
        assert_eq!(st, StatusCode::OK);
        assert!(ids(&r).is_empty());
        let (_, r) = search(&w, &w.ck_p, "%%", None).await;
        assert!(
            ids(&r).is_empty(),
            "метасимволы LIKE не должны расширять поиск"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_paginates_by_before_id_newest_first() {
    timed!(async {
        let w = world().await;
        for i in 0..25 {
            send(
                &w,
                w.conv,
                &w.ck_i,
                &format!("sr-p{i:04}"),
                &format!("тонер номер {i}"),
            )
            .await;
        }
        let (st, first) = search(&w, &w.ck_p, "тонер", None).await;
        assert_eq!(st, StatusCode::OK, "{first}");
        let a = ids(&first);
        assert_eq!(a.len(), 20);
        assert_eq!(first["hasMore"], json!(true));
        assert!(a.windows(2).all(|p| p[0] > p[1]), "сначала новые");
        let (_, second) = search(&w, &w.ck_p, "тонер", Some(*a.last().unwrap())).await;
        let b = ids(&second);
        assert_eq!(b.len(), 5);
        assert_eq!(second["hasMore"], json!(false));
        assert!(b[0] < *a.last().unwrap());
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_special_chars_neither_fail_nor_widen() {
    timed!(async {
        let w = world().await;
        send(&w, w.conv, &w.ck_i, "sr-0010", "тонер и бумага").await;
        send(&w, w.conv, &w.ck_i, "sr-0011", "совсем другое").await;
        for q in [
            "тонер\"",
            "тон*",
            "тонер AND бумага",
            "NEAR(тонер бумага)",
            "\"\"\"",
            "-тонер",
        ] {
            let (st, r) = search(&w, &w.ck_p, q, None).await;
            assert_eq!(st, StatusCode::OK, "{q}: {r}");
            assert!(ids(&r).len() <= 1, "{q}: {r}");
        }
        assert!(ids(&search(&w, &w.ck_p, "тон*", None).await.1).is_empty());
        assert_eq!(ids(&search(&w, &w.ck_p, "тонер и", None).await.1).len(), 1);
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_too_long_query_is_rejected() {
    timed!(async {
        let w = world().await;
        let (st, r) = search(&w, &w.ck_p, &"а".repeat(201), None).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_dialog_title_is_peer_name() {
    timed!(async {
        let w = world().await;
        let (st, d) = post(
            &w.ctx,
            "im_open_dialog",
            &w.ck_i,
            json!({ "peerUserId": w.petrov }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{d}");
        let conv = d["id"].as_i64().unwrap();
        send(&w, conv, &w.ck_i, "sr-0012", "личный тонер").await;
        let (_, r) = search(&w, &w.ck_i, "личный", None).await;
        assert_eq!(
            r["items"][0]["conversationTitle"],
            json!("Петров П.П."),
            "{r}"
        );
    })
}

/// S-WR-05: запрос длиннее сниппета (до 200 знаков) не даёт подсветку за границей
/// строки: `matchStart + matchLen` не больше длины сниппета в знаках.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_long_query_highlight_stays_inside_snippet() {
    timed!(async {
        let w = world().await;
        let q = "тонер замена ".repeat(12).trim().to_string();
        assert!(q.chars().count() > 120 && q.chars().count() <= 200);
        let body = format!("{} {} {}", "а".repeat(200), q, "б".repeat(200));
        send(&w, w.conv, &w.ck_i, "sr-0041", &body).await;
        let (st, r) = search(&w, &w.ck_i, &q, None).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let it = &r["items"][0];
        let snippet_len = it["snippet"].as_str().unwrap().chars().count() as i64;
        let (start, len) = (
            it["matchStart"].as_i64().unwrap(),
            it["matchLen"].as_i64().unwrap(),
        );
        assert!(len > 0, "{r}");
        assert!(
            start + len <= snippet_len,
            "подсветка {start}+{len} за границей сниппета {snippet_len}: {r}"
        );
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_finds_text_in_table_cell() {
    timed!(async {
        let w = world().await;
        let (st, r) = post(
            &w.ctx,
            "im_send",
            &w.ck_i,
            json!({ "conversationId": w.conv, "clientMsgId": "sr-t001",
                    "doc": table_doc(&[&["Позиция", "Кабинет"], &["Фотобарабан", "101"]]) }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let mid = r["message"]["id"].as_i64().unwrap();
        let (st, found) = search(&w, &w.ck_p, "фотобарабан", None).await;
        assert_eq!(st, StatusCode::OK, "{found}");
        assert_eq!(ids(&found), vec![mid], "{found}");
    })
}
