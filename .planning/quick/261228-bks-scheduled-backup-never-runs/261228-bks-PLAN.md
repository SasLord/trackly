---
phase: quick-261228-bks
plan: 01
type: execute
wave: 1
depends_on: []
files_modified:
  - crates/trackly-app/src/services/backup_service.rs
  - crates/trackly-app/src/services/supervisor.rs
  - crates/trackly-app/tests/backup_service.rs
  - crates/trackly-app/tests/tx_atomicity_gate.rs
autonomous: true
requirements: [SET-05, SET-06, B-CR-01]
must_haves:
  truths:
    - "Сохранение daily/weekly при выбранной папке ставит следующий запуск; disabled или пустая папка его снимают"
    - "Сохранение без смены расписания не отодвигает уже назначенный запуск"
    - "База с выбранным расписанием и пустым временем получает запуск при старте"
    - "После сбоя копии назначен повтор; отметка running при старте сбрасывается"
    - "Срок хранения удаляет только файлы trackly-backup-<цифры>.db; недописанная копия копией не считается"
---

<objective>
Исправить B-CR-01 (55.3-REVIEW-backend.md): копия БД по расписанию никогда не запускается.
</objective>

<tasks>
1. `set_config`: в той же транзакции привести `scheduled_tasks.next_run_at_utc` к настройкам.
2. `seed_supervisor_tasks`: сбросить `running`, затем то же приведение, время ставить только если пусто.
3. `run_db_backup`: итог одной записью; сбой — повтор через час; расписание перечитывается при записи.
4. `run_backup`: писать во временный файл и переименовывать, копии по одной; `apply_retention` — точная маска имени.
5. Тесты на каждый пункт, проверка падения без исправления; активация в тесте через `set_config`.
</tasks>

<verification>
Тесты workspace, clippy `-D warnings`, fmt.
</verification>
