//! Маршрут `im_history` (Phase 48 Plan 05, CHT-08): страницы, указатели, окно
//! видимости, авторизация. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, last_seq, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    conv: i64,
    ck_a: String,
    ck_b: String,
    ck_out: String,
    b: i64,
}

/// Комната автора A с участником B; в ней `extra` текстовых сообщений A поверх
/// системных строк создания. Посторонний C в беседе не состоит.
async fn world(extra: i64) -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "hs_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "hs_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "hs_c", "Сидоров С.С.", "employee").await;
    let conv = seed_room(&ctx, a, "История", &[b]).await;
    ctx.writer
        .execute(move |conn| {
            let base: i64 = conn
                .query_row(
                    "SELECT last_seq FROM im_conversations WHERE id = ?1",
                    [conv],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            for i in 1..=extra {
                let seq = base + i;
                conn.execute(
                    "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                     body_json, body_text, created_at_utc) \
                     VALUES (?1, ?2, ?2, 'text', ?3, '{}', 'сообщение', 1700000000)",
                    rusqlite::params![conv, seq, a],
                )
                .map_err(map_rusqlite)?;
            }
            conn.execute(
                "UPDATE im_conversations SET last_seq = ?2 WHERE id = ?1",
                rusqlite::params![conv, base + extra],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_out: cookie(&ctx, c, Role::Employee).await,
        ctx,
        _dir: dir,
        conv,
        b,
    }
}

async fn history(w: &World, ck: &str, extra: Value) -> (StatusCode, Value) {
    let mut body = json!({ "conversationId": w.conv });
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    post(&w.ctx, "im_history", ck, body).await
}

fn seqs(body: &Value) -> Vec<i64> {
    body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["seq"].as_i64().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_without_pointer_is_last_page_ascending() {
    let w = world(120).await;
    let top = last_seq(&w.ctx, w.conv).await;
    let (st, body) = history(&w, &w.ck_a, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let s = seqs(&body);
    assert_eq!(s.len(), 50);
    assert_eq!(*s.last().unwrap(), top);
    assert!(s.windows(2).all(|p| p[0] < p[1]));
    assert_eq!(body["hasOlder"], json!(true));
    assert_eq!(body["hasNewer"], json!(false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_two_pointers_is_400() {
    let w = world(5).await;
    let (st, body) = history(&w, &w.ck_a, json!({ "beforeSeq": 3, "afterSeq": 1 })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    let (st, _) = history(&w, &w.ck_a, json!({ "beforeSeq": 3, "aroundSeq": 2 })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_limit_is_clamped() {
    let w = world(250).await;
    let (_, body) = history(&w, &w.ck_a, json!({ "limit": 0 })).await;
    assert_eq!(seqs(&body).len(), 1);
    let (_, body) = history(&w, &w.ck_a, json!({ "limit": 1000 })).await;
    assert_eq!(seqs(&body).len(), 200);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_before_after_around_walk_the_chat() {
    let w = world(120).await;
    let top = last_seq(&w.ctx, w.conv).await;
    let (_, body) = history(&w, &w.ck_a, json!({ "beforeSeq": top - 49, "limit": 10 })).await;
    let s = seqs(&body);
    assert_eq!(s, ((top - 59)..=(top - 50)).collect::<Vec<_>>());
    assert_eq!(body["hasNewer"], json!(true));
    let (_, body) = history(&w, &w.ck_a, json!({ "afterSeq": top - 5 })).await;
    assert_eq!(seqs(&body), ((top - 4)..=top).collect::<Vec<_>>());
    assert_eq!(body["hasNewer"], json!(false));
    let (_, body) = history(&w, &w.ck_a, json!({ "aroundSeq": 60, "limit": 50 })).await;
    let s = seqs(&body);
    assert_eq!(s.len(), 50);
    assert!(s.contains(&60) && s[0] < 60 && *s.last().unwrap() > 60);
    assert_eq!(body["hasOlder"], json!(true));
    assert_eq!(body["hasNewer"], json!(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_non_member_is_404_and_no_session_is_401() {
    let w = world(3).await;
    let (st, body) = history(&w, &w.ck_out, json!({})).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
    let (st, _) = post(
        &w.ctx,
        "im_history",
        "",
        json!({ "conversationId": w.conv }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_respects_visible_from_seq() {
    let w = world(30).await;
    let top = last_seq(&w.ctx, w.conv).await;
    let (conv, b) = (w.conv, w.b);
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_members SET visible_from_seq = 20 WHERE conversation_id = ?1 \
                 AND user_id = ?2",
                rusqlite::params![conv, b],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let (_, body) = history(&w, &w.ck_b, json!({ "limit": 200 })).await;
    let s = seqs(&body);
    assert_eq!(s, (20..=top).collect::<Vec<_>>());
    assert_eq!(body["hasOlder"], json!(false));
    let (_, body) = history(&w, &w.ck_b, json!({ "beforeSeq": 25 })).await;
    assert_eq!(seqs(&body), (20..=24).collect::<Vec<_>>());
    assert_eq!(body["hasOlder"], json!(false));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_history_carries_author_name_and_is_own() {
    let w = world(3).await;
    let (_, body) = history(&w, &w.ck_a, json!({})).await;
    let texts: Vec<&Value> = body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "text")
        .collect();
    assert_eq!(texts.len(), 3);
    assert!(texts
        .iter()
        .all(|m| m["authorFullName"] == "Иванов И.И." && m["isOwn"] == json!(true)));
    let (_, body) = history(&w, &w.ck_b, json!({})).await;
    assert!(body["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["kind"] == "text")
        .all(|m| m["isOwn"] == json!(false) && m["authorFullName"] == "Иванов И.И."));
}

// --- Plan 06: вышедший участник (D-13), T-48-06-01/03 ---

/// Дописывает `n` сообщений автора после текущего хвоста и возвращает новый хвост.
async fn append(w: &World, n: i64) -> i64 {
    let conv = w.conv;
    w.ctx
        .writer
        .execute(move |conn| {
            let base: i64 = conn
                .query_row(
                    "SELECT last_seq FROM im_conversations WHERE id = ?1",
                    [conv],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            for i in 1..=n {
                let seq = base + i;
                conn.execute(
                    "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
                     body_json, body_text, created_at_utc) \
                     VALUES (?1, ?2, ?2, 'text', 1, '{}', 'после-выхода', 1700000000)",
                    rusqlite::params![conv, seq],
                )
                .map_err(map_rusqlite)?;
            }
            conn.execute(
                "UPDATE im_conversations SET last_seq = ?2 WHERE id = ?1",
                rusqlite::params![conv, base + n],
            )
            .map_err(map_rusqlite)?;
            Ok(base + n)
        })
        .await
        .unwrap()
}

async fn left_world() -> (World, i64) {
    let w = world(20).await;
    w.ctx
        .im
        .leave(&im_support::ident(w.b, Role::Employee), w.conv)
        .await
        .unwrap();
    let left_top = last_seq(&w.ctx, w.conv).await;
    // Сообщения после выхода, затем правка старого сообщения без снимка.
    append(&w, 10).await;
    (w, left_top)
}

fn assert_no_leak(body: &Value, left_top: i64) {
    for m in body["messages"].as_array().unwrap() {
        assert!(m["seq"].as_i64().unwrap() <= left_top, "{m}");
        assert_ne!(m["bodyText"], json!("после-выхода"), "{m}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_member_last_page_ends_at_left_seq() {
    let (w, top) = left_world().await;
    let (st, body) = history(&w, &w.ck_b, json!({ "limit": 200 })).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(*seqs(&body).last().unwrap(), top);
    assert_eq!(body["hasNewer"], json!(false));
    assert_no_leak(&body, top);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_member_pointers_never_cross_left_seq() {
    let (w, top) = left_world().await;
    for q in [
        json!({ "afterSeq": top - 3 }),
        json!({ "aroundSeq": top + 3, "limit": 20 }),
        json!({ "beforeSeq": top + 5 }),
        json!({ "aroundSeq": top, "limit": 200 }),
    ] {
        let (st, body) = history(&w, &w.ck_b, q.clone()).await;
        assert_eq!(st, StatusCode::OK, "{q} {body}");
        assert_eq!(body["hasNewer"], json!(false), "{q}");
        assert_no_leak(&body, top);
    }
    // Участник, оставшийся в комнате, видит всё (ветка выбирается по состоянию участника).
    let (_, body) = history(&w, &w.ck_a, json!({ "limit": 200 })).await;
    assert_eq!(*seqs(&body).last().unwrap(), top + 10);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_member_sees_snapshot_or_tombstone_of_edited_message() {
    let (w, top) = left_world().await;
    let conv = w.conv;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_messages SET rev = rev + 1000, body_text = 'правка-секрет', \
                 body_json = '{\"v\":1,\"x\":\"правка-секрет\"}' \
                 WHERE conversation_id = ?1 AND kind = 'text' AND seq = ?2",
                rusqlite::params![conv, top - 2],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let (_, body) = history(&w, &w.ck_b, json!({ "limit": 200 })).await;
    let raw = body.to_string();
    assert!(!raw.contains("правка-секрет"), "{raw}");
    assert_no_leak(&body, top);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejoined_member_gets_full_history_again() {
    let (w, top) = left_world().await;
    im_support::add_member(&w.ctx, w.conv, w.b).await.unwrap();
    let (_, body) = history(&w, &w.ck_b, json!({ "limit": 200 })).await;
    assert!(*seqs(&body).last().unwrap() > top);
}
