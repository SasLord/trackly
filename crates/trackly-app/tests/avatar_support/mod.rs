//! Общие помощники тестов аватарок (Phase 55.3): настоящий `AppCtx`, вымышленные
//! пользователи, синтетические картинки.
#![allow(dead_code)]

use rusqlite::{params, OptionalExtension};
use tokio::sync::broadcast::Receiver;
use trackly_app::context::AppCtx;
use trackly_app::dto::avatar::AvatarSaveDto;
use trackly_app::dto::printer::WsEvent;
use trackly_app::services::avatar_media::CropParams;
use trackly_app::services::avatar_service::SETTING_USER_CHANGE_ALLOWED;
use trackly_core::auth::{Identity, Role};
use trackly_infra::error_conversions::map_rusqlite;

#[path = "../entities_support/fixture.rs"]
#[allow(dead_code)]
mod fixture;
#[path = "../attachments_support/mod.rs"]
pub mod images;

pub use fixture::make_test_ctx;

pub const PHOTO_W: u32 = 480;
pub const PHOTO_H: u32 = 320;

/// Фото с четырьмя цветными четвертями.
pub fn photo() -> Vec<u8> {
    images::corners_jpeg(PHOTO_W, PHOTO_H, 1)
}

/// Кадр 128 px целиком внутри левой верхней четверти.
pub fn top_left() -> CropParams {
    CropParams {
        cx: 0.15,
        cy: 0.25,
        size: 0.4,
        rotation: 0,
    }
}

/// То же в правой нижней четверти.
pub fn bottom_right() -> CropParams {
    CropParams {
        cx: 0.85,
        cy: 0.75,
        ..top_left()
    }
}

pub fn ident(id: i64, role: Role) -> Identity {
    Identity {
        user_id: Some(id),
        role,
    }
}

pub async fn seed_user(ctx: &AppCtx, login: &str, full: &str, role: Role) -> i64 {
    let (login, full) = (login.to_string(), full.to_string());
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
                 VALUES (?1, ?2, ?3, 1700000000, 1700000000)",
                params![login, full, role.as_str()],
            )
            .map_err(map_rusqlite)?;
            Ok(conn.last_insert_rowid())
        })
        .await
        .expect("seed user")
}

pub async fn sql(ctx: &AppCtx, text: &'static str) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(text).map_err(map_rusqlite))
        .await
        .expect(text);
}

/// D-05: `None` — строки настройки нет.
pub async fn set_policy(ctx: &AppCtx, value: Option<&'static str>) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "DELETE FROM app_settings WHERE key = ?1",
                params![SETTING_USER_CHANGE_ALLOWED],
            )
            .map_err(map_rusqlite)?;
            if let Some(v) = value {
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES (?1, ?2, 1700000000, 1700000000)",
                    params![SETTING_USER_CHANGE_ALLOWED, v],
                )
                .map_err(map_rusqlite)?;
            }
            Ok(())
        })
        .await
        .expect("policy");
}

/// Имена всех файлов каталога аватарок.
pub fn files(ctx: &AppCtx) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(ctx.avatars.store().root())
        .expect("avatars dir")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

pub fn files_of(key: &str) -> Vec<String> {
    ["l", "s", "src"]
        .iter()
        .map(|s| format!("{key}-{s}.jpg"))
        .collect()
}

/// `(rev, ключ, непоказанное уведомление)`.
pub async fn row(ctx: &AppCtx, user: i64) -> Option<(i64, Option<String>, Option<String>)> {
    let readers = ctx.readers.clone();
    tokio::task::spawn_blocking(move || {
        readers
            .acquire()
            .query_row(
                "SELECT rev, file_key, pending_notice FROM user_avatars WHERE user_id = ?1",
                params![user],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .unwrap()
    })
    .await
    .unwrap()
}

/// Накопленные `AvatarChanged`: `(пользователь, rev, версия)`.
pub fn changes(rx: &mut Receiver<WsEvent>) -> Vec<(i64, i64, Option<String>)> {
    let mut out = Vec::new();
    while let Ok(e) = rx.try_recv() {
        if let WsEvent::AvatarChanged {
            user_id,
            rev,
            version,
        } = e
        {
            out.push((user_id, rev, version));
        }
    }
    out
}

/// Версия и `rev` удачного сохранения.
pub fn saved(dto: AvatarSaveDto) -> (String, i64) {
    assert_eq!(dto.reject_code, None);
    (dto.version.expect("version"), dto.rev.expect("rev"))
}
