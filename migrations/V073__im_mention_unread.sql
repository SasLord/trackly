-- V073: непрочитанные упоминания, добавленные правкой (R-WR-04, Phase 52),
-- и признак синтетического продвижения курсора (S-WR-02).
--
-- Только аддитивно (CREATE, ADD COLUMN), без FK и без перестроек.
-- Метки времени - unix-секунды.

-- Упоминание, появившееся правкой уже прочитанного сообщения: seq <= last_read_seq,
-- обычный счёт по seq его не видит. Строка снимается явным сигналом im_mentions_seen,
-- удалением сообщения или снятием упоминания правкой.
CREATE TABLE im_mention_unread (
  conversation_id  INTEGER NOT NULL,
  user_id          INTEGER NOT NULL,
  message_id       INTEGER NOT NULL,
  rev              INTEGER NOT NULL,
  PRIMARY KEY (user_id, message_id)
);

CREATE INDEX idx_im_mention_unread_user_conv
  ON im_mention_unread (user_id, conversation_id);

-- synthetic = 1: продвижение курсора поставлено системой, а не читателем;
-- время «Информации» для него неизвестно. Существующие строки - 0.
ALTER TABLE im_read_advances ADD COLUMN synthetic INTEGER NOT NULL DEFAULT 0;

PRAGMA user_version = 73;
