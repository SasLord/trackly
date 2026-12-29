//! Доставка сигналов чата заявки (Фаза 56-07): какие `WsEvent` уходят на каждую операцию,
//! кому они видны и что `ImHub` при этом молчит. Имена вымышленные.
//!
//! Сюда же перенесён смысл `chat_ws_fanout` (кадры по настоящему WebSocket) и
//! `chat_desktop_bridge` (что доходит до окна десктопа).

use std::net::SocketAddr;
use std::time::Duration;

use axum::http::StatusCode;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::net::TcpStream;
use tokio::sync::broadcast::Receiver;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use trackly_app::context::AppCtx;
use trackly_app::desktop_event_bridge::desktop_event_visible;
use trackly_app::dto::printer::WsEvent;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::attachment_service::ParentRef;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{ident, seed_request, soft_delete_request, upload};
use im_support::http::post;
use im_support::{drain, seed_room};
use request_chat_support::{
    delete, edit, react, request_conv, send, sent, set_status, world, World,
};

const SECRET: &str = "секретный текст сообщения";

/// Все с доступом к заявке мира тестов.
const INSIDERS: &[&str] = &[
    "admin",
    "manager",
    "manager2",
    "author",
    "participant",
    "system",
];

fn everyone(w: &World) -> [(&'static str, Identity); 7] {
    [
        ("admin", ident(w.admin.id, Role::Admin)),
        ("manager", ident(w.manager.id, Role::Manager)),
        ("manager2", ident(w.manager2.id, Role::Manager)),
        ("author", ident(w.author.id, Role::Employee)),
        ("participant", ident(w.participant.id, Role::Employee)),
        ("system", ident(w.system.id, Role::Admin)),
        ("outsider", ident(w.outsider.id, Role::Employee)),
    ]
}

/// Слушает оба канала: `ws_broadcast` целиком и каналы `ImHub` всех людей мира.
struct Watch {
    ws: Receiver<WsEvent>,
    hub: Vec<Receiver<ImSignal>>,
}

impl Watch {
    fn new(w: &World) -> Self {
        Self {
            ws: w.ctx.ws_broadcast.subscribe(),
            hub: everyone(w)
                .iter()
                .map(|(_, who)| w.ctx.im_hub.subscribe(who.user_id.expect("id")))
                .collect(),
        }
    }

    fn hub_signals(&mut self) -> Vec<ImSignal> {
        self.hub.iter_mut().flat_map(drain).collect()
    }

    /// События операции `op`; `ImHub` обязан молчать.
    fn take(&mut self, op: &str) -> Vec<WsEvent> {
        assert_eq!(self.hub_signals(), vec![], "{op}: заявка сигналит в ImHub");
        std::iter::from_fn(|| self.ws.try_recv().ok()).collect()
    }

    /// Ровно одно событие операции.
    fn one(&mut self, op: &str) -> WsEvent {
        let mut events = self.take(op);
        assert_eq!(events.len(), 1, "{op}: {events:?}");
        events.remove(0)
    }
}

fn kind(e: &WsEvent) -> String {
    let v = serde_json::to_value(e).expect("json");
    match v["scope"].as_str() {
        Some(scope) => format!("{}:{scope}", v["type"].as_str().unwrap()),
        None => v["type"].as_str().unwrap().to_string(),
    }
}

/// Событие нужного вида видно ровно перечисленным; окно десктопа (системный
/// «Администратор») получает то же, что показывает `is_visible_to`.
async fn assert_event(w: &World, op: &str, e: &WsEvent, expected: &str, seen_by: &[&str]) {
    let v = serde_json::to_value(e).expect("json");
    assert_eq!(kind(e), expected, "{op}: {v}");
    let id = if expected == "attachments_changed" {
        assert_eq!(v["parentKind"], "request", "{op}: {v}");
        &v["parentId"]
    } else {
        assert_eq!(v["conversationId"], w.conv, "{op}: {v}");
        &v["requestId"]
    };
    assert_eq!(id, &json!(w.request), "{op}: {v}");
    assert!(!v.to_string().contains(SECRET), "{op}: текст в событии");

    let seen: Vec<&str> = everyone(w)
        .iter()
        .filter(|(_, who)| e.is_visible_to(who))
        .map(|(name, _)| *name)
        .collect();
    let mut want = seen_by.to_vec();
    want.sort_unstable();
    let mut got = seen.clone();
    got.sort_unstable();
    assert_eq!(got, want, "{op}: кому видно {v}");
    assert!(
        !e.is_visible_to(&Identity {
            user_id: None,
            role: Role::Employee,
        }),
        "{op}: видно сеансу без пользователя"
    );
    assert_eq!(
        desktop_event_visible(&w.ctx, e).await,
        seen.contains(&"system"),
        "{op}: окно десктопа"
    );
}

async fn ok(w: &World, cmd: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, cmd, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{cmd}: {r}");
    r
}

/// Файл в черновике беседы заявки; возвращает id вложения.
async fn draft_file(w: &World, who: &Identity, n: u32) -> i64 {
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    upload(
        &w.ctx,
        who,
        parent,
        "фото.png",
        &attachments_support::png_sized(8 + n, 9),
    )
    .await
    .expect("загрузка")
    .attachment
    .expect("принят")
    .id
}

fn files_doc(ids: &[i64], text: &str) -> String {
    let mut nodes: Vec<Value> = ids
        .iter()
        .map(|i| json!({"type": "image", "attrs": {"attachmentId": i}}))
        .collect();
    nodes.push(json!({"type": "paragraph", "content": [{"type": "text", "text": text}]}));
    json!({"v": 1, "doc": {"type": "doc", "content": nodes}}).to_string()
}

// ---- Лента: отправка, правка, удаление, реакция, закреп ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn send_signals_everyone_with_access() {
    let w = world().await;
    let mut watch = Watch::new(&w);
    sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", SECRET).await;
    let e = watch.one("send");
    assert_event(&w, "send", &e, "request_chat_changed", INSIDERS).await;
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["actorUserId"], w.author.id, "{v}");
    assert_eq!(v["rev"], 1, "{v}");
    assert_eq!(v["requestedByUserId"], w.author.id, "{v}");
    assert_eq!(v["participantUserIds"], json!([w.participant.id]), "{v}");

    // Повтор той же отправки ничего не меняет и не сигналит.
    let (st, r) = send(&w.ctx, &w.author.ck, w.conv, "ws-0001", SECRET).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["replay"], json!(true));
    assert_eq!(watch.take("send replay").len(), 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn edit_and_delete_signal_everyone_with_access() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.participant.ck, w.conv, "ws-0001", "первое").await;
    let mut watch = Watch::new(&w);

    let (st, r) = edit(&w.ctx, &w.participant.ck, w.conv, mid, SECRET).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let e = watch.one("edit");
    assert_event(&w, "edit", &e, "request_chat_changed", INSIDERS).await;

    let (st, r) = edit(&w.ctx, &w.participant.ck, w.conv, mid, SECRET).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(watch.take("edit без изменений").len(), 0);

    let (st, r) = delete(&w.ctx, &w.participant.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let e = watch.one("delete");
    assert_event(&w, "delete", &e, "request_chat_changed", INSIDERS).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reaction_signals_feed_and_only_the_message_owner() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let mut watch = Watch::new(&w);

    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let events = watch.take("react");
    assert_eq!(events.len(), 2, "{events:?}");
    assert_event(&w, "react", &events[0], "request_chat_changed", INSIDERS).await;
    let owner = "request_chat_state:reaction";
    assert_event(&w, "react", &events[1], owner, &["author"]).await;

    // Просмотр реакции - личное дело владельца сообщения.
    ok(
        &w,
        "im_reactions_seen",
        &w.author.ck,
        json!({ "conversationId": w.conv, "messageIds": [mid] }),
    )
    .await;
    let e = watch.one("reactions_seen");
    assert_event(&w, "reactions_seen", &e, owner, &["author"]).await;

    // Реакция на своё сообщение владельцу отдельно не сообщается.
    let (st, r) = react(&w.ctx, &w.author.ck, w.conv, mid, "🔥", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let e = watch.one("react на своё");
    assert_event(&w, "react на своё", &e, "request_chat_changed", INSIDERS).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_and_unpin_signal_everyone_with_access() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let mut watch = Watch::new(&w);
    for (op, target) in [("pin", Some(mid)), ("unpin", None)] {
        ok(
            &w,
            "im_message_pin",
            &w.manager.ck,
            json!({ "conversationId": w.conv, "messageId": target }),
        )
        .await;
        let e = watch.one(op);
        assert_event(&w, op, &e, "request_chat_changed", INSIDERS).await;
    }
    w.ctx.shutdown.cancel();
}

// ---- Состояние: прочтение, черновик, заглушение, набор ----

/// ✓✓ меняется у авторов сообщений, поэтому прочтение видят все с доступом: одно событие
/// без владельца, и только когда курсор сдвинулся.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn read_signals_everyone_once_per_advance() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let mut watch = Watch::new(&w);
    let body = json!({ "conversationId": w.conv, "upToSeq": 1 });
    ok(&w, "im_mark_read", &w.manager.ck, body.clone()).await;
    let e = watch.one("mark_read");
    assert_event(&w, "mark_read", &e, "request_chat_state:read", INSIDERS).await;
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["userId"], Value::Null, "кто прочитал, не сообщается: {v}");

    ok(&w, "im_mark_read", &w.manager.ck, body).await;
    assert_eq!(watch.take("mark_read повтор").len(), 0);
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn draft_and_mute_reach_only_their_owner() {
    let w = world().await;
    let mut watch = Watch::new(&w);
    let draft = "request_chat_state:draft";
    for (name, ck) in [("author", &w.author.ck), ("system", &w.system.ck)] {
        ok(
            &w,
            "im_draft_put",
            ck,
            json!({ "conversationId": w.conv, "body": SECRET }),
        )
        .await;
        let e = watch.one("draft_put");
        assert_event(&w, "draft_put", &e, draft, &[name]).await;
        ok(
            &w,
            "im_mute",
            ck,
            json!({ "conversationId": w.conv, "muted": true }),
        )
        .await;
        let e = watch.one("mute");
        assert_event(&w, "mute", &e, "request_chat_state:mute", &[name]).await;
    }

    // Отправка стирает черновик автора: сначала личный сигнал, затем лента.
    sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "готово").await;
    let events = watch.take("send с черновиком");
    assert_eq!(events.len(), 2, "{events:?}");
    assert_event(&w, "send", &events[0], draft, &["author"]).await;
    assert_event(&w, "send", &events[1], "request_chat_changed", INSIDERS).await;
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn typing_reaches_others_with_access_and_keeps_the_limiter() {
    let w = world().await;
    let mut watch = Watch::new(&w);
    let body = |state: &str| json!({ "conversationId": w.conv, "state": state, "device": "dev-1" });
    ok(&w, "im_typing", &w.author.ck, body("typing")).await;
    let e = watch.one("typing");
    let others: Vec<&str> = INSIDERS
        .iter()
        .copied()
        .filter(|n| *n != "author")
        .collect();
    assert_event(&w, "typing", &e, "request_chat_typing", &others).await;
    let v = serde_json::to_value(&e).unwrap();
    assert_eq!(v["userId"], w.author.id, "{v}");
    assert_eq!(v["userName"], w.author.name, "{v}");
    assert_eq!(v["state"], "typing", "{v}");

    // Тот же сигнал сразу следом гасит ограничитель частоты.
    ok(&w, "im_typing", &w.author.ck, body("typing")).await;
    assert_eq!(watch.take("typing повтор").len(), 0);

    // Закрытая заявка: писать нельзя - набор не рассылается.
    set_status(&w.ctx, w.request, "completed").await;
    ok(&w, "im_typing", &w.manager.ck, body("typing")).await;
    assert_eq!(watch.take("typing в закрытой").len(), 0);
    w.ctx.shutdown.cancel();
}

