//! Сигнал набора на НАСТОЯЩЕМ WebSocket (Phase 55.2-05, ONL-02, ONL-04; D-16,
//! D-17): кому приходит кадр `im_typing`, кому нет, и что в БД ничего не пишется.
//! Имена вымышленные.
//!
//! Отрицательные проверки без sleep: после проверяемого действия выполняется
//! контрольное в другой беседе ([`control`]), и первый кадр получателя обязан
//! быть контрольным. Публикация набора происходит до ответа HTTP, поэтому порядок
//! в канале пользователя строгий.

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

mod chat_support;
mod im_support;
use chat_support::seed_request;
use im_support::http::post;
use im_support::{
    build_ctx, cookie, create_conversation, create_request_conversation, ident, seed_everyone,
    seed_room, seed_user,
};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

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

async fn connect(addr: SocketAddr, cookie: &str) -> Ws {
    let mut req = format!("ws://{addr}/api/v1/ws")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req)
        .await
        .expect("ws connect");
    let v = frame(&mut ws, "hello").await;
    assert_eq!(v["type"], "hello", "первым кадром ждали hello: {v}");
    ws
}

async fn frame(ws: &mut Ws, who: &str) -> Value {
    loop {
        let m = tokio::time::timeout(WAIT, ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: нет кадра за 5 с"))
            .unwrap_or_else(|| panic!("{who}: поток закрыт"))
            .expect("ws frame");
        if let TMessage::Text(t) = m {
            return serde_json::from_str(t.as_str()).expect("json frame");
        }
    }
}

struct Person {
    id: i64,
    ck: String,
}

async fn person(ctx: &AppCtx, login: &str, name: &str, role: Role) -> Person {
    let id = seed_user(ctx, login, name, role.as_str()).await;
    Person {
        id,
        ck: cookie(ctx, id, role).await,
    }
}

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    addr: SocketAddr,
    a: Person,
    b: Person,
    c: Person,
    /// Пишет только контрольные сообщения.
    d: Person,
    dialog: i64,
}

/// A и B - в диалоге; C в нём посторонний; D - автор контрольных действий.
async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = person(&ctx, "ty_a", "Иванов И.И.", Role::Employee).await;
    let b = person(&ctx, "ty_b", "Петров П.П.", Role::Employee).await;
    let c = person(&ctx, "ty_c", "Сидорова А.А.", Role::Employee).await;
    let d = person(&ctx, "ty_d", "Кузнецов К.К.", Role::Employee).await;
    let dialog = create_conversation(&ctx, a.id, "dialog", None, &[b.id])
        .await
        .expect("dialog");
    let addr = serve(&ctx).await;
    World {
        ctx,
        _dir: dir,
        addr,
        a,
        b,
        c,
        d,
        dialog,
    }
}

/// Комната D с перечисленными людьми для контрольных сообщений. Заводить ДО
/// подключения сокетов, чтобы её системные сигналы не попали в проверки.
async fn control_room(w: &World, members: &[i64]) -> i64 {
    seed_room(&w.ctx, w.d.id, "Контрольная", members).await
}

async fn control(w: &World, room: i64, cid: &str) {
    w.ctx
        .im
        .send(&ident(w.d.id, Role::Employee), room, cid, "контроль")
        .await
        .expect("control");
}

/// Первый кадр получателя - контрольный, значит до него ничего не приходило.
async fn assert_only_control(ws: &mut Ws, room: i64, who: &str) {
    let v = frame(ws, who).await;
    assert_eq!(v["type"], "im_changed", "{who}: лишний кадр: {v}");
    assert_eq!(v["conversationId"], room, "{who}: лишний кадр: {v}");
}

async fn typing(w: &World, who: &Person, conv: i64, state: &str) -> StatusCode {
    let body = json!({ "conversationId": conv, "state": state });
    post(&w.ctx, "im_typing", &who.ck, body).await.0
}

