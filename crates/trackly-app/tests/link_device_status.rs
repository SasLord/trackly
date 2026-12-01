//! Публичный маршрут link_device_status (Phase 44-23, G-2). Имена вымышленные.
//! Устройство запрещается настоящим `revoke_login`, разрешается `allow_device`.

mod im_support;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use im_support::{build_ctx, seed_user};
use tower::ServiceExt;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserNew;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_service::DeviceMeta;
use trackly_core::auth::Identity;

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
    admin: i64,
    secret: String,
}

async fn fx() -> Fx {
    let (ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "rd_adm", "Смирнов С.С.", "admin").await;
    ctx.auth
        .create_user(
            UserNew {
                login: "fedorov".into(),
                full_name: "Фёдоров Ф.Ф.".into(),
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
        admin,
        secret,
    }
}

const URI: &str = "/api/v1/link_device_status";

async fn status(f: &Fx, dev: &str, secret: &str) -> (StatusCode, serde_json::Value) {
    call(&f.app, "POST", URI, (dev, secret), None, None).await
}

async fn ban(f: &Fx) {
    let (st, json) = call(
        &f.app,
        "POST",
        "/api/v1/link_auth_login",
        (DEV, &f.secret),
        None,
        Some(serde_json::json!({ "login": "fedorov", "password": PASSWORD })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{json}");
    let id = f.ctx.link.list_active_logins().await.unwrap()[0].login_id;
    f.ctx.link.revoke_login(id, f.admin).await.unwrap();
}

#[tokio::test]
async fn active_device_not_banned() {
    let f = fx().await;
    let (st, json) = status(&f, DEV, &f.secret).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json, serde_json::json!({ "banned": false }));
}

#[tokio::test]
async fn banned_device_reports_banned_then_allowed() {
    let f = fx().await;
    ban(&f).await;
    let (st, json) = status(&f, DEV, &f.secret).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json, serde_json::json!({ "banned": true }));

    f.ctx.link.allow_device(DEV).await.unwrap();
    let (st, json) = status(&f, DEV, &f.secret).await;
    assert_eq!(st, StatusCode::OK, "{json}");
    assert_eq!(json, serde_json::json!({ "banned": false }));
}

#[tokio::test]
async fn bad_secret_and_unknown_device_are_indistinguishable() {
    let f = fx().await;
    let (s1, j1) = status(&f, DEV, "wrong-secret").await;
    let (s2, j2) = status(&f, "dddddddd-dddd-4ddd-8ddd-dddddddddddd", &f.secret).await;
    assert_eq!(s1, StatusCode::UNAUTHORIZED);
    assert_eq!(s2, StatusCode::UNAUTHORIZED);
    assert_eq!(j1["code"], "LINK_DEVICE_UNKNOWN");
    assert_eq!(j1, j2);
}

#[tokio::test]
async fn missing_headers_unauthorized() {
    let f = fx().await;
    let mut req = Request::builder()
        .method("POST")
        .uri(URI)
        .body(Body::empty())
        .unwrap();
    req.extensions_mut()
        .insert(ConnectInfo::<std::net::SocketAddr>(
            "192.0.2.77:4000".parse().unwrap(),
        ));
    let res = f.app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn rate_limited_on_sixth_request() {
    let f = fx().await;
    let mut last = StatusCode::OK;
    for _ in 0..6 {
        last = status(&f, DEV, &f.secret).await.0;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}
