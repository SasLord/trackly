---
phase: 57-link-requests
plan: 01
subsystem: notifications
tags: [sqlite, migration, prefs, link, gate]
requires: []
provides:
  - "V081: девять столбцов поводов в link_user_prefs, прежний выбор реакций в обеих группах"
  - "link_prefs_get и link_prefs_set с девятью полями notifChat* и notifReq*"
  - "normalizePrefs с запасным значением реакций для сервера до V081"
affects: [57-28, 57-31, 57-32]
tech-stack:
  added: []
  patterns:
    - "Прежнее поле notifReactions пишет обе группы, читается как группа «Чат»"
key-files:
  created:
    - migrations/V081__request_notify_prefs.sql
    - crates/trackly-infra/tests/request_notify_prefs_migration.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_client_state.rs
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/link_prefs.rs
    - packages/link-design/src/prefs.ts
    - ui/scripts/check-link-prefs-mirror.mjs
    - ui/scripts/fixtures/link-prefs-golden.json
    - crates/link-app/tests/link_prefs.rs
key-decisions:
  - "Своё значение группы в запросе важнее прежнего notifReactions"
  - "Запись notifChatReactions ставит и старый столбец; notifReqReactions его не меняет"
requirements-completed: []
duration: 16min
completed: 2026-12-31
---

# Phase 57 Plan 01: Настройки поводов уведомлений Summary

**Девять поводов уведомлений хранятся на сервере отдельно (V081), читаются и пишутся через `link_prefs_*`; старый Link продолжает работать через `notifReactions`.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `6b378b5f` | V081, репозиторий, тест подъёма с версии 80 |
| 2 | `47903c38` | DTO, сервис, HTTP-тесты |
| 3 | `69663eb5` | `prefs.ts`, фикстура, гейт зеркала, тест Link |

## Как действуют реакции

| Что записали | `notif_reactions` | Группа «Чат» | Группа «Заявки» |
|---|---|---|---|
| только `notifReactions` (старый Link) | меняется | меняется | меняется |
| `notifChatReactions` | меняется | меняется | нет |
| `notifReqReactions` | нет | нет | меняется |

Если в одном запросе есть и прежнее поле, и поле группы, для этой группы действует её поле. `notifReactions` в ответе равен группе «Чат».

## Проверки версии базы

Поднимать до 81 было нечего. Проверки «последней версии» берут число из `max_known_version()` или сравнивают через `>=`. Все места с числом 80 (`request_chat_migration.rs`, `request_chat_backfill.rs`, `legacy_chat_support`) идут через `run_up_to(…, 80)` и не менялись. Точный список столбцов дополнен в `im_migration.rs`. В `im_client_state.rs` такого списка нет, туда добавлена проверка умолчаний и независимости поводов.

## Результаты проверок

- `infra_tests`, четыре фильтра плана: 30 из 30. Соседние миграции и чат заявок: 226 прошли, 1 пропущен (`ignored`). `--lib migrat`: 11 из 11.
- `app_server link_prefs::`: 10 из 10. `export_bindings`: 1 из 1. Соседние тесты (реакции, сигнал `prefs`, матрица ролей `link_prefs_set`) зелёные.
- `link-app --test link_prefs`: 8 из 8.
- `check-link-prefs-mirror`: реальный код зелёный, 26 мутантов из 26 красные с ожидаемым кодом (10 новых).
- `svelte-check` в `ui` и `link-ui`: 0 ошибок. `lint:pool` в `ui`: 300 шагов из 300. `pnpm lint` в `link-ui` зелёный.
- `clippy -D warnings` для `trackly-infra`, `trackly-app`, `link-app` без замечаний.
- Мутации Rust, 6 из 6 красные: перенос реакций в V081, старый столбец, старое поле (в репозитории и в сервисе), перепутанный столбец, перепутанное поле в сервисе. Все возвращены.

## Deviations from Plan

- `ui/src/bindings.ts` в `.gitignore`, поэтому в коммит не вошёл. Файл перегенерирован тестом `export_bindings`, новые поля в нём есть.
- Между коммитами `6b378b5f` и `47903c38` крейт `trackly-app` не собирается: структура репозитория уже расширена, сервис ещё нет. Так разделены задачи плана; для `git bisect` этот коммит пропускать.
- Число или строка вместо bool в `link_prefs_set` дают 422 с текстом axum, а не JSON. Поведение прежнее и общее для маршрутов, не менялось.

## Не проверено

- Живой Link и браузерный Trackly не запускались; старый Link проверен только запросом его формы на уровне HTTP.
- V081 не применялась к рабочей или dev-базе, только к временным.
- Весь набор тестов workspace не запускался.

## Для следующих планов

- Выключатели пока ни на что не влияют: политика уведомлений и окна настроек читают прежнее `notifReactions` (планы 28, 31, 32).
- После перевода на группы писать `notifChatReactions` и `notifReqReactions`, не `notifReactions`: оно меняет обе группы.
- Сервер не ограничивает `notifReqNew` по роли. Показывать его только Менеджеру и Администратору (D-20) должно окно настроек.
- Стенды `check-request-notify.mjs` и `check-avatar-notice.mjs` держат свой объект настроек без новых полей. План 28 должен их дополнить.
- LRQ-05 и LRQ-08 остаются Pending: этот план даёт только хранение.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
