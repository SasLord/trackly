---
phase: 56-request-chat-im
plan: 35
subsystem: testing
tags: [chat, requests, browser, stand, adr, svelte]
requires:
  - phase: 56-30
    provides: "перенос переписки подключён к запуску"
  - phase: 56-34
    provides: "заявки в «Удалённых» и «Журнале»"
provides:
  - "стенд stand_chat_access на базе версии 79 с настоящим переносом и режимом STAND_BREAK_MIGRATION=1"
  - "56-STAND-CHECK.md: 48 пунктов, пройденных в Chromium"
  - "раздел «Чат заявок (Фаза 56)» в ADR 0003"
affects: [56-36, 56-37, 57]
tech-stack:
  added: []
  patterns:
    - "Высоту общей стопки тостов ToastHost отдаёт переменной --toast-stack-h, стопка чата встаёт над ней"
    - "Обработчик blur редактора меняет состояние через queueMicrotask: поле убирают посреди перерисовки"
key-files:
  created:
    - .planning/phases/56-request-chat-im/56-STAND-CHECK.md
  modified:
    - crates/trackly-app/tests/stand_chat_access.rs
    - docs/TESTING.md
    - docs/adr/0003-chat-model-fts-delivery.md
    - docs/LINK-CLIENT.md
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/editor/FloatingMenu.svelte
    - packages/chat/src/editor/TableHandle.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/components/Thread.svelte
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/ChatToastHost.svelte
    - packages/chat/src/stores/edit.svelte.ts
    - packages/chat/src/policies/draftDoc.ts
    - packages/kit/src/components/ToastHost.svelte
    - ui/src/features/requests/RequestDetail.svelte
    - ui/eslint.config.js
key-decisions:
  - "Тост чата встаёт над общими тостами Trackly, а не заменяет их"
  - "Время в «Истории» заявки местное, как у строк вложений"
requirements-completed: []
completed: 2026-12-30
---

# Phase 56 Plan 35: проход чата заявок в браузере Summary

**Чат заявок пройден в Chromium на настоящем сервере с перенесённой базой: 48 пунктов, 40 прошли сразу, в 8 найдены и исправлены ошибки, среди них потеря черновика с другого ПК.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `7cb28f49` | стенд на базе версии 79, режим сорванного переноса, раздел в `docs/TESTING.md` |
| 2 | `01d1efb8` | `56-STAND-CHECK.md` |
| 3 | `d02185ce` | ADR 0003, `docs/LINK-CLIENT.md` |

## Deviations from Plan

### Auto-fixed Issues

Все восемь - [Rule 1 - Bug], найдены в Task 2, у каждой проверка в гейте с мутантом.

| Коммит | Ошибка | Причина | Гейт |
|---|---|---|---|
| `5c9dcf36` | нетронутое поле затирало черновик, пришедший с другого ПК | `setEditable` в TipTap по умолчанию шлёт `onUpdate` с прежним документом | `check-chat-send` S21 |
| `27f3ceb8` | `state_unsafe_mutation` при уходе из чата с курсором в поле | потеря фокуса меняла состояние посреди перерисовки | `check-chat-send` S21 |
| `1beef868` | лента не доезжала до низа на 28px, если картинка не загрузилась | прокрутка шла раньше замены картинки плиткой | `check-chat-feed` S5 |
| `35b2597f` | закрытие заявки во время правки молча её отменяло | поле отменяло правку раньше, чем ветка о ней спрашивала | `check-thread-session` V2 |
| `0e2d97f0` | в «Истории» заявки смешаны UTC и местное время | свой формат даты в карточке | `check-attachments-block` G10 |
| `ed803b3e` | тост «Черновик удалён» накрыт тостом «Ваша заявка выполнена» | две стопки в одном углу | `check-thread-session` V12 |
| `dd1fa959` | ошибка в консоли при потере доступа с открытым чатом, подписки не снимались | поле при уходе читало беседу, которой уже нет | `check-chat-edit` E19 |
| `1b2abe78` | дописанное при правке сообщения с файлом уходило отдельной строкой | курсор вставал после невидимого блока файла | `check-chat-edit` E20 |

`801726cd` - правка по итогам полного lint: `queueMicrotask` добавлен в список имён eslint, эффект `Thread` читает признак через derived.

Исправления поля ввода, правки и ленты лежат в `packages/chat` и действуют также в разделе «Чат» и в Link. Стенд дополнительно запускает `presence_ticker`: без него присутствие на экране не обновляется.

## Проверки

| Проверка | Итог |
|---|---|
| `ui lint`, 292 шага, пул из 4, три пишущих в дерево - по одному, на итоговом дереве | все с кодом 0 |
| `link-ui lint`, сборка `link-ui` | код 0 |
| `svelte-check` в `ui` и `link-ui` | 0 ошибок и предупреждений |
| `cargo clippy -p trackly-app --all-targets -- -D warnings`, `cargo fmt --check` | чисто |
| `app_gates` | 437 прошли, 0 упали |
| Стенд после работы | процессов нет, порты свободны |

Серверный код не менялся, поэтому `app_auth` не гонялся.

Справки о чате заявок в программе нет: поиск по `docs`, `ui/src/features/settings` и `README.md` дал только `docs/TESTING.md` и ADR 0001, 0003.

## Не проверено

Десктоп, Windows, Link, звук, уведомления ОС и браузера, копия настоящей базы, брошенная папка. Полный список - в шапке `56-STAND-CHECK.md`.

## Вопросы пользователю

1. Сотрудник, окно 1280×800: блок «Мои заявки» оставляет чату 318px, ленте 151px. Сжимать ли его, когда открыта заявка?
2. После «Удалить навсегда» имя файла остаётся в «Истории» заявки строкой «Приложен файл «…»». Стирать ли его?
3. При объединении автор целевой заявки второй раз получает «Ваша заявка принята в работу». Убирать ли?

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы на месте, все коммиты в ветке.
