---
phase: 56-request-chat-im
plan: 32
subsystem: ui
tags: [chat, requests, search, gate]
requires:
  - phase: 56-16
    provides: "маршрут request_chat_search"
  - phase: 56-28
    provides: "openRequestTarget(requestId, 'chat', seq)"
  - phase: 56-29
    provides: "один чат заявки в интерфейсе"
provides:
  - "секция «Заявки» в поиске раздела «Чат» браузерного Trackly"
  - "возможность хоста ChatHost.requestSearch: без неё нет ни секции, ни запросов"
  - "гейт check-request-search"
affects: [56-35, 56-36, 56-37]
tech-stack:
  added: []
  patterns:
    - "Пустая страница с hasMore: догрузку не предлагать, сказать о частичном просмотре"
key-files:
  created:
    - packages/chat/src/stores/requestSearch.svelte.ts
    - packages/chat/src/components/RequestSearchResults.svelte
    - ui/scripts/check-request-search.mjs
    - ui/scripts/fixtures/request-search/SearchProbe.svelte
  modified:
    - packages/chat/src/host.ts
    - packages/chat/src/components/SidebarPanel.svelte
    - packages/chat/src/components/MessageSearchResults.svelte
    - ui/src/features/chat/chatHost.ts
    - ui/scripts/check-chat-search.mjs
    - ui/scripts/_component-harness.mjs
    - ui/scripts/fixtures/employee-allowed-commands.json
    - ui/scripts/fixtures/gate-coverage.baseline.json
    - ui/package.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
key-decisions:
  - "После пустой страницы с hasMore кнопки «Показать ещё» нет: курсора у такой страницы нет, повтор дал бы тот же ответ"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 32: секция «Заявки» в поиске Summary

**В поиске раздела «Чат» под «Сообщениями» стоит секция «Заявки»: своя догрузка, своя ошибка и подсказка; щелчок открывает чат заявки на найденном сообщении. В Link секции нет.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `41e8f690` | стор, секция, поле хоста, общее «Ничего не найдено», команда в списке сотрудника |
| 2 | `f390a84e` | гейт `check-request-search`, 23 мутанта, правка стенда компонентов |

## Как ведёт себя догрузка

- Непустая страница с `hasMore` - есть «Показать ещё», следующая просится с `beforeId` последней находки.
- Пустая страница с `hasMore` - кнопки нет, показано «Просмотрена только часть истории. Введите три знака и больше…».
  Так бывает только у запроса из двух знаков.
- Страница сорвалась - найденное остаётся, «Повторить» просит её с того же места.

## Проверки

| Проверка | Итог |
|---|---|
| `lint`: 290 шагов пулом из 4 | 289 с кодом 0; `eslint` нашёл ошибку в пробе гейта. Исправлено, `eslint`, `prettier`, новый гейт и `check-gate-coverage` повторены: код 0 |
| `svelte-check` в `ui` и `link-ui` | 0 ошибок и предупреждений (до правки пробы) |
| сборки `ui` и `link-ui`, `link-ui lint` | код 0 |
| `check-request-search --selftest` | 23 мутанта пойманы, около 5 секунд |
| `check-chat-search --selftest` | 41 мутант, как ожидалось |
| `app_auth` целиком | 176 прошли |
| clippy `trackly-app --all-targets` с `-D warnings`, `cargo fmt --check` | чисто |
| Node 20.11.0: `check-request-search`, `check-chat-search`, `check-request-chat-tab` | проходят (без `--selftest`) |
| `{@html}` в секции, `requestSearch` в `link-ui/src` | нет |

Угрозы: T-56-32-01 - текст тремя узлами, гейт проверяет, что разметка остаётся текстом; T-56-32-02 - сброс при смене
пользователя, ответ в пути отбрасывается.

## Deviations from Plan

1. **[Rule 3] `request_chat_search` добавлен в `employee_ui_commands()` и в `employee-allowed-commands.json`.** Команда
   теперь есть в коде чата, и `check-chat-section` требует её в списке. Поэтому прогнан `app_auth`.
2. **[Rule 1] «Ничего не найдено» показывалось дважды.** Его рисовали и сайдбар, и секция «Сообщения», причём секция -
   даже при найденных беседах. Теперь только сайдбар. Правка действует и в Link.
3. **[Rule 3] `_component-harness.mjs`: вставка рядом с узлом без родителя ничего не делает,** как в браузере. Раньше
   стенд падал, когда `{#each}` получал новые строки.
4. **[Rule 2] Находки стираются при уходе из раздела.** Иначе под новым запросом на миг показалась бы прежняя выдача,
   а сообщение за это время могли удалить.
5. **`check-chat-search` поправлен в первом коммите,** а не во втором: без этого первый коммит был бы красным.

## Замечено, не исправлено

В секции «Сообщения» после пустой страницы с `hasMore` кнопка «Показать ещё» остаётся и шлёт тот же запрос. Так было до
плана; видно из кода и случая MS9, только для запроса из двух знаков на большой переписке. Решение то же, что у заявок.

## Для следующих планов

- 35, 37: вживую посмотреть вид секции, переход к сообщению и подсветку, «Сообщение недоступно» при пропавшем доступе.
- Новый гейт, который листает файлы через `walk`, нужно вписать в `perGate` файла `gate-coverage.baseline.json`.

## Не проверено

- Живое приложение, браузер и Windows; переход проверен до ссылки, не до ленты.
- Cargo гонялся только в объёме `app_auth` и clippy: серверный код не менялся, только тест.
- RCH-12 не отмечено Complete: им заняты планы 35-37.

## Self-Check: PASSED

Четыре созданных файла и оба коммита на месте.
