-- V077: упоминания отсутствующих (Phase 55.1, G2).
--
-- Только аддитивно (CREATE), без FK и без перестроек. Метки времени - unix-секунды.

-- user_id - упомянутый, которого в момент отправки или правки не было в беседе.
-- Упоминание ему не доставляется (строки im_mentions нет), сервер только помнит
-- список для автора. hidden_at_utc - отметка «Скрыть».
-- Строки снимаются правкой, убравшей упоминание, и удалением сообщения.
CREATE TABLE im_mention_absent (
  message_id       INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  user_id          INTEGER NOT NULL,
  hidden_at_utc    INTEGER NULL,
  PRIMARY KEY (message_id, user_id)
);

CREATE INDEX idx_im_mention_absent_conv
  ON im_mention_absent (conversation_id);

PRAGMA user_version = 77;
