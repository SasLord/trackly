-- V068: настройки уведомлений и тема Link на сервере (Phase 51, D-10, D-19, D-20, D-26).
--
-- Только аддитивно (ADD COLUMN), без FK и перестроек таблиц.

ALTER TABLE link_user_prefs ADD COLUMN theme TEXT NOT NULL DEFAULT 'system'
  CHECK (theme IN ('system', 'light', 'dark'));
ALTER TABLE link_user_prefs ADD COLUMN notif_enabled INTEGER NOT NULL DEFAULT 1
  CHECK (notif_enabled IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_kind TEXT NOT NULL DEFAULT 'own'
  CHECK (notif_kind IN ('own', 'system'));
ALTER TABLE link_user_prefs ADD COLUMN notif_mode TEXT NOT NULL DEFAULT 'timed'
  CHECK (notif_mode IN ('timed', 'sticky'));
ALTER TABLE link_user_prefs ADD COLUMN notif_sound INTEGER NOT NULL DEFAULT 1
  CHECK (notif_sound IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_reactions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_reactions IN (0, 1));

PRAGMA user_version = 68;
