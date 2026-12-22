-- V074: канал 'link' в журнале модерации (Phase 52, D-25).
-- SQLite не меняет CHECK на месте, поэтому im_moderation_log перестраивается.
-- Внешних ключей и дочерних таблиц у журнала нет: PRAGMA foreign_keys не нужен.
-- DROP TABLE триггеры удаления не запускает. Строки переносятся со своими id,
-- индексы и триггеры неизменяемости создаются заново (тексты как в V072).

CREATE TABLE im_moderation_log_v074 (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  at_utc          INTEGER NOT NULL,
  actor_user_id   INTEGER NULL,
  via             TEXT    NOT NULL CHECK (via IN ('browser', 'desktop', 'link')),
  action          TEXT    NOT NULL,
  conversation_id INTEGER NULL,
  mode_id         TEXT    NULL,
  detail_json     TEXT    NULL
);

INSERT INTO im_moderation_log_v074
  (id, at_utc, actor_user_id, via, action, conversation_id, mode_id, detail_json)
SELECT id, at_utc, actor_user_id, via, action, conversation_id, mode_id, detail_json
  FROM im_moderation_log
 ORDER BY id;

DROP TABLE im_moderation_log;
ALTER TABLE im_moderation_log_v074 RENAME TO im_moderation_log;

CREATE INDEX idx_im_moderation_log_at   ON im_moderation_log (at_utc DESC, id DESC);
CREATE INDEX idx_im_moderation_log_conv ON im_moderation_log (conversation_id, id DESC);
CREATE INDEX idx_im_moderation_log_mode ON im_moderation_log (mode_id);

CREATE TRIGGER im_moderation_log_no_update
BEFORE UPDATE ON im_moderation_log
BEGIN
  SELECT RAISE(ABORT, 'im_moderation_log is append-only');
END;

CREATE TRIGGER im_moderation_log_no_delete
BEFORE DELETE ON im_moderation_log
BEGIN
  SELECT RAISE(ABORT, 'im_moderation_log is append-only');
END;

PRAGMA user_version = 74;
