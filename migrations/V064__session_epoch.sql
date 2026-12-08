-- T-47-11-01: поколение сессий пользователя. Сессия хранит поколение на момент входа;
-- расхождение с users.session_epoch делает её недействительной (http::refresh_session_role).
-- Увеличивает триггер, а не код: любой путь отключения, удаления или оживления учтён сам.
-- Сессии без отметки считаются поколением 0, поэтому обновление никого не разлогинивает.

ALTER TABLE users ADD COLUMN session_epoch INTEGER NOT NULL DEFAULT 0;

CREATE TRIGGER users_session_epoch_bump
AFTER UPDATE OF is_active, deleted_at_utc ON users
WHEN OLD.is_active IS NOT NEW.is_active
  OR OLD.deleted_at_utc IS NOT NEW.deleted_at_utc
BEGIN
  UPDATE users SET session_epoch = session_epoch + 1 WHERE id = NEW.id;
END;

PRAGMA user_version = 64;
