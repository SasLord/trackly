---
phase: 53-debt-overlay-spike
plan: 02
subsystem: database
tags: [sqlite, transactions, settings, ad, backup]

requires: []
provides:
  - "save_network_settings: общая для HTTP и Tauri запись сетевых ключей одной транзакцией"
  - "AuthService::set_ad_settings: три ключа AD одной транзакцией с проверкой ManageSettings"
  - "Атомарные set_config бэкапа и миграция реквизитов из org.json"
  - "Тесты отката настроек на триггерах SQLite"
affects: [53-04, 53-05, 53-06, 53-07, 53-11, 53-12]

tech-stack:
  added: []
  patterns:
    - "Многошаговая запись: одно замыкание писателя, conn.transaction(), записи через &tx, tx.commit()"
    - "Тест отката: триггер RAISE(ABORT) на втором или третьем по порядку ключе и сравнение снимков"

key-files:
  created:
    - crates/trackly-app/tests/tx_rollback_settings.rs
  modified:
    - crates/trackly-app/src/http/settings.rs
    - crates/trackly-app/src/http/auth.rs
    - crates/trackly-app/src/tauri_cmds/auth.rs
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/backup_service.rs
    - crates/trackly-app/src/services/org_db_service.rs
    - crates/trackly-app/tests/suites/server.rs

key-decisions:
  - "Отдельные set_ad_enabled / set_ad_auto_accept / set_ad_sso_enabled оставлены: ими пользуются тесты; обработчики сохранения формы их больше не зовут"
  - "Тесты сети и AD идут через транспортные build_*-функции обоих путей, а не через внутренние методы"

patterns-established:
  - "Для миграции без возвращаемого значения тест отката проверяет состояние и пробой без триггера доказывает, что фикстура мигрирует"

requirements-completed: []

duration: 6min
completed: 2026-12-25
---

# Phase 53 Plan 02: Атомарное сохранение настроек Summary

**Сетевые настройки, настройки AD, настройки бэкапа и миграция реквизитов из org.json теперь пишутся каждая одной транзакцией: сбой посередине не оставляет частичных данных.**

## Performance

- **Duration:** около 6 мин
- **Completed:** 2026-12-25
- **Tasks:** 2 из 2
- **Files modified:** 8

## Accomplishments

- Три upsert сетевых ключей вынесены в `save_network_settings` (`http/settings.rs`); копия SQL в `tauri_cmds/auth.rs` удалена.
- Добавлен `AuthService::set_ad_settings`, `authorize(ManageSettings)` стоит первой строкой; HTTP- и Tauri-обработчики зовут только его.
- `BackupService::set_config` и `migrate_from_org_json` пишут через `&tx`; `org.json` переименовывается только после успешного коммита.
- Тексты ошибок и UI не менялись (D-12).

## Task Commits

1. **Task 1: Красные тесты отката настроек** - `bd31c372` (test)
2. **Task 2: Транзакции в четырёх местах** - `d4de19bd` (fix)

## Красная фаза

До правки кода `cargo test -p trackly-app --test app_server tx_rollback` дал 5 passed и 6 failed. Все шесть тестов отката упали на ассертах состояния (первый ключ или первый UPDATE сохранился), а не на компиляции. Упали: сеть (Tauri и HTTP), AD (Tauri и HTTP), бэкап, миграция реквизитов.

## Проверки (на финальном коде, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`)

| Команда | Результат |
|---------|-----------|
| `cargo test -p trackly-app --test app_server tx_rollback` | 11 passed |
| `cargo test -p trackly-app --test app_auth settings_ad` | 4 passed |
| `cargo test -p trackly-app --test app_attachments backup_service` | 9 passed |
| `cargo test -p trackly-app --test app_attachments org_settings` | 6 passed |
| `cargo test -p trackly-app --test app_gates` (весь suite) | 367 passed, 1 ignored |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| check-privacy (pre-commit) | PASS |

## Deviations from Plan

Автоисправлений по правилам 1-4 не было. Два уточнения к тексту плана:

- `migrate_from_org_json` возвращает `()`, ошибка уходит в warn-лог. Поэтому для него требование «вызов возвращает Err с текстом триггера» неприменимо: тест проверяет строку `org_settings`, непереименованный файл и то, что после снятия триггера та же фикстура мигрирует.
- Вместо `app_gates entities_changed` прогнан весь `app_gates`, чтобы захватить остальные реестровые гейты.

## Issues Encountered

None

## Не проверено

- Живая проверка в приложении (тост ошибки при откате) не выполнялась: UI и тексты ошибок не менялись.
- Полный прогон workspace и остальные suite `trackly-app` (кроме перечисленных фильтров) не запускались.

## Threat Flags

Нет: новых эндпоинтов, путей доступа и изменений схемы нет. T-53-03, T-53-04, T-53-05 закрыты транзакциями и проверкой прав в `set_ad_settings`.

## Next Phase Readiness

DBT-02 закрывается несколькими планами фазы, поэтому требование здесь не отмечено выполненным.

## Self-Check: PASSED
