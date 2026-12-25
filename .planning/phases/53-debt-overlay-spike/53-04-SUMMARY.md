---
phase: 53-debt-overlay-spike
plan: 04
subsystem: database
tags: [sqlite, transactions, link, auth, ad, supervisor]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Образец многошаговой записи и теста отката на триггерах (53-02)"
provides:
  - "revoke_user_logins_on: отзыв входов Link на чужой транзакции"
  - "LinkService::apply_user_revoke_effects: эффекты hub и broadcast после коммита"
  - "Атомарные блокировка, удаление пользователя, отклонение AD-заявки, ветки force_admin"
  - "Атомарные add_build, record_check, set_hidden, seed_supervisor_tasks"
affects: [53-05, 53-06, 53-07, 53-11, 53-12]

tech-stack:
  added: []
  patterns:
    - "Помощник *_on(&Connection) без своей транзакции; вызывающий коммитит и только потом публикует эффекты"

key-files:
  created:
    - crates/trackly-app/tests/tx_rollback_accounts.rs
  modified:
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/link_service.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/link_build_service.rs
    - crates/trackly-app/src/services/supervisor.rs
    - crates/trackly-app/tests/suites/auth.rs
    - crates/trackly-app/tests/im_disable_paths_gate.rs

key-decisions:
  - "Сбой отзыва входов Link откатывает блокировку, удаление и отклонение AD-заявки и возвращается вызывающему: прежнее D-12 фазы 44 «сбой не откатывает» отменено ради DBT-02"
  - "Сбой записи ФИО в ветке принудительного админа откатывает и повышение роли: вход завершается ошибкой целиком"
  - "Тесты отката для record_check и seed_supervisor_tasks сделаны интеграционными: обе функции публичные"

requirements-completed: []

duration: 9min
completed: 2026-12-25
---

# Phase 53 Plan 04: Атомарные операции с учётными записями и Link Summary

**Блокировка и удаление пользователя, отклонение AD-заявки, повышение принудительного админа, отметка проверки сборки Link и начальные задачи супервизора теперь пишутся каждая одной транзакцией.**

## Performance

- **Duration:** около 9 мин
- **Completed:** 2026-12-25
- **Tasks:** 2 из 2
- **Files modified:** 8

## Accomplishments

- Из `revoke_user_logins` выделен помощник `revoke_user_logins_on`; `update_user`, `delete_user`, `reject_ad_register` зовут его внутри своей транзакции. Разрыв соединений hub и событие `LinkChanged` идут только после успешного коммита.
- `revoke_link_logins`, проглатывавший ошибку, удалён.
- Три ветки `force_admin` пишут роль и ФИО одной транзакцией через `sync_active_user_name_on`. Защиты 260805-wik вынесены в `directory_name_to_store`; сравнение с текущим именем в транзакции сделано условием `full_name <> ?1`.
- `set_hidden`, `add_build`, `record_check`, `seed_supervisor_tasks` обёрнуты в транзакции.
- В `im_disable_paths_gate` запись EXEMPT переименована в `sync_active_user_name_on`; новых освобождений нет.

## Смена поведения

Раньше при сбое отзыва входов Link пользователь всё равно блокировался или удалялся, а сбой попадал только в лог. Теперь операция откатывается целиком, администратор получает ошибку (существующий тост) и прежнее состояние и повторяет действие.

## Task Commits

1. **Task 1, красные тесты** - `9ae638ee` (test)
2. **Task 1, код** - `28d66fe4` (fix)
3. **Task 2, красные тесты** - `65674f3b` (test)
4. **Task 2, код** - `01ae7c6b` (fix)

## Красная фаза

- Task 1: `cargo test -p trackly-app --test app_auth tx_rollback_accounts` дал 3 passed (счастливые пути) и 6 failed. Все шесть тестов отката упали на состоянии или на `Ok` вместо ошибки.
- Task 2: 9 passed и 2 failed (`record_check`, `seed_supervisor_tasks`): первая запись сохранялась.

## Проверки (на финальном коде, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`)

| Команда | Результат |
|---------|-----------|
| `cargo test -p trackly-app --test app_auth` | 171 passed |
| `cargo test -p trackly-app --test app_server` (весь suite) | 630 passed |
| `cargo test -p trackly-app --test app_gates` | 367 passed, 1 ignored |
| `cargo test -p trackly-app --lib` | 507 passed |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| check-privacy (pre-commit) | PASS |

## Deviations from Plan

Автоисправлений по правилам 1-4 не было. Уточнения к тексту плана:

- Unit-тесты в модулях не понадобились, поэтому команда плана `cargo test --lib tx_rollback` находит 0 тестов. Тесты отката `record_check` и `seed_supervisor_tasks` лежат в `tx_rollback_accounts.rs` (suite `app_auth`).
- Для `add_build` отдельного теста отката нет: в каждой его ветке одна запись в БД, транзакция добавлена по требованию плана.
- Вместо фильтров `app_server link_`, `link_build`, `supervisor` в финале прогнан весь `app_server`.

## Issues Encountered

None

## Не проверено

- Живая проверка в приложении (тост ошибки при откате) не выполнялась; UI и тексты ошибок не менялись.
- Остальные тестовые цели `trackly-app` (acts, attachments, cartridges, chat, devices, groups, places, repairs, reports и отдельные бинарники) и полный прогон workspace не запускались.

## Threat Flags

Нет: новых эндпоинтов, путей доступа и изменений схемы нет. T-53-08, T-53-10, T-53-11, T-53-12 закрыты по реестру плана; guard'ы по `is_active` и `deleted_at_utc` (T-53-09) не менялись; T-53-39 принят.

## Next Phase Readiness

DBT-02 закрывается несколькими планами фазы, поэтому требование здесь не отмечено выполненным.

## Self-Check: PASSED

Созданный файл `tx_rollback_accounts.rs` и коммиты `9ae638ee`, `28d66fe4`, `65674f3b`, `01ae7c6b` есть в репозитории.