async fn expect_typing(ws: &mut Ws, conv: i64, from: i64, state: &str, who: &str) -> Value {
    let v = frame(ws, who).await;
    assert_eq!(v["type"], "im_typing", "{who}: {v}");
    assert_eq!(v["conversationId"], conv, "{who}: {v}");
    assert_eq!(v["userId"], from, "{who}: {v}");
    assert_eq!(v["state"], state, "{who}: {v}");
    v
}

async fn leave(w: &World, who: &Person, conv: i64) {
    let (st, body) = post(
        &w.ctx,
        "im_leave",
        &who.ck,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
}

async fn exec(ctx: &AppCtx, sql: &'static str, id: i64) {
    ctx.writer
        .execute(move |conn| conn.execute(sql, [id]).map_err(map_rusqlite))
        .await
        .expect("sql");
}

async fn bounded<F: std::future::Future<Output = ()>>(test: F) {
    tokio::time::timeout(Duration::from_secs(60), test)
        .await
        .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn dialog_peer_gets_name_from_database_and_sender_gets_nothing() {
    bounded(async {
        let w = world().await;
        let room = control_room(&w, &[w.a.id, w.b.id]).await;
        let mut a1 = connect(w.addr, &w.a.ck).await;
        let mut a2 = connect(w.addr, &w.a.ck).await;
        let mut b = connect(w.addr, &w.b.ck).await;

        // Подменить отправителя телом запроса нельзя.
        let body = json!({
            "conversationId": w.dialog, "state": "sticker",
            "userId": w.c.id, "userName": "Подменное имя"
        });
        let (st, r) = post(&w.ctx, "im_typing", &w.a.ck, body).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        control(&w, room, "ty-0001").await;

        let v = expect_typing(&mut b, w.dialog, w.a.id, "sticker", "b").await;
        assert_eq!(v["userName"], "Иванов И.И.", "{v}");
        assert_only_control(&mut a1, room, "a1").await;
        assert_only_control(&mut a2, room, "a2").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outsider_gets_not_found_and_no_frames() {
    bounded(async {
        let w = world().await;
        let room = control_room(&w, &[w.a.id, w.b.id, w.c.id]).await;
        let mut a = connect(w.addr, &w.a.ck).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let mut c = connect(w.addr, &w.c.ck).await;

        assert_eq!(
            typing(&w, &w.c, w.dialog, "typing").await,
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            typing(&w, &w.c, 999_999, "typing").await,
            StatusCode::NOT_FOUND
        );
        control(&w, room, "ty-0001").await;
        assert_only_control(&mut a, room, "a").await;
        assert_only_control(&mut b, room, "b").await;
        assert_only_control(&mut c, room, "c").await;

        // Набор участника до постороннего не доходит.
        assert_eq!(typing(&w, &w.a, w.dialog, "typing").await, StatusCode::OK);
        control(&w, room, "ty-0002").await;
        expect_typing(&mut b, w.dialog, w.a.id, "typing", "b").await;
        assert_only_control(&mut c, room, "c").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn left_members_of_everyone_and_ordinary_room_get_nothing() {
    bounded(async {
        let w = world().await;
        let everyone = seed_everyone(&w.ctx, w.a.id, "Общая комната").await;
        let ordinary = seed_room(&w.ctx, w.a.id, "Отдел закупок", &[w.b.id, w.c.id]).await;
        let room = control_room(&w, &[w.b.id, w.c.id]).await;
        leave(&w, &w.c, everyone).await;
        leave(&w, &w.c, ordinary).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let mut c = connect(w.addr, &w.c.ck).await;

        for (n, conv) in [everyone, ordinary].into_iter().enumerate() {
            assert_eq!(typing(&w, &w.a, conv, "typing").await, StatusCode::OK);
            control(&w, room, &format!("ty-000{n}")).await;
            expect_typing(&mut b, conv, w.a.id, "typing", "b").await;
            assert_only_control(&mut b, room, "b").await;
            assert_only_control(&mut c, room, "c").await;
        }

        // Вышедший и сам никому не сигналит: доступ на чтение без права писать.
        assert_eq!(typing(&w, &w.c, everyone, "typing").await, StatusCode::OK);
        control(&w, room, "ty-0009").await;
        assert_only_control(&mut b, room, "b").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

/// Читающий: менеджер видит переписку заявки, сам в ней не участвует и не писал.
/// Кадр заявки - `request_chat_typing` (Фаза 56): он идёт не через `ImHub`, поэтому и
/// контроль для постороннего - набор в его собственной заявке, в том же канале.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reader_of_request_chat_gets_frames() {
    bounded(async {
        let w = world().await;
        let manager = person(&w.ctx, "ty_m", "Орлов О.О.", Role::Manager).await;
        let request = seed_request(&w.ctx, w.a.id, "repair", "open").await;
        let conv = create_request_conversation(&w.ctx, request, w.a.id).await;
        let own = seed_request(&w.ctx, w.c.id, "repair", "open").await;
        let own_conv = create_request_conversation(&w.ctx, own, w.c.id).await;
        let mut m = connect(w.addr, &manager.ck).await;
        let mut c = connect(w.addr, &w.c.ck).await;

        assert_eq!(typing(&w, &w.a, conv, "typing").await, StatusCode::OK);
        assert_eq!(
            typing(&w, &manager, own_conv, "sticker").await,
            StatusCode::OK
        );
        let v = frame(&mut m, "менеджер").await;
        assert_eq!(v["type"], "request_chat_typing", "{v}");
        assert_eq!(v["requestId"], request, "{v}");
        assert_eq!(v["conversationId"], conv, "{v}");
        assert_eq!(v["userId"], w.a.id, "{v}");
        assert_eq!(v["state"], "typing", "{v}");
        let v = frame(&mut c, "посторонний").await;
        assert_eq!(v["type"], "request_chat_typing", "{v}");
        assert_eq!(v["requestId"], own, "чужой набор дошёл: {v}");
        w.ctx.shutdown.cancel();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn signal_without_write_right_is_ok_and_silent() {
    bounded(async {
        let w = world().await;
        let archived = seed_room(&w.ctx, w.a.id, "Архивная", &[w.b.id]).await;
        exec(
            &w.ctx,
            "UPDATE im_conversations SET archived_at_utc = 1700000001 WHERE id = ?1",
            archived,
        )
        .await;
        let request = seed_request(&w.ctx, w.a.id, "repair", "cancelled").await;
        let closed = create_request_conversation(&w.ctx, request, w.a.id).await;
        let manager = person(&w.ctx, "ty_m", "Орлов О.О.", Role::Manager).await;
        let room = control_room(&w, &[w.b.id, manager.id]).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let mut m = connect(w.addr, &manager.ck).await;

        assert_eq!(typing(&w, &w.a, archived, "typing").await, StatusCode::OK);
        assert_eq!(typing(&w, &w.a, closed, "typing").await, StatusCode::OK);
        control(&w, room, "ty-0001").await;
        assert_only_control(&mut b, room, "b").await;
        assert_only_control(&mut m, room, "менеджер").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn moderator_who_is_not_a_member_neither_sends_nor_receives() {
    bounded(async {
        let w = world().await;
        let admin = person(&w.ctx, "ty_adm", "Белов Б.Б.", Role::Admin).await;
        let (st, body) = post(
            &w.ctx,
            "chatmod_mode_set",
            &admin.ck,
            json!({ "enabled": true }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        let room = control_room(&w, &[w.b.id, admin.id]).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let mut m = connect(w.addr, &admin.ck).await;

        assert_eq!(
            typing(&w, &admin, w.dialog, "typing").await,
            StatusCode::NOT_FOUND
        );
        control(&w, room, "ty-0001").await;
        assert_only_control(&mut b, room, "b").await;
        assert_only_control(&mut m, room, "администратор").await;

        assert_eq!(typing(&w, &w.a, w.dialog, "typing").await, StatusCode::OK);
        control(&w, room, "ty-0002").await;
        expect_typing(&mut b, w.dialog, w.a.id, "typing", "b").await;
        assert_only_control(&mut m, room, "администратор").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn repeat_within_a_second_is_dropped_but_stop_is_delivered() {
    bounded(async {
        let w = world().await;
        let room = control_room(&w, &[w.b.id]).await;
        let mut b = connect(w.addr, &w.b.ck).await;

        // Все пять запросов укладываются в секунду.
        for state in ["typing", "typing", "stop", "stop", "typing"] {
            assert_eq!(typing(&w, &w.a, w.dialog, state).await, StatusCode::OK);
        }
        control(&w, room, "ty-0001").await;
        for state in ["typing", "stop", "typing"] {
            expect_typing(&mut b, w.dialog, w.a.id, state, "b").await;
        }
        assert_only_control(&mut b, room, "b").await;
        w.ctx.shutdown.cancel();
    })
    .await;
}

/// IN-01 ревью 55.2: `stop` второго устройства (вкладка ушла в фон) не гасит строку,
/// пока первое устройство того же пользователя печатает; `stop` последнего рассылается.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stop_from_one_device_is_silent_while_another_types() {
    bounded(async {
        let w = world().await;
        let room = control_room(&w, &[w.b.id]).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let on = |state: &'static str, device: &'static str| {
            json!({ "conversationId": w.dialog, "state": state, "device": device })
        };

        let (st, r) = post(&w.ctx, "im_typing", &w.a.ck, on("typing", "link-1")).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, r) = post(&w.ctx, "im_typing", &w.a.ck, on("stop", "tab-1")).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        control(&w, room, "ty-dev-1").await;
        expect_typing(&mut b, w.dialog, w.a.id, "typing", "b").await;
        assert_only_control(&mut b, room, "b").await;

        let (st, r) = post(&w.ctx, "im_typing", &w.a.ck, on("stop", "link-1")).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        expect_typing(&mut b, w.dialog, w.a.id, "stop", "b").await;

        // Ключ устройства ограничен по длине.
        let long = "x".repeat(65);
        let body = json!({ "conversationId": w.dialog, "state": "typing", "device": long });
        let (st, r) = post(&w.ctx, "im_typing", &w.a.ck, body).await;
        assert!(st.is_client_error(), "{st} {r}");
        w.ctx.shutdown.cancel();
    })
    .await;
}

/// Число строк каждой пользовательской таблицы, кроме сессий.
fn table_counts(conn: &rusqlite::Connection) -> Vec<(String, i64)> {
    let tables: Vec<String> = conn
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name NOT LIKE 'sqlite_%' AND name NOT LIKE '%session%' ORDER BY name",
        )
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("tables")
        .collect::<Result<_, _>>()
        .expect("names");
    assert!(tables.iter().any(|t| t == "im_messages"), "{tables:?}");
    tables
        .into_iter()
        .map(|t| {
            let n = conn
                .query_row(&format!("SELECT COUNT(*) FROM \"{t}\""), [], |r| r.get(0))
                .expect("count");
            (t, n)
        })
        .collect()
}

fn data_version(conn: &rusqlite::Connection) -> i64 {
    conn.query_row("PRAGMA data_version", [], |r| r.get(0))
        .expect("data_version")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn typing_writes_nothing_to_the_database() {
    bounded(async {
        let w = world().await;
        let room = control_room(&w, &[w.b.id]).await;
        let mut b = connect(w.addr, &w.b.ck).await;
        let probe = rusqlite::Connection::open(w.ctx.paths.db_path()).expect("probe");
        let counts = table_counts(&probe);
        let version = data_version(&probe);

        for state in ["typing", "sticker", "stop"] {
            assert_eq!(typing(&w, &w.a, w.dialog, state).await, StatusCode::OK);
            expect_typing(&mut b, w.dialog, w.a.id, state, "b").await;
        }
        assert_eq!(data_version(&probe), version, "набор записал в БД");
        assert_eq!(table_counts(&probe), counts);

        // Проба не вакуумна: настоящую запись она видит.
        control(&w, room, "ty-0001").await;
        assert_ne!(data_version(&probe), version);
        assert_ne!(table_counts(&probe), counts);
        w.ctx.shutdown.cancel();
    })
    .await;
}
