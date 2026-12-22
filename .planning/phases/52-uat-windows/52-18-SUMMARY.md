---
phase: 52-uat-windows
plan: 18
subsystem: chat-moderation-desktop
tags: [rust, tauri, specta, chatmod, desktop, parity-gate]
requires: [52-17, 52-40]
provides:
  - "18 команд Tauri chatmod_* и 18 общих хелперов build_chatmod_* (tauri_cmds/chat_moderation.rs)"
  - "HTTP-хендлеры http/chat_moderation.rs вызывают те же хелперы (один код, два транспорта)"
  - "DTO модерации с specta::Type; команды в collect_commands!, bindings.ts перегенерирован"
  - "Тесты десктопного пути chatmod_desktop (7) и роль-матрица Tauri-хелперов"
affects: [52-19, 52-36]
key-files:
  created:
    - crates/trackly-app/src/tauri_cmds/chat_moderation.rs
    - crates/trackly-app/tests/chatmod_desktop.rs
  modified:
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/tauri_cmds/mod.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/suites/server.rs
key-decisions:
  - "Хелпер build_chatmod_* принимает ModKey, а не пару (ModKey, Via): канал via выводится из ключа (ModKey::via), отдельный параметр был бы избыточным и мог бы разойтись с ключом"
  - "Команды берут identity через resolve_tauri_identity; подпись «Администратор (десктоп)» собирает сервис по via, адаптеры её не формируют"
  - "i64-поля DTO помечены #[specta(type = i32)] (как в dto/chat.rs): specta-typescript запрещает BigInt"
requirements: [ADM-03, ADM-04, ADM-05, ADM-06]
duration: ~45 мин
completed: 2026-12-22
---

# Phase 52 Plan 18: десктопные команды модерации chatmod_* Summary

Вся «Модерация» (18 операций) доступна в десктопном Trackly через Tauri-близнецов тех же хелперов, что обслуживают HTTP; режим десктопа живёт под ключом ModKey::Desktop, журнал подписывает канал.

## Что сделано

- **Хелперы и команды.** `tauri_cmds/chat_moderation.rs`: 18 `build_chatmod_*` (первая строка каждого - `authorize(ModerateChat)`) и 18 `#[tauri::command]`, которые берут identity через `resolve_tauri_identity` и ключ `ModKey::Desktop`. `Identity::trusted_admin()` не используется; без `user_id` сервис отвечает `Forbidden`.
- **HTTP на тех же хелперах.** Все 18 хендлеров `http/chat_moderation.rs` зовут `chatmod_cmds::build_chatmod_*` с `ModKey::Session` (как `http/link.rs` с `link_cmds`); поведение и прежние тесты 52-04..52-37 не менялись.
- **Регистрация.** 18 команд в `collect_commands!`; `ui/src/bindings.ts` перегенерирован тестом `export_bindings` (файл в .gitignore, в коммит не входит). Для specta на DTO добавлены `Type` и `#[specta(type = i32)]` на i64-полях.
- **Паритет.** Из `ROUTE_WITHOUT_CMD` удалены все 18 временных вердиктов chatmod_* (планы 04, 07, 09, 11, 13, 37, 17); в обоих списках файла chatmod_ больше нет, новых освобождений нет. `http_route_parity` (7 тестов) зелёный.
- **Файлы чужих бесед** по схеме trackly-att с `ModKey::Desktop` и «Скачать» через `chatmod_file_download_log` реализованы планом 37; здесь добавлена только команда журнала скачивания.

## Тесты

- `chatmod_desktop` (7, набор app_server): режим десктопа изолирован от браузерной сессии и обратно; подпись канала при lock=OFF (системный «Администратор»); подпись при lock=ON с единственным настоящим администратором (тот же человек, десктоп подписан «Администратор (десктоп)», браузер - его ФИО); отказ без `user_id` (get/set/log_list) без записей в журнал; чтение чужого сообщения и удаление чужого сообщения, via=desktop; рестарт (новый AppCtx на той же БД: mode_off с причиной restart, режим десктопа выключен); `conversations_list` без режима - `InvestigationOff`, в режиме - список, срок (`expiresAtUtc`) не продлён и журнал не вырос (подменяемые часы); набор команд сотрудника не содержит chatmod_ (CHT-11).
- `chatmod_tauri_helpers_role_matrix` (app_auth): Employee и Manager получают Forbidden на четырёх хелперах до обращения к сервису.
- Зелёные: export_bindings, app_gates (http_route_parity, suite_wiring), app_auth chatmod (19), app_server chatmod_desktop (7), `check-employee-api`, `check-transport-tauri`, `check-chat-section`, `cargo fmt --check`, `cargo clippy -p trackly-app --all-targets -D warnings`.

## Deviations from Plan

**1. [Rule 1 - сигнатура] Параметр `via: Via` у build_chatmod_* опущен.**
- **Причина:** сервис выводит канал из `ModKey` (`key.via()`, решение 52-03/52-07); отдельный `via` дублировал бы ключ и мог разойтись с ним. Хелперы без ключа (log_list, deleted_list, rooms_list, people_search) ключ не принимают, как и сервисные методы.
- **Эффект:** поведение то же, что требует план (via=desktop для десктопа, browser для сеанса).

**2. [Rule 3 - BigInt] `#[specta(type = i32)]` на i64-полях DTO** - без этого export_bindings падал с `BigIntForbidden`; приём из dto/chat.rs.

Помимо этого план выполнен как написан. Файлы ui/ не менялись (bindings.ts в .gitignore), поэтому полный проход check-*.mjs не требовался; профильные гейты выполнены.

## Checkpoints

Нет. Живая проверка десктопа не выполнялась (UAT закрывающим планом 52-36).

## Known Stubs

Нет.

## Threat Flags

Нет новых поверхностей: команды закрыты `authorize(ModerateChat)` в хелперах, identity - `resolve_tauri_identity` (T-52-18-01); подпись канала выводится на сервере из via (T-52-18-02); ключи Desktop и Session разные, тест изоляции (T-52-18-03).

## Commits

- 62cab932: feat(52-18): команды-близнецы chatmod_* и общие build_chatmod_* для двух транспортов
- 8c502e39: feat(52-18): регистрация chatmod_* в specta, снятие временных вердиктов паритета
- 0f3a4ff2: test(52-18): десктопный путь модерации - ключ, подпись канала, отказ без user_id, рестарт

## Self-Check: PASSED
