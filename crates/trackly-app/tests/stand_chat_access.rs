//! Одноразовый стенд «Нет доступа к переписке заявки» (фаза 55, план 10).
//!
//! Поднимает НАСТОЯЩИЙ `build_router` со встроенным `ui/dist` на 127.0.0.1 (HTTPS,
//! самоподписанный сертификат) и временную БД с ВЫМЫШЛЕННЫМИ данными:
//! администратор, менеджер, посторонний сотрудник, автор и открытая заявка с
//! двумя сообщениями чата.
//!
//! Участников заявки приложение добавляет только само (при объединении ремонтных
//! заявок) и никогда не удаляет — в интерфейсе такой операции нет. Поэтому стенд
//! добавляет к роутеру ТОЛЬКО СВОИ адреса `/stand/participant/{add,remove,status}`;
//! в приложении их нет. После изменения состава стенд шлёт `access_changed`
//! тем же событием, каким обязан сообщать об этом сервер.
//!
//! Пароли - константы ниже: это засев временной БД, не секрет.
//!
//! Запуск (не входит в обычный прогон, `#[ignore]`):
//! `pnpm --dir ui build && TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 \
//!  cargo test -p trackly-app --test stand_chat_access -- --ignored --nocapture`
//! Переменные: STAND_PORT (18455), STAND_HOLD_FILE (флаг; удалить файл = остановка),
//! STAND_MAX_SECS (3600).

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use axum::routing::get;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::dto::printer::WsEvent;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::server::{start_server_on_addr, tls};
use trackly_core::auth::{Identity, Role};
use trackly_infra::error_conversions::map_rusqlite;

mod chat_support;
mod im_support;
mod request_chat_support;
use im_support::cookie;
use im_support::http::post;
use request_chat_support::{ready, request_conv, sent};

const ADMIN: (&str, &str, &str) = ("uat_admin", "Образцов О.О.", "Stand-Admin-55");
const MANAGER: (&str, &str, &str) = ("uat_manager", "Петров П.П.", "Stand-Manager-55");
const EMPLOYEE: (&str, &str, &str) = ("uat_employee", "Сидорова А.А.", "Stand-Employee-55");
const AUTHOR: (&str, &str, &str) = ("uat_author", "Иванов И.И.", "Stand-Author-55");

async fn make_user(ctx: &AppCtx, user: (&str, &str, &str), role: &str) -> i64 {
    let (login, full, password) = user;
    ctx.auth
        .create_user(
            trackly_app::dto::auth::UserNew {
                login: login.to_string(),
                full_name: full.to_string(),
                password: password.to_string(),
                role: role.to_string(),
                email: None,
            },
            &Identity::trusted_admin(),
        )
        .await
        .expect("create user");
    let login = login.to_string();
    ctx.writer
        .execute(move |conn| {
            conn.query_row("SELECT id FROM users WHERE login = ?1", [&login], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(map_rusqlite)
        })
        .await
        .expect("user id")
}

async fn ok(ctx: &AppCtx, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, name, ck, body).await;
    assert!(st.is_success(), "{name}: {st} {r}");
    r
}

