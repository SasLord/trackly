//! Присутствие на НАСТОЯЩЕМ WebSocket (Phase 55.2-02, ONL-01, ONL-04; D-02..D-04,
//! D-12): тикер с коротким периодом и паузой, кадры `im_presence` и снимок
//! `im_presence_snapshot`. Имена вымышленные.
//!
//! Кадры фильтруются по `userId`: тикер рассылает изменения всех пользователей.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use trackly_app::context::AppCtx;
use trackly_app::dto::auth::UserPatch;
use trackly_app::http::build_router;
use trackly_app::server::presence_ticker::{
    spawn_presence_ticker_with, PRESENCE_SINGLE_FRAMES_MAX,
};
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_core::auth::{Identity, Role};

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_user};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const PERIOD: Duration = Duration::from_millis(50);
const GRACE: Duration = Duration::from_millis(600);
const WAIT: Duration = Duration::from_secs(5);

async fn serve(ctx: &AppCtx) -> SocketAddr {
    let app = build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    addr
}

/// Открывает сокет и дожидается hello: соединение к этому моменту зарегистрировано.
async fn connect(addr: SocketAddr, cookie: &str) -> Ws {
    let mut req = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    let v = tokio::time::timeout(WAIT, json_frame(&mut ws))
        .await
        .expect("нет hello");
    assert_eq!(v["type"], "hello", "{v}");
    ws
}

async fn json_frame(ws: &mut Ws) -> Value {
    loop {
        let m = ws.next().await.expect("stream closed").expect("ws frame");
        if let TMessage::Text(t) = m {
            return serde_json::from_str(t.as_str()).expect("json frame");
        }
    }
}

