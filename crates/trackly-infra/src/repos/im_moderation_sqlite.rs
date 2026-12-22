//! Журнал модерации чата im_moderation_log (V072, Phase 52): только добавление и чтение.
//!
//! Нулевой по размеру репозиторий со встроенными функциями над `&Connection`
//! (`Transaction` разыменовывается). Тексты сообщений и имена файлов в журнал не
//! пишутся (D-08): `detail_json` — произвольный объект идентификаторов и кодов, сам
//! репозиторий в него ничего не добавляет. Запросов на изменение или удаление строк
//! журнала здесь нет, их отклоняют и триггеры БД.

use rusqlite::{params_from_iter, Connection};
use trackly_core::error::AppError;

use crate::error_conversions::map_rusqlite;

/// Действия журнала.
pub const ACTION_MODE_ON: &str = "mode_on";
pub const ACTION_MODE_OFF: &str = "mode_off";

/// Группы действий для фильтра журнала: (имя группы, действия).
pub const ACTION_GROUPS: &[(&str, &[&str])] = &[
    ("mode", &["mode_on", "mode_off"]),
    (
        "views",
        &[
            "conv_open",
            "revisions_open",
            "file_download",
            "deleted_show",
        ],
    ),
    ("deletions", &["message_delete", "message_purge"]),
    (
        "rooms",
        &["author_assign", "room_archive", "room_unarchive"],
    ),
];

/// Действия группы или `None` для неизвестного имени.
pub fn actions_of_group(group: &str) -> Option<&'static [&'static str]> {
    ACTION_GROUPS
        .iter()
        .find(|(g, _)| *g == group)
        .map(|(_, a)| *a)
}

/// Максимальный размер страницы журнала.
pub const MOD_LOG_MAX_LIMIT: i64 = 200;

/// SQLite-backed moderation log repository (zero-sized).
#[derive(Debug, Default, Clone)]
pub struct SqliteImModerationRepository;

/// Новая запись журнала.
#[derive(Debug, Clone, PartialEq)]
pub struct NewModLogEntry {
    pub at_utc: i64,
    pub actor_user_id: Option<i64>,
    /// `browser` или `desktop`.
    pub via: String,
    pub action: String,
    pub conversation_id: Option<i64>,
    pub mode_id: Option<String>,
    /// Объект с идентификаторами и кодами; текстов сообщений и имён файлов нет.
    pub detail_json: Option<serde_json::Value>,
}

/// Строка журнала.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModLogRow {
    pub id: i64,
    pub at_utc: i64,
    pub actor_user_id: Option<i64>,
    pub via: String,
    pub action: String,
    pub conversation_id: Option<i64>,
    pub mode_id: Option<String>,
    pub detail_json: Option<String>,
}

/// Фильтр журнала.
#[derive(Debug, Clone, Default)]
pub struct ModLogFilter {
    /// Пусто — все действия.
    pub actions: Vec<String>,
    pub actor_user_id: Option<i64>,
    pub conversation_id: Option<i64>,
}

/// Включение режима без выключения.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnpairedMode {
    pub mode_id: String,
    pub actor_user_id: Option<i64>,
    pub via: String,
    /// Время последней известной записи этого режима.
    pub last_at_utc: i64,
}

impl SqliteImModerationRepository {
    /// Добавляет запись и возвращает её id.
    pub fn insert_on(&self, conn: &Connection, e: &NewModLogEntry) -> Result<i64, AppError> {
        if let Some(d) = &e.detail_json {
            if !d.is_object() {
                return Err(AppError::Internal {
                    source_chain: "im_moderation_log: detail_json должен быть объектом".to_string(),
                });
            }
        }
        let detail = e.detail_json.as_ref().map(|d| d.to_string());
        conn.execute(
            "INSERT INTO im_moderation_log
               (at_utc, actor_user_id, via, action, conversation_id, mode_id, detail_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                e.at_utc,
                e.actor_user_id,
                e.via,
                e.action,
                e.conversation_id,
                e.mode_id,
                detail
            ],
        )
        .map_err(map_rusqlite)?;
        Ok(conn.last_insert_rowid())
    }

    /// Страница журнала: новые сверху; курсор `(at_utc, id)` — строки строго старше него.
    pub fn list_on(
        &self,
        conn: &Connection,
        filter: &ModLogFilter,
        cursor: Option<(i64, i64)>,
        limit: i64,
    ) -> Result<Vec<ModLogRow>, AppError> {
        let limit = limit.clamp(1, MOD_LOG_MAX_LIMIT);
        let mut sql = String::from(
            "SELECT id, at_utc, actor_user_id, via, action, conversation_id, mode_id, detail_json
               FROM im_moderation_log WHERE 1 = 1",
        );
        let mut args: Vec<rusqlite::types::Value> = Vec::new();
        if !filter.actions.is_empty() {
            let ph = vec!["?"; filter.actions.len()].join(",");
            sql.push_str(&format!(" AND action IN ({ph})"));
            args.extend(filter.actions.iter().cloned().map(Into::into));
        }
        if let Some(a) = filter.actor_user_id {
            sql.push_str(" AND actor_user_id = ?");
            args.push(a.into());
        }
        if let Some(c) = filter.conversation_id {
            sql.push_str(" AND conversation_id = ?");
            args.push(c.into());
        }
        if let Some((at, id)) = cursor {
            sql.push_str(" AND (at_utc < ? OR (at_utc = ? AND id < ?))");
            args.push(at.into());
            args.push(at.into());
            args.push(id.into());
        }
        sql.push_str(" ORDER BY at_utc DESC, id DESC LIMIT ?");
        args.push(limit.into());
        let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
        let rows = stmt
            .query_map(params_from_iter(args.iter()), |r| {
                Ok(ModLogRow {
                    id: r.get(0)?,
                    at_utc: r.get(1)?,
                    actor_user_id: r.get(2)?,
                    via: r.get(3)?,
                    action: r.get(4)?,
                    conversation_id: r.get(5)?,
                    mode_id: r.get(6)?,
                    detail_json: r.get(7)?,
                })
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        Ok(rows)
    }

    /// Режимы с `mode_on`, но без `mode_off` (парность журнала, D-06).
    pub fn unpaired_modes_on(&self, conn: &Connection) -> Result<Vec<UnpairedMode>, AppError> {
        let mut stmt = conn
            .prepare(
                "SELECT m.mode_id, m.actor_user_id, m.via,
                        (SELECT MAX(l.at_utc) FROM im_moderation_log l WHERE l.mode_id = m.mode_id)
                   FROM im_moderation_log m
                  WHERE m.action = 'mode_on' AND m.mode_id IS NOT NULL
                    AND NOT EXISTS (SELECT 1 FROM im_moderation_log o
                                     WHERE o.mode_id = m.mode_id AND o.action = 'mode_off')
                  ORDER BY m.id",
            )
            .map_err(map_rusqlite)?;
        let rows = stmt
            .query_map([], |r| {
                Ok(UnpairedMode {
                    mode_id: r.get(0)?,
                    actor_user_id: r.get(1)?,
                    via: r.get(2)?,
                    last_at_utc: r.get(3)?,
                })
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        Ok(rows)
    }
}
