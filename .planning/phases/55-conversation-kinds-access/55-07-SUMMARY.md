---
phase: 55-conversation-kinds-access
plan: 07
subsystem: chat
tags: [rust, im, chat, attachments, moderation, access-control, idor]

requires:
  - phase: 55-04
    provides: "im_access::access_on и moderated_conversation_on"
  - phase: 55-06
    provides: "доступ путей ImService через вычислитель"
provides:
  - "authorize_im и im_left_files_on берут доступ из access_on"
  - "пути по id вложения отвечают постороннему NotFound attachment"
  - "open_for_moderation и маршруты chatmod_* по id ограничены диалогами и комнатами"
  - "тесты вложений и расследования для бесед заявки и объявления"
affects: [55-08..55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Нет доступа: Dialog/Room - прежний Forbidden, Request/Announcement - NotFound пути"
    - "Расследование: проверка вида после активности и режима, до чтения содержимого и журнала"

key-files:
  created: []
  modified:
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/tests/im_attachments.rs
    - crates/trackly-app/tests/chatmod_mode.rs

key-decisions:
  - "Закрытая заявка: черновые файлы не читаются и не загружаются (403), файлы сообщений читаются"
  - "chatmod_people_search для немодерируемого вида отвечает как для отсутствующей беседы: без Автора и участников"

requirements-completed: []  # RCH-02 остаётся Pending: его объявляют и планы 08-10

duration: 11min
completed: 2026-12-26
---

# Phase 55 Plan 07: Вложения и расследование по общему правилу доступа Summary

**Вложения чата берут доступ из `access_on`, а расследование администратора видит только диалоги и комнаты: чужой или закрытый объект отвечает так же, как отсутствующий.**

## Performance

- **Duration:** около 11 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- Автор заявки без строки членства загружает и читает файлы беседы заявки; до этого получал 403.
- Постороннему list, history, upload, file, thumb, delete, restore, purge и протокольный путь отвечают 404, равным ответу на отсутствующий id.
- У сообщения беседы заявки доступ проверяется раньше намерения, поэтому restore и purge не выдают существование.
- Вложения объявления закрыты всем, включая Администратора в режиме расследования.
- Маршруты `chatmod_*` по id беседы, сообщения и вложения не расширились на новые виды и не пишут журнал при отказе.
- Для диалогов и комнат прежние ответы, включая 403 вложений.

## Task Commits

1. **Task 1: вложения новых видов** - `9c0d0fad` (test, RED: 4 красных), `0e5900d8` (feat, GREEN)
2. **Task 2: расследование только для модерируемых видов** - `7be4301f` (test, RED), `0a5b5514` (feat, GREEN)

## Verification

- `app_attachments`: 117 passed, 0 failed
- `app_server -- im_ chatmod_`: 412 passed, 0 failed
- `app_gates -- im_`: 77 passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- `member_row_on` в `attachment_service.rs`: 0
- Полный прогон workspace не запускался (граница волны)

### Мутационные проверки (на реальном исходнике, файлы восстановлены)

- Отключена подмена на `attachment` в путях по id: краснеют тесты постороннего и объявления.
- `open_for_moderation` без проверки вида: краснеет тест объявления.
- Отказ вида заменён на `Forbidden`: краснеют те же тесты постороннего и объявления.
- Гейты расследования сняты по одному: краснеют `message_purge`, `message_delete`, `deleted_show`, `history`, `message_info`, `revisions`, `file_download_log`, `people_search`.
- Гейт `conversation_open` при снятии оставляет тест зелёным: тот же отказ уже даёт SQL-фильтр вида в `conversation_mod_row_on` (план 04). Оставлен вторым слоем.
- `author_assign` и `room_*` отказывают через `room_row_on` (как и ожидал план), покрыты тестом.

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical] chatmod_people_search не был в списке путей**
- **Found during:** Task 2
- **Issue:** путь принимает id беседы и отдавал `isMember` по строкам `im_members` беседы любого вида.
- **Fix:** для немодерируемого вида участники и Автор считаются пустыми, как для отсутствующей беседы.
- **Files modified:** `im_moderation_service.rs`, `chatmod_mode.rs`
- **Committed in:** `0a5b5514`

## Issues Encountered

Нет.

## Known Stubs

Нет.

## Next Phase Readiness

- В `trackly-app/src/services` вызов `member_row_on` остался только в `resolve_mentions_on` (проверка упомянутого, не доступ вызывающего).

## Self-Check: PASSED

- Четыре изменённых файла на месте
- Коммиты `9c0d0fad`, `0e5900d8`, `7be4301f`, `0a5b5514` есть в истории
