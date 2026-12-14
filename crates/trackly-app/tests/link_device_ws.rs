//! Связь устройства Link: публичный WS `/api/v1/link_device_ws` (Phase 45.1-09).
//! Данные вымышленные. Роутер собран настоящим `build_router`.

mod im_support;
use std::net::SocketAddr;
use std::time::Duration;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{header, Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use im_support::{build_ctx, seed_user};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tower::ServiceExt;
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;
use trackly_app::context::AppCtx;
use trackly_app::http::auth::SessionIdentity;
use trackly_app::http::build_router;
use trackly_app::http::link::{SESSION_DEVICE_KEY, SESSION_LOGIN_KEY};
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::link_service::{DeviceMeta, LoginMethod};

const DEV_A: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddd01";
const DEV_B: &str = "dddddddd-dddd-4ddd-8ddd-dddddddddd02";

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Fx {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    addr: SocketAddr,
    admin: i64,
}

/// Регистрирует устройство, возвращает его секрет.
async fn enroll(ctx: &AppCtx, admin: i64, device: &str) -> String {
    let issued = ctx
        .link
        .create_invite("trackly.example.test", 8443, [7u8; 32], 3600, admin)
        .await
        .unwrap();
    let decoded = link_proto::InviteCode::decode(&issued.code).unwrap();
    ctx.link
        .enroll(
            &URL_SAFE_NO_PAD.encode(decoded.secret),
            DeviceMeta {
                device_id: device.to_string(),
                hostname: "PC-EXAMPLE-01".into(),
                os: "windows".into(),
                arch: "x86_64".into(),
                client_version: "1.0.0".into(),
                ip: None,
            },
        )
        .await
        .unwrap()
}

async fn fx() -> Fx {
    let (ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "dw_adm", "Смирнов С.С.", "admin").await;
    let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let app = build_router(&ctx, store);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    Fx {
        ctx,
        _dir: dir,
        addr,
        admin,
    }
}

async fn try_connect(
    addr: SocketAddr,
    device: &str,
    secret: &str,
) -> Result<Ws, tokio_tungstenite::tungstenite::Error> {
    let mut req = format!("ws://{addr}/api/v1/link_device_ws")
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("x-link-device", device.parse().unwrap());
    req.headers_mut()
        .insert("x-link-secret", secret.parse().unwrap());
    tokio_tungstenite::connect_async(req)
        .await
        .map(|(ws, _)| ws)
}

async fn next_text(ws: &mut Ws) -> serde_json::Value {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await {
            Ok(Some(Ok(TMessage::Text(t)))) => return serde_json::from_str(t.as_str()).unwrap(),
            Ok(Some(Ok(_))) => continue,
            other => panic!("ждали текстовый кадр, получили {other:?}"),
        }
    }
}

/// Подключение и обязательный hello.
async fn connect(addr: SocketAddr, device: &str, secret: &str) -> Ws {
    let mut ws = try_connect(addr, device, secret).await.expect("ws connect");
    let hello = next_text(&mut ws).await;
    assert_eq!(hello["type"], "hello");
    ws
}

async fn close_code(ws: &mut Ws) -> Option<u16> {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await {
            Ok(Some(Ok(TMessage::Close(Some(f))))) => return Some(u16::from(f.code)),
            Ok(Some(Ok(TMessage::Close(None)))) => return None,
            Ok(Some(Ok(_))) => continue,
            other => panic!("ждали Close-кадр, получили {other:?}"),
        }
    }
}

async fn stays_open(ws: &mut Ws) -> bool {
    !matches!(
        tokio::time::timeout(Duration::from_millis(300), ws.next()).await,
        Ok(Some(Ok(TMessage::Close(_)))) | Ok(None)
    )
}

async fn wait_until<F: Fn() -> bool>(f: F) -> bool {
    for _ in 0..100 {
        if f() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

async fn row(ctx: &AppCtx, id: &str) -> trackly_app::dto::link::LinkDeviceRowDto {
    ctx.link
        .list_device_dtos()
        .await
        .unwrap()
        .into_iter()
        .find(|d| d.device_id == id)
        .expect("устройство в списке")
}

fn status_of(e: &tokio_tungstenite::tungstenite::Error) -> Option<u16> {
    match e {
        tokio_tungstenite::tungstenite::Error::Http(r) => Some(r.status().as_u16()),
        _ => None,
    }
}

#[tokio::test]
async fn link_device_ws_upgrades_without_session_and_tracks_presence() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;
    assert!(f.ctx.link_hub.is_online(DEV_A));
    ws.close(None).await.unwrap();
    drop(ws);
    assert!(
        wait_until(|| !f.ctx.link_hub.is_online(DEV_A)).await,
        "после закрытия запись должна исчезнуть"
    );
}

#[tokio::test]
async fn link_device_ws_rejects_bad_secret_unknown_and_banned_before_upgrade() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let err = try_connect(f.addr, DEV_A, "wrong-secret").await.err();
    assert_eq!(status_of(&err.expect("ошибка")), Some(401));
    let err = try_connect(f.addr, DEV_B, &secret).await.err();
    assert_eq!(status_of(&err.expect("ошибка")), Some(401));
    assert!(!f.ctx.link_hub.is_online(DEV_A));

    f.ctx.link.ban_device(DEV_A, f.admin).await.unwrap();
    let err = try_connect(f.addr, DEV_A, &secret).await.err();
    assert_eq!(status_of(&err.expect("ошибка")), Some(403));
}

