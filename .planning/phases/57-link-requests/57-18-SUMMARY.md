---
phase: 57-link-requests
plan: 18
subsystem: link
tags: [link, requests, navigation, tabs, gates]
requires: ["57-07", "57-10", "57-16", "57-17"]
provides:
  - "requestsNav: вкладка, выбранная заявка, место в её чате; openRequest, closeRequest, showTab, currentTab, requestThreadVisible"
  - "Хост заявок Link (installLinkRequestsHost), запуск ленты и непрочитанного, resetRequests"
  - "Вкладка «Заявки» в шапке и пустой RequestsView (панель 320px и место карточки)"
  - "гейт check-link-requests (LR1-LR6)"
affects: [57-19, 57-20, 57-22, 57-25, 57-28, 57-30]
tech-stack:
  added: []
  patterns:
    - "«Модерация» накрывает вкладки, но вкладку не меняет: возврат сам ведёт туда, откуда пришли"
    - "Гейт исполняет настоящий App Link на стенде компонентов: Tauri, сокет и ответы сервера заглушены"
key-files:
  created:
    - link-ui/src/lib/requestsNav.svelte.ts
    - link-ui/src/lib/requestsHost.ts
    - link-ui/src/components/requests/RequestsView.svelte
    - link-ui/scripts/check-link-requests.mjs
  modified:
    - link-ui/src/lib/moderation.svelte.ts
    - link-ui/src/lib/chatBoot.svelte.ts
    - link-ui/src/lib/chatHost.ts
    - link-ui/src/components/moderation/ModerationScreen.svelte
    - link-ui/src/App.svelte
    - link-ui/src/components/ChatView.svelte
    - link-ui/scripts/check-link-moderation.mjs
    - link-ui/scripts/check-link-layout.mjs
    - link-ui/package.json
    - ui/scripts/check-chat-ui.mjs
    - packages/requests/src/chat/unreadStore.svelte.ts
key-decisions:
  - "Переход к месту (seq или auditId) без названной вкладки открывает «Чат»"
  - "Последняя открытая вкладка карточки при смене пользователя не сбрасывается: это привычка устройства, а не данные"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 18: Вкладка «Заявки» в шапке Link Summary

**В шапке Link две вкладки со своими счётчиками; обе живут всё время входа, а при смене пользователя заявки прежнего стираются.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `967dee74` | навигация, хост, запуск и сброс сторов |
| 2 | `ea3f89d5` | вкладки, `RequestsView`, `chatHidden` и `suspended`; гейты раскладки и модерации под две вкладки |
| 3 | `c37b5a0c` | гейт `check-link-requests`, подключён парой в `lint` |

## Как устроено

- `requestsNav.tab` меняет только `showTab`. `currentTab()` на «Модерации» возвращает `null`.
- «Чат» получает `chatHidden` на «Заявках» и «Модерации», `suspended` - только когда виден чат заявки.
- `resetRequests` стоит в очистке того же эффекта, что сброс аватаров. Если следующий пользователь уже вошёл, его лента и непрочитанное загружаются заново.
- Открытая заявка не входит в счётчик, только пока её «Чат» на экране, а окно видимо и в фокусе - как у бесед.

## Результаты проверок

- Условие плана: строка «A2: подтверждено» в `57-10-SUMMARY.md` есть.
- `check-link-requests`: LR1-LR6, 48 мутантов красные под Node 20.11 и 24.21, самопроверка около 27 с.
- `check-link-moderation --selftest`: 72 мутанта пойманы. `check-link-layout --selftest` и `check-link-two-threads` зелёные.
- `pnpm --dir link-ui lint`, `svelte-check` (631 файл, 0 ошибок и предупреждений) и `build` зелёные.
- `pnpm --dir ui lint:pool`: 312 из 312, 589 с. Первый прогон был красным на одном пункте, см. ниже.
- Собранный Link в headless Chromium с подставным сервером, 1000×700 и 720×500: шапка 48px, зазор 16px, линия у активной вкладки, панель 320px, карточке 400px в узком окне, стрелка переводит фокус, прокрутки вбок и ошибок страницы нет.

## Deviations from Plan

- **[Rule 3] `packages/requests/src/chat/unreadStore.svelte.ts`:** сброс непрочитанного был безымянным, теперь это `resetUnread`. Поведение прежнее. Файла нет в списке плана.
- **[Rule 3] `check-link-layout`:** правило L9 описывает эффект аватаров дословно, в него добавлен `resetRequests()`; якорь мутанта про цвет линии вкладки обновлён.
- **[Rule 3] `check-chat-ui`:** самопроверка упала в первом `lint:pool`: якорь мутанта искал безымянный сброс. Якорь исправлен в коммите задачи 3, поэтому на коммитах задач 1 и 2 эта самопроверка красная.
- Правки `check-link-moderation` вошли в коммит задачи 2, а не 3: иначе он был бы с красным гейтом.
- **LM23 сужено до «Модерации»:** прежде правило запрещало имена вроде `stateBar` во всём Link, а экран заявок у него теперь свой. В «Модерации» запрет прежний. Во всём Link закрытые маршруты запрещает LR5, а слово `requestsList` - `check-request-investigation`.
- Мутант «поздний ответ о непрочитанном» сначала не ловился: при смене пользователя запоздавший ответ отсекает и новый запрос. Добавлен случай «ответ пришёл после выхода».

## Не проверено

- Живой Link на Windows: WebView2, трей, фокус окна, настоящий сервер и смена учётной записи.
- Тёмная тема, направления Б и В и масштаб 200% для новой вкладки.
- Передача ленты чату заявки целиком: самого чата в Link ещё нет, проверено только, что `suspended` ставится вовремя.

## Для следующих планов

- **19, 20:** содержимое ставить в `<aside class="side">` и `<section class="card">` в `RequestsView`. Экран не размонтируется, поэтому данные брать из сторов, а не читать при показе. Обновление по событиям уже идёт, ленту запускать не нужно.
- Открывать заявку через `openRequest(id)`, закрывать через `closeRequest()`. Чат (`openRequestThread`) навигация сама не открывает.
- **22:** `requestsNav.jump` - просьба перейти к месту; `n` у каждого перехода новый. Условие показа ленты - `requestThreadVisible()`; оно ложно на «Модерации», «Чате» и «Информации».
- **25:** правило L1 в `check-request-search` запрещает слово `requestSearch` в `link-ui/src`; первый экран поиска его заденет.
- **28, 30:** щелчок по карточке чата ведёт через `openOwnConversation` или `showTab('chat')`. В трей пока уходит только число бесед.
- До первого ответа ленты роль - `employee`, поэтому у Администратора кнопки по роли появятся чуть позже остального.
- Новый стор пакета с данными пользователя добавлять в `resetRequests` (`chatBoot.svelte.ts`) и в LR3.
- LRQ-01 остаётся Pending: списка и карточки ещё нет.

## Self-Check: PASSED

Файлы и три коммита из этого документа на месте.