/// Добавляет или убирает участника и отвечает, участник ли он после этого.
async fn set_participant(
    ctx: AppCtx,
    request_id: i64,
    user_id: i64,
    present: Option<bool>,
) -> String {
    let now = ctx.clock.unix_seconds();
    let (changed, members) = ctx
        .writer
        .execute(move |conn| {
            let mut changed = 0;
            match present {
                Some(true) => {
                    changed = conn
                        .execute(
                            "INSERT OR IGNORE INTO request_participants \
                         (request_id, user_id, joined_at_utc) VALUES (?1, ?2, ?3)",
                            [request_id, user_id, now],
                        )
                        .map_err(map_rusqlite)?;
                }
                Some(false) => {
                    changed = conn
                        .execute(
                            "DELETE FROM request_participants \
                         WHERE request_id = ?1 AND user_id = ?2",
                            [request_id, user_id],
                        )
                        .map_err(map_rusqlite)?;
                }
                None => {}
            }
            let members = conn
                .query_row(
                    "SELECT COUNT(*) FROM request_participants \
                     WHERE request_id = ?1 AND user_id = ?2",
                    [request_id, user_id],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(map_rusqlite)?;
            Ok((changed, members))
        })
        .await
        .expect("participant");
    if changed > 0 {
        // Без подписчиков отправка возвращает ошибку - это не сбой стенда.
        let _ = ctx.ws_broadcast.send(WsEvent::AccessChanged { user_id });
    }
    if members > 0 {
        format!("Сотрудник uat_employee — участник заявки №{request_id}\n")
    } else {
        format!("Сотрудник uat_employee — НЕ участник заявки №{request_id}\n")
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "stand: запускать вручную -- --ignored"]
async fn stand_serves_chat_access() {
    tls::ensure_crypto_provider();

    let dir = tempfile::TempDir::new().expect("tempdir");
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.keep()).expect("paths");
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config).unwrap_or_else(|_| {
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        guard
    });
    let ctx = AppCtx::build(paths, config, log_guard)
        .await
        .expect("AppCtx::build");

    make_user(&ctx, ADMIN, "admin").await;
    let manager = make_user(&ctx, MANAGER, "manager").await;
    let employee = make_user(&ctx, EMPLOYEE, "employee").await;
    let author = make_user(&ctx, AUTHOR, "employee").await;

    let ck_manager = cookie(&ctx, manager, Role::Manager).await;
    let ck_author = cookie(&ctx, author, Role::Employee).await;

    let request_id = ok(
        &ctx,
        "requests_create",
        &ck_author,
        json!({"dto": {
            "requestType": "free_form",
            "description": "Не работает настольная лампа в переговорной.",
        }}),
    )
    .await["id"]
        .as_i64()
        .expect("request id");
    ready(&ctx).await;
    let conv = request_conv(&ctx, request_id).await;
    for (ck, cid, text) in [
        (
            &ck_author,
            "stand-0001",
            "Добрый день, лампа не включается.",
        ),
        (&ck_manager, "stand-0002", "Принято, посмотрим сегодня."),
    ] {
        sent(&ctx, ck, conv, cid, text).await;
    }

    let session_store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let participant = |present: Option<bool>| {
        let ctx = ctx.clone();
        get(move || set_participant(ctx.clone(), request_id, employee, present))
    };
    let router = build_router(&ctx, session_store)
        .route("/stand/participant/add", participant(Some(true)))
        .route("/stand/participant/remove", participant(Some(false)))
        .route("/stand/participant/status", participant(None));

    let port: u16 = std::env::var("STAND_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(18455);
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let bundle = tls::generate_self_signed("127.0.0.1").expect("self-signed");
    let token = ctx.shutdown.child_token();
    let server = tokio::spawn(start_server_on_addr(
        router,
        addr,
        bundle.acceptor,
        token.clone(),
    ));

    let hold = std::env::var("STAND_HOLD_FILE")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join("trackly-stand-chat-access-hold"));
    std::fs::write(&hold, b"remove this file to stop the stand").expect("hold file");
    let max_secs: u64 = std::env::var("STAND_MAX_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3600);

    let base = format!("https://127.0.0.1:{port}");
    println!("STAND READY: {base}/");
    for (login, full, password) in [ADMIN, MANAGER, EMPLOYEE, AUTHOR] {
        println!("STAND LOGIN: {login} / {password}  ({full})");
    }
    println!("STAND REQUEST: №{request_id} (открытая, автор uat_author)");
    println!("STAND ADD PARTICIPANT:    {base}/stand/participant/add");
    println!("STAND REMOVE PARTICIPANT: {base}/stand/participant/remove");
    println!("STAND HOLD FILE: {}", hold.display());

    let started = Instant::now();
    while hold.exists() && started.elapsed() < Duration::from_secs(max_secs) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    let _ = std::fs::remove_file(&hold);
    token.cancel();
    ctx.shutdown.cancel();
    let _ = tokio::time::timeout(Duration::from_secs(10), server).await;
    println!("STAND STOPPED");
}
