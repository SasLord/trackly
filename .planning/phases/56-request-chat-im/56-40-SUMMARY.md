---
phase: 56-request-chat-im
plan: 40
subsystem: ui
tags: [chat, requests, stores, realtime, gate]
requires:
  - phase: 56-21
    provides: "openContext, findConversation, patchConversation, isRequest"
  - phase: 56-38
    provides: "операция request_chat_mute"
provides:
  - "messages, readTracker, pins, notifier находят беседу вне списка"
  - "openConversation(id, { summary? })"
  - "injectFrame(frame) и ImFrame.origin = 'request'"
  - "setConversationMuted для открытой заявки (request_chat_mute)"
affects: [56-25, 56-26, 56-27, 56-28]
tech-stack:
  added: []
  patterns:
    - "Кадр заявки помечает сам клиент; parseImFrame поле origin из сети не переносит"
key-files:
  created: []
  modified:
    - packages/chat/src/stores/messages.svelte.ts
    - packages/chat/src/stores/readTracker.svelte.ts
    - packages/chat/src/stores/pins.svelte.ts
    - packages/chat/src/stores/notifier.svelte.ts
    - packages/chat/src/stores/realtime.svelte.ts
    - packages/chat/src/stores/conversations.svelte.ts
    - packages/chat/src/types.ts
    - ui/scripts/check-chat-open-context.mjs
    - ui/scripts/check-chat-realtime.mjs
    - ui/scripts/fixtures/employee-allowed-commands.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
key-decisions:
  - "Уведомитель раздела «Чат» пропускает кадры заявок: о них уведомляет раздел «Заявки» (план 27)"
  - "После серии нажатий на заглушение заявки остаётся последнее сохранённое значение: im_list, который поправил бы его, для заявки не читается"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 40: сторы чата для беседы вне списка Summary

**Лента, прочтение, закреп и заглушение работают для заявки, открытой вне списка, а кадры заявок через `injectFrame` не перечитывают `im_list` и не доходят до уведомителя раздела «Чат».**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `ae47fcd5` | сторы на `findConversation` и `patchConversation`, сводка в `openConversation` |
| 2 | `429dd000` | `injectFrame`, `origin`, заглушение заявки, гейты |

## Проверки

- `check-chat-open-context`: зелёный, 19 мутантов пойманы (7 были, 12 новых, среди них все три из плана). `check-chat-realtime`: зелёный, 17 мутантов (2 новых). Оба с `--selftest` прошли и под Node 20.11.0.
- Прежние гейты `messages`, `read-tracker`, `pin`, `notifier-behavior` зелёные, файлы гейтов не менялись.
- Ещё 24 гейта `ui/scripts` (чат, сброс пользователя, ресинк, границы пакетов, команды сотрудника, `gate-coverage`, `lint-selftest-wiring`), каждый в обеих формах: зелёные.
- `link-ui lint`, `svelte-check` `ui` и `link-ui` (0 ошибок и предупреждений), eslint, prettier, сборка обоих приложений: чисто.
- `role_endpoint_matrix::employee_allowed_fixture_sound`: 1 прошёл. `cargo fmt --check`, clippy `trackly-app --all-targets -D warnings`: чисто.

## Deviations from Plan

1. **Заглушение (по поручению оркестратора, в плане не названо):** `setConversationMuted` для открытой заявки зовёт `request_chat_mute { requestId, muted }`. `im_list` не читается, при ошибке значение откатывается и показывается тост. Диалоги и комнаты работают прежним кодом.
2. **[Rule 1] `notifier.svelte.ts` пропускает кадры `origin: 'request'`:** иначе реакция в заявке дала бы карточку и в разделе «Чат», и в «Заявках».
3. **[Rule 3] `role_endpoint_matrix.rs` и `employee-allowed-commands.json`:** `check-chat-section` требует, чтобы каждая команда из `packages/chat` была разрешена сотруднику. Добавлена одна `request_chat_mute`, фикстура пересоздана тестом.
4. **`types.ts` не в списке файлов плана:** там объявлен `ImFrame`.
5. **`gate-coverage.baseline.json` не менялся:** новых гейтов нет, `check-gate-coverage` зелёный.

## Для следующих планов

- **25:** открывать так: `setOpenContext(сводка)`, затем `openConversation(id, { summary })`. Без `summary` курсор берётся из контекста.
- **26:** `injectFrame({ ..., origin: 'request' })`. Без `origin` кадр перечитает `im_list`. Сигналы `read`, `mute`, `list`, `draft` с `origin` список бесед пропускает целиком: сводку и черновик заявки обновляет `requestThreadStore`. До `messages`, `reactionSeen`, `typing`, `mentionNotice` кадры доходят.
- **26:** `injectFrame` раздаёт кадр и без запущенного сокета, но подписчики есть, только пока сторы запущены.
- **28:** `request_chat_mute` уже в `employee_ui_commands()`, второй раз не добавлять (тест не допускает дублей). `ChatMuteToggle` в шапке карточки работает через `unreadStore`; `setConversationMuted` нужен, если заглушение вызывают из самого чата, и `unreadStore` он не обновляет.

## Не проверено

- Живое приложение и Link: чат заявки этими сторами ещё не открывается, а `setConversationMuted` для заявки из интерфейса никто не зовёт.
- Полный `pnpm lint` одним прогоном и остальные тесты Rust (план 36).
- RCH-01 и RCH-05 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Изменённые файлы и коммиты `ae47fcd5`, `429dd000` на месте.
