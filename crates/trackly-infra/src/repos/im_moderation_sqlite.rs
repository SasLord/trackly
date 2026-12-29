//! Журнал модерации чата im_moderation_log (V072, Phase 52): только добавление и чтение.
//!
//! Нулевой по размеру репозиторий со встроенными функциями над `&Connection`
//! (`Transaction` разыменовывается). Тексты сообщений и имена файлов в журнал не
//! пишутся (D-08): `detail_json` — произвольный объект идентификаторов и кодов, сам
//! репозиторий в него ничего не добавляет. Запросов на изменение или удаление строк
//! журнала здесь нет, их отклоняют и триггеры БД.

use std::collections::HashMap;

use rusqlite::{params_from_iter, Connection};
use trackly_core::domain::im::ConversationKind;
use trackly_core::error::AppError;

use super::im_sqlite::conv_kind_at;
use super::request_chat;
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
        &[
            "author_assign",
            "room_archive",
            "room_unarchive",
            "room_open_to_all",
        ],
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
    /// Беседы, подошедшие под поиск по названию и участникам; `Some(пусто)` — ничего.
    pub conversation_ids: Option<Vec<i64>>,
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
        if let Some(ids) = &filter.conversation_ids {
            if ids.is_empty() {
                sql.push_str(" AND 0");
            } else {
                let ph = vec!["?"; ids.len()].join(",");
                sql.push_str(&format!(" AND conversation_id IN ({ph})"));
                args.extend(ids.iter().copied().map(Into::into));
            }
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

    /// Время записи журнала по id (для курсора страницы).
    pub fn at_of_on(&self, conn: &Connection, id: i64) -> Result<Option<i64>, AppError> {
        use rusqlite::OptionalExtension;
        conn.query_row(
            "SELECT at_utc FROM im_moderation_log WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Беседы, чьё название или ФИО участника содержит запрос (без учёта регистра и ё/е);
    /// у заявок - начало номера или ФИО участвующего (D-25).
    /// Тексты сообщений не участвуют. Потолок выборки — 5000 бесед.
    pub fn conversation_ids_matching_on(
        &self,
        conn: &Connection,
        query: &str,
    ) -> Result<Vec<i64>, AppError> {
        let mut like = String::from("%");
        for c in trackly_core::domain::im::fold_name(query).chars() {
            if matches!(c, '\\' | '%' | '_') {
                like.push('\\');
            }
            like.push(c);
        }
        like.push('%');
        let mut stmt = conn
            .prepare(&format!(
                "SELECT c.id FROM im_conversations c
                   LEFT JOIN requests r ON r.id = c.request_id
                  WHERE tr_fold(c.title) LIKE ?1 ESCAPE '\\'
                     OR EXISTS (SELECT 1 FROM im_members m JOIN users u ON u.id = m.user_id
                                 WHERE m.conversation_id = c.id
                                   AND tr_fold(u.full_name) LIKE ?1 ESCAPE '\\')
                     OR (r.id IS NOT NULL AND {})
                  LIMIT 5000",
                request_chat::mod_match_sql("?2", "?1")
            ))
            .map_err(map_rusqlite)?;
        let ids = stmt
            .query_map(
                rusqlite::params![like, request_chat::number_pattern(query)],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<i64>, _>>()
            .map_err(map_rusqlite)?;
        Ok(ids)
    }

    /// Названия бесед на момент чтения: комната — её название, диалог — «A — B» по
    /// участникам (по возрастанию id), заявка — «Заявка №N». Беседы, которых уже нет, в результате отсутствуют.
    pub fn conversation_titles_on(
        &self,
        conn: &Connection,
        ids: &[i64],
    ) -> Result<HashMap<i64, String>, AppError> {
        let mut out: HashMap<i64, String> = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let ph = vec!["?"; ids.len()].join(",");
        let mut stmt = conn
            .prepare(&format!(
                "SELECT id, kind, title, request_id FROM im_conversations WHERE id IN ({ph})"
            ))
            .map_err(map_rusqlite)?;
        let mut dialogs: Vec<i64> = Vec::new();
        let rows = stmt
            .query_map(params_from_iter(ids.iter()), |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    conv_kind_at(r, 1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        for (id, kind, title, request_id) in rows {
            match kind {
                ConversationKind::Dialog => dialogs.push(id),
                ConversationKind::Request => {
                    let title = request_id.map(|r| format!("Заявка №{r}"));
                    out.insert(id, title.unwrap_or_default());
                }
                ConversationKind::Room
                | ConversationKind::Announcement
                | ConversationKind::Everyone => {
                    out.insert(id, title.unwrap_or_default());
                }
            }
        }
        if !dialogs.is_empty() {
            let ph = vec!["?"; dialogs.len()].join(",");
            let mut stmt = conn
                .prepare(&format!(
                    "SELECT m.conversation_id, u.full_name
                       FROM im_members m LEFT JOIN users u ON u.id = m.user_id
                      WHERE m.conversation_id IN ({ph})
                      ORDER BY m.conversation_id, m.user_id"
                ))
                .map_err(map_rusqlite)?;
            let pairs = stmt
                .query_map(params_from_iter(dialogs.iter()), |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
                })
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            let mut names: HashMap<i64, Vec<String>> = HashMap::new();
            for (c, n) in pairs {
                names.entry(c).or_default().push(n.unwrap_or_default());
            }
            for id in dialogs {
                out.insert(id, names.remove(&id).unwrap_or_default().join(" — "));
            }
        }
        Ok(out)
    }

    /// Заявки бесед: `беседа -> (номер, удалена)`. Беседы других видов отсутствуют.
    pub fn request_refs_on(
        &self,
        conn: &Connection,
        ids: &[i64],
    ) -> Result<HashMap<i64, (i64, bool)>, AppError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let ph = vec!["?"; ids.len()].join(",");
        let mut stmt = conn
            .prepare(&format!(
                "SELECT c.id, r.id, r.deleted_at_utc IS NOT NULL
                   FROM im_conversations c JOIN requests r ON r.id = c.request_id
                  WHERE c.id IN ({ph})"
            ))
            .map_err(map_rusqlite)?;
        let rows = stmt
            .query_map(params_from_iter(ids.iter()), |r| {
                Ok((r.get(0)?, (r.get(1)?, r.get(2)?)))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<_, _>>().map_err(map_rusqlite)
    }

    /// ФИО пользователей на момент чтения.
    pub fn user_names_on(
        &self,
        conn: &Connection,
        ids: &[i64],
    ) -> Result<HashMap<i64, String>, AppError> {
        let mut out = HashMap::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let ph = vec!["?"; ids.len()].join(",");
        let mut stmt = conn
            .prepare(&format!(
                "SELECT id, full_name FROM users WHERE id IN ({ph})"
            ))
            .map_err(map_rusqlite)?;
        let rows = stmt
            .query_map(params_from_iter(ids.iter()), |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        out.extend(rows);
        Ok(out)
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
