-- V067: операции над сообщениями (Phase 50: реакции, прочтения по времени, закреп
-- сообщения, пересылка, время правки ревизий).
--
-- Только аддитивно (CREATE / ADD COLUMN), без FK и без перестроек таблиц.
-- Метки времени - unix-секунды.

-- Реакции (MOP-02/03). Лимит на пользователя - в домене (REACTIONS_PER_USER_MAX).
CREATE TABLE im_reactions (
  id              INTEGER PRIMARY KEY AUTOINCREMENT,
  message_id      INTEGER NOT NULL,
  user_id         INTEGER NOT NULL,
  emoji           TEXT    NOT NULL,
  rev             INTEGER NOT NULL,
  created_at_utc  INTEGER NOT NULL,
  UNIQUE (message_id, user_id, emoji)
);

CREATE INDEX idx_im_reactions_message ON im_reactions (message_id);

-- Продвижения курсора прочтения со временем (D-24).
-- at_utc NULL = время неизвестно (бэкфилл не выдумывает время, D-31).
CREATE TABLE im_read_advances (
  conversation_id  INTEGER NOT NULL,
  user_id          INTEGER NOT NULL,
  up_to_seq        INTEGER NOT NULL,
  at_utc           INTEGER NULL
);

CREATE INDEX idx_im_read_advances_lookup
  ON im_read_advances (conversation_id, user_id, up_to_seq);

INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
  SELECT conversation_id, user_id, last_read_seq, NULL
    FROM im_members
   WHERE last_read_seq > 0;

-- Закреплённое сообщение беседы: ровно одно (D-15).
ALTER TABLE im_conversations ADD COLUMN pinned_message_id INTEGER NULL;
ALTER TABLE im_conversations ADD COLUMN pinned_by_user_id INTEGER NULL;
ALTER TABLE im_conversations ADD COLUMN pinned_at_utc INTEGER NULL;

-- Исходный автор у копии при пересылке (D-20).
ALTER TABLE im_messages ADD COLUMN fwd_author_user_id INTEGER NULL;
ALTER TABLE im_messages ADD COLUMN fwd_author_name TEXT NULL;

-- Время правки на снимке ревизии: «изменено» берётся отсюда, не из rev > seq.
ALTER TABLE im_message_revisions ADD COLUMN edited_at_utc INTEGER NULL;

PRAGMA user_version = 67;
