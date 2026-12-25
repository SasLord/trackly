---
phase: 53-debt-overlay-spike
plan: 05
subsystem: api
tags: [printers, snmp, partial-result, tauri, axum, svelte]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Атомарное создание принтера и транзакционный долг (53-02, 53-04)"
provides:
  - "PrinterAdmitReport { created, failed } и PrinterAdmitFailure { ip, error_code, error_message }"
  - "printers_admit (Tauri и HTTP) отдаёт частичный результат"
  - "Окно поиска принтеров показывает несозданные адреса с причинами"
affects: [53-12]

tech-stack:
  added: []
  patterns:
    - "Пакетная операция без общей транзакции: ошибка элемента накапливается в отчёте, внутренние тексты заменяются общими"

key-files:
  created: []
  modified:
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/src/tauri_cmds/printers.rs
    - crates/trackly-app/src/http/printers.rs
    - crates/trackly-app/tests/printers_admit.rs
    - crates/trackly-app/tests/audit_author_p2.rs
    - ui/src/features/printers/api.ts
    - ui/src/features/printers/DiscoveryModal.svelte
    - ui/src/features/printers/PrintersPage.svelte

key-decisions:
  - "Занятый IP идёт в failed с кодом Duplicate, а не пропускается молча"
  - "Причина Conflict показывается только если содержит кириллицу; латинский текст ограничения SQLite заменяется общим"
  - "Частичный результат не вызывает onSuccess (он закрывает окно): добавлен колбэк onPartial, обновляющий только список"

patterns-established:
  - "admit_one возвращает Result<Option<Dto>>, цикл только раскладывает исход по created и failed"

requirements-completed: []

duration: около 30min
completed: 2026-12-25
---

# Phase 53 Plan 05: Частичный результат приёма принтеров Summary

**Пакетный приём принтеров по IP больше не обрывается на первом сбое: сервер возвращает созданные принтеры и список «адрес, код, причина», а окно поиска показывает это пользователю.**

## Выполнено

- Сервер: `build_printers_admit` возвращает `PrinterAdmitReport`; проверка прав `MutatePrinters` осталась до цикла; общей транзакции на пакет нет, каждый принтер создаётся атомарно.
- Ошибки адреса: занятый IP даёт «Принтер с этим адресом уже существует»; внутренние ошибки и сырые тексты SQLite заменяются общими русскими фразами; community в отчёт не попадает.
- UI: при непустом `failed` окно остаётся открытым, показывает «Заведено: X, не заведено: Y» и список причин; заведённые и занятые адреса снимаются с выбора и блокируются в таблице; кнопка «Отмена» становится «Закрыть».
- Рассылки для созданных принтеров не менялись: их шлёт `create_with_printer_block` на каждый принтер.

## Коммиты

1. Task 1 (RED): `61a49ac7` — test(53-05): красные тесты частичного результата
2. Task 1 (GREEN): `c9221ae9` — feat(53-05): сервер отдаёт частичный результат
3. Task 2: `16917b8c` — feat(53-05): окно поиска принтеров показывает результат

RED-состояние — ошибка компиляции тестов (типа `PrinterAdmitReport` ещё не было), а не падение проверок.

## Прогнанные проверки

| Команда | Результат |
|---|---|
| `cargo test -p trackly-app --test app_cartridges printers_admit` (TRACKLY_SNMP_MOCK=1) | 9/9 |
| `cargo test -p trackly-app --test app_devices` (AD/SNMP mock) | 292/292 |
| `cargo test -p trackly-app --test app_gates` (AD/SNMP mock) | 367 прошло, 1 ignored |
| `cargo test -p trackly-app --test export_bindings` | 1/1 |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | чисто |
| `cargo fmt --all -- --check` | чисто |
| `pnpm --dir ui svelte-check` | 0 ошибок, 0 предупреждений |
| `pnpm --dir ui lint` | код 0 |
| `pnpm --dir ui build` | код 0 |

## Отклонения от плана

**1. [Rule 3 - Blocking] Изменён `PrintersPage.svelte`, которого не было в списке файлов.**
`onSuccess` родителя закрывает окно, поэтому добавлен колбэк `onPartial` (план это допускал). Коммит `16917b8c`.

**2. [Rule 1 - Bug] Сбой чтения уже созданного принтера.**
Ошибка `get_by_device_id` после коммита создания попала бы в `failed` с текстом «внутренняя ошибка», хотя запись в БД есть. Для этого случая текст явный: «Принтер заведён, но его данные не прочитаны — обновите список». Тестом не покрыто (воспроизвести без подмены репозитория нечем). Коммит `c9221ae9`.

**3. Уточнения.** Занятые адреса (код Duplicate) тоже снимаются с выбора, не только созданные. `specta_export.rs` менять не пришлось. `ui/src/bindings.ts` регенерирован, но он в `.gitignore` и не коммитится. Добавлены два теста сверх плана: невалидный адрес в середине пакета и ошибка БД на одном адресе.

## Не проверено

- Окно результата в работающем приложении (десктоп и браузер) — по плану это 53-12.
- Полный `cargo test --workspace` не запускался.

## Замечено вне рамок плана (не исправлялось)

- Проверка занятого IP при ошибке чтения списка считает адрес свободным и смотрит только первые 10 000 принтеров; проверка и вставка не в одной транзакции, поэтому два одновременных приёма одного IP теоретически могут создать дубль. Поведение существовало до этого плана.

## Замечание по DBT-02

Требование DBT-02 закрывают несколько планов фазы; этим планом оно не помечается выполненным.

## Self-Check: PASSED

Коммиты `61a49ac7`, `c9221ae9`, `16917b8c` присутствуют в `git log`; изменённые файлы на месте.
