-- V079: ключи стёртых фото (S-01 фазы 55.3).
--
-- Резервная копия удаляет из своей папки avatars только эти ключи. Прочие файлы
-- могут принадлежать другой базе, которая делает копии в ту же папку.
CREATE TABLE erased_avatar_keys (
  file_key      TEXT    PRIMARY KEY,
  erased_at_utc INTEGER NOT NULL
);

PRAGMA user_version = 79;
