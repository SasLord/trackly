//! Контракт путей Link (52-23, W-1). Каждый путь, по которому клиент Link
//! обращается к серверу, вызывается против настоящего `build_router`:
//! ответом должен быть ответ маршрута, а не `spa_fallback` (index.html или
//! JSON NOT_FOUND с сущностью `api_route`).

mod im_support;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use im_support::build_ctx;
use tower::ServiceExt;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;

/// (метод, путь, ожидаемый статус без заголовков устройства и без сессии).
fn table() -> Vec<(&'static str, &'static str, StatusCode)> {
    use link_proto as p;
    vec![
        ("POST", p::PATH_ENROLL, StatusCode::BAD_REQUEST),
        ("POST", p::PATH_AUTH_LOGIN, StatusCode::UNAUTHORIZED),
        ("GET", p::PATH_AUTH_SSO, StatusCode::UNAUTHORIZED),
        ("POST", p::PATH_RESUME, StatusCode::UNAUTHORIZED),
        ("POST", p::PATH_LOGOUT, StatusCode::UNAUTHORIZED),
        ("POST", p::PATH_DEVICE_STATUS, StatusCode::UNAUTHORIZED),
        ("POST", p::PATH_UPDATE_CHECK, StatusCode::UNAUTHORIZED),
        ("GET", p::PATH_UPDATE_DOWNLOAD, StatusCode::UNAUTHORIZED),
        ("GET", p::PATH_DEVICE_WS, StatusCode::BAD_REQUEST),
        ("POST", p::PATH_PREFS_GET, StatusCode::UNAUTHORIZED),
    ]
}

#[tokio::test]
async fn every_client_path_hits_a_real_route() {
    let (ctx, _dir) = build_ctx().await;
    let app = build_router(
        &ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    for (method, path, expected) in table() {
        let mut req = Request::builder()
            .method(method)
            .uri(path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::empty())
            .unwrap();
        req.extensions_mut()
            .insert(ConnectInfo::<std::net::SocketAddr>(
                "192.0.2.77:4000".parse().unwrap(),
            ));
        let res = app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let ct = res
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !ct.starts_with("text/html"),
            "{method} {path}: ответ spa_fallback (index.html)"
        );
        assert!(
            !text.contains("api_route"),
            "{method} {path}: маршрут не зарегистрирован ({text})"
        );
        assert_eq!(status, expected, "{method} {path}: {text}");
    }
}
