---
phase: 56-request-chat-im
plan: 06
subsystem: api
tags: [websocket, visibility, request-chat]
requires:
  - phase: 56-01
    provides: "гейт плоских аргументов команд (общая база фазы)"
provides:
  - "WsEvent::RequestChatChanged, RequestChatState, RequestChatTyping и их видимость"
  - "RequestChatScope: read, reaction, draft, mute, events"
  - "WS_BROADCAST_CAPACITY = 512"
  - "Типы трёх событий в @trackly/transport и bindings-phase6"
affects: [56-31]
tech-stack:
  added: []
  patterns:
    - "Личное событие проверяется по владельцу до роли; личное без владельца не видит никто"
key-files:
  created: []
  modified:
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/http/ws.rs
    - crates/trackly-app/tests/ws_resync_required.rs
    - packages/transport/src/ws.ts
    - ui/src/bindings-phase6.ts
key-decisions:
  - "Состояние набора - тот же TypingState, что в im_typing"
  - "draft, mute и events без userId не видит никто"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 06: События чата заявки Summary

**Три события `WsEvent` для чата заявки с проверкой видимости на сервере; никто их пока не публикует и не слушает.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `f41e8ed0` | Варианты, видимость, ёмкость канала, тесты |
| 2 | `ed7e2a40` | Типы клиента |

## Кто что видит

| Событие | Видят |
|---|---|
| `request_chat_changed` | персонал, автор, участники |
| `request_chat_state` с `userId` | только этот пользователь, даже не Администратор |
| `request_chat_state` без `userId`: `read`, `reaction` | персонал, автор, участники |
| `request_chat_state` без `userId`: `draft`, `mute`, `events` | никто |
| `request_chat_typing` | персонал, автор, участники, кроме пишущего |

## Проверки

| Проверка | Итог |
|---|---|
| `--lib dto::printer` | 32 прошли, из них 3 новых |
| `app_server ws_resync_required::` | 1 прошёл, пачка `WS_BROADCAST_CAPACITY * 2` |
| `app_gates`, 11 гейтов плана | 183 прошли, у каждого гейта есть `ok` |
| `export_bindings` | прошёл |
| `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` | чисто |
| `svelte-check` ui и link-ui | 0 ошибок, 0 предупреждений |
| `check-ws-protocol-version`, `check-ws-resync-registry` | OK |
| prettier и eslint изменённых файлов | чисто |

## Deviations from Plan

1. **[Rule 3] Изменён `dto/im.rs`, его нет в списке плана.** `TypingState` получил `specta::Type`: без
   него он не входит в `WsEvent`. Второе такое же перечисление не заводил.
2. `ui/src/bindings.ts` пересобран, но он в `.gitignore` и `WsEvent` не содержит. Типы событий
   живут в `bindings-phase6.ts` и `packages/transport/src/ws.ts`.

## Для следующих планов

- Личное (`draft`, `mute`, `events`, своё прочтение) публиковать с `user_id: Some`. Забытый владелец не
  раскроет отметку, но и событие ни до кого не дойдёт.
- Адресатов (`requested_by_user_id`, `participant_user_ids`) читать в той же транзакции, что и изменение.
- Все десктопы действуют от одной учётной записи, поэтому набор текста с одного десктопа на другом не виден.
- У `ad_register` чата нет; фильтр событий вид заявки не проверяет, публиковать для неё нельзя.

## Не проверено

- Доставка по живому сокету и через мост десктопа: публикаций ещё нет. Мост вызывает тот же
  `is_visible_to`, это проверяет `chat_desktop_bridge`; в этом плане он не запускался.
- Полный `pnpm lint` и весь workspace тестов не гонялись (план 36).
- В комментариях `entities_changed_*` и `devices_csv_import` осталось прежнее число 128. Эти тесты
  ждут ровно одно событие и от ёмкости не зависят; прочитаны, но не запускались.

## Self-Check: PASSED

Файлы и оба коммита на месте.
