//! Фан-аут IM на НАСТОЯЩЕМ WebSocket (Phase 43-08, DLV-02, D-04, D-05, D-07).
//! Сигнал `im_changed` — только conversationId и rev; не участник и исключённый
//! его не получают. Имена и текст вымышленные.
//!
//! Отрицательные проверки без sleep: сигналы строго упорядочены в канале
//! пользователя, поэтому ПЕРВЫЙ кадр после контрольного сигнала в другую беседу
//! обязан быть контрольным, а не проверяемым.

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::StreamExt;
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::Role;

mod im_support;
use im_support::{build_ctx, cookie, ident, seed_everyone, seed_user};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const SECRET: &str = "секретная фраза про закупку";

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
    let (raw, v) = frame(&mut ws, "hello").await;
    assert_eq!(v["type"], "hello", "первым кадром ждали hello: {raw}");
    ws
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

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    addr: SocketAddr,
    a: i64,
    b: i64,
    d: i64,
    conv1: i64,
    conv2: i64,
    ck_a: String,
    ck_b: String,
    ck_c: String,
}

/// A, B — в беседе 1; C — нет. В беседе 2 участники D, B, C.
async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "fw_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "fw_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "fw_c", "Сидорова А.А.", "employee").await;
    let d = seed_user(&ctx, "fw_d", "Кузнецов К.К.", "employee").await;
    let conv1 = im_support::create_conversation(&ctx, a, "room", Some("Первая"), &[b])
        .await
        .unwrap();
    let conv2 = im_support::create_conversation(&ctx, d, "room", Some("Вторая"), &[b, c])
        .await
        .unwrap();
    let addr = serve(&ctx).await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_c: cookie(&ctx, c, Role::Employee).await,
        ctx,
        _dir: dir,
        addr,
        a,
        b,
        d,
        conv1,
        conv2,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_signal_reaches_members_only_without_body() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let mut a = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        let mut c = connect(w.addr, &w.ck_c).await;

        let out = w
            .ctx
            .im
            .send(&ident(w.a, Role::Employee), w.conv1, "m1", SECRET)
            .await
            .expect("send");
        // Контроль: D пишет в беседу 2, где участник C.
        w.ctx
            .im
            .send(&ident(w.d, Role::Employee), w.conv2, "c1", "контроль")
            .await
            .expect("control");

        for (who, ws) in [("a", &mut a), ("b", &mut b)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_changed", "{who}: {raw}");
            assert_eq!(v["conversationId"], w.conv1, "{who}: {raw}");
            assert_eq!(v["rev"], out.message.rev, "{who}: {raw}");
            assert!(!raw.contains(SECRET), "{who}: текст в кадре: {raw}");
            assert!(
                v.get("text").is_none() && v.get("body").is_none() && v.get("bodyText").is_none(),
                "{who}: {raw}"
            );
        }
        // C не участник беседы 1: первый кадр — контрольный сигнал беседы 2.
        let (raw, v) = frame(&mut c, "c").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        assert_eq!(v["conversationId"], w.conv2, "чужой сигнал дошёл: {raw}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn removed_member_gets_no_further_signals() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let b_id = w.b;
        let mut a = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        let author = ident(w.a, Role::Employee);

        // До исключения B сигнал получает.
        w.ctx.im.send(&author, w.conv1, "p1", "до").await.unwrap();
        let (raw, v) = frame(&mut b, "b до").await;
        assert_eq!(v["conversationId"], w.conv1, "{raw}");
        let _ = frame(&mut a, "a до").await;

        im_support::remove_member(&w.ctx, w.conv1, b_id)
            .await
            .unwrap();
        w.ctx
            .im
            .send(&author, w.conv1, "p2", "после")
            .await
            .unwrap();
        // Контроль в беседу 2, где B остаётся участником.
        w.ctx
            .im
            .send(&ident(w.d, Role::Employee), w.conv2, "c2", "контроль")
            .await
            .unwrap();

        let (raw, v) = frame(&mut a, "a после").await;
        assert_eq!(v["conversationId"], w.conv1, "{raw}");
        let (raw, v) = frame(&mut b, "b после").await;
        assert_eq!(
            v["conversationId"], w.conv2,
            "исключённый получил сигнал: {raw}"
        );
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// D-07: переполнение канала IM -> resync_required, соединение живо.
#[tokio::test(flavor = "current_thread")]
async fn im_lagged_yields_resync_required_and_keeps_connection() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let mut a = connect(w.addr, &w.ck_a).await;
        let sig = |rev| ImSignal::Changed {
            conversation_id: w.conv1,
            rev,
        };
        // Синхронный цикл без await: сокет-задача не успевает читать.
        for rev in 0..400 {
            w.ctx.im_hub.publish(&[w.a], sig(rev));
        }
        let (raw, v) = frame(&mut a, "a lagged").await;
        assert_eq!(v["type"], "resync_required", "{raw}");

        w.ctx.im_hub.publish(&[w.a], sig(1000));
        let mut got = false;
        for _ in 0..300 {
            let (_, v) = frame(&mut a, "a после lagged").await;
            if v["type"] == "im_changed" && v["rev"] == 1000 {
                got = true;
                break;
            }
        }
        assert!(got, "соединение не доставило обычный сигнал после resync");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Системный администратор десктопа (без user_id) подключается без ошибки.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn identity_without_user_id_connects() {
    tokio::time::timeout(Duration::from_secs(60), async {
        use tower_sessions::session::{Id, Record};
        use tower_sessions::SessionStore;
        let w = world().await;
        let store = RusqliteSessionStore::new(w.ctx.writer.clone(), w.ctx.readers.clone());
        let id = Id::default();
        let si = trackly_app::http::auth::SessionIdentity {
            user_id: None,
            role: "admin".to_string(),
        };
        let mut record = Record {
            id,
            data: Default::default(),
            expiry_date: time::OffsetDateTime::now_utc() + time::Duration::days(1),
        };
        record
            .data
            .insert("identity".to_string(), serde_json::to_value(&si).unwrap());
        store.create(&mut record).await.unwrap();
        let _ws = connect(w.addr, &format!("id={id}")).await;
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Phase 48-04 (D-07): `im_state_changed` — себе на все места и собеседнику диалога,
/// без тела; третьему не доходит; no-op не публикует.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_state_changed_reaches_self_everywhere_and_peer_only() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let conv3 = im_support::create_conversation(&w.ctx, w.a, "dialog", None, &[w.b])
            .await
            .unwrap();
        let mut a = connect(w.addr, &w.ck_a).await;
        let mut b1 = connect(w.addr, &w.ck_b).await;
        let mut b2 = connect(w.addr, &w.ck_b).await;
        let mut c = connect(w.addr, &w.ck_c).await;

        let out = w
            .ctx
            .im
            .send(&ident(w.a, Role::Employee), conv3, "sc1", SECRET)
            .await
            .expect("send");
        for (who, ws) in [("a", &mut a), ("b1", &mut b1), ("b2", &mut b2)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_changed", "{who}: {raw}");
        }
        let seq = out.message.rev;
        w.ctx
            .im
            .mark_read(&ident(w.b, Role::Employee), conv3, seq)
            .await
            .expect("mark_read");
        for (who, ws) in [("a", &mut a), ("b1", &mut b1), ("b2", &mut b2)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_state_changed", "{who}: {raw}");
            assert_eq!(v["conversationId"], conv3, "{who}: {raw}");
            assert_eq!(v["scope"], "read", "{who}: {raw}");
            assert!(!raw.contains(SECRET), "{who}: текст в кадре: {raw}");
        }
        // Повтор — no-op: сигнала нет; следующий кадр у A — новое сообщение.
        w.ctx
            .im
            .mark_read(&ident(w.b, Role::Employee), conv3, seq)
            .await
            .expect("mark_read noop");
        w.ctx
            .im
            .send(&ident(w.a, Role::Employee), conv3, "sc2", "второе")
            .await
            .expect("send2");
        let (raw, v) = frame(&mut a, "a").await;
        assert_eq!(v["type"], "im_changed", "no-op опубликовал сигнал: {raw}");
        // Контроль для C: первый кадр — сигнал беседы 2, а не состояния.
        w.ctx
            .im
            .send(&ident(w.d, Role::Employee), w.conv2, "c1", "контроль")
            .await
            .expect("control");
        let (raw, v) = frame(&mut c, "c").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        assert_eq!(v["conversationId"], w.conv2, "{raw}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Черновик: кадр scope=draft получают все подключения автора, больше никто; текста нет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_draft_put_signals_author_places_only_without_body() {
    tokio::time::timeout(Duration::from_secs(60), async {
        const SECRET: &str = "секретный черновик";
        let w = world().await;
        let mut a1 = connect(w.addr, &w.ck_a).await;
        let mut a2 = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        w.ctx
            .im
            .draft_put(
                &ident(w.a, Role::Employee),
                &trackly_app::dto::im::ImDraftPutRequestDto {
                    conversation_id: w.conv1,
                    body: SECRET.to_string(),
                    format: None,
                },
            )
            .await
            .expect("draft_put");
        for (who, ws) in [("a1", &mut a1), ("a2", &mut a2)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_state_changed", "{who}: {raw}");
            assert_eq!(v["scope"], "draft", "{who}: {raw}");
            assert_eq!(v["conversationId"], w.conv1, "{who}: {raw}");
            assert!(!raw.contains(SECRET), "{who}: текст в кадре: {raw}");
        }
        // Контроль для B: первый кадр — сообщение, а не черновик А.
        w.ctx
            .im
            .send(&ident(w.a, Role::Employee), w.conv1, "dr1", "привет")
            .await
            .expect("send");
        let (raw, v) = frame(&mut b, "b").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Оформление и скрытие: кадр scope=prefs / scope=list получают только подключения владельца.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn prefs_and_hide_signal_owner_only() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let mut a1 = connect(w.addr, &w.ck_a).await;
        let mut a2 = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        w.ctx
            .im
            .link_prefs_set(
                &ident(w.a, Role::Employee),
                &trackly_app::dto::im::LinkPrefsSetRequestDto {
                    direction: Some("V".to_string()),
                    ..Default::default()
                },
            )
            .await
            .expect("link_prefs_set");
        for (who, ws) in [("a1", &mut a1), ("a2", &mut a2)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_state_changed", "{who}: {raw}");
            assert_eq!(v["scope"], "prefs", "{who}: {raw}");
            assert!(v["conversationId"].is_null(), "{who}: {raw}");
        }
        // B выходит из беседы 1 и скрывает её: кадр scope=list только у B.
        im_support::remove_member(&w.ctx, w.conv1, w.b)
            .await
            .expect("remove");
        w.ctx
            .im
            .hide(&ident(w.b, Role::Employee), w.conv1)
            .await
            .expect("hide");
        let (raw, v) = frame(&mut b, "b").await;
        assert_eq!(v["type"], "im_state_changed", "{raw}");
        assert_eq!(v["scope"], "list", "{raw}");
        assert_eq!(v["conversationId"], w.conv1, "{raw}");
        // Заглушение: кадр scope=mute получают оба места A, B (участник той же беседы) — нет.
        let (st, body) = im_support::http::post(
            &w.ctx,
            "im_mute",
            &w.ck_a,
            serde_json::json!({"conversationId": w.conv1, "muted": true}),
        )
        .await;
        assert_eq!(st, axum::http::StatusCode::OK, "{body}");
        for (who, ws) in [("a1", &mut a1), ("a2", &mut a2)] {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["type"], "im_state_changed", "{who}: {raw}");
            assert_eq!(v["scope"], "mute", "{who}: {raw}");
            assert_eq!(v["conversationId"], w.conv1, "{who}: {raw}");
        }
        // Контроль для A: следующий кадр — сообщение, а не чужое скрытие.
        w.ctx
            .im
            .send(&ident(w.a, Role::Employee), w.conv1, "ph1", "контроль")
            .await
            .expect("send");
        let (raw, v) = frame(&mut a1, "a1").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// Phase 51-10 (D-07): кадр `scope=reaction` доходит только владельцу сообщения;
/// реактор получает лишь обычный `im_changed`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn reaction_state_frame_reaches_message_owner_only() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let author = ident(w.a, Role::Employee);
        let reactor = ident(w.b, Role::Employee);
        let sent = w
            .ctx
            .im
            .send(&author, w.conv1, "r1", "текст")
            .await
            .expect("send");
        let mut a = connect(w.addr, &w.ck_a).await;
        let mut b = connect(w.addr, &w.ck_b).await;
        w.ctx
            .im
            .react(
                &reactor,
                &trackly_app::dto::im::ImReactRequestDto {
                    conversation_id: w.conv1,
                    message_id: sent.message.id,
                    emoji: "👍".to_string(),
                    present: true,
                },
            )
            .await
            .expect("react");
        // Владелец: общий im_changed, затем адресный scope=reaction.
        let (raw, v) = frame(&mut a, "a").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        let (raw, v) = frame(&mut a, "a").await;
        assert_eq!(v["type"], "im_state_changed", "{raw}");
        assert_eq!(v["scope"], "reaction", "{raw}");
        assert_eq!(v["conversationId"], w.conv1, "{raw}");
        // Реактор: только im_changed; следующий кадр - контрольный, не reaction.
        let (raw, v) = frame(&mut b, "b").await;
        assert_eq!(v["type"], "im_changed", "{raw}");
        w.ctx
            .im
            .send(&author, w.conv1, "r2", "контроль")
            .await
            .expect("control");
        let (raw, v) = frame(&mut b, "b control").await;
        assert_eq!(v["type"], "im_changed", "реактору дошёл чужой кадр: {raw}");
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

/// 55.1-04: комната «для всех» - новичок получает сигнал, вышедший и заблокированный
/// нет; это же верно для удаления сообщения администратором.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everyone_signals_reach_newcomer_but_not_exited_or_blocked() {
    tokio::time::timeout(Duration::from_secs(60), async {
        let w = world().await;
        let conv = seed_everyone(&w.ctx, w.a, "Общая комната").await;
        let new = seed_user(&w.ctx, "fw_new", "Зайцев З.З.", "employee").await;
        let admin = seed_user(&w.ctx, "fw_adm", "Волков В.В.", "admin").await;
        let b = w.b;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE im_members SET hidden_at_utc = 1700000100 \
                     WHERE conversation_id = ?1 AND user_id = ?2",
                    [conv, b],
                )
                .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
        let ck_new = cookie(&w.ctx, new, Role::Employee).await;
        let ck_admin = cookie(&w.ctx, admin, Role::Admin).await;
        let mut n = connect(w.addr, &ck_new).await;
        let mut exited = connect(w.addr, &w.ck_b).await;
        let mut blocked = connect(w.addr, &w.ck_c).await;
        // Отключение прямо в БД: соединение открыто, сеанс ещё не перепроверен.
        let c = seed_id(&w.ctx, "fw_c").await;
        w.ctx
            .writer
            .execute(move |conn| {
                conn.execute("UPDATE users SET is_active = 0 WHERE id = ?1", [c])
                    .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();

        let out = w
            .ctx
            .im
            .send(&ident(w.a, Role::Employee), conv, "ev1", SECRET)
            .await
            .expect("send");
        let (raw, v) = frame(&mut n, "новичок").await;
        assert_eq!(v["conversationId"], conv, "{raw}");

        for (name, body) in [
            ("chatmod_mode_set", serde_json::json!({ "enabled": true })),
            (
                "chatmod_message_delete",
                serde_json::json!({ "conversationId": conv, "messageId": out.message.id }),
            ),
        ] {
            let (st, r) = im_support::http::post(&w.ctx, name, &ck_admin, body).await;
            assert!(st.is_success(), "{name}: {r}");
        }
        let (raw, v) = frame(&mut n, "новичок, удаление").await;
        assert_eq!(v["conversationId"], conv, "{raw}");

        // Контроль: первый кадр вышедшего и заблокированного - из другой беседы.
        w.ctx
            .im
            .send(&ident(w.d, Role::Employee), w.conv2, "ev2", "контроль")
            .await
            .expect("control");
        for (who, ws) in [("вышедший", &mut exited), ("заблокированный", &mut blocked)]
        {
            let (raw, v) = frame(ws, who).await;
            assert_eq!(v["conversationId"], w.conv2, "{who} получил сигнал: {raw}");
        }
        w.ctx.shutdown.cancel();
    })
    .await
    .expect("exceeded 60s");
}

async fn seed_id(ctx: &AppCtx, login: &str) -> i64 {
    ctx.readers
        .acquire()
        .query_row("SELECT id FROM users WHERE login = ?1", [login], |r| {
            r.get(0)
        })
        .expect("user id")
}
