-- V066: часто используемые эмодзи по пользователю (Phase 49, D-18, RTE-07).
--
-- Только аддитивно, без FK (как im_pins/im_drafts). Метки времени - unix-секунды.

CREATE TABLE im_emoji_recent (
  user_id           INTEGER NOT NULL,
  emoji             TEXT    NOT NULL,
  uses              INTEGER NOT NULL DEFAULT 1,
  last_used_at_utc  INTEGER NOT NULL,
  PRIMARY KEY (user_id, emoji)
);

PRAGMA user_version = 66;
