//! Доставка стирания навсегда на НАСТОЯЩЕМ WebSocket и дельтой (Фаза 52-07, D-11).
//! Данные вымышленные.

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use axum::http::StatusCode;
use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::im_hub::ImSignal;

mod chatmod_support;
mod im_support;
use chatmod_support::*;
use im_support::http::post;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn serve(ctx: &AppCtx) -> SocketAddr {
    let app = build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = tokio::net::TcpListener::local_addr(&listener).unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await;
    });
    addr
}

async fn frame(ws: &mut Ws, who: &str) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: no frame within 5s"))
            .unwrap_or_else(|| panic!("{who}: stream closed"))
            .expect("ws frame");
        if let TMessage::Text(t) = m {
            return serde_json::from_str(t.as_ref()).expect("json frame");
        }
    }
}

async fn connect(addr: SocketAddr, cookie: &str) -> Ws {
    let mut req = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    let v = frame(&mut ws, "hello").await;
    assert_eq!(v["type"], "hello");
    ws
}

/// Контрольный сигнал в несуществующую беседу: строго упорядочен в канале пользователя,
/// поэтому первый кадр после него обязан быть контрольным, а не проверяемым.
const CONTROL_CONV: i64 = 987_654;

fn control(ctx: &AppCtx, user: i64) {
    ctx.im_hub.publish(
        &[user],
        ImSignal::Changed {
            conversation_id: CONTROL_CONV,
            rev: 1,
        },
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_reaches_online_member_and_offline_member_by_delta() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let addr = serve(&w.ctx).await;
        let secret = "секретная закупочная фраза";
        let m = send(&w, &w.ck_author, w.conv, "d-0001", secret, None).await;
        let (mid, cursor) = (m["id"].as_i64().unwrap(), m["rev"].as_i64().unwrap());
        // Сидорова офлайн сохранила курсор до удаления, Петров онлайн.
        let mut online = connect(addr, &w.ck_author).await;
        let mut admin_ws = connect(addr, &w.ck_admin).await;
        author_delete(&w, w.conv, mid).await;
        let v = frame(&mut online, "автор: после удаления").await;
        assert_eq!(v["type"], "im_changed", "{v}");

        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let v = frame(&mut online, "автор: после стирания").await;
        assert_eq!(v["type"], "im_changed", "{v}");
        assert_eq!(v["conversationId"], json!(w.conv), "{v}");
        assert!(!v.to_string().contains(secret));
        let rev = v["rev"].as_i64().unwrap();

        // Дельта от старого курсора несёт надгробие без текста.
        let (st, s) = post(
            &w.ctx,
            "im_sync",
            &w.ck_peer,
            json!({ "cursors": [{ "conversationId": w.conv, "rev": cursor }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{s}");
        let msgs = s["conversations"][0]["messages"]
            .as_array()
            .unwrap()
            .clone();
        let t = msgs
            .iter()
            .find(|x| x["id"] == json!(mid))
            .expect("надгробие в дельте");
        assert_eq!(t["purged"], json!(true), "{t}");
        assert!(t["rev"].as_i64().unwrap() <= rev && t["rev"].as_i64().unwrap() > cursor);
        assert!(!t.to_string().contains(secret), "{t}");

        // Перезагрузка страницы истории надгробия не содержит.
        let page = history(&w, &w.ck_peer, w.conv).await;
        assert!(page.iter().all(|x| x["id"] != json!(mid)));

        // Администратор-неучастник сигнала не получает: первый кадр - контрольный.
        control(&w.ctx, w.admin);
        let v = frame(&mut admin_ws, "админ").await;
        assert_eq!(
            v["conversationId"],
            json!(CONTROL_CONV),
            "сигнал дошёл неучастнику: {v}"
        );
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chatmod_purge_is_invisible_to_a_member_who_left() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let addr = serve(&w.ctx).await;
        let m = send(&w, &w.ck_author, w.conv, "d-0002", "прощальное", None).await;
        let mid = m["id"].as_i64().unwrap();
        author_delete(&w, w.conv, mid).await;
        let mut peer = connect(addr, &w.ck_peer).await;
        im_support::remove_member(&w.ctx, w.conv, w.peer)
            .await
            .unwrap();

        let (st, r) = purge(&w, &w.ck_admin, w.conv, mid).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        // Вышедший сигнала не получает.
        control(&w.ctx, w.peer);
        let v = frame(&mut peer, "вышедший").await;
        assert_eq!(
            v["conversationId"],
            json!(CONTROL_CONV),
            "сигнал дошёл вышедшему: {v}"
        );
        // И снимка с надгробием не видит.
        let page = history(&w, &w.ck_peer, w.conv).await;
        assert!(page.iter().all(|x| x["id"] != json!(mid)), "{page:?}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}
