---
phase: 52-uat-windows
plan: 09
subsystem: chat-moderation
tags: [deleted-list, deleted-show, investigation-mode, journal, gate]
requires: [52-07]
provides:
  - "im_ops::deleted_list_on и deleted_body_on (только чтение)"
  - "ImModerationService::deleted_list и deleted_show"
  - "POST /api/v1/chatmod_deleted_list и chatmod_deleted_show (только Admin)"
affects: [52-18]
key-files:
  created:
    - crates/trackly-infra/tests/im_deleted.rs
    - crates/trackly-app/tests/chatmod_deleted_show.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/src/features/link/moderation/modApi.ts
decisions:
  - "deleted_show берёт ключ режима ModKey (как message_purge/message_delete): канал via для журнала идёт из режима, десктоп появится в 52-18"
  - "deleted_show продлевает срок режима (Touch::Yes): это чтение чужого содержимого, в отличие от удаления"
  - "Чужая беседа, неудалённое, стёртое навсегда и не-текстовое сообщения в «Показать» неотличимы от несуществующего (NotFound)"
  - "Курсор списка - id последней строки страницы; инфра разрешает его в (deleted_at_utc, id)"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 09: список удалённых и «Показать» Summary

Администратор всегда видит список удалённых сообщений (метаданные, без тела), а текст открывается только в режиме расследования и оставляет в журнале запись `deleted_show` без текста.

## Что сделано

- **infra (`im_ops`).** `deleted_list_on`: `kind = text`, `deleted_at_utc NOT NULL`, `purged_at_utc IS NULL`, новые удалённые сверху, курсор по `(deleted_at_utc, id)`, фильтр по названию беседы, участникам и автору (`tr_fold`), признак «удалил администратор» = удаливший не равен автору, число вложений по всем строкам `attachments` сообщения. Тело в выборку не входит. `deleted_body_on`: проверка беседы/удалённости/стёртости, тело из снимка `im_message_revisions` с `deleted = 0` и максимальным `rev` (нет снимка - пустой документ), вложения через `attachments_of_docs_on` плюс хеш и признак «убрано правкой»; id из документа без строки возвращаются как недоступные.
- **Сервис.** `deleted_list`: `authorize`, `require_active_caller_on` первым, режим НЕ нужен (D-09), 50 на страницу, потолок 200. `deleted_show`: `authorize`, `require_active_caller_on`, затем `require_mode(Touch::Yes)`, тело и запись `deleted_show` (`msg_created_at`, `msg_author_user_id`, `mode_id`) в одной транзакции писателя. «Файла на диске нет» определяется по `store.blob_path(..).is_file()` после коммита.
- **Маршруты и гейты.** Хендлеры `chatmod_deleted_list` / `chatmod_deleted_show`; роль-матрица (401/403/200, 409 для «Показать» без режима); `im_caller_active_gate` TOTAL_MOD 9 / CHECKED_MOD 8; `im_changed_gate` вердикт `deleted_show` (не публикует), PUBLISHING_MOD остаётся 2; два временных вердикта в `http_route_parity` (удаляет 52-18).
- **Тесты.** infra `im_deleted` (7): порядок, пагинация, фильтр, стёртое, живой снимок, пустой снимок, вложения (убранные и без строки), чужая беседа. app `chatmod_deleted_show` (8): стирание без режима и «Показать» 409 одним тестом, список без режима с метаданными и без текста/имён файлов, 409 без текста и без записи журнала, текст последней версии после правки, вложения (убрано правкой, файла нет), ровно одна запись журнала на нажатие без текста, стёртое отсутствует и 404, повторный 409 после выключения режима, живое и чужая беседа - 404.

## Мутационное доказательство

`require_mode` в `deleted_show` заменён заглушкой состояния режима: красными стали `..._without_mode_gives_no_text`, `..._purge_needs_no_mode_but_show_does`, `..._after_mode_off_is_conflict_again`. Первая попытка мутации (`registry.check`) осталась зелёной, потому что `check` тоже требует активный режим, поэтому использована полная подмена. Откат подтверждён `git checkout` файла.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Поле `query` в запросе списка**
- **Issue:** `DeletedListRequestDto` не имел поля для фильтра «Беседа или автор», требуемого планом.
- **Fix:** добавлено `query: Option<String>` в Rust-DTO и `query?: string` в `DeletedListRequest` (`modApi.ts`).
- **Files:** `crates/trackly-app/src/dto/chat_moderation.rs`, `ui/src/features/link/moderation/modApi.ts`.
- **Commit:** 1533e45c

**2. Сигнатура `deleted_show` принимает `ModKey`** (как у 52-07), не в плане, но необходима для канала `via` журнала.

**3. Тест фильтра в app-слое.** Запрос по имени участника совпадает с беседой (участник состоит в комнате), поэтому в `chatmod_deleted_show` фильтр проверяется по названию беседы и «никого такого»; фильтр по автору покрыт в infra-тесте `list_paginates_by_cursor_and_filters`.

## Deferred Issues

- Полный `pnpm --dir ui lint` не запускался (правило фазы): изменена одна строка типа в `modApi.ts`, проверена `prettier --check`.
- Команды Tauri для двух маршрутов появятся в 52-18; до тех пор вердикты паритета временные.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет. Вкладка «Удалённые сообщения» в UI - отдельный план.

## Threat Flags

Нет новой поверхности сверх плана: T-52-09-01..04 закрыты (require_mode после активности вызывающего, список без тел, запись в той же транзакции, проверка беседы/удалённости).

## Verification

- `infra_tests -- im_deleted im_purge` (21), `app_server -- chatmod_` (36), `app_gates -- im_changed_gate im_caller_active_gate suite_wiring http_route_parity` (71), `app_auth -- chatmod` (7).
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, privacy-хук на каждом коммите.
- `--list`: `im_deleted` 7, `chatmod_deleted_show` 8.

## Self-Check: PASSED

- 09fbc1d8 feat(52-09): запросы списка удалённых и тела из последнего живого снимка
- 1533e45c feat(52-09): список удалённых и «Показать» с серверным требованием режима
- 5e63a1df test(52-09): список удалённых и «Показать»: режим, журнал, вложения, стёртые
