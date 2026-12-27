-- V078: аватарки пользователей (Phase 55.3).
--
-- Только аддитивно (CREATE), без FK и без перестроек. Метки времени - unix-секунды.

-- Файлы лежат в каталоге avatars рядом с БД, имя строится из file_key.
-- Строка остаётся после удаления фото: rev не сбрасывается, иначе опоздавшее
-- событие вернуло бы стёртое фото. crop_* - доли повёрнутого фото, rotation -
-- поворот по часовой. pending_notice - последнее действие Администратора,
-- которого владелец ещё не видел.
CREATE TABLE user_avatars (
  user_id        INTEGER PRIMARY KEY,
  rev            INTEGER NOT NULL,
  file_key       TEXT    NULL,
  crop_cx        REAL    NULL,
  crop_cy        REAL    NULL,
  crop_size      REAL    NULL,
  rotation       INTEGER NOT NULL DEFAULT 0 CHECK (rotation IN (0, 90, 180, 270)),
  pending_notice TEXT    NULL CHECK (pending_notice IN ('changed', 'deleted')),
  updated_at_utc INTEGER NOT NULL
);

PRAGMA user_version = 78;
