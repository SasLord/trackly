-- V069: упоминания, непрочитанные реакции, метки «меня добавили» (Phase 51).
--
-- Только аддитивно (CREATE), без FK и без перестроек. Backfill не делается (D-30).
-- Метки времени - unix-секунды.

-- Упоминания. user_id = 0 означает «@все». rev - ревизия сообщения,
-- на которой упоминание появилось.
CREATE TABLE im_mentions (
  message_id       INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  seq              INTEGER NOT NULL,
  user_id          INTEGER NOT NULL,
  rev              INTEGER NOT NULL,
  created_at_utc   INTEGER NOT NULL,
  PRIMARY KEY (message_id, user_id)
);

CREATE INDEX idx_im_mentions_conv_seq ON im_mentions (conversation_id, seq);
CREATE INDEX idx_im_mentions_user ON im_mentions (user_id, conversation_id, seq);

-- Непрочитанные реакции на сообщения владельца; не зависят от notif_reactions (D-10, D-31).
CREATE TABLE im_reaction_unread (
  message_id       INTEGER NOT NULL,
  owner_user_id    INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  seq              INTEGER NOT NULL,
  reactor_user_id  INTEGER NOT NULL,
  emoji            TEXT    NOT NULL,
  created_at_utc   INTEGER NOT NULL,
  PRIMARY KEY (message_id, reactor_user_id, emoji)
);

CREATE INDEX idx_im_reaction_unread_owner
  ON im_reaction_unread (owner_user_id, conversation_id, seq);

-- Метка «меня добавили в комнату» (D-05).
CREATE TABLE im_added_notice (
  conversation_id   INTEGER NOT NULL,
  user_id           INTEGER NOT NULL,
  seq               INTEGER NOT NULL,
  added_by_user_id  INTEGER NOT NULL,
  created_at_utc    INTEGER NOT NULL,
  PRIMARY KEY (conversation_id, user_id, seq)
);

PRAGMA user_version = 69;
