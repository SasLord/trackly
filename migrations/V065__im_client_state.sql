-- V065: клиентское состояние мессенджера (Phase 48, CHT-10, CHT-08).
--
-- Только аддитивные изменения (без DROP и перестроек: PRAGMA foreign_keys = OFF
-- внутри refinery-транзакции не действует). Все метки времени - unix-секунды.

-- D-01: серверный черновик по паре (пользователь, беседа); без FK, как im_pins.
CREATE TABLE im_drafts (
  user_id          INTEGER NOT NULL,
  conversation_id  INTEGER NOT NULL,
  body             TEXT    NOT NULL,
  format           TEXT    NOT NULL DEFAULT 'text' CHECK (format IN ('text', 'doc')),
  updated_at_utc   INTEGER NOT NULL,
  PRIMARY KEY (user_id, conversation_id)
);

-- D-10: оформление Link по пользователю; умолчания - направление A, значок 3.
CREATE TABLE link_user_prefs (
  user_id         INTEGER PRIMARY KEY,
  direction       TEXT    NOT NULL DEFAULT 'A' CHECK (direction IN ('A', 'B', 'V')),
  icon            INTEGER NOT NULL DEFAULT 3 CHECK (icon BETWEEN 1 AND 3),
  updated_at_utc  INTEGER NOT NULL
);

-- Момент последнего продвижения курсора прочтения.
ALTER TABLE im_members ADD COLUMN last_read_at_utc INTEGER NULL;

-- D-14: «Убрать из списка» вышедшим/исключённым; сбрасывается при возврате.
ALTER TABLE im_members ADD COLUMN hidden_at_utc INTEGER NULL;

PRAGMA user_version = 65;
