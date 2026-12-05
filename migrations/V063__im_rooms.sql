-- V063: правила комнат мессенджера (Phase 47, CHT-03/04/06/12/13).
--
-- Только аддитивные изменения: ALTER ADD COLUMN, CREATE TABLE / INDEX /
-- VIRTUAL TABLE. Ни одного DROP и ни одной перестройки (урок V042:
-- PRAGMA foreign_keys = OFF внутри refinery-транзакции не действует).

-- D-05: состояние «в архиве» — колонка; запись в архивную комнату запрещает
-- вычислитель, а не отдельная таблица.
ALTER TABLE im_conversations ADD COLUMN archived_at_utc INTEGER NULL;

-- CHT-04, D-03: в комнате не более одного действующего Автора.
CREATE UNIQUE INDEX uq_im_members_one_creator
  ON im_members (conversation_id)
  WHERE role = 'creator' AND left_at_utc IS NULL;

-- D-16: закрепление личное; PK покрывает выборку по user_id.
CREATE TABLE im_pins (
  user_id          INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  pinned_at_utc    INTEGER NOT NULL,
  PRIMARY KEY (user_id, conversation_id)
);

-- D-13: снимки ревизий сообщения (а не надгробие).
CREATE TABLE im_message_revisions (
  message_id       INTEGER NOT NULL,
  rev              INTEGER NOT NULL,
  body_json        TEXT    NOT NULL,
  body_text        TEXT    NOT NULL,
  deleted          INTEGER NOT NULL DEFAULT 0,
  snapshot_at_utc  INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (message_id, rev)
);

-- Задел поиска (Фаза 50): rowid = im_messages.id; регистр и ё=е нормализуются
-- в Rust (norm_fts), SQLite lower() кириллицу не знает.
CREATE VIRTUAL TABLE im_messages_fts USING fts5(body_norm, tokenize='trigram');

INSERT INTO im_messages_fts(rowid, body_norm)
  SELECT id, replace(replace(body_text, 'ё', 'е'), 'Ё', 'Е')
  FROM im_messages WHERE kind IN ('text', 'user');

PRAGMA user_version = 63;
