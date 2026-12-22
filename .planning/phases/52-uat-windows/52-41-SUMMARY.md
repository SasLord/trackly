---
phase: 52-uat-windows
plan: 41
subsystem: chat-moderation
tags: [sqlite-migration, moderation, audit-log, trackly-link, d-25]
requires:
  - phase: 52-uat-windows (планы 52-01, 52-03, 52-32)
    provides: "журнал im_moderation_log (V072), реестр режимов, решение D-25"
provides:
  - "V074: журнал модерации принимает via='link'"
  - "ModKey::Link { device_id, instance, user_id }, Via::Link, VIA_LINK"
  - "ModeOffReason::LinkClosed (link_closed, вторая строка «Link был закрыт»)"
  - "ImModerationService::close_link_modes(device_id, keep) -> Result<usize, AppError>"
  - "подпись «ФИО (Link)» в log_list"
affects: ["52-42", "52-43..52-51", "52-35", "52-36"]
key-files:
  created:
    - migrations/V074__im_moderation_via_link.sql
    - crates/trackly-infra/tests/im_moderation_via_link_migration.rs
  modified:
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/services/im_moderation_service_tests.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
key-decisions:
  - "Журнал перестроен новой таблицей с переносом строк по id; PRAGMA foreign_keys не трогается (внешних ключей и дочерних таблиц нет)"
  - "close_link_modes - системный вызов без caller; keep - пара (instance, user_id), всё остальное на этом устройстве закрывается"
  - "Подпись канала строится на сервере одной функцией actor_label, поэтому одинакова в Trackly и Link"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 41: серверная модель канала Link (D-25) Summary

Журнал модерации и сервис различают третий канал - клиент Trackly Link: миграция V074, отдельный
ключ режима, подпись «ФИО (Link)» и закрытие режимов прежнего запуска Link.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Живая проверка не выполнялась; транспорта для ключа Link ещё нет (план 52-42).

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 (RED) | 75f85279 | тесты миграции V074 |
| 1 (GREEN) | 6e2253e5 | миграция V074 |
| 2 (RED) | 6f8ac1c8 | пять тестов канала Link в сервисе |
| 2 (GREEN) | 528e13ee | сервис, DTO, вердикт гейта |

## Что сделано

- **V074:** `CHECK (via IN ('browser','desktop','link'))`; строки переносятся со своими id, три индекса и
  два триггера неизменяемости созданы заново с прежними именами; в конце `PRAGMA user_version = 74`.
  V072 и V073 не менялись.
- **Сервис:** режим с ключом Link не виден ключам Session и Desktop и наоборот. `close_link_modes` пишет
  `mode_off` причины `link_closed`, для просроченного режима - `timeout` временем `last_seen + срок`;
  реестр читается повторно под писателем, записи удаляются после коммита.

## Проверки

| Команда | Результат |
|---------|-----------|
| `cargo test -p trackly-infra --test infra_tests -- moderation` | 13 passed |
| `cargo test -p trackly-infra --test infra_tests` | 464 passed |
| `cargo test -p trackly-app --lib im_moderation` | 12 passed |
| `cargo test -p trackly-app --test app_gates` | 367 passed, 1 ignored |
| `cargo test -p trackly-app --test app_server -- chatmod` | 65 passed |
| `cargo test -p trackly-app --test export_bindings` | 1 passed |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | без предупреждений |
| `cargo fmt --all -- --check` | чисто |
| гейт приватности (pre-commit) | PASS на каждом коммите |

Сплошной прогон рабочего пространства и UI-гейты не запускались: план их не требует, код UI не менялся.

## Deviations from Plan

**1. [Rule 3 - блокирующее] Вердикт `close_link_modes` в `im_changed_gate`.** Гейт требует вердикт у
каждого владельца `writer.execute`. Добавлена строка «публикует: false», тем же образом, что у `close_key`;
освобождений не добавлено. Заодно уточнён комментарий в `im_caller_active_gate.rs`. Оба файла не входили в
`files_modified` плана. Коммит 528e13ee.

`ui/src/bindings.ts` перегенерирован тестом `export_bindings` (изменились только комментарии DTO); файл в
`.gitignore`, в коммиты не входит.

## Замечания для следующих планов

- `ui/src/features/link/moderation/modApi.ts` всё ещё описывает `via` как `browser | desktop` (комментарий);
  поправить при UI-планах D-25.
- Сервис не сверяет `ModKey::Link.user_id` с пользователем вызова при включении: ключ обязан строиться
  транспортом (52-42) из аутентифицированного пользователя. Чтение чужого содержимого всё равно защищено
  `require_mode` по `actor_user_id`.

## Self-Check: PASSED

- Файлы `migrations/V074__im_moderation_via_link.sql` и
  `crates/trackly-infra/tests/im_moderation_via_link_migration.rs` существуют.
- Коммиты 75f85279, 6e2253e5, 6f8ac1c8, 528e13ee есть в истории.