#[tokio::test]
async fn link_device_ws_ban_closes_with_revoked_code() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;
    f.ctx.link.ban_device(DEV_A, f.admin).await.unwrap();
    assert_eq!(
        close_code(&mut ws).await,
        Some(link_proto::dto::REVOKED_CLOSE_CODE)
    );
}

#[tokio::test]
async fn link_device_ws_client_state_is_recorded_and_garbage_ignored() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;

    // Невалидные кадры не рвут соединение и ничего не пишут.
    ws.send(TMessage::Text("не json".into())).await.unwrap();
    ws.send(TMessage::Text(
        r#"{"type":"client_state","version":"не версия"}"#.into(),
    ))
    .await
    .unwrap();
    let big = format!(
        r#"{{"type":"client_state","version":"1.2.3","state":"downloading","pad":"{}"}}"#,
        "x".repeat(2048)
    );
    ws.send(TMessage::Text(big.into())).await.unwrap();
    ws.send(TMessage::Binary(vec![1, 2, 3].into()))
        .await
        .unwrap();
    assert!(stays_open(&mut ws).await);
    assert_eq!(row(&f.ctx, DEV_A).await.client_version, "1.0.0");

    // id в кадре не доверяется: запись идёт по устройству из заголовков.
    ws.send(TMessage::Text(
        format!(
            r#"{{"type":"client_state","deviceId":"{DEV_B}","version":"1.4.0","state":"downloading"}}"#
        )
        .into(),
    ))
    .await
    .unwrap();
    for _ in 0..100 {
        if row(&f.ctx, DEV_A).await.client_version == "1.4.0" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let r = row(&f.ctx, DEV_A).await;
    assert_eq!(r.client_version, "1.4.0");
    assert_eq!(r.update_state.as_deref(), Some("downloading"));
    assert!(stays_open(&mut ws).await);
}

#[tokio::test]
async fn link_device_ws_state_frames_are_rate_limited() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;
    for i in 1..=30 {
        ws.send(TMessage::Text(
            format!(r#"{{"type":"client_state","version":"2.0.{i}"}}"#).into(),
        ))
        .await
        .unwrap();
    }
    tokio::time::sleep(Duration::from_millis(800)).await;
    // Принято ровно 20 кадров: последняя записанная версия 2.0.20.
    assert_eq!(row(&f.ctx, DEV_A).await.client_version, "2.0.20");
    assert!(stays_open(&mut ws).await);
}

#[tokio::test]
async fn link_device_ws_ping_gets_pong() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;
    ws.send(TMessage::Text(r#"{"type":"ping"}"#.into()))
        .await
        .unwrap();
    assert_eq!(next_text(&mut ws).await["type"], "pong");
}

#[tokio::test]
async fn link_device_ws_update_now_online_and_offline_mark() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;

    // Офлайн-отметка выдаётся сразу после hello и снимается.
    f.ctx
        .link_builds
        .mark_update_now(&[DEV_A.to_string()])
        .await
        .unwrap();
    assert!(f.ctx.link_builds.has_update_now_mark(DEV_A).await.unwrap());
    let mut ws = try_connect(f.addr, DEV_A, &secret).await.unwrap();
    assert_eq!(next_text(&mut ws).await["type"], "hello");
    assert_eq!(next_text(&mut ws).await["type"], "update_now");
    for _ in 0..100 {
        if !f.ctx.link_builds.has_update_now_mark(DEV_A).await.unwrap() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!f.ctx.link_builds.has_update_now_mark(DEV_A).await.unwrap());

    // Онлайн-сигналы хаба превращаются в кадры.
    f.ctx.link_hub.signal_devices(
        &[DEV_A.to_string()],
        trackly_app::server::link_hub::LinkSignal::UpdateNow,
    );
    assert_eq!(next_text(&mut ws).await["type"], "update_now");
    f.ctx.link_hub.hint_devices(&[DEV_A.to_string()]);
    assert_eq!(next_text(&mut ws).await["type"], "update_hint");
}

