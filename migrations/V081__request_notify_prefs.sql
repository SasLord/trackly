-- V081: поводы уведомлений «Чат» и «Заявки» по отдельности (Phase 57, D-18, D-19, D-21).
--
-- Только аддитивно (ADD COLUMN) и один UPDATE, без FK и перестроек таблиц. Всё включено по
-- умолчанию; прежний выбор «Уведомлять о реакциях» переносится в обе группы. Столбец
-- notif_reactions остаётся: его читает и пишет уже установленный Link.

ALTER TABLE link_user_prefs ADD COLUMN notif_chat_messages INTEGER NOT NULL DEFAULT 1
  CHECK (notif_chat_messages IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_chat_mentions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_chat_mentions IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_chat_reactions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_chat_reactions IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_messages INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_messages IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_mentions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_mentions IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_reactions INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_reactions IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_new INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_new IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_status INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_status IN (0, 1));
ALTER TABLE link_user_prefs ADD COLUMN notif_req_other INTEGER NOT NULL DEFAULT 1
  CHECK (notif_req_other IN (0, 1));

UPDATE link_user_prefs
   SET notif_chat_reactions = notif_reactions,
       notif_req_reactions = notif_reactions;

PRAGMA user_version = 81;