// ---- Вложения и модерация ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn attachments_changed_follows_the_set_of_files() {
    let w = world().await;
    let author = ident(w.author.id, Role::Employee);
    let first = draft_file(&w, &author, 1).await;
    let second = draft_file(&w, &author, 2).await;
    let mut watch = Watch::new(&w);
    let feed = "request_chat_changed";
    let files = "attachments_changed";
    let kinds = |events: &[WsEvent]| events.iter().map(kind).collect::<Vec<_>>();

    let r = ok(
        &w,
        "im_send",
        &w.author.ck,
        json!({ "conversationId": w.conv, "clientMsgId": "ws-0001",
                "doc": files_doc(&[first], "с файлом") }),
    )
    .await;
    let mid = r["message"]["id"].as_i64().unwrap();
    let events = watch.take("send с файлом");
    assert_eq!(kinds(&events), [feed, files]);
    assert_event(&w, "send с файлом", &events[1], files, INSIDERS).await;

    let put = |ids: &[i64], text: &str| json!({ "conversationId": w.conv, "messageId": mid, "doc": files_doc(ids, text) });
    for (op, body, want) in [
        ("правка текста", put(&[first], "другой"), vec![feed]),
        (
            "файл добавлен",
            put(&[first, second], "другой"),
            vec![feed, files],
        ),
        ("файл убран", put(&[second], "другой"), vec![feed, files]),
    ] {
        ok(&w, "im_edit", &w.author.ck, body).await;
        assert_eq!(kinds(&watch.take(op)), want, "{op}");
    }

    // D-18: удаление сообщения оставляет файлы во «Вложениях», стирание их убирает.
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(kinds(&watch.take("delete")), [feed]);
    let target = json!({ "conversationId": w.conv, "messageId": mid });
    ok(&w, "chatmod_message_purge", &w.admin.ck, target).await;
    let events = watch.take("purge");
    assert_eq!(kinds(&events), [feed, files]);
    assert_event(&w, "purge", &events[0], feed, INSIDERS).await;
    assert_event(&w, "purge", &events[1], files, INSIDERS).await;
    let v = serde_json::to_value(&events[0]).unwrap();
    assert_eq!(v["actorUserId"], Value::Null, "кто стёр, не сообщается");
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn moderator_delete_uses_the_request_channel() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    ok(
        &w,
        "chatmod_mode_set",
        &w.admin.ck,
        json!({ "enabled": true }),
    )
    .await;
    let mut watch = Watch::new(&w);
    let target = json!({ "conversationId": w.conv, "messageId": mid });
    ok(&w, "chatmod_message_delete", &w.admin.ck, target).await;
    let e = watch.one("chatmod_message_delete");
    assert_event(&w, "mod delete", &e, "request_chat_changed", INSIDERS).await;
    w.ctx.shutdown.cancel();
}