#[tokio::test]
async fn link_device_ws_open_unhides_device() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    f.ctx.link.hide_device(DEV_A).await.unwrap();
    assert!(row(&f.ctx, DEV_A).await.hidden);
    let _ws = connect(f.addr, DEV_A, &secret).await;
    // Скрытие снимается после отправки hello (device_ws_loop), асинхронно к клиенту:
    // ждём, как в link_device_ws_update_now_*, иначе гонка на медленном раннере macOS.
    for _ in 0..100 {
        if !row(&f.ctx, DEV_A).await.hidden {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(
        !row(&f.ctx, DEV_A).await.hidden,
        "открытие связи возвращает компьютер в список"
    );
}

#[tokio::test]
async fn link_device_ws_plain_get_is_not_spa_html() {
    let f = fx().await;
    let store = RusqliteSessionStore::new(f.ctx.writer.clone(), f.ctx.readers.clone());
    let app = build_router(&f.ctx, store);
    let mut req = Request::builder()
        .method("GET")
        .uri("/api/v1/link_device_ws")
        .body(Body::empty())
        .unwrap();
    req.extensions_mut().insert(ConnectInfo::<SocketAddr>(
        "192.0.2.55:4000".parse().unwrap(),
    ));
    let res = app.oneshot(req).await.unwrap();
    assert!(res.status().is_client_error(), "{}", res.status());
    assert_ne!(res.status(), StatusCode::OK);
    let ct = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(!ct.starts_with("text/html"), "content-type: {ct}");
}

#[tokio::test]
async fn link_device_ws_online_device_is_not_deleted_then_deleted_offline() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let mut ws = connect(f.addr, DEV_A, &secret).await;
    let out = f
        .ctx
        .link
        .delete_devices(&[DEV_A.to_string()])
        .await
        .unwrap();
    assert_eq!((out.deleted, out.skipped_online), (0, 1));
    assert!(stays_open(&mut ws).await);

    ws.close(None).await.unwrap();
    drop(ws);
    assert!(wait_until(|| !f.ctx.link_hub.is_online(DEV_A)).await);
    let out = f
        .ctx
        .link
        .delete_devices(&[DEV_A.to_string()])
        .await
        .unwrap();
    assert_eq!(out.deleted, 1);
    // Удалённое устройство больше не принимается.
    let err = try_connect(f.addr, DEV_A, &secret).await.err();
    assert_eq!(status_of(&err.expect("ошибка")), Some(401));
}

/// Устаревшая Link-сессия (вход отозван) в запросе не должна ломать связь
/// устройства: маршрут публичный и идёт мимо link_guard (PUBLIC_ROUTES).
#[tokio::test]
async fn link_device_ws_ignores_stale_revoked_link_session() {
    let f = fx().await;
    let secret = enroll(&f.ctx, f.admin, DEV_A).await;
    let uid = seed_user(&f.ctx, "dw_emp", "Петров П.П.", "employee").await;
    let issued = f
        .ctx
        .link
        .record_login(DEV_A, uid, LoginMethod::Password)
        .await
        .unwrap();
    let store = RusqliteSessionStore::new(f.ctx.writer.clone(), f.ctx.readers.clone());
    let id = Id::default();
    let si = SessionIdentity {
        user_id: Some(uid),
        role: "employee".to_string(),
    };
    let mut record = Record {
        id,
        data: Default::default(),
        expiry_date: time::OffsetDateTime::now_utc() + time::Duration::days(1),
    };
    record
        .data
        .insert("identity".into(), serde_json::to_value(&si).unwrap());
    record
        .data
        .insert(SESSION_DEVICE_KEY.into(), serde_json::json!(DEV_A));
    record
        .data
        .insert(SESSION_LOGIN_KEY.into(), serde_json::json!(issued.login_id));
    store.create(&mut record).await.unwrap();
    // Вход отозван, само устройство не запрещено: сессия устарела, устройство валидно.
    let login_id = issued.login_id;
    f.ctx
        .writer
        .execute(move |c| {
            c.execute(
                "UPDATE link_logins SET revoked_at_utc = 1700000000 WHERE id = ?1",
                [login_id],
            )
            .map_err(trackly_infra::error_conversions::map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();

    let mut req = format!("ws://{}/api/v1/link_device_ws", f.addr)
        .into_client_request()
        .unwrap();
    req.headers_mut()
        .insert("x-link-device", DEV_A.parse().unwrap());
    req.headers_mut()
        .insert("x-link-secret", secret.parse().unwrap());
    req.headers_mut()
        .insert("cookie", format!("id={id}").parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("публичный маршрут принимает устройство");
    assert_eq!(next_text(&mut ws).await["type"], "hello");
}
