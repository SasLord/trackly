//! SQLite adapter for the `audit_log` table.
//!
//! Thin repository with insert + JSON1-based selection. Used by:
//!   - `ActService::create` / `do_return` to record device mutations
//!     (`payload_json = {act_id, kind}`) and the act-level create event.
//!   - Future undo path (plan 03): `select_device_mutations_for_act`
//!     reads `before_json` rows to restore device snapshots.
//!
//! NB: V008 declares `audit_log` as a hard-delete table (no `deleted_at_utc`
//! / no `version`). Retention is owned by Phase 7 scheduled tasks.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use trackly_core::error::AppError;

use super::request_chat::migrated_at_on;
use crate::error_conversions::map_rusqlite;

/// SQLite-backed audit_log repository adapter (zero-sized).
#[derive(Debug, Default, Clone)]
pub struct SqliteAuditLogRepository;

/// A single audit_log entry, ready to be inserted.
///
/// `'a` ties the `action` borrow to the caller's frame; strings carried
/// inside (`before_json`, `after_json`, `payload_json`) are owned because
/// they typically come from `serde_json::to_string(...)`.
#[derive(Debug, Clone)]
pub struct AuditEntry<'a> {
    pub entity_type: &'static str,
    pub entity_id: i64,
    pub action: &'a str,
    pub user_id: Option<i64>,
    pub before_json: Option<String>,
    pub after_json: Option<String>,
    pub payload_json: Option<String>,
    pub created_at_utc: i64,
}

impl SqliteAuditLogRepository {
    /// Insert a single audit_log row inside an open transaction.
    pub fn insert(&self, tx: &Transaction<'_>, e: AuditEntry<'_>) -> Result<(), AppError> {
        tx.execute(
            "INSERT INTO audit_log \
             (entity_type, entity_id, action, user_id, before_json, after_json, payload_json, created_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                e.entity_type,
                e.entity_id,
                e.action,
                e.user_id,
                e.before_json,
                e.after_json,
                e.payload_json,
                e.created_at_utc,
            ],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// SELECT device-mutation rows linked to a given act via
    /// `json_extract(payload_json, '$.act_id') = act_id`.
    ///
    /// Returns pairs `(device_id, before_json)` in chronological insert
    /// order. Used by the undo path (delete handover → restore each
    /// device from its snapshot) — plan 03 will consume this.
    pub fn select_device_mutations_for_act(
        &self,
        tx: &Transaction<'_>,
        act_id: i64,
    ) -> Result<Vec<(i64, String)>, AppError> {
        let mut stmt = tx
            .prepare(
                "SELECT entity_id, before_json FROM audit_log \
                 WHERE entity_type = 'device' \
                   AND json_extract(payload_json, '$.act_id') = ?1 \
                   AND before_json IS NOT NULL \
                 ORDER BY created_at_utc ASC, id ASC",
            )
            .map_err(map_rusqlite)?;
        let rows = stmt
            .query_map(params![act_id], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(map_rusqlite)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(map_rusqlite)?);
        }
        Ok(out)
    }

