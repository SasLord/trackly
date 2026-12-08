---
phase: 48-ui
plan: 26
requirements: [CHT-11, CHT-07, CHT-08, CHT-09, CHT-10]
key-files:
  created:
    - ui/scripts/check-chat-section.mjs
  modified:
    - ui/src/features/layout/EmployeeLayout.svelte
    - ui/scripts/check-employee-tabs.mjs
    - ui/scripts/fixtures/employee-tabs/cases.json
    - ui/scripts/check-employee-api.mjs
    - ui/scripts/fixtures/employee-allowed-commands.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - ui/package.json
    - ui/scripts/fixtures/gate-coverage.baseline.json
---

# Фаза 48 План 26: вкладка сотрудника, матрица команд, check-chat-section — Summary

Третья вкладка «Чат» у сотрудника с бейджем, 17 команд im_* и link_prefs_get в матрице ролей и фикстуре, новый гейт `check-chat-section` с охраной списка команд пакета чата.

## Что сделано

- `EmployeeLayout.svelte`: вкладка «Чат» после «Устройств» под `{#if !isTauri}`, `UnreadBadge` по `chatUnreadTotal()`, `startChatBadge()`/`stopChatBadge()` в `onMount` и его cleanup.
- `check-employee-tabs`: `MIN_TABS=3`, порядок «Заявки» → «Устройства» → «Чат», бейдж чата только внутри «Чат» и не в «Устройства», правило [T6] (isTauri и запуск бейджа); 5 новых мутантов, 3 кейса `/chat` в golden.
- `employee_ui_commands()` дополнен командами `im_*` (17) и `link_prefs_get` с payload (вымышленные данные, несуществующие беседы 999999: ответ структурированная ошибка без 401/403); фикстура пересоздана, `employee_allowed_fixture_sound` и вся `role_endpoint_matrix` (35) зелёные.
- `check-chat-section.mjs` (в `lint`, selftest + прогон): правила S1–S6 (маршруты, пункт без roles, фильтр isTauri, вкладка, нет `@tauri-apps`, порядок вызовов в ChatShell и chatBadge) и C1–C3 (все `.call(` в packages/chat с литералом и известным получателем; литералы и `apiCall('..')` из ui/src/features/chat ⊆ фикстура ⊆ `employee_ui_commands()`); минимум 10 литералов против вакуума; 15 мутантов пойманы.

## Отклонения

1. `check-employee-api`: резолвер не расширялся (слепота к `@trackly/chat/*` остаётся), только комментарий над ENTRIES; охрана переехала в `check-chat-section` (разрешено планом).
2. Команды `im_hide`, `im_pin`, `im_leave` и др. внесены в матрицу, хотя пакет чата их пока не зовёт (панели 48-31/32): C3 проверяет фикстуру ⊆ Rust для семейства im_*/link_prefs_*.
3. `check-chat-section` обходит файлы через `_roots.mjs` (гейт покрытия [C6] запрещает локальный readdirSync), поэтому добавлен ключ `chat-section: 45` в `gate-coverage.baseline.json`.

## Проверки

cargo fmt --check, role_endpoint_matrix 35/35, три гейта (chat-section, employee-tabs, employee-api) под Node 20 и TZ=UTC, svelte-check 0 ошибок, check-privacy. Живая проверка вкладки: UNVERIFIED (План 33).

## Для следующих планов

- Новая команда чата: литерал в `host.call`, затем строка в `employee_ui_commands()` и пересоздание фикстуры, иначе `check-chat-section` красный.
- Панели 48-31/32 могут вызывать `im_hide`/`im_pin`/`im_members_*`/`im_leave`/`im_transfer_author`: уже в матрице.

## Self-Check: PASSED
