---
phase: 49-rich-editor
plan: 02
subsystem: attachments-im
tags: [rust, attachments, im, authorization]
requires: []
provides:
  - ParentKind::ImDraft / ImMessage ("im_draft" / "im_message")
  - RejectCode::TooMany ("too_many"), IM_DRAFT_MAX_FILES = 10
  - authorize_im в attachment_service (членство, окно видимости, приватность черновика)
  - текст отказа «Не больше 10 файлов в сообщении» в packages/attachments
affects: [49-04, 49-12]
tech-stack:
  added: []
  patterns: [лимит считается внутри writer.execute, права чата отдельной веткой authorize]
key-files:
  created: [crates/trackly-app/tests/im_draft_attachments.rs]
  modified:
    - crates/trackly-core/src/domain/attachments.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/tests/suites/attachments.rs
    - packages/attachments/src/rejectText.ts
    - packages/attachments/src/api.ts
decisions:
  - "ImDraft: parent_id = id беседы; ImMessage: parent_id = id сообщения (im_messages.id)"
  - "Права чата решает authorize_im по членству; роль Admin ничего не обходит"
  - "Для im-видов не пишутся audit-записи заявок и не шлётся AttachmentsChanged"
  - "Тесты подключены в suite app_attachments (autotests = false), а не отдельной целью"
metrics:
  tasks: 3
  completed: 2026-12-10
---

# Phase 49 Plan 02: серверный фундамент вложений чата

Файлы чата получили виды родителя `im_draft` и `im_message`: черновик виден только автору (включая другой ПК), лимит 10 живых файлов проверяется внутри писателя, сообщение читает участник беседы в окне `visible_from_seq`/`left_seq`.

## Что сделано

- Домен: `ParentKind::ImDraft/ImMessage`, `RejectCode::TooMany`, `IM_DRAFT_MAX_FILES`; в `rejectLine` ветка `too_many`.
- Сервис: `authorize_im` (ImDraft: Read/Attach/DeleteOwn активному участнику не в архивной беседе; DeleteAny/ManageDeleted запрещены; ImMessage: только Read в окне видимости, прямая загрузка запрещена всем). `list` и `open_for_read` фильтруют чужие файлы черновика. Лимит 11-го файла возвращает отказ `too_many`, удалённые не считаются.
- Тесты: 8 в `im_draft_attachments.rs` (через suite `app_attachments`, 86/86 зелёные), часть проверок идёт через `build_router` (список для участника, автора и админа).

## Deviations from Plan

**1. [Rule 3 - Blocking] Тест подключён в suite, а не отдельной целью**
- Проблема: `autotests = false`, цели `im_draft_attachments` нет.
- Исправление: `#[path]`-строка в `tests/suites/attachments.rs`. Проверочная команда: `cargo test -p trackly-app --test app_attachments`.

**2. [Rule 3] Клиентский тип кода отказа отсутствует**
- В `packages/attachments/src/types.ts` перечисления RejectCode нет (код строкой); обновлён комментарий в `api.ts`. Bindings не менялись (RejectCode не экспортируется).

Загрузка файла через HTTP multipart в новых тестах не гоняется (используется сервисный путь, как в attachments_draft.rs); список идёт через маршрут.

## Known Stubs

Нет.

## Threat Flags

Нет новых поверхностей сверх плана. Перенос файла черновика в сообщение (ImMessage) делает план 04.

## Verification

- `cargo test -p trackly-app --test app_attachments` : 86 passed
- `cargo clippy -p trackly-core -p trackly-app --all-targets -- -D warnings`: чисто; `cargo fmt --all`: чисто
- Не гонялись: pnpm lint/check (TS-изменение только строка в rejectText.ts и комментарий).

## Commits

- e155dc75 domain + rejectText
- 8069d810 attachment_service
- 7e7dcbaa tests

## Self-Check: PASSED
