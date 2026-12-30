//! Phase 55, план 12: потеря и получение доступа на НАСТОЯЩИХ сокетах (D-02, D-03).
//!
//! Поднимается реальный сервер (`build_router` + `axum::serve`), клиенты
//! подключаются к `/api/v1/ws` с cookie своей роли, мутации идут через настоящие
//! сервисы. Интервал ping по умолчанию (25 с) заведомо больше окна чтения, поэтому
//! личность сокета может обновиться здесь только по событию `access_changed`.
//!
//! Перед каждой отрицательной проверкой живость сокета подтверждается контрольным
//! событием (`flush`): молчание не может быть следствием мёртвого соединения.
//! Данные вымышленные.

mod entities_support;
mod im_support;
mod repair_support;

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::StreamExt;
use rusqlite::params;
use serde_json::{json, Value};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message as TMessage;
use tokio_tungstenite::{client_async, MaybeTlsStream, WebSocketStream};
use tokio_util::sync::CancellationToken;

use entities_support::fixture::{admin, make_test_ctx, seed_device};
use im_support::cookie;
use im_support::http::post;
use repair_support::{emp, seed_user_group};
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::{UserDto, UserNew, UserPatch};
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::repair::RepairCreateDto;
use trackly_app::dto::request::{ApproveAdRegisterDto, RequestCreateDto, RequestTransitionPayload};
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::{Identity, Role};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;
use trackly_infra::error_conversions::map_rusqlite;

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

const BUDGET: Duration = Duration::from_secs(60);
const RECV: Duration = Duration::from_secs(3);

struct Server {
    addr: SocketAddr,
    stop: CancellationToken,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

async fn serve(ctx: &AppCtx) -> Server {
    let router = build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    );
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local_addr");
    let stop = CancellationToken::new();
    let stop_clone = stop.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async move { stop_clone.cancelled().await })
        .await
        .expect("axum::serve");
    });
    Server { addr, stop }
}

async fn mk_user(ctx: &AppCtx, login: &str, name: &str, role: &str) -> UserDto {
    ctx.auth
        .create_user(
            UserNew {
                login: login.to_string(),
                full_name: name.to_string(),
                password: "password123".to_string(),
                role: role.to_string(),
                email: None,
            },
            &admin(),
        )
        .await
        .expect("create user")
}

async fn connect(ctx: &AppCtx, server: &Server, user_id: i64, role: Role) -> (Ws, String) {
    let ck = cookie(ctx, user_id, role).await;
    let mut request = format!("ws://{}/api/v1/ws", server.addr)
        .into_client_request()
        .expect("client request");
    request
        .headers_mut()
        .insert("cookie", ck.parse().expect("cookie header"));
    let tcp = TcpStream::connect(server.addr).await.expect("tcp connect");
    let (mut ws, _) = client_async(request, MaybeTlsStream::Plain(tcp))
        .await
        .expect("ws handshake");
    let hello = next_json(&mut ws, "hello").await;
    assert_eq!(hello["type"], "hello", "первым кадром ждали hello: {hello}");
    (ws, ck)
}

