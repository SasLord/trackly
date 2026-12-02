-- V061: сборки Trackly Link и каналы обновления (Phase 45, UPD-02..UPD-06).
--
-- Только CREATE TABLE / CREATE INDEX; ни одного DROP и ни одной перестройки
-- существующих таблиц (урок V042). Без внешних ключей на users: записи
-- переживают удаление учётной записи (как V050 / V054 / V058 / V060).
--
--   - link_builds: загруженные подписанные сборки; version строго X.Y.Z (D-13),
--     сам файл лежит блобом в каталоге link-builds по sha256 (D-11).
--   - link_channel_state: какая сборка назначена каналу stable / test.
--   - link_channel_assignments: явные назначения компьютеров и пользователей
--     каналу (D-14, D-24); одно назначение на субъект.

CREATE TABLE link_builds (
  id                  INTEGER PRIMARY KEY AUTOINCREMENT,
  version             TEXT NOT NULL UNIQUE,
  sha256              TEXT NOT NULL,
  size                INTEGER NOT NULL CHECK (size > 0),
  file_name           TEXT NOT NULL,
  descriptor          TEXT NOT NULL,
  signature           TEXT NOT NULL,
  uploaded_at_utc     INTEGER NOT NULL,
  uploaded_by_user_id INTEGER NULL
);

CREATE TABLE link_channel_state (
  channel             TEXT PRIMARY KEY CHECK (channel IN ('stable','test')),
  build_id            INTEGER NULL,
  assigned_at_utc     INTEGER NULL,
  assigned_by_user_id INTEGER NULL
);

INSERT INTO link_channel_state (channel, build_id) VALUES ('stable', NULL), ('test', NULL);

CREATE TABLE link_channel_assignments (
  kind             TEXT NOT NULL CHECK (kind IN ('device','user')),
  subject_id       TEXT NOT NULL,
  channel          TEXT NOT NULL CHECK (channel IN ('stable','test')),
  added_at_utc     INTEGER NOT NULL,
  added_by_user_id INTEGER NULL,
  PRIMARY KEY (kind, subject_id)
);

CREATE INDEX idx_link_channel_assignments_channel ON link_channel_assignments (channel, kind);

PRAGMA user_version = 61;
