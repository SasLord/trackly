---
phase: 57-link-requests
plan: 22
subsystem: link
tags: [link, requests, chat, thread, gates]
requires: ["57-10", "57-14", "57-18", "57-20", "57-21"]
provides:
  - "RequestThread (Link): вкладка «Чат» карточки заявки"
  - "@trackly/requests/chat/threadTexts: слова чата заявки, одни на Trackly и Link"
  - "Thread.jumpEvent: открыть ленту на событии"
  - "check-link-two-threads TT8-TT10 и check-link-requests LR23-LR26"
affects: [57-24, 57-25, 57-28, 57-30, 57-34]
tech-stack:
  added: []
  patterns:
    - "Лента смонтирована, только пока чат заявки на экране: уход сначала убирает её, потом отдаёт разделу «Чат»"
    - "Переход к месту исполняется один раз: уходя с «Чата», его стирает dropJump"
key-files:
  created:
    - link-ui/src/components/requests/RequestThread.svelte
    - packages/requests/src/chat/threadTexts.ts
  modified:
    - link-ui/src/components/requests/RequestCard.svelte
    - link-ui/src/lib/requestCard.svelte.ts
    - link-ui/src/lib/requestsNav.svelte.ts
    - packages/chat/src/components/Thread.svelte
    - packages/requests/src/chat/requestThreadStore.svelte.ts
    - packages/requests/src/chat/threadEvent.ts
    - ui/src/features/requests/chat/RequestThread.svelte
    - ui/src/features/requests/chat/RequestChatNotice.svelte
    - ui/scripts/_component-harness.mjs
    - ui/scripts/check-request-chat-tab.mjs
    - ui/scripts/check-request-chat-frames.mjs
    - ui/scripts/check-request-investigation.mjs
    - link-ui/scripts/check-link-two-threads.mjs
    - link-ui/scripts/check-link-requests.mjs
key-decisions:
  - "Место в ленте помнится у открытой заявки и забывается при переходе к другой, как у бесед"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 22: Чат заявки в Link Summary

**В карточке заявки Link есть вкладка «Чат» с той же лентой, что в Trackly; чат бесед и чат заявки не мешают друг другу и на настоящих экранах.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `bf0e02cb` | обёртка ленты, вкладка, переходы, место |
| 2 | `a14bad6d` | слова Trackly из общего файла, случай T1 |
| 3 | `b929b84b` | TT8-TT10, LR23-LR26, ожидание отложенного import в стенде |

## Как устроено

- Чат заявки открывается, когда вкладка на экране, и закрывается при уходе на «Информацию», «Чат» или «Модерацию». При возвращении он загружается заново на прежнем месте, черновик на месте.
- После объединения заявок прежнее место и номер из перехода не действуют: номера сообщений другие.
- Если уведомление обогнало список событий, перед переходом к событию список перечитывается.

## Результаты проверок

- `check-link-two-threads`: TT1-TT10, 25 мутантов красные под Node 20.11 и 24.21, самопроверка 43 с.
- `check-link-requests`: LR1-LR26, 250 мутантов красные под Node 20.11 и 24.21 (один из них - подтверждённый эквивалент), 75-81 с; до плана 224 мутанта и 68 с. Под Node 20 обычный прогон повторён 21 раз, красных нет.
- `check-request-chat-tab`: 22 мутанта, из них 6 новых. R3 в `check-request-investigation` проверен ручной порчей.
- `cargo test --test app_chat`, `request_chat_ws` и `request_chat_desktop`: 28 из 28.
- `pnpm --dir ui lint:pool`: 312 из 312, 576 с. Остальные гейты link-ui с самопроверками зелёные.
- `svelte-check` в ui и link-ui: 0 ошибок и предупреждений. Сборка Link проходит.
- Собранный Link на подставном сервере, headless Chromium, светлая и тёмная темы, 1000×700 и 720×500. Путь «Чат» - чат заявки - «Чат» и пять быстрых переключений: оба черновика и верхнее сообщение на месте с точностью до пикселя, поле ввода одно, отправка ушла в заявку.
- Там же просмотрены загрузка, пустая лента, объединённая, не перенесённая, ошибка, нет доступа, закрытая, меню, пересылка с переходом в беседу, файл и ссылка события. Прокрутки вбок и ошибок страницы нет.

## Deviations from Plan

- **[Rule 3] Стенд `_component-harness`:** `apiCall` каждый раз зовёт `import()`, и под Node 20 стенд не дожидался ответа. `check-link-requests` из-за этого краснел через раз и до плана (3 из 8 прогонов на `02c3a8a7`), а в CI стоит Node 20. Там же исправлена гонка поиска в LR3.
- **`Thread.jumpEvent`:** в пакете чата не было способа открыть ленту на событии снаружи. Trackly его не передаёт.
- **Файлы вне списка:** `requestsNav`, `requestCard`, `requestThreadStore` (экспорт `mergesIn`), `threadEvent` (`auditKey`), `RequestChatNotice`, гейты `check-request-chat-frames` и `check-request-investigation` (читают новое место слов).
- **Сниппет `chat` у `RequestCard` убран** вместе со стендом `RequestCardWithChat`: вкладка «Чат» есть всегда. Случаи LR3, LR13, LR16, LR19 обновлены под это, два мутанта про отсутствие вкладки заменены.
- **TT1-TT7** идут с настоящим `RequestThread`, но с одним `ChatShell`, а не всем App: часть случаев намеренно нарушает порядок признаков. Весь App - в TT8-TT10. Поле ввода во всех случаях заглушка.

## Не проверено

- Живой Link на Windows: WebView2, прокси, настоящий сервер. Обмен сообщениями между Link, браузером и десктопом вживую не пробовали; сервер держат тесты `app_chat`.
- Экран Trackly в браузере после переноса слов: проверены гейтами и типами.
- Направления Б и В, масштаб 200%, скринридер, WebKit.

## Замечено, не исправлено

- При 720×500 ленте остаётся 190px, а не около 350px, как в UI-SPEC §3.6: шапка карточки, вкладки и поле ввода занимают остальное. Сжатый вид полосы при этом действует.
- Поле ввода забирает фокус при открытии ленты, как в Trackly. Со стрелками по вкладкам это значит: «Чат» открылся, и фокус ушёл с вкладки в поле.

## Для следующих планов

- **24:** заглушение не показывать при `requestThread.phase === 'not_migrated'`; фазу знает стор, кнопка стоит в `.head` карточки.
- **25, 28, 30:** к сообщению вести `openRequest(id, { seq })`, к событию `openRequest(id, { auditId })`; повторный переход срабатывает.
- Новые слова чата заявки добавлять в `threadTexts.ts`, T1 сверяет их дословно.
- `resetRequests` по-прежнему сам закрывает чат заявки: LR3 проверяет это без открытой вкладки.
- LRQ-01 и RCH-07 остаются Pending: их закрывает живая проверка в конце фазы.

## Self-Check: PASSED

Файлы и три коммита из этого документа на месте.
