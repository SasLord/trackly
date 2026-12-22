---
phase: 52-uat-windows
plan: 37
subsystem: chat-moderation
tags: [attachments, investigation-mode, download-log, trackly-att]
requires: [52-13]
provides:
  - "AttachmentService::open_for_moderation: файл сообщения чата для Admin в режиме"
  - "attachments_protocol::open_for_read_or_moderation: единый путь LAN /file, /thumb и trackly-att"
  - "ImModerationService::file_download_log, touch_mode; POST /api/v1/chatmod_file_download_log"
affects: [52-18]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_attachments.rs
  modified:
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/attachments_protocol.rs
    - crates/trackly-app/src/http/attachments.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/tests/suites/attachments.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - docs/adr/0003-chat-model-fts-delivery.md
decisions:
  - "open_for_moderation принимает не ключ, а ModState (результат require_mode): проверка режима и часы остаются в ImModerationService, реестр не дублируется в AttachmentService; роль Admin и владелец режима перепроверяются внутри"
  - "Обычная проверка идёт первой; к модерации переходят только при Forbidden/NotFound и роли Admin; при отсутствии режима возвращается прежняя ошибка (403/404), а не 409"
  - "Режим проверяется с Touch::No, продление (touch_mode) только после реально выданного файла"
  - "В журнале file_download: беседа, msg_created_at, msg_author_user_id, attachment_id; имени файла нет"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 37: файлы чужих бесед и журнал скачивания Summary

Администратор в режиме расследования открывает вложения чужой беседы по LAN (`/file`, `/thumb`) и через `trackly-att`; скачивание фиксируется отдельным явным вызовом `chatmod_file_download_log`, ограничение этого журнала записано в ADR 0003.

## Что сделано

- **Сервис.** `open_for_moderation` отдаёт файл любого сообщения чата (включая удалённые сообщения и убранные правкой файлы); строки или сообщения нет (стёрто навсегда) - 404. `authorize_im` и `open_for_read` не менялись.
- **Транспорты.** `open_for_read_or_moderation` вызывается и из `http/attachments.rs::serve` (ключ `ModKey::Session`), и из `attachments_protocol::serve` (`ModKey::Desktop`). Заголовки ветки участника не тронуты.
- **Журнал.** `file_download_log` (`require_active_caller_on` первым, `require_mode` вторым, запись в той же транзакции), маршрут `chatmod_file_download_log`; ADR 0003 пп. 8-9.
- **Гейты.** `im_caller_active_gate` TOTAL_MOD 15 / CHECKED_MOD 14; `im_changed_gate` вердикт «не публикует»; `http_route_parity` - временный вердикт ROUTE_WITHOUT_CMD (удаляет 52-18); роль-матрица `chatmod_file_download_log_role_matrix`.
- **Тесты** `chatmod_attachments` (10, набор `app_attachments`): без режима отказ на /file и /thumb; в режиме 200 с заголовками, равными ответу участника; файл удалённого сообщения и убранный правкой; Manager и Employee - отказ; стёртое навсегда - 404; журнал (409 без режима, нет имени файла, чужой id - 404); продление last_seen по управляемым часам и отказ после часа; десктопная ветка на уровне функции (ключ Desktop отделён от ключа сеанса).

## Мутационное доказательство

Убран `touch_mode` из `open_for_read_or_moderation`: красный `chatmod_attachments_viewing_a_file_extends_mode_last_seen`; откат `git checkout`.

## Deviations from Plan

**1. [Rule 3 - сигнатура] open_for_moderation принимает ModState, а не ModKey.** Сервис вложений не держит реестр режимов, а `with_chatmod` подменяет сервис модерации в тестах; передача результата `require_mode` исключает расхождение реестров. Эффект для поведения тот же.

**2. [Rule 3] Добавлены файлы, не названные в плане:** `dto/chat_moderation.rs` (DTO запроса журнала скачивания). `context.rs` не менялся.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет.

## Deferred Issues

- Команды Tauri для `chatmod_*` (в том числе журнал скачивания) - план 52-18; клиентский вызов журнала перед сохранением - клиентские планы.
- Просмотр файла (в отличие от скачивания) отдельной записью не фиксируется (Q4, ADR).
- `pnpm` гейты не запускались: UI-файлы не менялись.

## Threat Flags

Нет новой поверхности сверх плана (T-52-37-01..04: режим и роль серверно, тесты отказа; заголовки сравниваются с веткой участника; в журнале нет имени файла).

## Verification

- `app_attachments` целиком (113), `app_auth -- chatmod_file_download_log`, `app_gates -- suite_wiring im_changed_gate im_caller_active_gate http_route_parity` (71).
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, privacy-хук на каждом коммите.

## Self-Check: PASSED

- 1b16b915 feat(52-37): выдача файлов чужих бесед в режиме и журнал скачивания
- 6bb71846 test(52-37): выдача файлов чужих бесед: /file, /thumb, роли, заголовки, журнал скачивания
