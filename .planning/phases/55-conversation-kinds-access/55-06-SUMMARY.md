---
phase: 55-conversation-kinds-access
plan: 06
subsystem: chat
tags: [rust, im, chat, access-control, idor]

requires:
  - phase: 55-04
    provides: "im_access::access_on"
  - phase: 55-05
    provides: "require_access_on, require_can_write, тест im_conv_access"
provides:
  - "pin, mute, hide, reactions_seen, mentions_seen, members_list берут доступ из access_on"
  - "require_author_on и leave_on начинают с access_on"
  - "readOnly в сводке беседы отражает can_write"
  - "тесты путей состояния, черновиков, списков и состава"
affects: [55-07..55-10, 56]

tech-stack:
  added: []
  patterns:
    - "Порядок на пути: доступ (NotFound), вышедший, вид, роль"

key-files:
  created: []
  modified:
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/tests/im_conv_access.rs

key-decisions:
  - "Беседа заявки: личный pin и hide - Forbidden, операции состава и members_list - validation conversationId"
  - "readOnly=true у закрытой заявки при readOnlyReason=null: новый код причины не вводился"
  - "Вышедший в leave по-прежнему получает NotFound, как до перевода на access_on"

requirements-completed: []  # RCH-02 остаётся Pending: вложения и расследование - план 07 и далее

duration: 10min
completed: 2026-12-26
---

# Phase 55 Plan 06: Пути состояния и состава на едином вычислителе Summary

**Пути личного состояния, черновиков, состава и роли Автора берут доступ из `access_on`: посторонний не отличает чужую беседу от несуществующей, а участник заявки получает явный отказ на операции комнаты.**

## Performance

- **Duration:** около 10 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments

- Подброшенная строка `im_members` больше не открывает pin, mute, hide, отметки просмотра, состав и выход у бесед заявки и объявления.
- Участник заявки заглушает и отмечает прочитанной беседу заявки, не получая строки в `im_members`.
- Черновик в закрытой заявке не сохраняется и не выдаётся.
- `im_list`, `im_search`, `im_reactions_unread`, `im_draft_list` не выдают беседу заявки постороннему с подброшенной строкой; `im_list` и `im_search` не выдают её и имеющему доступ.
- Закрыт перенесённый из 55-05 пункт: сводка закрытой заявки (ответ `mark_read`) отдаёт `readOnly: true`.

## Task Commits

1. **Task 1: личное состояние и черновики** - `74f227f4` (test, RED: 3 красных), `ea7bd8d4` (feat, GREEN)
2. **Task 2: состав, выход, Автор** - `b617427d` (test, RED: 2 красных), `66042a84` (feat, GREEN)

## Verification

- `app_server -- im_ chatmod_`: 411 passed, 0 failed
- `app_gates -- im_`: 77 passed, 0 failed
- `infra_tests -- im_`: 186 passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- Полный прогон workspace не запускался (граница волны)

### Мутационные проверки (на реальном исходнике, файл восстановлен)

- Прежняя проверка через `member_row_on` в `leave_on`: краснеют `roster_paths_equal_missing_for_outsider` и `request_insider_gets_room_operations_refused`.
- То же в `require_author_on`: краснеют те же два теста.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] readOnly у закрытой заявки был false**
- **Found during:** Task 1 (пункт из 55-05 SUMMARY)
- **Issue:** сводка строилась только по `read_only_reason`, хотя сервер запись запрещал.
- **Fix:** `conversation_dto_on` добавляет `!can_write` из вычислителя; для диалога и комнаты значение не меняется.
- **Files modified:** `im_service.rs`, `im_conv_access.rs`
- **Committed in:** `ea7bd8d4`

`draft_put` и `draft_list` переведены ещё в 55-05; здесь добавлены только их тесты.

## Issues Encountered

Нет.

## Known Stubs

Нет.

## Next Phase Readiness

- В `trackly-app/src/services` вызовы `member_row_on` остались в `attachment_service.rs` (план вложений) и в `resolve_mentions_on` (проверка упомянутого, не доступ вызывающего).
- Для Фазы 56: у закрытой заявки `readOnlyReason` равен `null` при `readOnly: true`; клиенту, открывающему такие беседы, может понадобиться свой код причины. Путь `sync` и `list` беседы заявки не выдают, поэтому там правка не нужна.

## Self-Check: PASSED

- Файл `crates/trackly-app/tests/im_conv_access.rs` на месте
- Коммиты `74f227f4`, `ea7bd8d4`, `b617427d`, `66042a84` есть в истории
