//! Сканер утечки текста удалённого сообщения (Фаза 50-06, MOP-02, D-06).
//! Маркер удалённого сообщения не должен встретиться ни в одном JSON-ответе чата
//! и в кадре доставки. Имена и текст вымышленные.
//!
//! Регистр маршрутов, покрытых сканером (планы 12, 14, 16 дополняют его своими
//! ответами через `assert_no_marker`):
//! - im_history, im_sync, im_list (превью и плашка закрепа), im_members_list,
//!   ответ самого im_delete, цитата ответа, кадр WS `im_changed`.
//! - im_forward (пересылка, план 12): ответ и копия без маркера удалённого.
//! - im_message_info (план 14): удалённое сообщение - отказ, маркера нет.
//! - TODO плана 16: поиск.

use std::net::SocketAddr;
use std::time::Duration;

use axum::http::StatusCode;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const MARKER: &str = "СЕКРЕТНЫЙ_МАРКЕР_01";

/// Единая точка проверки: маркера нет ни в одном из собранных ответов.
fn assert_no_marker(responses: &[(&str, Value)]) {
    for (route, v) in responses {
        let s = v.to_string();
        assert!(
            !s.contains(MARKER),
            "{route}: маркер удалённого в ответе: {s}"
        );
    }
}

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_i: String,
    ck_p: String,
    ivanov: i64,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "sv_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "sv_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        conv,
    }
}

async fn send(w: &World, ck: &str, cid: &str, text: &str, reply: Option<i64>) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "text": text, "replyToId": reply }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

/// Ответы всех маршрутов чтения от имени читателя.
async fn read_all(w: &World, ck: &str) -> Vec<(&'static str, Value)> {
    let mut out = Vec::new();
    for (name, body) in [
        (
            "im_history",
            json!({ "conversationId": w.conv, "limit": 200 }),
        ),
        (
            "im_sync",
            json!({ "cursors": [{ "conversationId": w.conv, "rev": 0 }] }),
        ),
        ("im_list", json!({})),
        ("im_members_list", json!({ "conversationId": w.conv })),
    ] {
        let (st, r) = post(&w.ctx, name, ck, body).await;
        assert_eq!(st, StatusCode::OK, "{name}: {r}");
        out.push((name, r));
    }
    out
}

async fn pin(w: &World, mid: i64) {
    let (conv, ivanov) = (w.conv, w.ivanov);
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_conversations SET pinned_message_id = ?2, pinned_by_user_id = ?3, \
                 pinned_at_utc = 1700000000 WHERE id = ?1",
                rusqlite::params![conv, mid, ivanov],
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_marker_absent_after_delete_of_quoted_pinned_edited_message() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let orig = send(&w, &w.ck_i, "v-0001", &format!("{MARKER} исходно"), None).await;
        let oid = orig["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_edit",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": oid, "text": format!("{MARKER} после правки") }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let _ = send(&w, &w.ck_p, "v-0002", "ответ без маркера", Some(oid)).await;
        pin(&w, oid).await;

        // Контроль: до удаления маркер виден (сканер не вакуумный).
        let before = read_all(&w, &w.ck_p).await;
        assert!(
            before.iter().any(|(_, v)| v.to_string().contains(MARKER)),
            "до удаления маркер обязан быть виден хотя бы в истории"
        );
        let list_before = before
            .iter()
            .find(|(n, _)| *n == "im_list")
            .map(|(_, v)| v.to_string())
            .unwrap();
        assert!(
            list_before.contains("pinnedMessage") && list_before.contains(MARKER),
            "контроль: плашка закрепа до удаления несёт маркер"
        );

        let (st, del) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": oid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{del}");
        let mut all = read_all(&w, &w.ck_p).await;
        all.extend(read_all(&w, &w.ck_i).await);
        all.push(("im_delete", del));
        assert_no_marker(&all);
        // MOP-07: плашка с маркером исчезла вместе со снятым закрепом.
        let (_, list) = post(&w.ctx, "im_list", &w.ck_p, json!({})).await;
        let conv = list["conversations"]
            .as_array()
            .and_then(|a| a.iter().find(|c| c["id"] == json!(w.conv)))
            .cloned()
            .expect("беседа в списке");
        assert!(conv["pinnedMessage"].is_null(), "{conv}");
    })
    .await
    .expect("exceeded 120s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_marker_absent_from_list_preview_when_deleted_is_last() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let _ = send(&w, &w.ck_p, "v-0003", "предыдущее", None).await;
        let last = send(&w, &w.ck_i, "v-0004", &format!("{MARKER} последнее"), None).await;
        let lid = last["id"].as_i64().unwrap();
        let (_, before) = post(&w.ctx, "im_list", &w.ck_p, json!({})).await;
        assert!(before.to_string().contains(MARKER), "контроль превью");
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": lid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let all = read_all(&w, &w.ck_p).await;
        assert_no_marker(&all);
        let (_, list) = post(&w.ctx, "im_list", &w.ck_p, json!({})).await;
        let conv = list["conversations"]
            .as_array()
            .and_then(|a| a.iter().find(|c| c["id"] == json!(w.conv)))
            .cloned()
            .expect("беседа в списке");
        assert_eq!(conv["lastMessage"]["deleted"], json!(true), "{conv}");
        assert_eq!(conv["lastMessage"]["bodyText"], json!(""), "{conv}");
    })
    .await
    .expect("exceeded 120s");
}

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

