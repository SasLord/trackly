//! Поиск людей и диалоги 1:1 по маршрутам (Phase 47-10; CHT-01, CHT-02; D-07, D-08, D-09).
//! Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_user, seed_user_with};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    system_name: String,
    searcher: i64,
    ivanov: i64,
    elkin: i64,
    petrov: i64,
    disabled: i64,
    ck: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let searcher = seed_user(&ctx, "pp_s", "Кузнецов К.К.", "employee").await;
    let ivanov = seed_user(&ctx, "pp_i", "Иванов И.И.", "employee").await;
    let elkin = seed_user(&ctx, "pp_e", "Ёлкин А.А.", "it_specialist").await;
    let petrov = seed_user(&ctx, "pp_p", "Петров П.П.", "admin").await;
    // Системный «Администратор» создаётся самим приложением (уникальный is_system).
    let system_name: String = ctx
        .writer
        .execute(|conn| {
            conn.query_row("SELECT full_name FROM users WHERE is_system = 1", [], |r| {
                r.get(0)
            })
            .map_err(trackly_infra::error_conversions::map_rusqlite)
        })
        .await
        .expect("системный пользователь есть");
    let disabled = seed_user_with(&ctx, "pp_d", "Сидоров С.С.", "employee", false, false).await;
    let deleted = seed_user(&ctx, "pp_x", "Орлов О.О.", "employee").await;
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE users SET deleted_at_utc = 1700000100 WHERE id = ?1",
                [deleted],
            )
            .map_err(trackly_infra::error_conversions::map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
    let ck = cookie(&ctx, searcher, Role::Employee).await;
    World {
        ctx,
        _dir: dir,
        system_name,
        searcher,
        ivanov,
        elkin,
        petrov,
        disabled,
        ck,
    }
}

async fn search(w: &World, q: &str) -> Vec<Value> {
    let (st, body) = post(
        &w.ctx,
        "im_people_search",
        &w.ck,
        json!({ "query": q, "limit": 50 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body.as_array().expect("массив людей").clone()
}

fn names(v: &[Value]) -> Vec<String> {
    v.iter()
        .map(|p| p["fullName"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_empty_query_lists_every_role_but_not_system_disabled_deleted_or_self() {
    let w = world().await;
    let all = search(&w, "").await;
    let n = names(&all);
    assert_eq!(n.len(), 3, "{n:?}");
    for want in ["Иванов И.И.", "Ёлкин А.А.", "Петров П.П."] {
        assert!(n.iter().any(|x| x == want), "нет {want}: {n:?}");
    }
    for bad in [
        w.system_name.as_str(),
        "Сидоров С.С.",
        "Орлов О.О.",
        "Кузнецов К.К.",
    ] {
        assert!(!n.iter().any(|x| x == bad), "лишний {bad}: {n:?}");
    }
    // Ключи ответа — только userId и fullName (логина нет, D-07).
    for p in &all {
        let mut keys: Vec<_> = p.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(keys, vec!["fullName", "userId"], "{p}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_search_is_case_insensitive() {
    let w = world().await;
    let lower = search(&w, "иванов").await;
    let upper = search(&w, "ИВАНОВ").await;
    assert_eq!(lower.len(), 1, "{lower:?}");
    assert_eq!(lower, upper, "регистр не должен влиять на результат");
    assert_eq!(lower[0]["userId"], json!(w.ivanov));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_yo_equals_ye() {
    let w = world().await;
    let a = search(&w, "Ёлкин").await;
    let b = search(&w, "елкин").await;
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!(a, b, "ё и е должны находить одного человека");
    assert_eq!(a[0]["userId"], json!(w.elkin));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_response_has_no_login() {
    let w = world().await;
    // Сырой текст ответа не содержит ни одного логина сидированных людей.
    let all = search(&w, "").await;
    let raw = serde_json::to_string(&all).unwrap();
    for login in ["pp_s", "pp_i", "pp_e", "pp_p", "pp_d"] {
        assert!(!raw.contains(login), "логин {login} утёк: {raw}");
    }
    assert!(!raw.contains("login"), "{raw}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_search_without_session_is_unauthorized_json() {
    let w = world().await;
    let (st, _) = post(
        &w.ctx,
        "im_people_search",
        "id=нет-такой",
        json!({ "query": "" }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_dialog_with_self_is_400() {
    let w = world().await;
    let (st, body) = post(
        &w.ctx,
        "im_open_dialog",
        &w.ck,
        json!({ "peerUserId": w.searcher }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(body["code"].is_string(), "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_dialog_reopen_returns_same_conversation() {
    let w = world().await;
    let (st, first) = post(
        &w.ctx,
        "im_open_dialog",
        &w.ck,
        json!({ "peerUserId": w.petrov }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{first}");
    assert_eq!(first["kind"], json!("dialog"));
    let id = first["id"].as_i64().expect("id беседы");
    let (st, second) = post(
        &w.ctx,
        "im_open_dialog",
        &w.ck,
        json!({ "peerUserId": w.petrov }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{second}");
    assert_eq!(second["id"], json!(id), "повторное открытие — та же беседа");

    // Собеседник, открыв диалог со своей стороны, получает ту же беседу.
    let ck_p = cookie(&w.ctx, w.petrov, Role::Admin).await;
    let (st, from_peer) = post(
        &w.ctx,
        "im_open_dialog",
        &ck_p,
        json!({ "peerUserId": w.searcher }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{from_peer}");
    assert_eq!(from_peer["id"], json!(id));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_dialog_with_disabled_or_unknown_is_404() {
    let w = world().await;
    for peer in [w.disabled, 999_999] {
        let (st, body) = post(
            &w.ctx,
            "im_open_dialog",
            &w.ck,
            json!({ "peerUserId": peer }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "peer {peer}: {body}");
    }
}
