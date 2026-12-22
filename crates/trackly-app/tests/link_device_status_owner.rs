//! link_device_status и владелец входа устройства (52-23, W-3). Имена вымышленные.
//! Отключённый или удалённый владелец не получает статус «не запрещено».

mod im_support;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use im_support::{build_ctx, seed_user};
use rusqlite::params;
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserNew;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_service::DeviceMeta;
use trackly_core::auth::Identity;
use trackly_infra::error_conversions::map_rusqlite;

const PASSWORD: &str = "Пароль-Тест-123";
const DEV: &str = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    device: (&str, &str),
    extra: Option<(&str, &str)>,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-link-device", device.0)
        .header("x-link-secret", device.1);
    if body.is_some() {
        b = b.header(header::CONTENT_TYPE, "application/json");
    }
    if let Some((k, v)) = extra {
        b = b.header(k, v);
    }
    let mut req = b
        .body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo::<std::net::SocketAddr>(
            "192.0.2.77:4000".parse().unwrap(),
        ));
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null),
    )
}

struct Fx {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    app: axum::Router,
    secret: String,
}

async fn fx() -> Fx {
    let (ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "rd_adm", "Смирнов С.С.", "admin").await;
    ctx.auth
        .create_user(
            UserNew {
                login: "petrov".into(),
                full_name: "Петров П.П.".into(),
                password: PASSWORD.into(),
                role: "employee".into(),
                email: None,
            },
            &Identity::trusted_admin(),
        )
        .await
        .unwrap();
    let issued = ctx
        .link
        .create_invite("trackly.example.test", 8443, [7u8; 32], 3600, admin)
        .await
        .unwrap();
    let decoded = link_proto::InviteCode::decode(&issued.code).unwrap();
    let secret = ctx
        .link
        .enroll(
            &URL_SAFE_NO_PAD.encode(decoded.secret),
            DeviceMeta {
                device_id: DEV.into(),
                hostname: "PC-EXAMPLE-02".into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                client_version: "1.0.0".into(),
                ip: None,
            },
        )
        .await
        .unwrap();
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    Fx {
        ctx,
        _dir: dir,
        app,
        secret,
    }
}

const URI: &str = "/api/v1/link_device_status";

async fn status(f: &Fx, dev: &str, secret: &str) -> (StatusCode, serde_json::Value) {
    call(&f.app, "POST", URI, (dev, secret), None, None).await
}

async fn login(f: &Fx) {
    let (st, json) = call(
        &f.app,
        "POST",
        "/api/v1/link_auth_login",
        (DEV, &f.secret),
        None,
        Some(serde_json::json!({ "login": "petrov", "password": PASSWORD })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
}

async fn set_user(f: &Fx, sql: &'static str) {
    f.ctx
        .writer
        .execute(move |conn| {
            conn.execute(sql, params![]).map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}

async fn banned(f: &Fx) -> bool {
    let (st, json) = status(f, DEV, &f.secret).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    json["banned"].as_bool().unwrap()
}

#[tokio::test]
async fn active_owner_is_not_banned() {
    let f = fx().await;
    login(&f).await;
    assert!(!banned(&f).await);
}

#[tokio::test]
async fn device_without_owner_keeps_old_behaviour() {
    let f = fx().await;
    assert!(!banned(&f).await);
}

#[tokio::test]
async fn disabled_owner_gets_banned_answer() {
    let f = fx().await;
    login(&f).await;
    set_user(&f, "UPDATE users SET is_active = 0 WHERE login = 'petrov'").await;
    assert!(banned(&f).await);
    set_user(&f, "UPDATE users SET is_active = 1 WHERE login = 'petrov'").await;
    assert!(
        !banned(&f).await,
        "после включения владельца статус возвращается"
    );
}

#[tokio::test]
async fn deleted_owner_gets_banned_answer() {
    let f = fx().await;
    login(&f).await;
    set_user(
        &f,
        "UPDATE users SET deleted_at_utc = 1700000000 WHERE login = 'petrov'",
    )
    .await;
    assert!(banned(&f).await);
}