/// Чат удалённой заявки недоступен никому: стирание в нём не сигналит ни в один канал.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_request_is_silent() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    soft_delete_request(&w.ctx, w.request).await;
    let mut watch = Watch::new(&w);
    let target = json!({ "conversationId": w.conv, "messageId": mid });
    ok(&w, "chatmod_message_purge", &w.admin.ck, target).await;
    assert_eq!(watch.take("purge в удалённой").len(), 0);
    w.ctx.shutdown.cancel();
}

/// Контроль к «ImHub молчит»: те же операции в комнате слышны там и не дают `WsEvent`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn room_still_signals_through_the_hub_only() {
    let w = world().await;
    let room = seed_room(&w.ctx, w.author.id, "Общая", &[w.manager.id]).await;
    let mut watch = Watch::new(&w);
    // Пересылка из заявки: сигналит комната-цель, а не заявка.
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    watch.one("send в заявку");
    sent(&w.ctx, &w.author.ck, room, "ws-0002", "в комнату").await;
    ok(
        &w,
        "im_forward",
        &w.author.ck,
        json!({ "sourceConversationId": w.conv, "messageId": mid,
                "targets": [{ "conversationId": room, "clientMsgId": "ws-0003" }] }),
    )
    .await;
    let signals = watch.hub_signals();
    // Две записи, два участника.
    assert_eq!(signals.len(), 4, "{signals:?}");
    assert!(signals.iter().all(
        |s| matches!(s, ImSignal::Changed { conversation_id, .. } if *conversation_id == room)
    ));
    assert_eq!(watch.take("комната").len(), 0, "комната шлёт WsEvent");
    w.ctx.shutdown.cancel();
}

