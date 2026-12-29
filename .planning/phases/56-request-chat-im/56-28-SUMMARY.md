---
phase: 56-request-chat-im
plan: 28
subsystem: ui
tags: [chat, requests, unread, employee, gate]
requires:
  - phase: 56-26
    provides: "RequestThread.svelte, requestChatApi"
  - phase: 56-27
    provides: "уведомления о чате заявки"
provides:
  - "вкладка «Чат» заявки на RequestThread"
  - "requestTargetHref и openRequestTarget с seq, parseRequestTarget"
  - "unreadStore по request_chat_unread, поле migrated"
  - "команды request_chat_* в списке сотрудника"
  - "гейт check-request-chat-tab"
affects: [56-29, 56-30, 56-32, 56-35, 56-36]
tech-stack:
  added: []
  patterns:
    - "Номер сообщения из ссылки действует один переход: страница держит его вместе с id заявки"
key-files:
  created:
    - ui/scripts/check-request-chat-tab.mjs
    - ui/scripts/fixtures/request-chat-tab/ThreadProbe.svelte
  modified:
    - ui/src/features/requests/RequestDetail.svelte
    - ui/src/features/requests/RequestsPage.svelte
    - ui/src/features/requests/requestTarget.ts
    - ui/src/features/requests/chat/unreadStore.svelte.ts
    - ui/src/features/requests/chat/ChatMuteToggle.svelte
    - ui/src/features/employee/EmployeeDevicesPage.svelte
    - ui/src/lib/platform/systemNotify.ts
    - ui/scripts/check-unread-store-behavior.mjs
    - ui/scripts/check-employee-api.mjs
    - ui/scripts/check-chat-ui.mjs
    - ui/scripts/check-chat-effects.mjs
    - ui/scripts/check-chat-notify-behavior.mjs
    - ui/scripts/fixtures/employee-allowed-commands.json
    - ui/package.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
key-decisions:
  - "Пока открыта вкладка «Чат», перечитывание той же заявки её не пересоздаёт"
  - "Колокольчик показывается только после ответа сервера migrated: true"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 28: переключение на новый чат заявки Summary

**Вкладка «Чат» показывает `RequestThread`, счётчики и заглушение берутся из `request_chat_*`. Старые маршруты `chat_*` работающий интерфейс больше не зовёт.**

До плана 30 перенос не подключён к запуску: вкладка показывает «Переписка ещё не перенесена», счётчиков и колокольчика нет. **Сборок до конца плана 30 не выпускать.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `69f11d73` | новый чат на вкладке, `seq` в ссылке |
| 2 | `66a3faa7` | счётчики, заглушение, команды сотрудника, гейты |

## Как работает

- Ссылка `#/requests?id=5&tab=chat&seq=12` открывает чат на сообщении. Номер принимается только целым больше нуля и только вместе с заявкой и вкладкой «Чат».
- Номер получает только своя заявка. После ухода с вкладки или к другой заявке переход не повторяется.
- Счётчик убывает, когда сервер принял прочтение. Открытие вкладки его не меняет.
- Подсказка колокольчика при выключенных оповещениях: «… Упоминания и ответы вам приходят всегда».

## Проверки

- Все шаги `lint`, 298: код 0 у каждого (пул из 4 процессов, пишущие в дерево - по одному, около 10 минут).
- `svelte-check` в `ui` и `link-ui`: 0 ошибок и предупреждений. Обе сборки и `link-ui lint`: код 0.
- `check-unread-store-behavior`: 14 мутантов пойманы, в том числе «открытие чата обнуляет счётчик активной заявки».
- `check-request-chat-tab` (новый, около 3 секунд): 14 мутантов пойманы, один признан равносильным. Проходит и под Node 20.11.0.
- `app_auth` целиком: 177 прошли, среди них `employee_allowed_fixture_sound`. `cargo fmt` и clippy этого набора: чисто.
- Фикстура команд сотрудника записана тестом (`TRACKLY_UPDATE_FIXTURES=1`), руками не правилась.
- Угроза T-56-28-01: случай L1. T-56-28-02: клиент переключён, маршруты уберёт план 30.

## Deviations from Plan

1. **[Rule 1] Чат пересоздавался при смене состояния заявки.** На каждое `request_status_changed` и своё действие карточка показывала «Загрузка заявки…» и убирала чат. Тогда при закрытии заявки не было бы тоста «Заявка закрыта. Черновик удалён.» (UI-SPEC §7.2), и лента теряла место. Теперь на вкладке «Чат» та же заявка перечитывается без этого экрана. На «Информации» всё как было.
2. **Разбор ссылки** вынесен в `parseRequestTarget`, чтобы проверять его гейтом.
3. **Новый гейт** `check-request-chat-tab`: повторный переход, пересоздание чата и скрытый колокольчик другие проверки не видят.
4. **`check-employee-api`** понимает помощника, который передаёт имя команды в `apiCall`; два новых мутанта.
5. **`check-chat-notify-behavior`** и комментарий в `systemNotify.ts` поправлены сверх списка файлов: первый подменял старый источник счётчиков, второй мешал проверке `grep`.
6. **`check-ws-resync-registry` и `check-request-access`** менять не пришлось, они зелёные.
7. **`setActiveChat` и `activeChatRequestId`** остались: их импортируют старые `RequestChat` и ветка `chat_message`. Счётчик они больше не трогают.

## Для следующих планов

- **29:** вместе с `RequestChat` убрать `setActiveChat` и `activeChatRequestId` из `unreadStore`, вызовы и мутанты про них в `check-unread-store-behavior`. Случай «просмотр двух из пяти оставляет 3» (U2) сохранить. `RequestDetail` от старых файлов уже не зависит.
- **29:** `check-chat-effects` держится только на `RequestChat`. C7, C10 и часть C6, C11 в `check-chat-ui` уже про новый код, их сохранить.
- **30:** шесть `chat_*` в `employee_ui_commands()` убрать и пересоздать фикстуру тестом, затем прогнать `app_auth` целиком.
- **30:** после переноса экран оживает при ресинке: счётчики и чат перечитываются сами.
- **32:** открывать найденное через `openRequestTarget(requestId, 'chat', seq)`. Повторный щелчок по тому же результату работает.

## Известные ограничения

- В десктопе при открытии чата уходит `im_draft_list`, которой там нет. Ошибка гасится в сторе, на черновик заявки не влияет.
- Если первый запрос счётчиков не удался, колокольчика нет до следующего удачного.
- Прочтение приходит без имени читателя, поэтому сводку перечитывают все, кому видна заявка (не чаще раза в 150 мс).

## Не проверено

- Живое приложение, браузер и Windows: вид, высота, прокрутка, фокус. До плана 30 на вкладке виден только экран «не перенесена».
- Переход по `seq` до самого сообщения вживую: новый гейт проверяет, что номер дошёл до чата, прокрутку исполняют гейты планов 25 и 26.
- Полный cargo-набор не гонялся: в Rust изменён только список в тесте.
- RCH-01, RCH-05, RCH-08 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Два созданных файла и два коммита на месте.
