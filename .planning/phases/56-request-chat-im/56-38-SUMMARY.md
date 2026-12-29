---
phase: 56-request-chat-im
plan: 38
subsystem: api
tags: [chat, requests, http, tauri, roles, link]
requires:
  - phase: 56-08
    provides: "RequestChatService (ctx.request_chat) и dto::request_chat"
provides:
  - "POST /api/v1/request_chat_{open,events,events_read,unread,people,mute} и одноимённые команды Tauri"
  - "build_request_chat_* - общие хелперы двух транспортов"
  - "request_chat_role_matrix_http; request_chat_support подключён в role_endpoint_matrix"
affects: [56-20, 56-26, 56-30, 56-36]
tech-stack:
  added: []
  patterns:
    - "build_* принимает тот же DTO, что и маршрут; команда собирает его из плоских аргументов"
key-files:
  created:
    - crates/trackly-app/src/http/request_chat.rs
    - crates/trackly-app/src/tauri_cmds/request_chat.rs
  modified:
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/src/tauri_cmds/mod.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/tauri_flat_args_gate.rs
    - crates/trackly-app/tests/tx_atomicity_gate.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/link-app/src/api_proxy.rs
key-decisions:
  - "Маршруты request_chat_* в im_kind_matrix стоят исключениями: они принимают номер заявки, а не id беседы"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 38: маршруты и команды request_chat_* Summary

**Шесть операций чата заявки открыты браузеру и десктопу через одни и те же `build_request_chat_*`; посторонний получает 404 на каждой операции с номером заявки, прокси Link их не пропускает.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `c36363cf` | маршруты, команды, регистрация, строки гейтов |
| 2 | `d86591e0` | матрица ролей, тест отказа в прокси Link |

## Проверки

| Проверка | Итог |
|---|---|
| `export_bindings` | 1 прошёл, в `ui/src/bindings.ts` все шесть команд (файл в `.gitignore`, в коммит не входит) |
| `app_auth`, фильтр `role_endpoint_matrix::request_chat` | 1 прошёл |
| `app_gates`, 12 гейтов плана | 201 прошёл, у каждого гейта есть тесты в выводе |
| `app_server`, `im_kind_matrix::` | 6 прошли |
| `link-app`, фильтр `api_proxy` | 8 прошли |
| svelte-check `ui` с новыми типами | 0 ошибок |
| `cargo fmt --check`, clippy `trackly-app` и `link-app` `--all-targets -D warnings` | чисто |

Матрица: 6 операций x Администратор, Менеджер, автор, участник, посторонний, без сессии. Ответ обязан быть
`application/json`, тело сверяется с ответом `build_*`. У 404 проверяется `entity = "request"`: отсутствующий
маршрут тоже отвечает 404 в JSON, но с `entity = "api_route"`.

Разовая порча исходника, три поломки: убран маршрут `people`; обработчики `mute` и `events_read` ничего не
пишут. Матрица поймала все три. Первая её версия пустой `mute` у имеющих доступ не замечала (запись делал
следом десктопный путь), поэтому база теперь сверяется сразу после HTTP-вызова.

## Deviations from Plan

1. **[Rule 2] Изменён `tauri_flat_args_gate.rs`, его нет в списке плана:** новый файл команд внесён в `FILES`,
   иначе гейт его не проверял бы.
2. **`im_kind_matrix`:** операции записаны исключениями с причиной, а не строками матрицы. Инвентарь теперь
   читает и `request_chat.rs`, новый маршрут `request_chat_*` без вердикта его красит.
3. **`tx_atomicity_gate`:** строки добавлены только `events_read` и `mute`; остальные четыре команды не пишут.

## Для следующих планов

- Клиент шлёт плоские ключи: `requestId`, `upToAuditId`, `muted`. У `request_chat_unread` тело не читается.
  `events_read` и `mute` отвечают `null`.
- Лишний ключ в теле HTTP отклоняется (`deny_unknown_fields`).
- `employee_ui_commands` и `employee-allowed-commands.json` не менялись: интерфейс этих команд ещё не зовёт.
  Их дополняет план, который подключает вкладку «Чат» у сотрудника.

## Не проверено

- Сами команды через `invoke` в живом десктопе: тест вызывает `build_*`, форму аргументов сверяет гейт.
- Живое приложение и браузер, весь workspace тестов и полный `pnpm lint` (план 36).
- RCH-01, RCH-05, RCH-08 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Созданные файлы и коммиты `c36363cf`, `d86591e0` на месте.
