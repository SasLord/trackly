-- V072: журнал модерации чата (Phase 52, ADM-03..06).
-- Только добавление: ни одна существующая таблица не меняется.
-- Связей по внешним ключам нет (как в V058): запись журнала переживает
-- удаление пользователя и комнаты.
-- Журнал бессрочный и неизменяемый: триггеры ниже отклоняют любые правки и
-- удаления на уровне БД, в том числе из API.
-- Тексты сообщений и имена файлов сюда НЕ пишутся: колонок под них нет,
-- detail_json содержит только идентификаторы, времена и коды.
-- Допустимые значения action: mode_on, mode_off, conv_open, revisions_open,
-- file_download, deleted_show, message_delete, message_purge, author_assign,
-- room_archive, room_unarchive.

CREATE TABLE im_moderation_log (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  at_utc          INTEGER NOT NULL,
  actor_user_id   INTEGER NULL,
  via             TEXT    NOT NULL CHECK (via IN ('browser', 'desktop')),
  action          TEXT    NOT NULL,
  conversation_id INTEGER NULL,
  mode_id         TEXT    NULL,
  detail_json     TEXT    NULL
);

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

PRAGMA user_version = 72;
