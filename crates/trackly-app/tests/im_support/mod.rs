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
        .room_create(&ident(creator, Role::Employee), title, members, false)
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

// --- «Грязные» состояния для тестов (WR-07) ---------------------------------
// Раньше жили в ImService как `pub` и обходили im_ops (без системных строк,
// сигнала, смены Автора и автоархива). Теперь — только тестовый код.

fn dirty_validation(field: &str, message: &str) -> trackly_core::error::AppError {
    trackly_core::error::AppError::Validation {
        field: field.to_string(),
        message: message.to_string(),
    }
}

/// dialog — ровно двое, идемпотентно по dialog_key; room — создатель с ролью creator.
pub async fn create_conversation(
    ctx: &AppCtx,
    creator_user_id: i64,
    kind: &str,
    title: Option<&str>,
    member_user_ids: &[i64],
) -> Result<i64, trackly_core::error::AppError> {
    use trackly_core::domain::im::ConversationKind;
    use trackly_infra::repos::im_sqlite::SqliteImRepository;
    let mut all: Vec<i64> = vec![creator_user_id];
    for m in member_user_ids {
        if !all.contains(m) {
            all.push(*m);
        }
    }
    let is_dialog = match kind {
        "dialog" => true,
        "room" => false,
        _ => return Err(dirty_validation("kind", "dialog или room")),
    };
    if is_dialog && all.len() != 2 {
        return Err(dirty_validation("members", "диалог — ровно двое"));
    }
    let key = is_dialog.then(|| trackly_core::domain::im::dialog_key(all[0], all[1]));
    let title = title.map(str::to_string);
    let kind = if is_dialog {
        ConversationKind::Dialog
    } else {
        ConversationKind::Room
    };
    let repo = SqliteImRepository;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            if let Some(k) = &key {
                use rusqlite::OptionalExtension;
                let existing: Option<i64> = tx
                    .query_row(
                        "SELECT id FROM im_conversations WHERE dialog_key = ?1",
                        [k],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;
                if let Some(id) = existing {
                    return Ok(id);
                }
            }
            let id = repo.create_conversation_on(
                &tx,
                kind,
                title.as_deref(),
                key.as_deref(),
                creator_user_id,
                now,
            )?;
            for u in &all {
                let role = if !is_dialog && *u == creator_user_id {
                    "creator"
                } else {
                    "member"
                };
                repo.insert_member_on(&tx, id, *u, role, now, 0)?;
            }
            tx.commit().map_err(map_rusqlite)?;
            Ok(id)
        })
        .await
}

/// Беседа заявки без участников (Фаза 55). Заявку `request_id` засевает тест.
pub async fn create_request_conversation(ctx: &AppCtx, request_id: i64, creator: i64) -> i64 {
    use trackly_infra::repos::im_sqlite::SqliteImRepository;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            SqliteImRepository.create_request_conversation_on(conn, request_id, creator, now)
        })
        .await
        .expect("seed request conversation")
}

/// Беседа-объявление без участников: закрыта для всех до Фазы 59.
pub async fn create_announcement_conversation(ctx: &AppCtx, creator: i64) -> i64 {
    use trackly_core::domain::im::ConversationKind;
    use trackly_infra::repos::im_sqlite::SqliteImRepository;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            SqliteImRepository.create_conversation_on(
                conn,
                ConversationKind::Announcement,
                Some("Объявление"),
                None,
                creator,
                now,
            )
        })
        .await
        .expect("seed announcement conversation")
}

/// Комната «для всех» через операцию репозитория; без сигнала. Личное состояние
/// получают все годные на момент вызова (новых дозаводит триггер V076).
pub async fn seed_everyone(ctx: &AppCtx, creator: i64, title: &str) -> i64 {
    let title = title.to_string();
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            let (id, _) =
                trackly_infra::repos::im_ops::create_everyone_room_on(&tx, creator, &title, now)?;
            tx.commit().map_err(map_rusqlite)?;
            Ok(id)
        })
        .await
        .expect("seed everyone room")
}

/// Новый участник и вернувшийся видят всю историю беседы (D-11); без сигнала.
pub async fn add_member(
    ctx: &AppCtx,
    conversation_id: i64,
    user_id: i64,
) -> Result<(), trackly_core::error::AppError> {
    use trackly_infra::repos::im_sqlite::SqliteImRepository;
    let repo = SqliteImRepository;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            match repo.member_row_on(&tx, conversation_id, user_id)? {
                None => {
                    repo.insert_member_joined_on(&tx, conversation_id, user_id, "member", now)?
                }
                Some(m) if m.left_at_utc.is_some() => {
                    repo.rejoin_member_on(&tx, conversation_id, user_id, now)?
                }
                Some(_) => {}
            }
            tx.commit().map_err(map_rusqlite)?;
            Ok(())
        })
        .await
}

/// Помечает выход без системной строки и без сигнала.
pub async fn remove_member(
    ctx: &AppCtx,
    conversation_id: i64,
    user_id: i64,
) -> Result<(), trackly_core::error::AppError> {
    use trackly_infra::repos::im_sqlite::SqliteImRepository;
    let repo = SqliteImRepository;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            let m = repo.member_row_on(&tx, conversation_id, user_id)?.ok_or(
                trackly_core::error::AppError::NotFound {
                    entity: "im_member",
                    id: user_id,
                },
            )?;
            if m.left_at_utc.is_none() {
                let last = repo.last_seq_on(&tx, conversation_id)?;
                repo.mark_left_on(&tx, conversation_id, user_id, now, last)?;
            }
            tx.commit().map_err(map_rusqlite)?;
            Ok(())
        })
        .await
}

/// JSON-строка документа с одной таблицей: строки из простых текстов ячеек.
pub fn table_doc(rows: &[&[&str]]) -> String {
    let rows: Vec<serde_json::Value> = rows
        .iter()
        .map(|cells| {
            let cells: Vec<serde_json::Value> = cells
                .iter()
                .map(|t| {
                    serde_json::json!({"type": "tableCell", "content": [
                        {"type": "paragraph", "content": [{"type": "text", "text": t}]}]})
                })
                .collect();
            serde_json::json!({"type": "tableRow", "content": cells})
        })
        .collect();
    serde_json::json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "table", "content": rows}]}})
    .to_string()
}
