-- V075: четыре вида бесед и личное состояние без членства (Phase 55, RCH-02, D-06).
--
-- SQLite не меняет CHECK на месте, поэтому im_conversations перестраивается.
-- Внешних ключей на таблицу нет ни у кого: DROP не каскадирует в дочерние строки.
-- PRAGMA foreign_keys не нужен (внутри refinery-транзакции он не действует).
-- Виды 'request' и 'announcement' только вводятся в схему: беседы заявок здесь
-- не создаются, переписка заявок не переносится (D-08).

CREATE TABLE im_conversations_new (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  kind                TEXT    NOT NULL CHECK (kind IN ('dialog', 'room', 'request', 'announcement')),
  title               TEXT    NULL,
  dialog_key          TEXT    NULL UNIQUE,
  created_by_user_id  INTEGER NOT NULL,
  created_at_utc      INTEGER NOT NULL,
  last_seq            INTEGER NOT NULL DEFAULT 0,
  archived_at_utc     INTEGER NULL,
  pinned_message_id   INTEGER NULL,
  pinned_by_user_id   INTEGER NULL,
  pinned_at_utc       INTEGER NULL,
  -- без внешнего ключа, как весь im_*: заявки удаляются мягко
  request_id          INTEGER NULL,
  CHECK ((kind = 'request') = (request_id IS NOT NULL))
);

INSERT INTO im_conversations_new
  (id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
   archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc)
SELECT id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
       archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc
  FROM im_conversations
 ORDER BY id;

-- id удалённых бесед не переиспользуются: на них ссылаются строки по числу.
-- Схема main названа явно: V015 создаёт TEMP-таблицу с AUTOINCREMENT, и на
-- соединении, прошедшем V015, голое sqlite_sequence означало бы temp (см. V042).
DELETE FROM main.sqlite_sequence WHERE name = 'im_conversations_new';
INSERT INTO main.sqlite_sequence (name, seq)
  SELECT 'im_conversations_new', seq FROM main.sqlite_sequence
   WHERE name = 'im_conversations';

DROP TABLE im_conversations;
ALTER TABLE im_conversations_new RENAME TO im_conversations;

CREATE UNIQUE INDEX uq_im_conversations_request
  ON im_conversations (request_id) WHERE request_id IS NOT NULL;

-- Личное состояние в беседе, где доступ не из im_members (вид 'request').
CREATE TABLE im_reader_state (
  conversation_id   INTEGER NOT NULL,
  user_id           INTEGER NOT NULL,
  last_read_seq     INTEGER NOT NULL DEFAULT 0,
  last_read_at_utc  INTEGER NULL,
  muted             INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (conversation_id, user_id)
);

PRAGMA user_version = 75;
