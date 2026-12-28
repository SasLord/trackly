-- V080: чат заявок на модели im_* (Phase 56, RCH-03, RCH-05).
--
-- Только новые колонки, индекс и таблица: прежние строки не меняются.
-- Переписку из chat_* переносит Rust после миграций (одной транзакцией, с
-- проверкой «до и после»); признак - app_settings.request_chat_im_migrated.
-- im_conversations не перестраивается: на неё завязаны триггеры users (см. V076).

-- «из заявки №N»: заявка, из которой сообщение пришло при объединении.
ALTER TABLE im_messages ADD COLUMN moved_from_request_id INTEGER NULL;

-- chat_messages.id перенесённого сообщения. Индекс не UNIQUE: сообщение, где
-- файлов больше 10, переносится несколькими частями с одним legacy_chat_id.
ALTER TABLE im_messages ADD COLUMN legacy_chat_id INTEGER NULL;
CREATE INDEX idx_im_messages_legacy
  ON im_messages (legacy_chat_id) WHERE legacy_chat_id IS NOT NULL;

-- Курсор прочитанных событий заявки (audit_log.id).
-- NULL = водяной знак app_settings.chat_unread_baseline_audit_id.
ALTER TABLE im_reader_state ADD COLUMN last_audit_id INTEGER NULL;

-- Прочитано выше курсора last_read_seq: после объединения заявок прочитанные
-- сообщения не образуют сплошного начала ленты. at_utc NULL - время неизвестно.
CREATE TABLE im_message_reads (
  message_id INTEGER NOT NULL,
  user_id    INTEGER NOT NULL,
  at_utc     INTEGER NULL,
  PRIMARY KEY (message_id, user_id)
) WITHOUT ROWID;

PRAGMA user_version = 80;
