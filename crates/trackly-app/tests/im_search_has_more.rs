//! S-IN-04: has_more короткого поиска (2 знака) при упоре в потолок скана
//! SEARCH_SHORT_SCAN_MAX. Имена и тексты вымышленные.

use std::time::Duration;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_core::domain::im::SEARCH_SHORT_SCAN_MAX;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

macro_rules! timed {
    ($body:expr) => {
        tokio::time::timeout(Duration::from_secs(300), $body)
            .await
            .expect("timeout")
    };
}

/// Комната «Общая» (Иванов, Петров) и `filler` сообщений-заполнителей от Иванова:
/// самое старое содержит «ъщ», остальные - нет.
async fn world(filler: i64) -> (AppCtx, tempfile::TempDir, String, i64) {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "hm_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "hm_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    let ck = cookie(&ctx, petrov, Role::Employee).await;
    ctx.writer
        .execute(move |conn| {
            let seq0: i64 = conn
                .query_row(
                    "SELECT COALESCE(MAX(seq), 0) FROM im_messages WHERE conversation_id = ?1",
                    [conv],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            let tx = conn.unchecked_transaction().map_err(map_rusqlite)?;
            for i in 1..=filler {
                let seq = seq0 + i;
                let text = if i == 1 {
                    "объёмный ъщ документ".to_string()
                } else {
                    format!("служебная запись номер {i}")
                };
                tx.execute(
                    "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                     body_json, body_text, created_at_utc) \
                     VALUES (?1, ?2, ?2, 'text', ?3, '{\"v\":1}', ?4, 1700000000)",
                    rusqlite::params![conv, seq, ivanov, text],
                )
                .map_err(map_rusqlite)?;
            }
            tx.execute(
                "UPDATE im_conversations SET last_seq = ?2 WHERE id = ?1",
                rusqlite::params![conv, seq0 + filler],
            )
            .map_err(map_rusqlite)?;
            tx.commit().map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    (ctx, dir, ck, conv)
}

async fn search(ctx: &AppCtx, ck: &str, q: &str) -> Value {
    let (st, r) = post(ctx, "im_search", ck, json!({ "query": q })).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_has_more_true_when_short_scan_hits_ceiling() {
    timed!(async {
        // Совпадение (самое старое) за потолком скана: на странице пусто, но has_more=true.
        let (ctx, _d, ck, _conv) = world(SEARCH_SHORT_SCAN_MAX + 100).await;
        let r = search(&ctx, &ck, "ъщ").await;
        assert!(r["items"].as_array().unwrap().is_empty(), "{r}");
        assert_eq!(r["hasMore"], json!(true), "{r}");
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_search_has_more_false_when_scan_complete() {
    timed!(async {
        let (ctx, _d, ck, _conv) = world(10).await;
        let r = search(&ctx, &ck, "ъщ").await;
        assert_eq!(r["items"].as_array().unwrap().len(), 1, "{r}");
        assert_eq!(r["hasMore"], json!(false), "{r}");
        // обычный поиск (3+ знака) не затронут потолком
        let r = search(&ctx, &ck, "служебная").await;
        assert_eq!(r["hasMore"], json!(false), "{r}");
    })
}
