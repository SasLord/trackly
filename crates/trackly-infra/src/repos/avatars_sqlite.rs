//! SQLite-адаптер таблиц `user_avatars` (V078, Phase 55.3) и `erased_avatar_keys` (V079).
//!
//! Функции над `&Connection`: `Transaction` разыменовывается в `Connection`,
//! границы транзакции задаёт сервис. Строка пользователя никогда не удаляется,
//! `rev` растёт при каждом изменении фото.

use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, Row};
use trackly_core::error::AppError;

use crate::error_conversions::map_rusqlite;

/// SQLite-backed avatars repository (zero-sized).
#[derive(Debug, Default, Clone)]
pub struct SqliteAvatarRepository;

#[derive(Debug, Clone, PartialEq)]
pub struct AvatarRow {
    pub user_id: i64,
    pub rev: i64,
    /// `None` — фото нет, строка хранит только `rev` и уведомление.
    pub file_key: Option<String>,
    pub crop_cx: Option<f64>,
    pub crop_cy: Option<f64>,
    pub crop_size: Option<f64>,
    pub rotation: u16,
    pub pending_notice: Option<String>,
    pub updated_at_utc: i64,
}

/// Кадр в долях повёрнутого фото; `rotation` — 0, 90, 180 или 270 по часовой.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AvatarCrop {
    pub cx: f64,
    pub cy: f64,
    pub size: f64,
    pub rotation: u16,
}

fn map_row(r: &Row<'_>) -> rusqlite::Result<AvatarRow> {
    Ok(AvatarRow {
        user_id: r.get(0)?,
        rev: r.get(1)?,
        file_key: r.get(2)?,
        crop_cx: r.get(3)?,
        crop_cy: r.get(4)?,
        crop_size: r.get(5)?,
        rotation: r.get(6)?,
        pending_notice: r.get(7)?,
        updated_at_utc: r.get(8)?,
    })
}

impl SqliteAvatarRepository {
    pub fn get_on(&self, conn: &Connection, user_id: i64) -> Result<Option<AvatarRow>, AppError> {
        conn.query_row(
            "SELECT user_id, rev, file_key, crop_cx, crop_cy, crop_size, rotation, \
             pending_notice, updated_at_utc FROM user_avatars WHERE user_id = ?1",
            params![user_id],
            map_row,
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Все строки `(user_id, rev, file_key)`, включая пользователей со стёртым фото.
    pub fn list_on(&self, conn: &Connection) -> Result<Vec<(i64, i64, Option<String>)>, AppError> {
        let mut st = conn
            .prepare("SELECT user_id, rev, file_key FROM user_avatars ORDER BY user_id")
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        Ok(rows)
    }

    /// Запоминает ключ стоящего фото перед тем, как его снимут.
    fn remember_erased_on(
        &self,
        conn: &Connection,
        user_id: i64,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "INSERT OR IGNORE INTO erased_avatar_keys (file_key, erased_at_utc) \
             SELECT file_key, ?2 FROM user_avatars \
             WHERE user_id = ?1 AND file_key IS NOT NULL",
            params![user_id, now],
        )
        .map(|_| ())
        .map_err(map_rusqlite)
    }

    /// Ставит фото и возвращает новый `rev`; прежний ключ попадает в стёртые, поэтому
    /// вызывать внутри транзакции. `notice` заменяет прежнее непоказанное
    /// уведомление; `None` его снимает.
    pub fn set_photo_on(
        &self,
        conn: &Connection,
        user_id: i64,
        file_key: &str,
        crop: &AvatarCrop,
        notice: Option<&str>,
        now: i64,
    ) -> Result<i64, AppError> {
        self.remember_erased_on(conn, user_id, now)?;
        conn.query_row(
            "INSERT INTO user_avatars (user_id, rev, file_key, crop_cx, crop_cy, crop_size, \
             rotation, pending_notice, updated_at_utc) \
             VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT(user_id) DO UPDATE SET rev = rev + 1, file_key = excluded.file_key, \
             crop_cx = excluded.crop_cx, crop_cy = excluded.crop_cy, \
             crop_size = excluded.crop_size, rotation = excluded.rotation, \
             pending_notice = excluded.pending_notice, updated_at_utc = excluded.updated_at_utc \
             RETURNING rev",
            params![
                user_id,
                file_key,
                crop.cx,
                crop.cy,
                crop.size,
                crop.rotation,
                notice,
                now
            ],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// Снимает фото и возвращает новый `rev`; строка остаётся.
    /// Транзакция и `notice` — как в `set_photo_on`.
    pub fn clear_photo_on(
        &self,
        conn: &Connection,
        user_id: i64,
        notice: Option<&str>,
        now: i64,
    ) -> Result<i64, AppError> {
        self.remember_erased_on(conn, user_id, now)?;
        conn.query_row(
            "INSERT INTO user_avatars (user_id, rev, pending_notice, updated_at_utc) \
             VALUES (?1, 1, ?2, ?3) \
             ON CONFLICT(user_id) DO UPDATE SET rev = rev + 1, file_key = NULL, \
             crop_cx = NULL, crop_cy = NULL, crop_size = NULL, rotation = 0, \
             pending_notice = excluded.pending_notice, updated_at_utc = excluded.updated_at_utc \
             RETURNING rev",
            params![user_id, notice, now],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// Читает и обнуляет уведомление; `rev` не меняется. Вызывать внутри
    /// транзакции писателя, иначе уведомление могут забрать дважды.
    pub fn take_notice_on(
        &self,
        conn: &Connection,
        user_id: i64,
    ) -> Result<Option<String>, AppError> {
        let notice: Option<String> = conn
            .query_row(
                "SELECT pending_notice FROM user_avatars WHERE user_id = ?1",
                params![user_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_rusqlite)?
            .flatten();
        if notice.is_some() {
            conn.execute(
                "UPDATE user_avatars SET pending_notice = NULL WHERE user_id = ?1",
                params![user_id],
            )
            .map_err(map_rusqlite)?;
        }
        Ok(notice)
    }

    /// Ключи всех стоящих фото; остальные файлы каталога — сироты.
    pub fn live_keys_on(&self, conn: &Connection) -> Result<HashSet<String>, AppError> {
        keys(
            conn,
            "SELECT file_key FROM user_avatars WHERE file_key IS NOT NULL",
        )
    }

    /// Ключи фото, которые стёрли в этой базе.
    pub fn erased_keys_on(&self, conn: &Connection) -> Result<HashSet<String>, AppError> {
        keys(conn, "SELECT file_key FROM erased_avatar_keys")
    }
}

fn keys(conn: &Connection, sql: &str) -> Result<HashSet<String>, AppError> {
    let mut st = conn.prepare(sql).map_err(map_rusqlite)?;
    let keys = st
        .query_map([], |r| r.get(0))
        .map_err(map_rusqlite)?
        .collect::<Result<HashSet<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(keys)
}
