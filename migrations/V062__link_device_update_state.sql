-- Фаза 45.1: состояние обновления компьютера Link и служебные отметки.
-- Только добавления колонок: FK OFF внутри транзакции refinery не работает,
-- поэтому перестроек таблицы здесь нет. Допустимость значений проверяет
-- сервер (link-proto), CHECK в SQLite не ставится.

ALTER TABLE link_devices ADD COLUMN hidden_at_utc INTEGER NULL;
ALTER TABLE link_devices ADD COLUMN update_state TEXT NULL;
ALTER TABLE link_devices ADD COLUMN update_reason TEXT NULL;
ALTER TABLE link_devices ADD COLUMN update_build TEXT NULL;
ALTER TABLE link_devices ADD COLUMN update_state_at_utc INTEGER NULL;
ALTER TABLE link_devices ADD COLUMN last_check_utc INTEGER NULL;
ALTER TABLE link_devices ADD COLUMN update_now_at_utc INTEGER NULL;

PRAGMA user_version = 62;
