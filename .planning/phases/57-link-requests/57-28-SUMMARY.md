---
phase: 57-link-requests
plan: 28
subsystem: chat
tags: [chat, requests, notifications, gates]
requires: ["57-01", "57-27"]
provides:
  - "decideNotify: поводы чата и заявок, scope 'chat' | 'request', выключатель на каждый повод"
  - "notifyPrefsFrom - единственный перевод LinkPrefs в настройки политики"
  - "Карточки заявок: request_new, request_status, request_event, строка «Заявка №118 · Ремонт»"
  - "summarize(events, requests) - одна сводка на беседы и заявки"
affects: [57-29, 57-30, 57-31, 57-32]
tech-stack:
  added: []
  patterns:
    - "Выключенное упоминание: decideNotify отвечает demoted, потребитель меняет вид карточки на 'message'"
key-files:
  created:
    - packages/chat/src/policies/notifyPrefs.ts
  modified:
    - packages/chat/src/policies/notifyPolicy.ts
    - packages/chat/src/policies/notifyCards.ts
    - packages/chat/src/components/NotifyCard.svelte
    - packages/chat/src/stores/notifier.svelte.ts
    - link-ui/src/lib/notifyBridge.svelte.ts
    - ui/src/features/chat/chatNotify.svelte.ts
    - ui/src/features/requests/chat/chatNotifications.svelte.ts
    - ui/scripts/check-chat-notify-policy.mjs
    - ui/scripts/check-chat-notifier-behavior.mjs
    - ui/scripts/check-chat-open-context.mjs
    - ui/scripts/check-chat-browser-notify.mjs
    - ui/scripts/check-request-notify.mjs
    - ui/scripts/check-avatar-notice.mjs
    - ui/scripts/fixtures/chat-notify/cases.json
key-decisions:
  - "Пакет чата не знает подписей типов заявок (импорт @trackly/requests запрещён B7): в request.type кладётся готовая подпись «Ремонт», а не код"
  - "Карточка нового статуса получает свой ключ: срок показа отсчитывается заново"
  - "Если новое и в беседах, и в заявках, у сводки нет одной цели: targetConvId = null"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 28: Политика и карточки уведомлений заявок Summary

**Девять выключателей поводов действуют в Link и Trackly, а уведомление заявки рисует та же карточка, что и чат. Сами события заявок в Link ещё не подключены (план 29).**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `8100299c` | группы поводов, `notifyPrefsFrom`, потребители и гейты |
| 2 | `431b0706` | виды карточек заявок, складывание, сводка, системные тексты |

## Правила

| Повод | Включён | Выключен | Включён, заглушено | Выключен, заглушено |
|---|---|---|---|---|
| Сообщение | обычное | молчит | молчит | молчит |
| Упоминание, ответ, правка с упоминанием | «зовут» | обычное сообщение | «зовут» | молчит |
| Реакция | без звука | молчит | молчит | молчит |
| Новая заявка | обычное | молчит | обычное | молчит |
| Смена статуса (и итог), прочее событие | обычное | молчит | молчит | молчит |

- Новая заявка показывается и при открытой заявке.
- «Вас добавили в комнату» и «Ваше фото» гасит только общий выключатель.
- В Trackly сообщения заявок слушают группу «Заявки», раздел «Чат» - группу «Чат».

## Результаты проверок

- `check-chat-notify-policy`: 36 мутантов красные (было 17). Таблица всех девяти выключателей - [P19], перевод настроек - [P21], складывание и обрезка - [P22]; тексты §9.1, §9.4, §9.5 - в фикстуре.
- С самопроверкой зелёные: `check-chat-notifier-behavior` (20 мутантов), `check-chat-open-context` (23), `check-request-notify` (50), `check-avatar-notice` (29), `check-chat-browser-notify` (15).
- `pnpm --dir ui lint:pool`: 314 из 314, 572 с. `pnpm --dir link-ui lint`: зелёный, 140 с.
- `svelte-check` в `ui` и `link-ui`: 0 ошибок и предупреждений.
- Прежние ожидания текстов чата в фикстуре не менялись.

## Deviations from Plan

- **[Rule 1 - Bug]** `route` в `notifier.svelte.ts` узнавал складывание по длине стопки. Замена статуса длину не меняет, и учёт новой карточки стёрся бы. Теперь сравнивается ключ, учёт снятой карточки удаляется. Коммит `431b0706`. Своего случая в гейте нет: карточек статуса в стопке до плана 29 не бывает.
- **`demoted`** в ответе политики и **`eventText`** в карточке (текст события у статуса) в interfaces плана не было.
- `notifyLife.ts` менять не понадобилось: новых видов нет в списке «до закрытия», срок закреплён фикстурой.
- Фикстура `chat-notify/cases.json` в списке файлов плана не значилась; `check-chat-browser-notify` правлен уже в задаче 1: якорь его мутанта переехал в `notifyPrefs.ts`.
- Меткам и строке «где» карточки добавлен `overflow-wrap: anywhere`, общий для чата и заявок: в метку статуса теперь попадает введённый текст.
- `lint:pool` дольше предела одной команды, шёл отдельным процессом; конца дождались, код 0.

## Не проверено

- Вид карточки в живых Link и Trackly: снимков не делалось.
- Node 20: на этой машине не найден, гейты шли только под Node 24.21.

## Для следующих планов

- **29:** у карточки заявки `convKind: 'dm'` (иначе аватар комнаты), `request.type` - через `requestTypeLabel`, текст события статуса - в `eventText`, комментарий итога - в `text`, текст прочего события - в `text`.
- **29:** `raise` в `notifier` сейчас всегда передаёт `scope: 'chat'`; новому входу нужен `'request'` и та же замена вида при `demoted`. Проверить гейтом замену статуса: старая карточка ушла, новая снимается.
- **30:** `summarize(events, requests)` принимает заявки уже без заглушённых и выключенных. `emitSummary` и `recountSummaries` собирают `summary` по полям: дописать `requests` и `targetRequest`. Сейчас `recountSummaries` снимает сводку при `messages === 0`, даже если в ней есть заявки.
- **31:** окно настроек Link пишет прежнее `notifReactions`: переключатель меняет реакции обеих групп после ответа сервера.
- **32:** тосты Trackly «Новая заявка» и «Ваша заявка …» своих выключателей ещё не читают.
- LRQ-05 и LRQ-08 остаются Pending.

## Self-Check: PASSED

Файлы и два коммита из этого документа на месте, удалённых файлов нет.
