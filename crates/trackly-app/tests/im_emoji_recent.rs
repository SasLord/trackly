//! «Часто используемые» эмодзи по маршрутам (Phase 49-03; RTE-07; D-18).
//! Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, cookie_without_user, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    ck_a: String,
    ck_b: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "em_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "em_b", "Петров П.П.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        a,
        ctx,
        _dir: dir,
    }
}

async fn use_emoji(w: &World, ck: &str, e: &str) -> (StatusCode, Value) {
    post(&w.ctx, "im_emoji_use", ck, json!({ "emoji": e })).await
}

async fn list(w: &World, ck: &str) -> Vec<String> {
    let (st, body) = post(&w.ctx, "im_emoji_recent_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn new_user_has_empty_list() {
    let w = world().await;
    assert!(list(&w, &w.ck_a).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_is_ordered_by_uses() {
    let w = world().await;
    use_emoji(&w, &w.ck_a, "🔥").await;
    for _ in 0..3 {
        let (st, body) = use_emoji(&w, &w.ck_a, "🙂").await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
    assert_eq!(list(&w, &w.ck_a).await, ["🙂", "🔥"]);
    // ответ use несёт обновлённый список
    let (_, body) = use_emoji(&w, &w.ck_a, "🔥").await;
    assert_eq!(body["items"], json!(["🙂", "🔥"]));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn lists_are_isolated_per_user() {
    let w = world().await;
    use_emoji(&w, &w.ck_a, "🙂").await;
    assert!(list(&w, &w.ck_b).await.is_empty());
    use_emoji(&w, &w.ck_b, "👍").await;
    assert_eq!(list(&w, &w.ck_a).await, ["🙂"]);
    assert_eq!(list(&w, &w.ck_b).await, ["👍"]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn list_is_capped_at_24_and_oldest_evicted() {
    let w = world().await;
    let all: Vec<String> = (0..25u32)
        .map(|i| char::from_u32(0x1F600 + i).unwrap().to_string())
        .collect();
    for (i, e) in all.iter().enumerate() {
        // метка времени в секундах: разводим вызовы, чтобы «старейший» был определён
        if i > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        }
        let (st, body) = use_emoji(&w, &w.ck_a, e).await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
    let got = list(&w, &w.ck_a).await;
    assert_eq!(got.len(), 24);
    assert!(!got.contains(&all[0]), "самый старый вытеснен");
    assert!(got.contains(&all[24]));
}

/// IN-01: вытеснение в порядке списка (по `uses`): частое старое эмодзи не уходит под потоком
/// разовых новых, а только что использованное новое попадает в заполненный список.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn frequent_emoji_survives_many_new_ones() {
    let w = world().await;
    let heavy = "🔥";
    for _ in 0..5 {
        let (st, body) = use_emoji(&w, &w.ck_a, heavy).await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
    // «частое» заметно старше всех следующих: прежнее вытеснение по давности убрало бы его
    tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
    let fresh: Vec<String> = (0..24u32)
        .map(|i| char::from_u32(0x1F600 + i).unwrap().to_string())
        .collect();
    for e in &fresh {
        let (st, body) = use_emoji(&w, &w.ck_a, e).await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
    let got = list(&w, &w.ck_a).await;
    assert_eq!(got.len(), 24);
    assert_eq!(got[0], heavy, "частое эмодзи вытеснено разовыми: {got:?}");
    assert!(
        got.contains(&fresh[23]),
        "только что использованное не попало в список: {got:?}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn invalid_emoji_is_rejected() {
    let w = world().await;
    for bad in [
        "".to_string(),
        "a".repeat(17),
        "<".to_string(),
        "a&b".to_string(),
        "\u{202E}".to_string(),
        "\u{7}".to_string(),
        // IN-01: подмена, которую validate_doc отвергает у узла emoji
        "\u{3164}".to_string(),
        "\u{AD}".to_string(),
        "a\u{200D}b".to_string(),
    ] {
        let (st, body) = use_emoji(&w, &w.ck_a, &bad).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{bad:?}: {body}");
    }
    assert!(list(&w, &w.ck_a).await.is_empty());
}

/// ZWJ между пиктограммами — составное эмодзи, а не подмена.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn zwj_sequence_is_accepted() {
    let w = world().await;
    let (st, body) = use_emoji(&w, &w.ck_a, "\u{2764}\u{FE0F}\u{200D}\u{1F525}").await;
    assert_eq!(st, StatusCode::OK, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn routes_reject_without_session_or_user() {
    let w = world().await;
    let no_user = cookie_without_user(&w.ctx, Role::Employee).await;
    for name in ["im_emoji_recent_list", "im_emoji_use"] {
        let body = json!({ "emoji": "🙂" });
        let (st, _) = post(&w.ctx, name, "", body.clone()).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{name} без сессии");
        let (st, _) = post(&w.ctx, name, &no_user, body).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{name} без user_id");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_is_rejected() {
    let w = world().await;
    let id = w.a;
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [id])
                .unwrap();
            Ok(())
        })
        .await
        .unwrap();
    let (st, _) = use_emoji(&w, &w.ck_a, "🙂").await;
    assert_ne!(st, StatusCode::OK);
    let (st, _) = post(&w.ctx, "im_emoji_recent_list", &w.ck_a, json!({})).await;
    assert_ne!(st, StatusCode::OK);
}