/// Значение `state` следующего кадра присутствия указанного пользователя.
async fn next_presence(ws: &mut Ws, user_id: i64) -> Value {
    tokio::time::timeout(WAIT, async {
        loop {
            let v = json_frame(ws).await;
            if v["type"] == "im_presence" && v["userId"] == user_id {
                return v["state"].clone();
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("нет кадра присутствия пользователя {user_id}"))
}

/// Первое появление `online`: до него пауза после запуска могла уже дать `offline`.
async fn wait_online(ws: &mut Ws, user_id: i64) {
    loop {
        let state = next_presence(ws, user_id).await;
        if state == "online" {
            return;
        }
        assert_eq!(state, "offline", "до подключения ждали только offline");
    }
}

async fn activity(ws: &mut Ws, state: &str) {
    let frame = json!({ "type": "activity", "state": state }).to_string();
    ws.send(TMessage::Text(frame.into())).await.unwrap();
}

async fn close(mut ws: Ws) {
    ws.close(None).await.unwrap();
    tokio::time::timeout(WAIT, async { while ws.next().await.is_some() {} })
        .await
        .expect("сервер не закрыл соединение");
}

async fn snapshot(ctx: &AppCtx, cookie: &str) -> HashMap<i64, String> {
    let (st, body) = post(ctx, "im_presence_snapshot", cookie, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body["users"]
        .as_array()
        .expect("users")
        .iter()
        .map(|u| {
            (
                u["userId"].as_i64().expect("userId"),
                u["state"].as_str().expect("state").to_string(),
            )
        })
        .collect()
}

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    addr: SocketAddr,
    a: i64,
    b: i64,
    ck_a: String,
    ck_b: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "pr_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "pr_b", "Петров П.П.", "employee").await;
    let addr = serve(&ctx).await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        addr,
        a,
        b,
    }
}

fn start_ticker(w: &World) {
    spawn_presence_ticker_with(&w.ctx, w.ctx.shutdown.clone(), PERIOD, GRACE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn connect_away_second_connection_and_offline_after_grace() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        start_ticker(&w);
        let mut observer = connect(w.addr, &w.ck_b).await;

        let mut first = connect(w.addr, &w.ck_a).await;
        wait_online(&mut observer, w.a).await;

        activity(&mut first, "away").await;
        assert_eq!(next_presence(&mut observer, w.a).await, "away");

        // Второе активное соединение перевешивает простаивающее.
        let second = connect(w.addr, &w.ck_a).await;
        assert_eq!(next_presence(&mut observer, w.a).await, "online");

        // Сначала простаивающее: активное остаётся, состояние не меняется.
        close(first).await;
        tokio::time::sleep(PERIOD * 4).await;
        let closed_at = Instant::now();
        close(second).await;

        // Следующий кадр — сразу offline, и не раньше паузы.
        assert_eq!(next_presence(&mut observer, w.a).await, "offline");
        assert!(
            closed_at.elapsed() >= GRACE,
            "offline раньше паузы: {:?}",
            closed_at.elapsed()
        );
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn snapshot_has_online_away_offline() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let c = seed_user(&w.ctx, "pr_c", "Сидорова А.А.", "employee").await;
        let _a = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        activity(&mut b, "away").await;

        // Кадр activity сервер разбирает асинхронно.
        let users = tokio::time::timeout(WAIT, async {
            loop {
                let users = snapshot(&w.ctx, &w.ck_a).await;
                if users.get(&w.b).map(String::as_str) == Some("away") {
                    return users;
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .expect("away не дошёл до снимка");

        assert_eq!(users[&w.a], "online");
        assert_eq!(users[&c], "offline");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn system_user_is_absent_from_snapshot_and_frames() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let system: i64 = w
            .ctx
            .readers
            .acquire()
            .query_row("SELECT id FROM users WHERE is_system = 1", [], |r| r.get(0))
            .expect("системная запись");
        let ck_system = cookie(&w.ctx, system, Role::Admin).await;
        start_ticker(&w);
        let mut observer = connect(w.addr, &w.ck_b).await;
        // Даже с открытым соединением системной записи в присутствии нет.
        let _system = connect(w.addr, &ck_system).await;
        let _a = connect(w.addr, &w.ck_a).await;

        // Кадры одной сверки уходят по возрастанию id, системный — раньше новичков:
        // дойдя до A, мы прочли бы и его.
        assert!(system < w.a);
        loop {
            let v = tokio::time::timeout(WAIT, json_frame(&mut observer))
                .await
                .expect("нет кадра");
            assert_ne!(v["userId"], system, "кадр о системной записи: {v}");
            if v["userId"] == w.a && v["state"] == "online" {
                break;
            }
        }

        let users = snapshot(&w.ctx, &w.ck_b).await;
        assert!(users.contains_key(&w.a), "{users:?}");
        assert!(!users.contains_key(&system), "{users:?}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_gives_null_and_leaves_snapshot() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        start_ticker(&w);
        let mut observer = connect(w.addr, &w.ck_b).await;
        let _a = connect(w.addr, &w.ck_a).await;
        wait_online(&mut observer, w.a).await;

        let version = w.ctx.auth.get_user_by_id(w.a).await.unwrap().version;
        let patch = UserPatch {
            full_name: None,
            role: None,
            email: None,
            is_active: Some(false),
            password: None,
        };
        let admin = Identity {
            user_id: None,
            role: Role::Admin,
        };
        w.ctx
            .auth
            .update_user(w.a, version, patch, &admin)
            .await
            .expect("update_user");

        assert_eq!(next_presence(&mut observer, w.a).await, Value::Null);
        let users = snapshot(&w.ctx, &w.ck_b).await;
        assert!(!users.contains_key(&w.a), "{users:?}");
        assert!(users.contains_key(&w.b), "{users:?}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// WR-01: много изменений за один тик доходят до сокета одним кадром `im_presence_batch`,
/// а не россыпью `im_presence` (проверяется подключение пачки в самом тикере).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mass_tick_reaches_socket_as_single_batch() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let mut crowd = vec![w.a];
        for i in 0..=PRESENCE_SINGLE_FRAMES_MAX {
            let login = format!("pr_m{i}");
            crowd.push(seed_user(&w.ctx, &login, "Сидорова А.А.", "employee").await);
        }
        let mut observer = connect(w.addr, &w.ck_b).await;
        // Не входившие становятся «не в сети» все разом: в первый тик после паузы.
        start_ticker(&w);

        let batch = loop {
            let v = tokio::time::timeout(WAIT, json_frame(&mut observer))
                .await
                .expect("нет кадра im_presence_batch");
            if v["type"] == "im_presence_batch" {
                break v;
            }
            let single = v["userId"].as_i64();
            assert!(
                v["type"] != "im_presence" || !single.is_some_and(|id| crowd.contains(&id)),
                "массовый тик ушёл отдельным кадром: {v}"
            );
        };
        let users: HashMap<i64, &str> = batch["users"]
            .as_array()
            .expect("users")
            .iter()
            .map(|u| (u["userId"].as_i64().unwrap(), u["state"].as_str().unwrap()))
            .collect();
        for id in &crowd {
            assert_eq!(users.get(id), Some(&"offline"), "{batch}");
        }
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}