/// Следующий текстовый кадр как JSON; паника, если за `RECV` ничего не пришло.
async fn next_json(ws: &mut Ws, who: &str) -> Value {
    loop {
        let msg = tokio::time::timeout(RECV, ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: кадр не пришёл за {RECV:?}"))
            .unwrap_or_else(|| panic!("{who}: поток закрыт сервером"))
            .unwrap_or_else(|e| panic!("{who}: ошибка сокета: {e}"));
        match msg {
            TMessage::Text(t) => return serde_json::from_str(t.as_str()).expect("json frame"),
            TMessage::Ping(_) | TMessage::Pong(_) => continue,
            other => panic!("{who}: ожидали текстовый кадр, пришло {other:?}"),
        }
    }
}

/// Читать кадры, пока не придёт кадр типа `kind`.
async fn read_until(ws: &mut Ws, who: &str, kind: &str) -> Value {
    loop {
        let frame = next_json(ws, who).await;
        if frame["type"] == kind {
            return frame;
        }
    }
}

/// Контрольное событие, видимое пользователю `user_id` при любой роли. Возвращает
/// кадры, пришедшие ДО него: по ним судят и о доставке, и о молчании.
async fn flush(ctx: &AppCtx, ws: &mut Ws, who: &str, user_id: i64, marker: i64) -> Vec<Value> {
    ctx.ws_broadcast
        .send(WsEvent::RequestStatusChanged {
            request_id: marker,
            new_status: "accepted".to_string(),
            status_changed: true,
            requested_by_user_id: user_id,
            participant_user_ids: vec![],
            actor_user_id: None,
        })
        .expect("send control");
    let mut before = Vec::new();
    loop {
        let frame = next_json(ws, who).await;
        if frame["type"] == "request_status_changed" && frame["requestId"] == marker {
            return before;
        }
        before.push(frame);
    }
}

fn has(frames: &[Value], kind: &str, request_id: i64) -> bool {
    frames
        .iter()
        .any(|f| f["type"] == kind && f["requestId"] == request_id)
}

/// Следующим после уже прочитанного обязано быть закрытие сокета.
async fn expect_closed(ws: &mut Ws, who: &str) {
    loop {
        match tokio::time::timeout(RECV, ws.next())
            .await
            .unwrap_or_else(|_| panic!("{who}: сокет не закрыт за {RECV:?}"))
        {
            None | Some(Err(_)) | Some(Ok(TMessage::Close(_))) => return,
            Some(Ok(TMessage::Ping(_) | TMessage::Pong(_))) => continue,
            Some(Ok(other)) => panic!("{who}: ожидали закрытие, пришло {other:?}"),
        }
    }
}

async fn create_request(ctx: &AppCtx, author: i64, text: &str) -> i64 {
    ctx.requests
        .create(
            RequestCreateDto {
                request_type: "free_form".to_string(),
                printer_device_id: None,
                cartridge_model_id: None,
                category_id: None,
                description: Some(text.to_string()),
                client_request_id: None,
            },
            &emp(author),
        )
        .await
        .expect("create request")
        .id as i64
}

async fn set_role(ctx: &AppCtx, user: &UserDto, role: &str) {
    ctx.auth
        .update_user(
            user.id,
            user.version,
            UserPatch {
                full_name: None,
                role: Some(role.to_string()),
                email: None,
                is_active: None,
                password: None,
            },
            &admin(),
        )
        .await
        .expect("update role");
}

/// Статус `requests_get` и признак «заявка есть в `requests_list`».
async fn http_access(ctx: &AppCtx, ck: &str, request_id: i64) -> (u16, bool) {
    let (status, list) = post(
        ctx,
        "requests_list",
        ck,
        json!({
            "filter": {"status": null, "requestType": null,
                       "assignedToUserId": null, "requestedByUserId": null},
            "pagination": {"offset": 0, "limit": 50}
        }),
    )
    .await;
    assert!(status.is_success(), "requests_list: {status} {list}");
    let listed = list["items"]
        .as_array()
        .expect("items")
        .iter()
        .any(|r| r["id"] == request_id);
    let (status, _) = post(ctx, "requests_get", ck, json!({"id": request_id})).await;
    (status.as_u16(), listed)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn demoted_manager_stops_receiving_foreign_requests() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let demoted = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
        let other = mk_user(&ctx, "ws_manager2", "Сидоров С.С.", "manager").await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let server = serve(&ctx).await;
        let (mut ws_demoted, ck) = connect(&ctx, &server, demoted.id, Role::Manager).await;
        let (mut ws_other, _) = connect(&ctx, &server, other.id, Role::Manager).await;
        let old = create_request(&ctx, author.id, "Не включается монитор").await;
        read_until(&mut ws_demoted, "demoted", "new_request").await;
        assert_eq!(http_access(&ctx, &ck, old).await, (200, true));

        set_role(&ctx, &demoted, "employee").await;
        let frame = read_until(&mut ws_demoted, "demoted", "access_changed").await;
        assert_eq!(frame["userId"], demoted.id);

        let fresh = create_request(&ctx, author.id, "Шумит системный блок").await;
        let seen = flush(&ctx, &mut ws_demoted, "demoted", demoted.id, 9001).await;
        assert!(
            !has(&seen, "new_request", fresh),
            "пониженный получил чужую заявку: {seen:?}"
        );
        let seen = flush(&ctx, &mut ws_other, "other", other.id, 9002).await;
        assert!(has(&seen, "new_request", fresh), "менеджер: {seen:?}");

        assert_eq!(http_access(&ctx, &ck, old).await, (403, false));
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn promoted_employee_starts_receiving_requests() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let promoted = mk_user(&ctx, "ws_employee", "Сидоров С.С.", "employee").await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let server = serve(&ctx).await;
        let (mut ws, ck) = connect(&ctx, &server, promoted.id, Role::Employee).await;
        let old = create_request(&ctx, author.id, "Не включается монитор").await;
        let seen = flush(&ctx, &mut ws, "employee", promoted.id, 9001).await;
        assert!(!has(&seen, "new_request", old), "до повышения: {seen:?}");
        assert_eq!(http_access(&ctx, &ck, old).await, (403, false));

        set_role(&ctx, &promoted, "manager").await;
        read_until(&mut ws, "promoted", "access_changed").await;

        let fresh = create_request(&ctx, author.id, "Шумит системный блок").await;
        let seen = flush(&ctx, &mut ws, "promoted", promoted.id, 9002).await;
        assert!(has(&seen, "new_request", fresh), "повышенный: {seen:?}");

        assert_eq!(http_access(&ctx, &ck, old).await, (200, true));
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

async fn assert_socket_dropped(ctx: &AppCtx, ws: &mut Ws, ck: &str, user_id: i64) {
    let frame = read_until(ws, "removed", "access_changed").await;
    assert_eq!(frame["userId"], user_id);
    expect_closed(ws, "removed").await;
    let (status, body) = post(ctx, "auth_status", ck, json!({})).await;
    assert!(status.is_success(), "auth_status: {status} {body}");
    assert!(
        body["user"].is_null(),
        "auth_status вернул пользователя: {body}"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_gets_the_signal_and_is_disconnected() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let user = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
        let server = serve(&ctx).await;
        let (mut ws, ck) = connect(&ctx, &server, user.id, Role::Manager).await;

        ctx.auth
            .update_user(
                user.id,
                user.version,
                UserPatch {
                    full_name: None,
                    role: None,
                    email: None,
                    is_active: Some(false),
                    password: None,
                },
                &admin(),
            )
            .await
            .expect("disable");

        assert_socket_dropped(&ctx, &mut ws, &ck, user.id).await;
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn deleted_user_gets_the_signal_and_is_disconnected() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let user = mk_user(&ctx, "ws_employee", "Сидоров С.С.", "employee").await;
        let server = serve(&ctx).await;
        let (mut ws, ck) = connect(&ctx, &server, user.id, Role::Employee).await;

        ctx.auth
            .delete_user(user.id, user.version, &admin())
            .await
            .expect("delete");

        assert_socket_dropped(&ctx, &mut ws, &ck, user.id).await;
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

/// Два сотрудника с доступом к одному устройству (вложенные группы): первый
/// создаёт ремонтную заявку, второй к ней присоединяется.
async fn shared_device(ctx: &AppCtx, author: i64, joiner: i64) -> i64 {
    let pc = seed_device(ctx, 1, "Общий АРМ", "INV-1", None, None).await;
    let child = seed_user_group(ctx, author, "Комплект первый", &[pc]).await;
    let parent = seed_user_group(ctx, joiner, "Комплект второй", &[]).await;
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE groups SET parent_group_id = ?1 WHERE id = ?2",
                params![parent, child],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .expect("nest");
    pc
}

async fn repair(ctx: &AppCtx, device: i64, author: i64) -> (i64, bool) {
    let res = ctx
        .repairs
        .create(
            RepairCreateDto {
                device_id: Some(device),
                description: "Не включается".to_string(),
            },
            &emp(author),
        )
        .await
        .expect("repair");
    (res.request.id as i64, res.joined)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn joined_participant_is_notified_and_sees_the_request() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let joiner = mk_user(&ctx, "ws_joiner", "Петров П.П.", "employee").await;
        let pc = shared_device(&ctx, author.id, joiner.id).await;
        let (request_id, _) = repair(&ctx, pc, author.id).await;
        let server = serve(&ctx).await;
        let (mut ws, ck) = connect(&ctx, &server, joiner.id, Role::Employee).await;
        assert_eq!(http_access(&ctx, &ck, request_id).await, (403, false));

        let (joined_id, joined) = repair(&ctx, pc, joiner.id).await;
        assert!(joined);
        assert_eq!(joined_id, request_id);
        let seen = flush(&ctx, &mut ws, "joiner", joiner.id, 9001).await;
        assert!(has(&seen, "request_status_changed", request_id), "{seen:?}");
        assert_eq!(http_access(&ctx, &ck, request_id).await, (200, true));
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn request_removed_reaches_only_those_with_access() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let boss = mk_user(&ctx, "ws_admin", "Образцов О.О.", "admin").await;
        let manager = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let joiner = mk_user(&ctx, "ws_joiner", "Сидоров С.С.", "employee").await;
        let outsider = mk_user(&ctx, "ws_outsider", "Сидорова А.А.", "employee").await;
        // Ремонтную заявку обычным удалением не убрать, а участников других
        // типов приложение не добавляет - участник засеивается напрямую.
        let request_id = create_request(&ctx, author.id, "Не включается монитор").await;
        add_participant(&ctx, request_id, joiner.id).await;
        let version = ctx
            .requests
            .get(request_id, &admin())
            .await
            .expect("get")
            .version;

        let server = serve(&ctx).await;
        let mut sockets = Vec::new();
        for (who, id, role) in [
            ("admin", boss.id, Role::Admin),
            ("manager", manager.id, Role::Manager),
            ("author", author.id, Role::Employee),
            ("joiner", joiner.id, Role::Employee),
            ("outsider", outsider.id, Role::Employee),
        ] {
            sockets.push((who, id, connect(&ctx, &server, id, role).await.0));
        }

        ctx.requests
            .delete(request_id, version as i64, &admin())
            .await
            .expect("delete request");

        for (marker, (who, id, ws)) in (9001..).zip(sockets.iter_mut()) {
            let seen = flush(&ctx, ws, who, *id, marker).await;
            assert_eq!(
                has(&seen, "request_removed", request_id),
                *who != "outsider",
                "{who}: {seen:?}"
            );
        }
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

async fn add_participant(ctx: &AppCtx, request_id: i64, user_id: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO request_participants (request_id, user_id, joined_at_utc) \
                 VALUES (?1, ?2, 1700000000)",
                params![request_id, user_id],
            )
            .map_err(map_rusqlite)?;
            Ok(())
        })
        .await
        .expect("participant");
}

/// Открытая заявка регистрации AD у уже действующей учётки (режим auto-accept).
async fn seed_ad_register(ctx: &AppCtx, user_id: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO requests \
                 (request_type, status, requested_by_user_id, description, ad_subtype, \
                  created_at_utc, updated_at_utc, version) \
                 VALUES ('ad_register', 'open', ?1, 'Сидоров С.С.', 'register', \
                         1700000000, 1700000000, 1)",
                params![user_id],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed ad_register")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_approval_with_role_refreshes_the_socket() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let target = mk_user(&ctx, "ws_ad", "Сидоров С.С.", "employee").await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let request_id = seed_ad_register(&ctx, target.id).await;
        let server = serve(&ctx).await;
        let (mut ws, _) = connect(&ctx, &server, target.id, Role::Employee).await;

        ctx.requests
            .approve_ad_register(
                ApproveAdRegisterDto {
                    request_id,
                    version: 1,
                    role: Some("manager".to_string()),
                },
                &admin(),
            )
            .await
            .expect("approve");
        let frame = read_until(&mut ws, "target", "access_changed").await;
        assert_eq!(frame["userId"], target.id);

        let fresh = create_request(&ctx, author.id, "Шумит системный блок").await;
        let seen = flush(&ctx, &mut ws, "target", target.id, 9001).await;
        assert!(has(&seen, "new_request", fresh), "{seen:?}");
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}

// --- quick 261227-1st: CR-01, ad_register по id закрыта всем, кроме админа ---

fn manager_identity(user_id: i64) -> Identity {
    Identity {
        user_id: Some(user_id),
        role: Role::Manager,
    }
}

/// Статусы `requests_get` и `requests_get_history`.
async fn http_by_id(ctx: &AppCtx, ck: &str, request_id: i64) -> (u16, u16) {
    let (get, _) = post(ctx, "requests_get", ck, json!({"id": request_id})).await;
    let (history, _) = post(ctx, "requests_get_history", ck, json!({"id": request_id})).await;
    (get.as_u16(), history.as_u16())
}

/// Статус, версия строки и число записей audit_log по заявке.
async fn request_state(ctx: &AppCtx, request_id: i64) -> (String, i64, i64) {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT status, version, \
                        (SELECT COUNT(*) FROM audit_log \
                          WHERE entity_type = 'request' AND entity_id = ?1) \
                   FROM requests WHERE id = ?1",
                params![request_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("request state")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_is_not_readable_by_id_for_manager() {
    let (ctx, _dir) = make_test_ctx().await;
    let boss = mk_user(&ctx, "ws_admin", "Образцов О.О.", "admin").await;
    let manager = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
    let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
    let request_id = seed_ad_register(&ctx, author.id).await;
    let ordinary = create_request(&ctx, author.id, "Не включается монитор").await;
    let boss_ck = cookie(&ctx, boss.id, Role::Admin).await;
    let ck = cookie(&ctx, manager.id, Role::Manager).await;

    assert_eq!(http_by_id(&ctx, &boss_ck, request_id).await, (200, 200));
    assert_eq!(http_by_id(&ctx, &ck, ordinary).await, (200, 200));
    assert_eq!(http_by_id(&ctx, &ck, request_id).await, (403, 403));
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_is_closed_to_a_demoted_admin() {
    let (ctx, _dir) = make_test_ctx().await;
    let demoted = mk_user(&ctx, "ws_admin", "Образцов О.О.", "admin").await;
    // Последнего администратора понизить нельзя.
    mk_user(&ctx, "ws_admin2", "Сидоров С.С.", "admin").await;
    let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
    let request_id = seed_ad_register(&ctx, author.id).await;
    let ck = cookie(&ctx, demoted.id, Role::Admin).await;
    assert_eq!(http_by_id(&ctx, &ck, request_id).await, (200, 200));

    set_role(&ctx, &demoted, "manager").await;

    assert_eq!(http_by_id(&ctx, &ck, request_id).await, (403, 403));
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_cannot_be_accepted_or_completed_by_manager() {
    let (ctx, _dir) = make_test_ctx().await;
    let manager = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
    let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
    let request_id = seed_ad_register(&ctx, author.id).await;
    let before = request_state(&ctx, request_id).await;

    for payload in [
        RequestTransitionPayload::Accept {
            request_id,
            version: 1,
            assigned_to_user_id: None,
        },
        RequestTransitionPayload::Complete {
            request_id,
            version: 1,
            notes: None,
            linked_cartridge_id: None,
        },
    ] {
        let res = ctx
            .requests
            .transition(payload, &manager_identity(manager.id))
            .await;
        // Состояние проверяется первым: отказ после коммита тоже Forbidden.
        assert_eq!(request_state(&ctx, request_id).await, before);
        assert!(matches!(res, Err(AppError::Forbidden)), "{res:?}");
    }
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_cannot_be_cancelled_by_its_employee_author() {
    let (ctx, _dir) = make_test_ctx().await;
    let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
    let request_id = seed_ad_register(&ctx, author.id).await;
    let before = request_state(&ctx, request_id).await;

    let res = ctx.requests.cancel(request_id, 1, &emp(author.id)).await;

    assert_eq!(request_state(&ctx, request_id).await, before);
    assert!(matches!(res, Err(AppError::Forbidden)), "{res:?}");
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_attachments_are_closed_to_manager() {
    let (ctx, _dir) = make_test_ctx().await;
    let manager = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
    let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
    let request_id = seed_ad_register(&ctx, author.id).await;
    let parent = ParentRef {
        kind: ParentKind::Request,
        id: request_id,
    };
    let who = manager_identity(manager.id);

    assert!(ctx.attachments.list(parent, &admin()).await.is_ok());
    assert!(ctx.attachments.history(&admin(), parent).await.is_ok());
    let list = ctx.attachments.list(parent, &who).await;
    assert!(matches!(list, Err(AppError::Forbidden)), "list: {list:?}");
    let history = ctx.attachments.history(&who, parent).await;
    assert!(
        matches!(history, Err(AppError::Forbidden)),
        "history: {history:?}"
    );
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_events_reach_only_the_administrator() {
    tokio::time::timeout(BUDGET, async {
        let (ctx, _dir) = make_test_ctx().await;
        let boss = mk_user(&ctx, "ws_admin", "Образцов О.О.", "admin").await;
        let manager = mk_user(&ctx, "ws_manager", "Петров П.П.", "manager").await;
        let author = mk_user(&ctx, "ws_author", "Иванов И.И.", "employee").await;
        let request_id = seed_ad_register(&ctx, author.id).await;

        let server = serve(&ctx).await;
        let mut sockets = Vec::new();
        for (who, id, role) in [
            ("admin", boss.id, Role::Admin),
            ("manager", manager.id, Role::Manager),
            ("author", author.id, Role::Employee),
        ] {
            sockets.push((who, id, connect(&ctx, &server, id, role).await.0));
        }

        ctx.ws_broadcast
            .send(WsEvent::NewRequest {
                request_id,
                requester_name: "Иванов И.И.".to_string(),
                request_type: "ad_register".to_string(),
                requested_by_user_id: Some(author.id),
            })
            .expect("send new_request");
        ctx.requests
            .delete(request_id, 1, &admin())
            .await
            .expect("delete request");

        let mut got = Vec::new();
        for (marker, (who, id, ws)) in (9001..).zip(sockets.iter_mut()) {
            let seen = flush(&ctx, ws, who, *id, marker).await;
            got.push((
                *who,
                has(&seen, "new_request", request_id),
                has(&seen, "request_removed", request_id),
            ));
        }
        assert_eq!(
            got,
            [
                ("admin", true, true),
                ("manager", false, false),
                ("author", false, false),
            ],
            "(кто, new_request, request_removed)"
        );
        ctx.shutdown.cancel();
    })
    .await
    .expect("budget");
}