// ---- Настоящий WebSocket (смысл chat_ws_fanout) ----

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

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

async fn frame(ws: &mut Ws, who: &str) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: нет кадра за 5 с"))
            .unwrap_or_else(|| panic!("{who}: поток закрыт"))
            .expect("кадр");
        if let TMessage::Text(t) = m {
            return serde_json::from_str(&t).expect("json");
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
    assert_eq!(v["type"], "hello", "{v}");
    ws
}

/// Отрицательная проверка без sleep: события `ws_broadcast` строго упорядочены, поэтому
/// первым кадром постороннего обязано быть контрольное событие его собственной заявки.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn socket_frames_reach_insiders_and_not_the_outsider() {
    let w = world().await;
    let own = seed_request(&w.ctx, w.outsider.id, "free_form", "open").await;
    let own_conv = request_conv(&w.ctx, own).await;
    let addr = serve(&w.ctx).await;
    let mut author = connect(addr, &w.author.ck).await;
    let mut author2 = connect(addr, &w.author.ck).await;
    let mut participant = connect(addr, &w.participant.ck).await;
    let mut manager = connect(addr, &w.manager.ck).await;
    let mut admin = connect(addr, &w.admin.ck).await;
    let mut outsider = connect(addr, &w.outsider.ck).await;

    // Личное автора, затем сообщение, затем контроль в чужой для автора заявке.
    ok(
        &w,
        "im_mute",
        &w.author.ck,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    sent(&w.ctx, &w.manager.ck, w.conv, "ws-0001", SECRET).await;
    sent(&w.ctx, &w.outsider.ck, own_conv, "ws-0002", "контроль").await;

    for (who, ws) in [("author", &mut author), ("author#2", &mut author2)] {
        let v = frame(ws, who).await;
        assert_eq!(v["type"], "request_chat_state", "{who}: {v}");
        assert_eq!(v["scope"], "mute", "{who}: {v}");
        assert_eq!(v["userId"], w.author.id, "{who}: {v}");
    }
    for (who, ws) in [
        ("author", &mut author),
        ("author#2", &mut author2),
        ("participant", &mut participant),
        ("manager", &mut manager),
        ("admin", &mut admin),
    ] {
        let v = frame(ws, who).await;
        assert_eq!(v["type"], "request_chat_changed", "{who}: {v}");
        assert_eq!(v["requestId"], w.request, "{who}: {v}");
        assert!(!v.to_string().contains(SECRET), "{who}: текст в кадре: {v}");
    }
    let v = frame(&mut outsider, "outsider").await;
    assert_eq!(v["type"], "request_chat_changed", "{v}");
    assert_eq!(v["requestId"], own, "чужое сообщение дошло: {v}");
    w.ctx.shutdown.cancel();
}

