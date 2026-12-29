---
phase: 56-request-chat-im
plan: 12
subsystem: api
tags: [chat, tauri, specta, desktop]
requires:
  - phase: 56-11
    provides: "общие помощники build_im_* и build_link_prefs_get"
provides:
  - "21 команда Tauri: 20 im_* и link_prefs_get"
  - "тест чата заявки от системной записи десктопа"
affects: [56-28, 56-36]
tech-stack:
  added: []
  patterns:
    - "у команды с ключом клиента state контекст Tauri зовётся ctx"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_desktop.rs
  modified:
    - crates/trackly-app/src/tauri_cmds/im.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/tx_atomicity_gate.rs
    - crates/trackly-app/tests/tauri_flat_args_gate.rs
    - crates/trackly-app/tests/suites/chat.rs
key-decisions:
  - "Гейт плоских аргументов сам подставляет пути из констант link_proto::PATH_*"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 12: команды чата для десктопа Summary

**У десктопа есть 21 команда чата с плоскими аргументами; тест подтверждает, что системный «Администратор» пользуется чатом заявки целиком (D-30).**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `87d217cd` | команды, регистрация, реестры гейтов |
| 2 | `47972b43` | `request_chat_desktop.rs`, 12 тестов |

## Проверки

| Проверка | Итог |
|---|---|
| `export_bindings` | 1 прошёл, 21 команда попала в `bindings.ts` |
| `app_chat -- request_chat_desktop::` | 12 прошли |
| `app_gates`: 14 гейтов плана | 205 прошли, тесты есть у каждого гейта |
| `svelte-check` | 0 ошибок |
| clippy `trackly-app --all-targets -D warnings`, `cargo fmt --check` | чисто |
| `check-employee-api`, `check-chat-section`, `check-chat-ui`, `check-store-response-shape` | прошли |

`tx_atomicity_gate` в последнем прогоне разбит на две части, чтобы уложиться во время.

Ключи вызовов пакета чата сверены с аргументами команд чтением кода. Ответ `null` вместо `{}` клиент терпит:
`reactions_seen`, `mentions_seen`, `mention_notice_hide` и `typing` его не читают, `im_mute` при пустом ответе
перечитывает список.

## Deviations from Plan

**1. [Rule 3 - Blocking] Гейт не видел маршрут `link_prefs_get`**
- Маршрут задан константой `link_proto::PATH_PREFS_GET`, а `tauri_flat_args_gate` искал только строку.
- Гейт теперь подставляет значения констант из `link-proto/src/update.rs`. Добавлена самопроверка: нужная
  константа находится, чужая даёт «нет маршрута». Правило не ослаблено. Коммит задачи 1.

**2. `ui/src/bindings.ts` не закоммичен:** файл в `.gitignore`, его создаёт `export_bindings`.

## Для следующих планов

- На десктопе `link_prefs_get` теперь отвечает (раньше команды не было) и отдаёт настройки системной записи.
- Списка черновиков (`im_draft_list`), `im_list`, пересылки, поиска и комнат в десктопе по-прежнему нет: карточка
  заявки не должна их вызывать.
- Сейчас вызов `im_list` остался: `reactionSeen` и `mentionSeen` после просмотра зовут `scheduleRefresh`. В десктопе
  команда не найдётся; ошибка перехвачена и ставит `chatConversations.error`. Найдено чтением кода, не исправлено:
  сторы пакета вне файлов плана. Для заявок это нужно убрать до подключения `Thread` в карточке.
- При включённой блокировке десктоп действует от единственного настоящего администратора и сообщения системной
  записи не правит.

## Не проверено

- Живое приложение: вызов команд через настоящий `invoke`. Тесты зовут `build_*`, имена аргументов сверяет гейт.
- Блокировка при нескольких администраторах: `resolve_tauri_identity` тогда возвращает системную запись, это прежнее
  поведение, план его не менял.
- Весь workspace тестов и полный `pnpm lint` (план 36).
- RCH-01 не отмечено Complete: им заняты следующие планы.

## Self-Check: PASSED

Файлы и оба коммита на месте, в `specta_export.rs` 21 строка `tauri_cmds::im::`.
