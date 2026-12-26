-- V076: вид беседы 'everyone' и личное состояние новых пользователей
-- (Phase 55.1, ROOM-02, D-02, D-08, D-10).
--
-- SQLite не меняет CHECK на месте, поэтому im_conversations перестраивается по
-- рецепту V075. Внешних ключей на таблицу нет ни у кого: DROP не каскадирует.
-- PRAGMA foreign_keys не нужен (внутри refinery-транзакции он не действует).
--
-- Триггеры на users заводят строку im_members (курсор на конце беседы) для
-- каждого нового или заново активированного годного пользователя. Строка сама
-- доступа не даёт: доступ вычисляется по users.
--
-- ВНИМАНИЕ будущим миграциям:
--   - следующая перестройка im_conversations обязана сначала выполнить
--     DROP TRIGGER для обоих триггеров и создать их заново после RENAME;
--   - перестройка users МОЛЧА уничтожит оба триггера: создать их заново.

CREATE TABLE im_conversations_new (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  kind                TEXT    NOT NULL
                      CHECK (kind IN ('dialog', 'room', 'request', 'announcement', 'everyone')),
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
   archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc, request_id)
SELECT id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
       archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc, request_id
  FROM im_conversations
 ORDER BY id;

-- id удалённых бесед не переиспользуются: на них ссылаются строки по числу.
-- Схема main названа явно: V015 создаёт TEMP-таблицу с AUTOINCREMENT (см. V042).
DELETE FROM main.sqlite_sequence WHERE name = 'im_conversations_new';
INSERT INTO main.sqlite_sequence (name, seq)
  SELECT 'im_conversations_new', seq FROM main.sqlite_sequence
   WHERE name = 'im_conversations';

DROP TABLE im_conversations;
ALTER TABLE im_conversations_new RENAME TO im_conversations;

CREATE UNIQUE INDEX uq_im_conversations_request
  ON im_conversations (request_id) WHERE request_id IS NOT NULL;

-- Годный пользователь: активен, не удалён, не системный (D-03).
-- Порядок операторов важен: синтетическое продвижение пишется только тем
-- беседам, где строки ещё нет, поэтому оно идёт до вставки в im_members.
-- ON CONFLICT DO NOTHING сохраняет личное состояние разблокированного (D-10);
-- INSERT OR IGNORE не годится: конфликт-клауза внешнего оператора его перекрывает.
CREATE TRIGGER im_everyone_state_on_user_insert
AFTER INSERT ON users
WHEN NEW.is_active = 1 AND NEW.deleted_at_utc IS NULL AND NEW.is_system = 0
BEGIN
  INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic)
  SELECT c.id, NEW.id, c.last_seq, NULL, 1
    FROM im_conversations c
   WHERE c.kind = 'everyone' AND c.last_seq > 0
     AND NOT EXISTS (SELECT 1 FROM im_members m
                      WHERE m.conversation_id = c.id AND m.user_id = NEW.id);

  INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc,
                          visible_from_seq, last_read_seq)
  SELECT id, NEW.id, 'member', NEW.updated_at_utc, 0, last_seq
    FROM im_conversations
   WHERE kind = 'everyone'
  ON CONFLICT (conversation_id, user_id) DO NOTHING;
END;

CREATE TRIGGER im_everyone_state_on_user_update
AFTER UPDATE OF is_active, deleted_at_utc ON users
WHEN NEW.is_active = 1 AND NEW.deleted_at_utc IS NULL AND NEW.is_system = 0
BEGIN
  INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic)
  SELECT c.id, NEW.id, c.last_seq, NULL, 1
    FROM im_conversations c
   WHERE c.kind = 'everyone' AND c.last_seq > 0
     AND NOT EXISTS (SELECT 1 FROM im_members m
                      WHERE m.conversation_id = c.id AND m.user_id = NEW.id);

  INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc,
                          visible_from_seq, last_read_seq)
  SELECT id, NEW.id, 'member', NEW.updated_at_utc, 0, last_seq
    FROM im_conversations
   WHERE kind = 'everyone'
  ON CONFLICT (conversation_id, user_id) DO NOTHING;
END;

PRAGMA user_version = 76;
