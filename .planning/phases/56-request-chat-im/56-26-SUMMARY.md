---
phase: 56-request-chat-im
plan: 26
subsystem: ui
tags: [chat, requests, thread, drafts, gate]
requires:
  - phase: 56-12
    provides: "события WsEvent request_chat_changed, request_chat_state, request_chat_typing"
  - phase: 56-20
    provides: "toThreadEvents, buildStateBar"
  - phase: 56-25
    provides: "Thread.svelte, applyServerDraft"
  - phase: 56-38
    provides: "операции request_chat_*"
provides:
  - "RequestThread.svelte: чат заявки целиком (props request, repair, isAdmin, jumpSeq)"
  - "requestThread, openRequestThread, reloadSummary, reloadEvents (requestThreadStore)"
  - "requestChat.*: операции request_chat_* с проверкой формы ответа"
  - "toImFrame: WsEvent -> ImFrame с origin 'request'"
  - "гейт check-request-chat-frames"
affects: [56-27, 56-28, 56-36]
tech-stack:
  added: []
  patterns:
    - "Черновик беседы вне im_draft_list не уходит на сервер, пока неизвестна серверная версия"
key-files:
  created:
    - ui/src/features/requests/chat/requestChatApi.ts
    - ui/src/features/requests/chat/requestChatFrames.ts
    - ui/src/features/requests/chat/requestThreadStore.svelte.ts
    - ui/src/features/requests/chat/RequestThread.svelte
    - ui/src/features/requests/chat/RequestChatNotice.svelte
    - ui/scripts/check-request-chat-frames.mjs
  modified:
    - ui/src/features/chat/chatHost.ts
    - ui/package.json
    - ui/scripts/check-ws-resync-registry.mjs
    - packages/chat/src/components/Thread.svelte
    - packages/chat/src/stores/drafts.svelte.ts
    - packages/chat/src/stores/pending.svelte.ts
    - ui/scripts/check-chat-drafts.mjs
    - ui/scripts/check-chat-pending.mjs
    - ui/scripts/check-chat-send.mjs
    - ui/scripts/check-thread-session.mjs
key-decisions:
  - "После объединения лента открывается заново: стор замечает новое событие repair_merge или repair_merged_into"
  - "Копия черновика заявки ждёт серверную версию; разошедшиеся тексты склеиваются"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 26: чат заявки в интерфейсе Summary

**`RequestThread` собирает чат заявки целиком: данные, события, полоса состояния, все экраны §7 и §8. В карточку его ставит план 28.**

План начал один исполнитель, закончил другой. Незакоммиченный код проверен заново, найденные ошибки перечислены в отклонениях.

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| отклонение 1 | `43f99c0c` | неотправленный текст и локальная копия не затирают черновик заявки |
| 1 | `e92ed0f4` | `requestChatApi`, `requestChatFrames`, `requestThreadStore`, фоновые вызовы |
| 2 | `245b2df3` | `RequestThread`, `RequestChatNotice`, гейт `check-request-chat-frames` |

## Проверки

- `check-request-chat-frames`: 30 мутантов пойманы. Исполняются настоящие стор, `RequestThread`, `Thread` и сторы чата. Среди случаев: счётчик `chatUnreadTotal` обновляется после размонтирования вкладки (C3).
- Угрозы: T-56-26-01 - случай S4, T-56-26-02 - S2, T-56-26-03 - S3.
- `check-chat-drafts`: 5 новых мутантов; `check-thread-session`: 2 новых, всего 31.
- Полный набор `pnpm --dir ui lint`, 294 шага: в прогоне прошли 292. Два упали на якорях мутантов (`check-chat-send` и `check-chat-pending` с `--selftest`); якоря исправлены, оба повторены и зелёные. Весь набор после этого заново не гонялся.
- `svelte-check` в `ui` и `link-ui`: 0 ошибок и предупреждений. `link-ui lint` и сборка обоих приложений: чисто.
- Под Node 20.11.0 без `--selftest`: `check-request-chat-frames`, `check-thread-session`, `check-chat-drafts`.

## Deviations from Plan

1. **Черновики, `43f99c0c` (наказ из передачи).** У черновика заявки версия сервера известна только после открытия. Поэтому копия, оставшаяся без связи, и неотправленный текст прошлого сеанса ждут её и не уходят раньше. Если на сервере более новый текст, в поле встают оба. У бесед раздела «Чат» правило прежнее.
2. **[Rule 1] Переход по ссылке после объединения.** Лента, открытая заново, повторила бы переход к `jumpSeq`, хотя номера сообщений уже другие. Теперь номер действует только для той ленты, при которой пришёл. Есть случай и мутант.
3. **[Rule 1] Гейты после правки черновиков.** Якоря мутантов в `check-chat-drafts`, `check-chat-send` и `check-chat-pending` обновлены. В `check-thread-session` мутант «сверка раньше черновика не видит его» перестал ловиться, для него добавлен случай повторного открытия.
4. **Порядок коммитов.** Правка черновиков стоит первой: ветка проверялась вместе с ней. Гейт кадров вошёл в коммит задачи 2, потому что исполняет и `RequestThread`.
5. **`gate-coverage.baseline.json` не менялся:** гейту на `_rune-harness` строка там не нужна, `check-gate-coverage` зелёный.

## Для следующих планов

- **27:** стор чата заявки не уведомляет, кадры с `origin: 'request'` общий `notifier` пропускает. Чат заявки на экране, если `requestThread.requestId === id` и `requestThread.phase === 'ready'`; окно активно - `chatRead.foreground`. Непрочитанное и заглушение: `requestChat.unread()` и `requestChat.mute()`, форма ответа `unread` уже проверяется.
- **27:** у ответов после объединения растёт `attentionRev`: повторно не уведомлять. По цели приходит один `request_chat_changed` и `request_status_changed`.
- **28:** `<RequestThread {request} repair={repairState} {isAdmin} {jumpSeq} />`. Высоту берёт у родителя (`height: 100%`). Стор один на приложение: монтировать одну вкладку и не вместе с `ChatShell`.
- **28:** для повторного перехода к тому же `jumpSeq` сначала передать `null`.
- **28:** `repair` брать из карточки. Место устройства в полосе обновляет она: сам чат по `entities_changed` ничего не перечитывает.
- **28:** `events_read` и `mute` до переноса отвечают 404. `RequestThread` в `not_migrated` их не зовёт, `ChatMuteToggle` надо скрыть.
- **28:** сотруднику нужны `request_chat_open`, `request_chat_events`, `request_chat_events_read`, `request_chat_people`, а также `im_*` ветки, `link_prefs_get` и список вложений заявки.

## Известные ограничения

- Если черновик не сохранился из-за разового сбоя, а сокет не рвался, копия при следующем запуске чата уходит без сравнения с версией другого ПК.
- После обрыва связи черновик открытой заявки не сохраняется на сервер, пока не придёт её новая сводка. Текст всё это время лежит в локальной копии.
- Если чат открыли уже после закрытия заявки, оставшаяся на ПК копия черновика удаляется без тоста.

## Не проверено

- Живое приложение: `RequestThread` пока нигде не показан (план 28). Высота, вид острова, прокрутка, фокус, просмотр файла из события и переход из тоста не смотрели.
- Объединение, закрытие и потеря доступа с настоящим сервером: только подставные ответы.
- Rust не менялся, cargo не запускался.
- RCH-01, RCH-08, RCH-13 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Шесть созданных файлов и три коммита на месте.
