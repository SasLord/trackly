---
phase: 55-conversation-kinds-access
plan: 08
subsystem: chat
tags: [rust, svelte, chat, attachments, access-control, idor]

requires:
  - phase: 55-01
    provides: "trackly_core::domain::chat::request_chat_can_access"
provides:
  - "chat_feed, chat_send, chat_mark_read, chat_set_muted, chat_discard_drafts отвечают постороннему 404 request"
  - "черновики чата заявки (MessageDraft) отвечают постороннему 404, по id вложения - 404 attachment"
  - "UI чата и загрузчик вложений трактуют NOT_FOUND и 404 как отказ доступа"
affects: [55-09, 55-10, 56]

tech-stack:
  added: []
  patterns:
    - "Черновик чата: сначала доступ, затем статус и тип заявки"

key-files:
  created: []
  modified:
    - crates/trackly-app/src/services/chat_service.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/tests/chat_access.rs
    - crates/trackly-app/tests/chat_http.rs
    - crates/trackly-app/tests/chat_mute.rs
    - crates/trackly-app/tests/chat_unread.rs
    - crates/trackly-app/tests/chat_send.rs
    - crates/trackly-app/tests/chat_drafts.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/attachments_draft.rs
    - packages/attachments/src/api.ts
    - ui/src/features/requests/chat/RequestChat.svelte
    - ui/src/features/requests/chat/ChatComposer.svelte

key-decisions:
  - "A3: 404 постороннему только на путях чата; вложения самой заявки и requests_get сохраняют 403"
  - "Отказы имеющему доступ не изменены: ad_register, закрытая заявка, чужие id черновиков, caller без user_id у персонала - прежний Forbidden"

requirements-completed: []  # RCH-02 остаётся Pending: его объявляют и планы 09-10

duration: 25min
completed: 2026-12-26
---

# Phase 55 Plan 08: Чат заявки отвечает постороннему 404 Summary

**Посторонний на путях чата заявки получает тот же ответ, что и на несуществующую заявку; решение о доступе принимает `request_chat_can_access`, а UI показывает «Нет доступа».**

## Performance

- **Duration:** около 25 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 13

## Accomplishments

- Пять маршрутов `chat_*`: постороннему и сотруднику без `user_id` - `NotFound request`; статус и тело по HTTP равны ответу после soft-delete той же заявки.
- `MessageDraft`: доступ проверяется раньше статуса и типа, поэтому закрытая чужая заявка неотличима от отсутствующей; пути по id вложения отвечают `NotFound attachment`.
- Сервис общий для HTTP и Tauri, отдельных правок транспортов нет.
- UI: три признака отказа включают `NOT_FOUND`; `uploadAttachment` считает 404/`NOT_FOUND` отказом доступа, а не сбоем сети, поэтому вызывается `checkClosed()`.

## Task Commits

1. **Task 1: chat_* и MessageDraft отдают 404** - `c842e147` (test, RED: 8 красных в `app_chat`, 3 в черновиках), `42c040b7` (feat, GREEN)
2. **Task 2: UI трактует NOT_FOUND как «Нет доступа»** - `c332aa7e` (feat)

## Verification

- `app_chat`: 50 passed; `app_attachments`: 118 passed; `app_auth -- chat_role_matrix_http`: 1 passed
- `app_gates`: 381 passed, 1 ignored
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- `pnpm --dir ui lint`, `ui svelte-check`, `ui build`, `link-ui lint`, `link-ui build`, `link-ui svelte-check`: все exit 0
- `chat_access_ad_register_has_no_chat` не изменён и зелёный
- Интерфейс в запущенном приложении не проверялся
- Полный прогон workspace не запускался (план 10)

### Мутационные проверки (на реальном исходнике, файл восстановлен)

- Проверка доступа черновика перенесена после статуса: краснеет `attachments_draft_upload_roles_and_status`.
- Убрана подмена на `attachment` для `MessageDraft`: краснеет `attachments_draft_stranger_not_found_by_id`.

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

None - plan executed exactly as written.

Добавлен тест `attachments_draft_stranger_not_found_by_id` (пути по id и по родителю из блока behavior).

## Issues Encountered

- `pnpm --dir ui lint` идёт около 10 минут из-за мутантных прогонов рун-харнесса.

## Known Stubs

Нет.

## Next Phase Readiness

- Планы 09 (матрица «вид x операция») и 10 (полный прогон и живая проверка) не затронуты.

## Self-Check: PASSED

- Изменённые файлы на месте
- Коммиты `c842e147`, `42c040b7`, `c332aa7e` есть в истории