    /// SELECT the single most-recent device-mutation snapshot linked to a
    /// given act, for one specific device (Phase 19, ACT-02).
    ///
    /// Unlike `select_device_mutations_for_act` (which returns ALL rows in
    /// chronological ASC order for full-act LIFO undo), this returns just the
    /// single row immediately preceding the most recent edit — `ORDER BY
    /// created_at_utc DESC, id DESC LIMIT 1` (Pitfall 2: taking the FIRST
    /// (ASC) row instead would restore to the ORIGINAL creation-time
    /// snapshot rather than the state right before the most recent edit).
    ///
    /// Callers: `ActService::update`'s handover-edit removed-device restore,
    /// and `ActService::update_return`'s un-return restore (Phase 22).
    ///
    /// CR-02 (Phase 22 gap-closure): excludes rows tagged `action =
    /// 'custom:return_item_edit'` — those rows are written by
    /// `update_return`'s retained-edit loop and capture an intermediate
    /// within-act mutation snapshot, not the act's own original device
    /// mutation. A caller restoring a device's pre-mutation state (un-return,
    /// handover-edit-removal) must never pick up that intermediate snapshot
    /// instead of the act's true original mutation. This exclusion is inert
    /// for the handover-edit caller, which never writes rows with that
    /// action tag.
    pub fn select_latest_device_mutation(
        &self,
        tx: &Transaction<'_>,
        act_id: i64,
        device_id: i64,
    ) -> Result<Option<String>, AppError> {
        tx.query_row(
            "SELECT before_json FROM audit_log \
             WHERE entity_type = 'device' \
               AND entity_id = ?2 \
               AND json_extract(payload_json, '$.act_id') = ?1 \
               AND before_json IS NOT NULL \
               AND action != 'custom:return_item_edit' \
             ORDER BY created_at_utc DESC, id DESC LIMIT 1",
            params![act_id, device_id],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// SELECT the single most-recent device-mutation `(before_json,
    /// after_json)` pair linked to a given act, for one specific device
    /// (Phase 22, ACT-03 — D-11 safety check).
    ///
    /// Sibling of `select_latest_device_mutation`, same `ORDER BY
    /// created_at_utc DESC, id DESC LIMIT 1` predicate, but returns both
    /// columns in one query round-trip: `before_json` is the un-return
    /// restore basis, `after_json` is the D-11 drift-comparison basis
    /// ("what this act's own most-recent mutation set the device to").
    pub fn select_latest_device_mutation_pair(
        &self,
        tx: &Transaction<'_>,
        act_id: i64,
        device_id: i64,
    ) -> Result<Option<(String, String)>, AppError> {
        tx.query_row(
            "SELECT before_json, after_json FROM audit_log \
             WHERE entity_type = 'device' \
               AND entity_id = ?2 \
               AND json_extract(payload_json, '$.act_id') = ?1 \
               AND before_json IS NOT NULL \
             ORDER BY created_at_utc DESC, id DESC LIMIT 1",
            params![act_id, device_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Отвязать от акта строки аудита одного устройства с заданным `action` (Phase 41.2).
    ///
    /// Нужна, когда правка акта сняла группу с акта: следы `custom:group_moved_by_act`
    /// по деталям этой группы несут снимок «до» и `act_id`, и позднее удаление акта
    /// восстановило бы из него устаревшее состояние деталей поверх их более поздних правок.
    /// Строка остаётся в журнале как история: `action` получает суффикс `_reverted`, из
    /// `payload_json` убирается `act_id`, добавляется `reverted_act_id`. Чтения по акту
    /// (`select_device_mutations_for_act`, `select_latest_device_mutation`) её больше не видят.
    /// Возвращает число отвязанных строк. Кроме неё `audit_log` правит
    /// только [`Self::mark_message_file_on`] и [`Self::erase_message_file_names_on`].
    pub fn detach_act_link_in_tx(
        &self,
        tx: &Transaction<'_>,
        act_id: i64,
        action: &str,
        device_id: i64,
    ) -> Result<usize, AppError> {
        tx.execute(
            "UPDATE audit_log \
             SET action = action || '_reverted', \
                 payload_json = json_set(json_remove(payload_json, '$.act_id'), \
                                         '$.reverted_act_id', ?1) \
             WHERE entity_type = 'device' \
               AND entity_id = ?2 \
               AND action = ?3 \
               AND json_extract(payload_json, '$.act_id') = ?1",
            params![act_id, device_id, action],
        )
        .map_err(map_rusqlite)
    }

    /// «Приложен файл» в истории заявки для файла, отправленного в её чате (Phase 56).
    ///
    /// Беседа другого вида - ничего не пишется: у неё нет истории. `message_id` в записи
    /// убирает её из ленты и счётчика чата: файл виден в самом сообщении. Звать в той же
    /// транзакции, что привязывает файл к сообщению.
    pub fn message_file_added_on(
        &self,
        conn: &Connection,
        attachment_id: i64,
        conversation_id: i64,
        message_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<usize, AppError> {
        conn.execute(
            "INSERT INTO audit_log \
             (entity_type, entity_id, action, user_id, payload_json, created_at_utc) \
             SELECT 'request', c.request_id, 'custom:attachment_added', ?4, \
                    json_object('attachment_id', a.id, 'name', a.original_name, \
                                'message_id', ?3), ?5 \
               FROM im_conversations c JOIN attachments a ON a.id = ?1 \
              WHERE c.id = ?2 AND c.request_id IS NOT NULL",
            params![attachment_id, conversation_id, message_id, user_id, now],
        )
        .map_err(map_rusqlite)
    }

    /// «Удалён файл» в истории заявки `request_id` для файла, убранного правкой сообщения
    /// (quick 261230-e56). `message_id` убирает запись из ленты и счётчика чата, как и в
    /// [`Self::message_file_added_on`]. Звать в транзакции правки.
    pub fn message_file_removed_on(
        &self,
        conn: &Connection,
        attachment_id: i64,
        request_id: i64,
        message_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<usize, AppError> {
        conn.execute(
            "INSERT INTO audit_log \
             (entity_type, entity_id, action, user_id, payload_json, created_at_utc) \
             SELECT 'request', ?2, 'custom:attachment_deleted', ?4, \
                    json_object('attachment_id', a.id, 'name', a.original_name, \
                                'message_id', ?3), ?5 \
               FROM attachments a WHERE a.id = ?1",
            params![attachment_id, request_id, message_id, user_id, now],
        )
        .map_err(map_rusqlite)
    }

    /// Дописать `message_id` в старые записи о файле сообщения заявки (Phase 56).
    ///
    /// До Фазы 56 удаление и восстановление такого файла писались без `message_id`, и лента
    /// событий узнаёт их по строке `attachments`. Звать в транзакции, которая эту строку
    /// удаляет: иначе событие всплыло бы в ленте и в счётчике непрочитанного. Кто, что и
    /// когда сделал, не меняется. Заявка не сверяется: после объединения запись остаётся у
    /// поглощённой, а id вложения не повторяется.
    pub fn mark_message_file_on(
        &self,
        conn: &Connection,
        attachment_id: i64,
        message_id: i64,
    ) -> Result<usize, AppError> {
        conn.execute(
            "UPDATE audit_log SET payload_json = json_set(payload_json, '$.message_id', ?2) \
             WHERE entity_type = 'request' AND action LIKE 'custom:attachment_%' \
               AND CASE WHEN json_valid(payload_json) \
                        THEN json_extract(payload_json, '$.attachment_id') = ?1 \
                             AND json_extract(payload_json, '$.message_id') IS NULL \
                        ELSE 0 END",
            params![attachment_id, message_id],
        )
        .map_err(map_rusqlite)
    }

    /// Стереть имена файлов сообщения `mid` из «Истории» всех заявок, где о них есть записи
    /// (quick 261230-r56, «Удалить навсегда»). Возвращает эти заявки.
    ///
    /// Звать, когда строки `attachments` сообщения уже удалены. `file_ids` - их номера.
    /// Остальное находит журнал: копии и оригиналы файла у объединённых заявок связаны через
    /// `source_attachment_id`, файлы, стёртые из «Вложений» раньше, - через `message_id`.
    /// Файл, у которого есть строка `attachments`, жив: его имя не трогается. Совпадение имени
    /// или содержимого связью не считается. Кто, что и когда сделал, не меняется.
    pub fn erase_message_file_names_on(
        &self,
        conn: &Connection,
        mid: i64,
        file_ids: &[i64],
    ) -> Result<BTreeSet<i64>, AppError> {
        let legacy: Option<i64> = conn
            .query_row(
                "SELECT legacy_chat_id FROM im_messages WHERE id = ?1",
                [mid],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
        // До переноса в `message_id` писали номер из `chat_messages`, после - из `im_messages`;
        // номера пересекаются, различает их только время переноса.
        let moved_at = migrated_at_on(conn)?.unwrap_or(i64::MIN);
        let rows: Vec<FileAudit> = {
            let mut st = conn
                .prepare_cached(
                    "SELECT id, entity_id, created_at_utc, \
                            CAST(json_extract(payload_json, '$.attachment_id') AS INTEGER), \
                            CAST(json_extract(payload_json, '$.source_attachment_id') AS INTEGER), \
                            CAST(json_extract(payload_json, '$.message_id') AS INTEGER) \
                       FROM audit_log \
                      WHERE entity_type = 'request' AND action LIKE 'custom:attachment_%' \
                        AND CASE WHEN json_valid(payload_json) \
                                 THEN json_extract(payload_json, '$.attachment_id') END \
                            IS NOT NULL",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([], |r| {
                    let created_at_utc: i64 = r.get(2)?;
                    let number: Option<i64> = r.get(5)?;
                    Ok(FileAudit {
                        id: r.get(0)?,
                        request_id: r.get(1)?,
                        file: r.get(3)?,
                        source: r.get(4)?,
                        message: number.map(|n| {
                            if created_at_utc < moved_at {
                                MessageNo::Legacy(n)
                            } else {
                                MessageNo::Current(n)
                            }
                        }),
                    })
                })
                .map_err(map_rusqlite)?;
            rows.collect::<Result<_, _>>().map_err(map_rusqlite)?
        };
        let mut links: HashMap<i64, Vec<i64>> = HashMap::new();
        for r in &rows {
            if let Some(source) = r.source {
                links.entry(r.file).or_default().push(source);
                links.entry(source).or_default().push(r.file);
            }
        }
        // Файл и все его копии по цепочке объединений.
        let family = |seed: i64| {
            let mut seen = HashSet::from([seed]);
            let mut queue = vec![seed];
            while let Some(id) = queue.pop() {
                for next in links.get(&id).into_iter().flatten() {
                    if seen.insert(*next) {
                        queue.push(*next);
                    }
                }
            }
            seen
        };
        let mut files: HashSet<i64> = file_ids.iter().flat_map(|id| family(*id)).collect();
        for r in &rows {
            let ours = match r.message {
                Some(MessageNo::Current(n)) => n == mid,
                Some(MessageNo::Legacy(n)) => legacy == Some(n),
                None => false,
            };
            if !ours || files.contains(&r.file) {
                continue;
            }
            // Старое сообщение могло разделиться на несколько новых: файл другой части не наш.
            let family = family(r.file);
            let of_other = rows.iter().any(|o| {
                family.contains(&o.file)
                    && matches!(o.message, Some(MessageNo::Current(n)) if n != mid)
            });
            if of_other || any_in_message_on(conn, &family)? {
                continue;
            }
            files.extend(family);
        }
        let mut requests = BTreeSet::new();
        for r in rows.iter().filter(|r| files.contains(&r.file)) {
            let changed = conn
                .execute(
                    "UPDATE audit_log SET payload_json = json_remove(payload_json, '$.name') \
                      WHERE id = ?1 AND json_extract(payload_json, '$.name') IS NOT NULL \
                        AND NOT EXISTS (SELECT 1 FROM attachments WHERE id = ?2)",
                    params![r.id, r.file],
                )
                .map_err(map_rusqlite)?;
            if changed > 0 {
                requests.insert(r.request_id);
            }
        }
        Ok(requests)
    }
}

/// Номер сообщения в записи о файле: из `chat_messages` или из `im_messages`.
enum MessageNo {
    Legacy(i64),
    Current(i64),
}

/// Запись «Истории» заявки о файле.
struct FileAudit {
    id: i64,
    request_id: i64,
    file: i64,
    source: Option<i64>,
    message: Option<MessageNo>,
}

/// Есть ли среди файлов приложенный к сообщению сейчас.
fn any_in_message_on(conn: &Connection, ids: &HashSet<i64>) -> Result<bool, AppError> {
    let mut st = conn
        .prepare_cached("SELECT 1 FROM attachments WHERE id = ?1 AND parent_kind = 'im_message'")
        .map_err(map_rusqlite)?;
    for id in ids {
        if st.exists([id]).map_err(map_rusqlite)? {
            return Ok(true);
        }
    }
    Ok(false)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::migrations;
    use crate::db::pragmas::apply_writer_pragmas;
    use rusqlite::Connection;
    use tempfile::TempDir;

    fn fresh_conn() -> (Connection, TempDir) {
        let dir = TempDir::new().expect("tempdir");
        let path = dir.path().join("audit-test.db");
        let mut conn = Connection::open(&path).expect("open");
        apply_writer_pragmas(&conn).expect("pragmas");
        migrations::run(&mut conn).expect("migrations");
        (conn, dir)
    }

    #[test]
    fn round_trip_insert_and_select_by_act_id() {
        let (mut conn, _g) = fresh_conn();
        let repo = SqliteAuditLogRepository;

        let tx = conn.transaction().expect("tx");
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "update",
                user_id: None,
                before_json: Some("{\"name\":\"A\"}".into()),
                after_json: Some("{\"name\":\"B\"}".into()),
                payload_json: Some("{\"act_id\":42,\"kind\":\"handover\"}".into()),
                created_at_utc: 1_700_000_000,
            },
        )
        .expect("insert device");

        // Unrelated row: different act_id, should NOT be returned.
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 9,
                action: "update",
                user_id: None,
                before_json: Some("{\"name\":\"X\"}".into()),
                after_json: Some("{\"name\":\"Y\"}".into()),
                payload_json: Some("{\"act_id\":99,\"kind\":\"handover\"}".into()),
                created_at_utc: 1_700_000_001,
            },
        )
        .expect("insert unrelated");

        let rows = repo
            .select_device_mutations_for_act(&tx, 42)
            .expect("select");
        assert_eq!(rows.len(), 1, "exactly one row for act_id=42");
        assert_eq!(rows[0].0, 7);
        assert!(rows[0].1.contains("\"name\":\"A\""));

        tx.commit().expect("commit");
    }

    #[test]
    fn select_latest_device_mutation_pair_returns_newest_row_for_act() {
        let (mut conn, _g) = fresh_conn();
        let repo = SqliteAuditLogRepository;

        let tx = conn.transaction().expect("tx");

        // Two rows for the SAME device_id under two DIFFERENT act_ids.
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "update",
                user_id: None,
                before_json: Some("{\"status_id\":1}".into()),
                after_json: Some("{\"status_id\":2}".into()),
                payload_json: Some("{\"act_id\":42,\"kind\":\"handover\"}".into()),
                created_at_utc: 1_700_000_000,
            },
        )
        .expect("insert act 42 row");

        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "update",
                user_id: None,
                before_json: Some("{\"status_id\":2}".into()),
                after_json: Some("{\"status_id\":3}".into()),
                payload_json: Some("{\"act_id\":50,\"kind\":\"return\"}".into()),
                created_at_utc: 1_700_000_001,
            },
        )
        .expect("insert act 50 row (older, for act 50)");

        // Newer THIRD row for the same device_id AND the same act_id as the
        // first row (act 42) — must be the one returned for act_id=42.
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "custom:update_remove",
                user_id: None,
                before_json: Some("{\"status_id\":2}".into()),
                after_json: Some("{\"status_id\":4}".into()),
                payload_json: Some("{\"act_id\":42,\"kind\":\"return\"}".into()),
                created_at_utc: 1_700_000_002,
            },
        )
        .expect("insert newest act 42 row");

