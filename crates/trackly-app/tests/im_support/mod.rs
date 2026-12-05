//! Помощники для тестов ядра мессенджера (Phase 43). Имена вымышленные.
#![allow(dead_code)]

pub mod http;

use rusqlite::params;
use tokio::sync::broadcast::{error::TryRecvError, Receiver};
use tower_sessions::session::{Id, Record};
use tower_sessions::SessionStore;
use trackly_app::context::AppCtx;
use trackly_app::http::auth::SessionIdentity;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::{Identity, Role};
use trackly_infra::error_conversions::map_rusqlite;

pub fn ident(id: i64, role: Role) -> Identity {
    Identity {
        user_id: Some(id),
        role,
    }
}

pub async fn seed_user(ctx: &AppCtx, login: &str, full: &str, role: &str) -> i64 {
    let (login, full, role) = (login.to_string(), full.to_string(), role.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
                 VALUES (?1, ?2, ?3, 1700000000, 1700000000)",
                params![login, full, role],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed user")
}

/// Пользователь с явными флагами активности и системности.
pub async fn seed_user_with(
    ctx: &AppCtx,
    login: &str,
    full: &str,
    role: &str,
    is_active: bool,
    is_system: bool,
) -> i64 {
    let (login, full, role) = (login.to_string(), full.to_string(), role.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO users (login, full_name, role, is_active, is_system, \
                 created_at_utc, updated_at_utc) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 1700000000, 1700000000)",
                params![login, full, role, is_active, is_system],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed user")
}

/// Комната через серверный путь `ImService::room_create`.
pub async fn seed_room(ctx: &AppCtx, creator: i64, title: &str, members: &[i64]) -> i64 {
    ctx.im
        .room_create(&ident(creator, Role::Employee), title, members)
        .await
        .expect("seed room")
        .id
}

/// (kind, body_text) сообщений беседы по порядку seq.
pub async fn system_messages(ctx: &AppCtx, conv: i64) -> Vec<(String, String)> {
    ctx.writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(
                    "SELECT kind, body_text FROM im_messages WHERE conversation_id = ?1 \
                     ORDER BY seq",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([conv], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

/// Настоящий AppCtx во временном каталоге; каталог живёт, пока жив возвращённый TempDir.
pub async fn build_ctx() -> (AppCtx, tempfile::TempDir) {
    let dir = tempfile::TempDir::new().unwrap();
    let paths = trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).unwrap();
    let config = trackly_infra::AppConfig::default();
    let log_guard = trackly_app::logging::init(&paths, &config).or_else(|_| {
        let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
        Ok::<_, anyhow::Error>(guard)
    });
    let ctx = AppCtx::build(paths, config, log_guard.unwrap())
        .await
        .unwrap();
    (ctx, dir)
}

/// Все накопленные сигналы без ожидания.
pub fn drain(rx: &mut Receiver<ImSignal>) -> Vec<ImSignal> {
    let mut v = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(s) => v.push(s),
            Err(TryRecvError::Empty) | Err(TryRecvError::Closed) => return v,
            Err(TryRecvError::Lagged(_)) => continue,
        }
    }
}

pub async fn count_messages(ctx: &AppCtx, conv: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1",
                [conv],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

pub async fn last_seq(ctx: &AppCtx, conv: i64) -> i64 {
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT last_seq FROM im_conversations WHERE id = ?1",
                [conv],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .unwrap()
}

/// Cookie настоящей сессии (запись в RusqliteSessionStore).
pub async fn cookie(ctx: &AppCtx, user_id: i64, role: Role) -> String {
    let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let id = Id::default();
    let si = SessionIdentity {
        user_id: Some(user_id),
        role: role.as_str().to_string(),
    };
    let mut record = Record {
        id,
        data: Default::default(),
        expiry_date: time::OffsetDateTime::now_utc() + time::Duration::days(1),
    };
    record
        .data
        .insert("identity".to_string(), serde_json::to_value(&si).unwrap());
    store.create(&mut record).await.expect("session");
    format!("id={id}")
}

/// Cookie сессии без user_id (для проверки 403).
pub async fn cookie_without_user(ctx: &AppCtx, role: Role) -> String {
    let store = RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone());
    let id = Id::default();
    let si = SessionIdentity {
        user_id: None,
        role: role.as_str().to_string(),
    };
    let mut record = Record {
        id,
        data: Default::default(),
        expiry_date: time::OffsetDateTime::now_utc() + time::Duration::days(1),
    };
    record
        .data
        .insert("identity".to_string(), serde_json::to_value(&si).unwrap());
    store.create(&mut record).await.expect("session");
    format!("id={id}")
}
