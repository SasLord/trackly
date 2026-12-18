-- V071: набор звуков уведомлений Link (2026-12-19). Только аддитивно, без FK и перестроек.
ALTER TABLE link_user_prefs ADD COLUMN notif_sound_set TEXT NOT NULL DEFAULT 'bright'
  CHECK (notif_sound_set IN ('bright', 'soft', 'bell'));

PRAGMA user_version = 71;
