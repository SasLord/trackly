//! Отзыв браузерной сессии отключённого/удалённого пользователя (Phase 47-11, CR-01, CHT-12, D-10).
//! Отключение и удаление идут настоящими сервисными путями. Имена вымышленные.

mod im_support;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use im_support::http::{app, post};
use im_support::{build_ctx, cookie, cookie_without_user, seed_room, seed_user};
use serde_json::{json, Value};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::{UserNew, UserPatch};
use trackly_core::auth::{Identity, Role};

fn admin() -> Identity {
    Identity {
        user_id: None,
        role: Role::Admin,
    }
}

async fn set_active(ctx: &AppCtx, id: i64, active: bool) {
    let v = ctx.auth.get_user_by_id(id).await.unwrap().version;
    ctx.auth
        .update_user(
            id,
            v,
            UserPatch {
                full_name: None,
                role: None,
                email: None,
                is_active: Some(active),
                password: None,
            },
            &admin(),
        )
        .await
        .expect("update_user");
}

async fn remove(ctx: &AppCtx, id: i64) {
    let v = ctx.auth.get_user_by_id(id).await.unwrap().version;
    ctx.auth
        .delete_user(id, v, &admin())
        .await
        .expect("delete_user");
}

fn body(name: &str, conv: i64) -> Value {
    match name {
        "im_people_search" => json!({ "query": "" }),
        "im_members_list" => json!({ "conversationId": conv }),
        "im_pin" => json!({ "conversationId": conv, "pinned": true }),
        _ => json!({}),
    }
}

const ROUTES: [&str; 5] = [
    "im_list",
    "im_sync",
    "im_people_search",
    "im_pin",
    "im_members_list",
];

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    uid: i64,
    conv: i64,
    ck: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b]).await;
    let ck = cookie(&ctx, a, Role::Employee).await;
    World {
        ctx,
        _dir: dir,
        uid: a,
        conv,
        ck,
    }
}

async fn assert_all(w: &World, ck: &str, want: StatusCode, label: &str) {
    for name in ROUTES {
        let (st, b) = post(&w.ctx, name, ck, body(name, w.conv)).await;
        assert_eq!(st, want, "{label}: {name}: {b}");
    }
}

async fn auth_status_user(ctx: &AppCtx, ck: &str) -> (StatusCode, Value) {
    let res = app(ctx)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth_status")
                .header("content-type", "application/json")
                .header("cookie", ck)
                .body(Body::from("{}"))
                .unwrap(),
        )
        .await
        .unwrap();
    let st = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn active_user_has_access() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        assert_all(&w, &w.ck, StatusCode::OK, "active").await;
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_session_is_revoked() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        set_active(&w.ctx, w.uid, false).await;
        assert_all(&w, &w.ck, StatusCode::UNAUTHORIZED, "disabled").await;
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_user_session_is_revoked() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        remove(&w.ctx, w.uid).await;
        assert_all(&w, &w.ck, StatusCode::UNAUTHORIZED, "deleted").await;
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn revoked_cookie_stays_dead_after_reenable() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        set_active(&w.ctx, w.uid, false).await;
        let (st, _) = post(&w.ctx, "im_list", &w.ck, json!({})).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        set_active(&w.ctx, w.uid, true).await;
        assert_all(&w, &w.ck, StatusCode::UNAUTHORIZED, "re-enabled").await;
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn public_route_not_broken_by_stale_cookie() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        let (st, b) = auth_status_user(&w.ctx, &w.ck).await;
        assert_eq!(st, StatusCode::OK, "{b}");
        assert!(!b["user"].is_null(), "активный: user есть: {b}");
        set_active(&w.ctx, w.uid, false).await;
        let (st, b) = auth_status_user(&w.ctx, &w.ck).await;
        assert_eq!(st, StatusCode::OK, "{b}");
        assert!(b["user"].is_null(), "отключённый: user = null: {b}");
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_user_session_and_role_change_unaffected() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        // Сессия без user_id (bootstrap): refresh_session_role её не трогает;
        // im_* отвечает прежним отказом (не 200), но сессия не сбрасывается.
        let no_user = cookie_without_user(&w.ctx, Role::Admin).await;
        let (st, _) = post(&w.ctx, "im_list", &no_user, json!({})).await;
        assert_ne!(st, StatusCode::OK);
        let (st, _) = post(&w.ctx, "im_list", &no_user, json!({})).await;
        assert_ne!(st, StatusCode::OK);

        // Смена роли без перелогина: cookie выдана как employee, в БД — admin.
        let v = w.ctx.auth.get_user_by_id(w.uid).await.unwrap().version;
        w.ctx
            .auth
            .update_user(
                w.uid,
                v,
                UserPatch {
                    full_name: None,
                    role: Some("admin".to_string()),
                    email: None,
                    is_active: None,
                    password: None,
                },
                &admin(),
            )
            .await
            .expect("role change");
        assert_all(&w, &w.ck, StatusCode::OK, "role changed").await;
    })
    .await
    .expect("exceeded 60s");
}

