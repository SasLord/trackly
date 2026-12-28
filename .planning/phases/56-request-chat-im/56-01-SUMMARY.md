---
phase: 56-request-chat-im
plan: 01
subsystem: api
tags: [tauri, specta, moderation, gate]
requires: []
provides:
  - "18 команд chatmod_* принимают плоские ключи клиента"
  - "Гейт tauri_flat_args_gate: аргументы команд против полей DTO маршрутов"
affects: [56-12, 56-38, 56-39]
tech-stack:
  added: []
  patterns:
    - "Команда Tauri принимает поля DTO отдельными аргументами и собирает DTO внутри"
key-files:
  created:
    - crates/trackly-app/tests/tauri_flat_args_gate.rs
  modified:
    - crates/trackly-app/src/tauri_cmds/chat_moderation.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/suites/gates.rs
key-decisions:
  - "Параметры, которые подставляет Tauri, гейт узнаёт по типу, а не по имени"
  - "Поле с serde(default) гейт считает необязательным наравне с Option"
requirements-completed: []
duration: 9min
completed: 2026-12-29
---

# Phase 56 Plan 01: Плоские аргументы модерации Summary

**Команды `chatmod_*` в десктопе ждали ключ `req`, которого клиент не шлёт; теперь они принимают те же плоские ключи, что и HTTP, а гейт не даёт этому повториться.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `6aeae2c4` | Гейт и доказательство поломки |
| 2 | `3d1093f7` | Плоские аргументы, один реестр |

## Доказательство поломки

Гейт на дереве до исправления: `команд 19, нарушений 18`.

```
test tauri_flat_args_gate::commands_take_flat_args ... FAILED
аргументы команд расходятся с ключами клиента (18):
chatmod_mode_set: принимает `req: ModeSetRequestDto` вместо плоских ключей
chatmod_log_list: принимает `req: ModLogListRequestDto` вместо плоских ключей
chatmod_message_purge: принимает `req: MessageRefDto` вместо плоских ключей
chatmod_message_delete: принимает `req: MessageRefDto` вместо плоских ключей
chatmod_deleted_list: принимает `req: DeletedListRequestDto` вместо плоских ключей
chatmod_deleted_show: принимает `req: MessageRefDto` вместо плоских ключей
chatmod_conversations_list: принимает `req: ModConversationsListRequestDto` вместо плоских ключей
chatmod_conversation_open: принимает `req: ModConversationOpenRequestDto` вместо плоских ключей
chatmod_history: принимает `req: ModHistoryRequestDto` вместо плоских ключей
chatmod_message_info: принимает `req: MessageRefDto` вместо плоских ключей
chatmod_revisions: принимает `req: MessageRefDto` вместо плоских ключей
chatmod_file_download_log: принимает `req: FileDownloadLogRequestDto` вместо плоских ключей
chatmod_rooms_list: принимает `req: ModRoomsListRequestDto` вместо плоских ключей
chatmod_people_search: принимает `req: ModPeopleSearchRequestDto` вместо плоских ключей
chatmod_author_assign: принимает `req: ModAuthorAssignRequestDto` вместо плоских ключей
chatmod_room_archive: принимает `req: ModRoomArchiveRequestDto` вместо плоских ключей
chatmod_room_unarchive: принимает `req: ModRoomUnarchiveRequestDto` вместо плоских ключей
chatmod_room_open_to_all: принимает `req: ModRoomOpenToAllRequestDto` вместо плоских ключей
```

`commands_are_registered_once` тоже был красным: каждая из 19 команд стояла в реестре дважды.

## Проверки

| Проверка | Итог |
|---|---|
| `app_gates`: `tauri_flat_args_gate`, `http_route_parity`, `tx_atomicity_gate`, `specta_roundtrip`, `suite_wiring` | 36 прошли, 0 упали |
| `app_server`: `chatmod_desktop` | 7 прошли, 0 упали |
| `export_bindings` | прошёл; `chatmodModeSet(enabled: boolean)` |
| `cargo fmt --check`, clippy `trackly-app --all-targets -D warnings` | чисто |
| `pnpm --dir ui svelte-check` | 0 ошибок, 0 предупреждений |
| `chatmod_mode_get` в `specta_export.rs` | 1 раз |
| Вызовы `chatmod*` через `bindings` в `ui/` и `packages/` | нет |

Самопроверка гейта ловит: обёртку `req`/`payload`/`input`/`dto`, опечатку, пропущенное поле,
потерянный ключ `state`, обязательный аргумент у необязательного поля, команду без маршрута,
двойную регистрацию.

## Deviations from Plan

1. **[Rule 1 - Bug] Параметры Tauri отличаются по типу, а не по имени.** Одно из полей фильтра
   комнат называется `state`, как и обычный параметр `State`. Исключение по имени из плана
   пропустило бы потерю этого ключа. В `chatmod_rooms_list` контекст назван `ctx`.
2. **[Rule 2] Гейт строже плана.** Проверяет однократную регистрацию и считает поле с
   `#[serde(default)]` необязательным: без ключа Tauri откажет, а HTTP нет.
3. `ui/src/bindings.ts` пересобран, но не закоммичен: он в `.gitignore`.

## Для следующих планов

- Новый файл команд добавить в `FILES` гейта; маршрут и DTO он находит сам.
- Поле DTO с `Option` или `serde(default)` (например, `Vec`) в команде должно быть `Option<…>`.
- Если у DTO есть поле `state`, параметр контекста назвать `ctx`.

## Не проверено

- Живой вызов из окна десктопного Trackly: проверены исходники, bindings и `build_*`, но не сам
  `invoke`. Открыть «Модерацию» в десктопе на живой проверке фазы.
- Гейт не читает TypeScript: ключи `modApi.ts` сверены с DTO чтением. `chatmod_file_download_log`
  получает от клиента ещё `conversationId` и `messageId`; сервер их не использует ни в HTTP, ни в Tauri.
- RCH-06 не отмечено Complete: его закрывают следующие планы фазы.

## Self-Check: PASSED

Файлы и оба коммита на месте.