        let pair = repo
            .select_latest_device_mutation_pair(&tx, 42, 7)
            .expect("select")
            .expect("row exists");
        assert_eq!(
            pair.0, "{\"status_id\":2}",
            "before_json of newest act-42 row"
        );
        assert_eq!(
            pair.1, "{\"status_id\":4}",
            "after_json of newest act-42 row"
        );

        tx.commit().expect("commit");
    }

    #[test]
    fn select_latest_device_mutation_pair_returns_none_when_no_match() {
        let (mut conn, _g) = fresh_conn();
        let repo = SqliteAuditLogRepository;

        let tx = conn.transaction().expect("tx");
        let pair = repo
            .select_latest_device_mutation_pair(&tx, 999, 999)
            .expect("select");
        assert!(pair.is_none(), "no matching audit rows → Ok(None)");
        tx.commit().expect("commit");
    }

    #[test]
    fn select_latest_device_mutation_excludes_return_item_edit_action() {
        let (mut conn, _g) = fresh_conn();
        let repo = SqliteAuditLogRepository;

        let tx = conn.transaction().expect("tx");

        // Older row: the return's own original device mutation.
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "update",
                user_id: None,
                before_json: Some("{\"status_id\":2}".into()),
                after_json: Some("{\"status_id\":1}".into()),
                payload_json: Some("{\"act_id\":42,\"kind\":\"return\"}".into()),
                created_at_utc: 1_700_000_000,
            },
        )
        .expect("insert older 'update' row");

        // Newer row: a within-return retained-edit mutation — must be
        // EXCLUDED from select_latest_device_mutation's restore lookup
        // (CR-02).
        repo.insert(
            &tx,
            AuditEntry {
                entity_type: "device",
                entity_id: 7,
                action: "custom:return_item_edit",
                user_id: None,
                before_json: Some("{\"status_id\":3}".into()),
                after_json: Some("{\"status_id\":1}".into()),
                payload_json: Some("{\"act_id\":42,\"kind\":\"return\"}".into()),
                created_at_utc: 1_700_000_001,
            },
        )
        .expect("insert newer 'custom:return_item_edit' row");

        let before_json = repo
            .select_latest_device_mutation(&tx, 42, 7)
            .expect("select")
            .expect("row exists");
        assert_eq!(
            before_json, "{\"status_id\":2}",
            "must skip the newer excluded-action row and return the older 'update' row"
        );

        tx.commit().expect("commit");
    }

    #[test]
    fn detach_act_link_hides_only_the_matching_rows_from_act_reads() {
        let (mut conn, _g) = fresh_conn();
        let repo = SqliteAuditLogRepository;
        let tx = conn.transaction().expect("tx");
        let put = |device: i64, action: &str, act: i64, before: &str| {
            repo.insert(
                &tx,
                AuditEntry {
                    entity_type: "device",
                    entity_id: device,
                    action,
                    user_id: None,
                    before_json: Some(before.into()),
                    after_json: None,
                    payload_json: Some(format!("{{\"act_id\":{act}}}")),
                    created_at_utc: 1_700_000_000,
                },
            )
            .expect("insert");
        };
        // Целевая строка, соседняя строка того же устройства с другим action,
        // строка другого акта и строка другого устройства.
        put(7, "custom:group_moved_by_act", 42, "{\"place_id\":1}");
        put(7, "update", 42, "{\"place_id\":2}");
        put(7, "custom:group_moved_by_act", 43, "{\"place_id\":3}");
        put(8, "custom:group_moved_by_act", 42, "{\"place_id\":4}");

        let before = repo
            .select_device_mutations_for_act(&tx, 42)
            .expect("select before");
        assert_eq!(before.len(), 3, "до отвязки акт видит три строки");

        let n = repo
            .detach_act_link_in_tx(&tx, 42, "custom:group_moved_by_act", 7)
            .expect("detach");
        assert_eq!(n, 1, "отвязана ровно одна строка");

        let after = repo
            .select_device_mutations_for_act(&tx, 42)
            .expect("select after");
        assert_eq!(
            after.len(),
            2,
            "осталось: другой action и другое устройство"
        );
        assert!(after
            .iter()
            .any(|(d, b)| *d == 7 && b.contains("\"place_id\":2")));
        assert!(after.iter().any(|(d, _)| *d == 8));
        assert_eq!(
            repo.select_device_mutations_for_act(&tx, 43)
                .expect("select other act")
                .len(),
            1,
            "строка другого акта не тронута"
        );
        let (action, payload): (String, String) = tx
            .query_row(
                "SELECT action, payload_json FROM audit_log \
                 WHERE entity_id = 7 AND action LIKE '%_reverted'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .expect("reverted row stays as history");
        assert_eq!(action, "custom:group_moved_by_act_reverted");
        assert!(payload.contains("\"reverted_act_id\":42"));
        assert!(!payload.contains("\"act_id\":42"));
        // Повторный вызов ничего не находит.
        assert_eq!(
            repo.detach_act_link_in_tx(&tx, 42, "custom:group_moved_by_act", 7)
                .expect("detach again"),
            0
        );
    }
}
