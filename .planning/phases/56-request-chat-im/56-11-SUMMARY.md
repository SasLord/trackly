---
phase: 56-request-chat-im
plan: 11
subsystem: api
tags: [chat, tauri, specta, http]
requires:
  - phase: 56-10
    provides: "операции im_* в беседе заявки"
provides:
  - "tauri_cmds/im.rs: 20 build_im_* и build_link_prefs_get, их зовут обработчики HTTP"
  - "specta::Type на DTO запросов и ответов 21 операции"
affects: [56-12]
tech-stack:
  added: []
  patterns:
    - "build_* без authorize: доступ к беседе проверяет ImService в транзакции"
key-files:
  created:
    - crates/trackly-app/src/tauri_cmds/im.rs
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/tauri_cmds/mod.rs
key-decisions:
  - "Пять операций без данных в ответе возвращают из помощника (), а {} для HTTP собирает обработчик"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 11: общие помощники операций чата Summary

**21 операция чата вынесена в `tauri_cmds/im.rs`: HTTP уже работает через эти помощники, команды десктопа добавит план 12.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `b9c15d92` | `specta::Type` на DTO, `i64` описан как `i32` |
| 2 | `ae35c92c` | `build_im_*`, HTTP через них |

## Проверки

| Проверка | Итог |
|---|---|
| `app_server`: `im_http`, `im_presence`, `im_emoji_recent`, `link_prefs`, `im_caller_active`, `im_dto_golden` | 39 прошли, тесты есть у каждого фильтра |
| `app_gates`: 11 гейтов плана и `tauri_flat_args_gate` | 201 прошёл, тесты есть у каждого гейта |
| `app_chat`: `request_chat_ops`, `request_chat_drafts` | 30 прошли |
| clippy `trackly-app --all-targets -D warnings`, `cargo fmt --check` | чисто |

Тесты, фикстуры и реестры гейтов не менялись. serde-атрибуты DTO не менялись.

## Deviations from Plan

1. Фразы «поэтому specta не нужна» в шапке `dto/im.rs` уже не было: её убрал один из прежних планов. Шапка
   обновлена под новое положение.
2. Сверх плана прогнаны `tauri_flat_args_gate` и наборы `request_chat_*`: маршруты `im_*` проверяются и там.

## Для плана 12

- `reactions_seen`, `mentions_seen`, `mention_notice_hide`, `mute` и `typing` возвращают `()`: команда отдаст
  `null`, а HTTP по-прежнему отдаёт `{}`. Клиент не должен читать этот ответ.
- `build_im_message_pin` возвращает `Option<ImPinnedMessageDto>`: `None` - закрепа нет.
- Команд пока нет, `bindings.ts` не менялся. Аргументы команд - плоские.

## Не проверено

- Экспорт новых типов в `bindings.ts`: типы попадут туда только вместе с командами (план 12).
- Живое приложение, весь workspace тестов и `pnpm lint` (план 36); файлы UI не менялись.
- RCH-01 не отмечено Complete: им заняты следующие планы.

## Self-Check: PASSED

Файл `tauri_cmds/im.rs` и коммиты `b9c15d92`, `ae35c92c` на месте, помощников 21.