async fn frame(ws: &mut Ws, who: &str) -> (String, Value) {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: no frame within 5s"))
            .unwrap_or_else(|| panic!("{who}: stream closed"))
            .expect("ws frame");
        if let TMessage::Text(t) = m {
            let raw = t.to_string();
            let v: Value = serde_json::from_str(&raw).expect("json frame");
            return (raw, v);
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_delete_signal_frame_carries_no_body_or_marker() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let addr = serve(&w.ctx).await;
        let mut req = format!("ws://{addr}/api/v1/ws")
            .into_client_request()
            .unwrap();
        req.headers_mut().insert("cookie", w.ck_p.parse().unwrap());
        let (mut ws, _) = tokio_tungstenite::connect_async(req)
            .await
            .expect("ws connect");
        let (raw, v) = frame(&mut ws, "hello").await;
        assert_eq!(v["type"], "hello", "{raw}");

        let m = send(&w, &w.ck_i, "v-0005", &format!("{MARKER} в кадре"), None).await;
        let (raw, _) = frame(&mut ws, "после отправки").await;
        assert!(raw.contains("im_changed"), "{raw}");
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (raw, v) = frame(&mut ws, "после удаления").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        assert_eq!(v["conversationId"], w.conv, "{raw}");
        assert!(v["rev"].is_i64(), "{raw}");
        assert!(!raw.contains(MARKER), "маркер в кадре: {raw}");
        assert!(
            v.get("bodyText").is_none() && v.get("bodyJson").is_none(),
            "{raw}"
        );
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_deleted_message_returns_no_reactions_anywhere() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let m = send(&w, &w.ck_i, "v-0005", "сообщение с реакцией", None).await;
        let mid = m["id"].as_i64().unwrap();
        let (st, r) = post(
            &w.ctx,
            "im_react",
            &w.ck_p,
            json!({ "conversationId": w.conv, "messageId": mid, "emoji": "👍", "present": true }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let before = read_all(&w, &w.ck_i).await;
        assert!(
            before.iter().any(|(_, v)| v.to_string().contains("👍")),
            "контроль: до удаления реакция видна"
        );
        let (st, del) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": mid }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{del}");
        let mut all = read_all(&w, &w.ck_i).await;
        all.extend(read_all(&w, &w.ck_p).await);
        all.push(("im_delete", del));
        for (route, v) in &all {
            assert!(
                !v.to_string().contains("👍"),
                "{route}: реакция удалённого: {v}"
            );
        }
    })
    .await
    .expect("exceeded 120s");
}