/// Вход настоящим маршрутом: cookie с поколением, а не собранная руками.
async fn login(ctx: &AppCtx, login: &str, password: &str) -> String {
    let res = app(ctx)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/auth_login")
                .extension(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                    [127, 0, 0, 1],
                    50000,
                ))))
                .header("content-type", "application/json")
                .body(Body::from(
                    json!({ "req": { "login": login, "password": password, "remember": true } })
                        .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK, "вход");
    let raw = res.headers()["set-cookie"].to_str().unwrap();
    raw.split(';').next().unwrap().to_string()
}

fn new_user(login: &str, password: &str, role: &str) -> UserNew {
    UserNew {
        login: login.to_string(),
        full_name: "Сидоров С.С.".to_string(),
        password: password.to_string(),
        role: role.to_string(),
        email: None,
    }
}

/// T-47-11-01: за время отключения запросов с cookie НЕ было, сессия цела в БД.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn idle_cookie_stays_dead_after_reenable() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        set_active(&w.ctx, w.uid, false).await;
        set_active(&w.ctx, w.uid, true).await;
        assert_all(&w, &w.ck, StatusCode::UNAUTHORIZED, "idle re-enabled").await;
    })
    .await
    .expect("exceeded 60s");
}

/// T-47-11-01, худший случай: удалённый логин создан заново с ролью admin.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn idle_cookie_stays_dead_after_recreate_as_admin() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        remove(&w.ctx, w.uid).await;
        let revived = w
            .ctx
            .auth
            .create_user(new_user("ivanov", "NewPassw0rd!", "admin"), &admin())
            .await
            .expect("create_user");
        assert_eq!(revived.id, w.uid, "оживлён тот же id — иначе тест пуст");
        assert_all(&w, &w.ck, StatusCode::UNAUTHORIZED, "recreated").await;
    })
    .await
    .expect("exceeded 60s");
}

/// После включения новый вход работает (поколение > 0), а следующее отключение гасит и его.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn fresh_login_works_after_reenable_and_dies_on_next_disable() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let w = world().await;
        let u = w
            .ctx
            .auth
            .create_user(new_user("sidorov", "Passw0rd!1", "employee"), &admin())
            .await
            .expect("create_user");
        set_active(&w.ctx, u.id, false).await;
        set_active(&w.ctx, u.id, true).await;
        let ck = login(&w.ctx, "sidorov", "Passw0rd!1").await;
        let (st, b) = post(&w.ctx, "im_list", &ck, json!({})).await;
        assert_eq!(st, StatusCode::OK, "новый вход: {b}");

        set_active(&w.ctx, u.id, false).await;
        set_active(&w.ctx, u.id, true).await;
        let (st, _) = post(&w.ctx, "im_list", &ck, json!({})).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
    })
    .await
    .expect("exceeded 60s");
}
