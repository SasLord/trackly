---
phase: 56
slug: request-chat-im
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-28
---

# Phase 56 — Validation Strategy

> Контракт проверок на время исполнения. Источник: `56-RESEARCH.md` §«Validation Architecture».

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (suite-бинарники), гейты Node в `ui/scripts/*.mjs` |
| **Config file** | `crates/*/Cargo.toml` `[[test]]`, `docs/TESTING.md` |
| **Quick run command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p <crate> --test <suite> <файл>:: -- --test-threads=1` |
| **Full suite command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1`; `pnpm --dir ui svelte-check`; `pnpm --dir ui lint`; `pnpm --dir link-ui lint` |
| **Estimated runtime** | точечный набор — минуты; полный прогон — часы |

## Sampling Rate

- **After every task commit:** файл тестов задачи и затронутый гейт
- **After every plan wave:** `app_chat`, `app_gates`, `infra_tests`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint`
- **Before `/gsd-verify-work`:** полный прогон зелёный
- **Одновременно — один `cargo test`**, без запуска в фоне исполнителем

## Per-Requirement Verification Map

Номера задач и планов проставляются по PLAN.md; колонка «Есть?» — состояние на момент планирования.

| Req | Поведение | Тип | Команда (сокращённо) | Есть? | Status |
|-----|-----------|-----|----------------------|-------|--------|
| RCH-03 | перенос, все инварианты §4, повторный запуск, откат при порче, `chat_*` без изменений, 20k сообщений | integration | `-p trackly-infra --test infra_tests request_chat_backfill::` | Wave 0 | ⬜ pending |
| RCH-03 | сбой переноса: `AppCtx` собран, `request_chat_open` = `not_migrated`, `im_*` = 404, следующий запуск переносит | integration | `-p trackly-app --test app_chat request_chat_migration_state::` | Wave 0 | ⬜ pending |
| RCH-01 | отправка, ответ, реакция, правка, удаление, @ по HTTP и через Tauri `build_*` от системного | integration | `--test app_chat request_chat_ops::` | Wave 0 | ⬜ pending |
| RCH-01 | каждая команда имеет маршрут | gate | `--test app_gates http_route_parity::` | есть, изменить | ⬜ pending |
| RCH-04 | перенесённое правит только автор; NULL-автора никто | integration | `--test app_chat request_chat_ops::migrated_` | Wave 0 | ⬜ pending |
| RCH-05 | таблица «другой стороны», участвующие, «время неизвестно», системный | integration | `--test app_chat request_chat_reads::` | Wave 0 | ⬜ pending |
| RCH-06 | список, открытие, удалённая заявка, журнал, стирание (текст отсутствует во всех таблицах), Link не видит списка | integration | `--test app_server chatmod_requests::` | Wave 0 | ⬜ pending |
| RCH-08 | выбор события, `custom:complete`, цвета и уровни | node gate | `node ui/scripts/check-request-statebar.mjs --selftest` | Wave 0 | ⬜ pending |
| RCH-09 | видео в черновик заявки, Range 206 по обоим транспортам | integration | `--test app_chat request_chat_media::` | Wave 0 | ⬜ pending |
| RCH-10 | закреп: Manager да, сотрудник 403, закрытая заявка 403 | integration | `--test app_chat request_chat_ops::pin_` | Wave 0 | ⬜ pending |
| RCH-11 | из заявки можно, в заявку нельзя | integration | `--test app_server im_forward::` | есть, расширить | ⬜ pending |
| RCH-12 | только доступные заявки, без удалённых и `ad_register`; `im_search` прежний | integration | `--test app_server request_chat_search::` | Wave 0 | ⬜ pending |
| RCH-13 | черновик по заявке, нет в `im_draft_list`, стёрт всеми путями закрытия | integration | `--test app_chat request_chat_drafts::` | Wave 0 | ⬜ pending |
| все | сигналы: `is_visible_to` × роль × событие; `ImHub` по заявке молчит | integration | `--test app_chat request_chat_ws::` | Wave 0 | ⬜ pending |
| объединение | §11 пункты 1-9 | integration | `--test app_repairs repair_chat_merge::` | есть, переписать | ⬜ pending |
| `Thread` | слияние событий с окном, список «Чат» не загрязняется | node gate | `node ui/scripts/check-thread-events.mjs --selftest` | Wave 0 | ⬜ pending |

## Wave 0 Requirements

- [ ] `trackly-infra/tests/request_chat_backfill.rs` + построитель старой базы через `migrations::run_up_to(conn, 79)` (Pitfall 4); строка в `suites/infra.rs`
- [ ] `trackly-app/tests/request_chat_support/` на основе `im_support`, `chat_support`
- [ ] новые файлы в `suites/chat.rs`, `suites/server.rs` (иначе красный `suite_wiring`)
- [ ] расширение `stand_chat_access.rs` (или новый `#[ignore]`-стенд) для проверки в браузере

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Раскладка полосы состояния и закрепа на малой высоте | RCH-08, RCH-10 | рендер движка webview | открыть чат заявки в низком окне в браузере и десктопе |
| Остров `.lk-root` в карточке заявки, темы и направления | RCH-01 | рендер | сменить тему и оформление, сверить с 56-UI-SPEC |
| Прокрутка к событию по щелчку на полосе | RCH-08 | рендер | щёлкнуть по полосе в длинной ленте |
| Видео в десктопе у предела размера | RCH-09 | WebView2 на Windows | отправить и проиграть файл у предела |
| Обновление непустой базы | RCH-03 | рабочая база есть только у пользователя | поставить Windows-сборку на копию базы, сверить переписку |
| Один черновик на двух компьютерах | RCH-13 | два клиента | написать на одном, открыть на другом |

## Validation Sign-Off

- [ ] У каждой задачи есть `<automated>` или зависимость от Wave 0
- [ ] Нет трёх задач подряд без автоматической проверки
- [ ] Wave 0 закрывает все отсутствующие файлы
- [ ] Нет watch-режимов
- [ ] `nyquist_compliant: true` выставлен после исполнения

**Approval:** pending