/// Фаза 50-12: ответ пересылки и копия не несут текст удалённого сообщения;
/// удалённое сообщение переслать нельзя.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_forward_response_and_copy_carry_no_deleted_marker() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let dst = seed_room(&w.ctx, w.ivanov, "Целевая", &[]).await;
        let live = send(&w, &w.ck_i, "v-0101", "живое сообщение", None).await;
        let gone = send(&w, &w.ck_i, "v-0102", MARKER, None).await;
        let (st, del) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": gone["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{del}");
        let (st, r) = post(
            &w.ctx,
            "im_forward",
            &w.ck_i,
            json!({ "sourceConversationId": w.conv, "messageId": gone["id"],
                    "targets": [{ "conversationId": dst, "clientMsgId": "v-f0001" }] }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert_no_marker(&[("im_forward(deleted)", r)]);
        let (st, ok) = post(
            &w.ctx,
            "im_forward",
            &w.ck_i,
            json!({ "sourceConversationId": w.conv, "messageId": live["id"],
                    "targets": [{ "conversationId": dst, "clientMsgId": "v-f0002" }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{ok}");
        let (_, hist) = post(
            &w.ctx,
            "im_history",
            &w.ck_i,
            json!({ "conversationId": dst, "limit": 50 }),
        )
        .await;
        assert_no_marker(&[("im_forward", ok), ("im_history(copy)", hist)]);
    })
    .await
    .expect("exceeded 120s");
}

/// Фаза 50-14: «Информация о сообщении» для удалённого сообщения - отказ без маркера;
/// для живого ответ не несёт текст удалённого.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_message_info_for_deleted_is_refused_without_marker() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let live = send(&w, &w.ck_i, "v-0201", "живое сообщение", None).await;
        let gone = send(&w, &w.ck_i, "v-0202", MARKER, None).await;
        let (st, del) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": gone["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{del}");
        let (st, r) = post(
            &w.ctx,
            "im_message_info",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": gone["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
        assert_no_marker(&[("im_message_info(deleted)", r)]);
        let (st, ok) = post(
            &w.ctx,
            "im_message_info",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": live["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{ok}");
        assert_no_marker(&[("im_message_info", ok)]);
    })
    .await
    .expect("exceeded 120s");
}

/// Фаза 50-16: поиск не возвращает удалённое сообщение (ни по фразе, ни по короткому
/// запросу), маркера в ответе нет; живое находится.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_visibility_search_never_returns_deleted_marker() {
    tokio::time::timeout(Duration::from_secs(120), async {
        let w = world().await;
        let live = send(&w, &w.ck_i, "v-0301", "живое сообщение СЕКРЕТ", None).await;
        let gone = send(&w, &w.ck_i, "v-0302", MARKER, None).await;
        let (st, del) = post(
            &w.ctx,
            "im_delete",
            &w.ck_i,
            json!({ "conversationId": w.conv, "messageId": gone["id"] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{del}");
        let mut all = Vec::new();
        for (name, q) in [
            ("фраза", "СЕКРЕТНЫЙ_МАРКЕР"),
            ("коротко", "СЕ"),
            ("живое", "живое"),
        ] {
            for ck in [&w.ck_i, &w.ck_p] {
                let (st, r) = post(&w.ctx, "im_search", ck, json!({ "query": q })).await;
                assert_eq!(st, StatusCode::OK, "{name}: {r}");
                if name == "живое" {
                    assert_eq!(r["items"][0]["messageId"], live["id"], "{r}");
                }
                if q == "СЕКРЕТНЫЙ_МАРКЕР" {
                    assert!(r["items"].as_array().unwrap().is_empty(), "{r}");
                }
                all.push(("im_search", r));
            }
        }
        assert_no_marker(&all);
    })
    .await
    .expect("exceeded 120s");
}
