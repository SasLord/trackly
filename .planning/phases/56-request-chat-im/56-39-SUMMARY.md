---
phase: 56-request-chat-im
plan: 39
subsystem: api
tags: [chat, requests, moderation, investigation, link]
requires:
  - phase: 56-17
    provides: "ImModerationService::requests_list, conversation_open с request и events"
provides:
  - "chatmod_requests_list: маршрут, плоская команда Trackly, тип в bindings.ts"
  - "modApi.requestsList и типы списка заявок"
  - "прокси Link закрыт для списка заявок: TRACKLY_ONLY"
affects: [56-18, 56-33, 56-34, 56-35, 56-36]
tech-stack:
  added: []
  patterns:
    - "Серверный маршрут модерации без Link - только через явный список TRACKLY_ONLY в двух тестах"
key-files:
  created:
    - crates/trackly-app/tests/chatmod_requests.rs
  modified:
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/tauri_cmds/chat_moderation.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/link-app/src/api_proxy.rs
    - crates/trackly-app/tests/chatmod_link.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/suites/server.rs
    - packages/chatmod/src/modApi.ts
    - ui/scripts/check-chat-moderation.mjs
key-decisions:
  - "Обёртка modApi.requestsList добавлена сейчас: проверка требует её для каждого имени CHATMOD_ROUTES"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 39: маршрут списка заявок и правила расследования Summary

**`chatmod_requests_list` работает в браузере и десктопе Trackly только у Администратора в режиме, прокси Link его не
пропускает; тесты на маршрутах доказывают, что вне режима Администратор не видит удалённого и не пишет в журнал.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `bdf0138a` | маршрут, команда, запрет в Link, строка матрицы видов, обёртка в `modApi.ts` |
| 2 | `21561f00` | `chatmod_requests.rs` (8 тестов), матрица ролей |

## Что доказано

| Тест | Правило |
|---|---|
| `list_and_open_need_admin_and_mode` | без режима 409, остальным ролям 403 даже при включённом режиме, отказ в журнал не пишется |
| `normal_admin_work_leaves_no_log` | 13 обычных операций, файл, отправка, правка и удаление своего: записей 0 (D-21) |
| `deleted_text_hidden_outside_mode` | `request_chat_open`, `im_history`, `im_sync`, `request_chat_search`: текста нет, в том числе в закрепе и цитате |
| `investigation_shows_everything_with_one_record` | одна запись `conv_open` «Заявка №N», события, удалённый текст, версии (D-22, D-24) |
| `deleted_request_only_in_mode` | 14 обычных маршрутов отвечают 404, `im_sync` и поиск пусты; в режиме открывается, файл и миниатюра отдаются (D-23) |
| `investigation_does_not_mark_read` | четыре таблицы прочтения, ✓✓, «Информация» и счётчик не меняются |
| `before_migration_the_list_says_so` | `migrated: false` |
| `desktop_follows_the_same_rules` | то же через `build_chatmod_*` с `ModKey::Desktop`, режим браузера десктопу не помогает |

Разовая проверка порчей (изменения отменены): 6 поломок, каждую поймал тест. Список без режима, вторая запись
журнала, прочтение при открытии, удалённая заявка в поиске, а также текст удалённого сообщения - для него пришлось
сломать сразу две защиты: стирание в строке при удалении и пустую обёртку в `to_dto`. Одну вторую тест не ловит,
потому что текста в строке уже нет.

## Проверки

| Проверка | Итог |
|---|---|
| `export_bindings` | прошёл, команда и типы в `bindings.ts` |
| `app_server`: `chatmod_`, `im_kind_matrix::` | 89 прошли |
| `app_gates`: 11 гейтов без `tx_atomicity_gate` | 194 прошли |
| `app_gates`: `tx_atomicity_gate::` | 13 прошли за 213 с (до последней правки одного теста, код `src` тот же) |
| `app_auth`: `role_endpoint_matrix::chatmod` | 21 прошёл |
| `link-app`: `api_proxy` | 9 прошли |
| clippy `trackly-app` и `link-app` с `-D warnings`, `cargo fmt --check` | чисто |
| все 296 шагов `pnpm --dir ui lint` | зелёные |
| `svelte-check` в `ui` и `link-ui`, `check-link-moderation` с селфтестом | зелёные |

## Одновременный запуск бинарников

По коду и на деле `app_server`, `app_gates`, `app_auth` и тесты `link-app` друг другу не мешают: порты
`127.0.0.1:0`, базы и файлы в своих `TempDir`, фикстуры пишутся только при `TRACKLY_UPDATE_FIXTURES=1`.
`export_bindings` пишет `ui/src/bindings.ts`: запускать первым и отдельно. `tx_atomicity_gate` - самый долгий, его
выгодно пускать отдельным процессом того же `app_gates`. Гейты читают исходники: пока они идут, дерево не менять.

## Deviations from Plan

**1. [Rule 3] `modApi.ts` и `check-chat-moderation.mjs`.** Проверка сверяет `CHATMOD_ROUTES` с обёртками клиента и
ждала ровно 19 имён. Добавлены `modApi.requestsList` с типами, число стало 20.

**2. [Rule 3] `im_kind_matrix.rs`.** Матрица требует строку для каждого маршрута чата. Список заявок показывает только
беседы заявок. Мир матрицы теперь с признаком переноса, без него список пуст.

**3. [Rule 1 - осталось от плана 16] Тест `api_name_rejects_every_request_chat_route` был красным:** ждал 6 маршрутов
`request_chat_*`, после поиска их 7. Число исправлено, сам запрет не менялся.

**4. `tx_atomicity_gate.rs` не менялся:** команда списка ничего не пишет, гейт зелёный.

## Для следующих планов

- **18:** тест стирания можно строить на `request_chat_support::world`. Удаление уже опустошает текст в
  `im_messages`, но оставляет его в ревизиях; исходная строка `chat_messages` не тронута. Новый файл подключить в
  `suites/server.rs`.
- **33:** `modApi.requestsList` и типы готовы, число в `check-chat-moderation` уже 20.
- **33, 34:** Link зовёт тот же пакет `chatmod`: `requestsList` в нём не вызывать, прокси ответит отказом.

## Не проверено

- Живое приложение: экрана списка ещё нет (план 33).
- Сам сервер запрос списка из сеанса Link не отличает: запрет стоит в прокси клиента, как и задумано планом.
- Весь workspace тестов (план 36).
- RCH-06 не отмечен Complete: им заняты планы 18, 33-37.

## Self-Check: PASSED

Коммиты `bdf0138a`, `21561f00` и файл `chatmod_requests.rs` на месте.