// ---- Окно десктопа (смысл chat_desktop_bridge) ----

/// Чужое личное состояние не доходит до окна десктопа, хотя он Администратор; включённая
/// блокировка меняет личность окна, и вместе с ней - что считается своим.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn desktop_window_follows_its_identity() {
    let w = world().await;
    let system = w.ctx.auth.system_admin_identity().await.unwrap();
    assert_eq!(system.user_id, Some(w.system.id));
    let mut watch = Watch::new(&w);
    let mut mutes = Vec::new();
    for ck in [&w.system.ck, &w.admin.ck, &w.author.ck] {
        ok(
            &w,
            "im_mute",
            ck,
            json!({ "conversationId": w.conv, "muted": true }),
        )
        .await;
        mutes.push(watch.one("mute"));
    }
    sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let changed = watch.one("send");

    for (lock, desktop, own) in [
        (false, w.system.id, [true, false, false]),
        (true, w.admin.id, [false, true, false]),
    ] {
        w.ctx
            .auth
            .set_desktop_lock_enabled(lock, &system)
            .await
            .unwrap();
        for (e, want) in mutes.iter().zip(own) {
            assert_eq!(
                desktop_event_visible(&w.ctx, e).await,
                want,
                "блокировка {lock}: {e:?}"
            );
        }
        assert!(
            desktop_event_visible(&w.ctx, &changed).await,
            "лента, блокировка {lock}"
        );
        // Сигналы доступа (Фаза 55): свой доходит, чужой нет, удаление заявки доходит.
        for (e, want) in [
            (WsEvent::AccessChanged { user_id: desktop }, true),
            (
                WsEvent::AccessChanged {
                    user_id: w.author.id,
                },
                false,
            ),
            (
                WsEvent::RequestRemoved {
                    request_id: w.request,
                    requested_by_user_id: w.author.id,
                    participant_user_ids: vec![],
                    admin_only: false,
                },
                true,
            ),
        ] {
            assert_eq!(
                desktop_event_visible(&w.ctx, &e).await,
                want,
                "блокировка {lock}: {e:?}"
            );
        }
    }
    w.ctx.shutdown.cancel();
}

/// Проверка действительно подключена: единственный `emit` моста в `main.rs` стоит сразу
/// за `desktop_event_visible`.
#[test]
fn desktop_bridge_emit_is_gated() {
    let src = include_str!("../src/main.rs");
    let emits: Vec<_> = src.match_indices("emit(\"trackly-event\"").collect();
    assert_eq!(emits.len(), 1, "ровно один emit trackly-event в main.rs");
    let gate_at = src
        .rfind("desktop_event_visible(")
        .expect("мост зовёт desktop_event_visible");
    assert!(gate_at < emits[0].0, "проверка стоит до emit");
    let between = &src[gate_at..emits[0].0];
    assert!(
        between.contains("if ") || between.contains(".await\n"),
        "emit внутри ветки проверки"
    );
    assert!(
        !between.contains("};") && !between.contains("loop"),
        "emit стоит сразу за проверкой"
    );
}

/// Адресаты события - состав заявки на момент записи, а не на момент создания беседы.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_participant_is_not_in_the_audience() {
    let w = world().await;
    let (request, user) = (w.request, w.participant.id);
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "DELETE FROM request_participants WHERE request_id = ?1 AND user_id = ?2",
                [request, user],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("снять участника");
    let mut watch = Watch::new(&w);
    sent(&w.ctx, &w.author.ck, w.conv, "ws-0001", "первое").await;
    let e = watch.one("send");
    let left: Vec<&str> = INSIDERS
        .iter()
        .copied()
        .filter(|n| *n != "participant")
        .collect();
    assert_event(&w, "send", &e, "request_chat_changed", &left).await;
    w.ctx.shutdown.cancel();
}
