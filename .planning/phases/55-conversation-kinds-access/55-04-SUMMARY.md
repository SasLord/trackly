---
phase: 55-conversation-kinds-access
plan: 04
subsystem: chat
tags: [rust, sqlite, im, chat, access-control, fail-closed]

requires:
  - phase: 55-01
    provides: "ConversationKind с политиками вида и request_chat_can_access"
  - phase: 55-02
    provides: "request_id, im_reader_state"
  - phase: 55-03
    provides: "типизированный вид беседы в строках репозитория"
provides:
  - "trackly_infra::repos::im_access: ConvAccess, access_on, recipients_on, moderated_conversation_on"
  - "SqliteImRepository::create_request_conversation_on"
  - "личное состояние беседы заявки в im_reader_state (advance_read_on, mute_set_on)"
  - "фильтр по виду в SQL списка, поиска, реакций, удалённых и расследования"
  - "im_support: create_request_conversation, create_announcement_conversation"
affects: [55-05..55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Доступ к беседе - один вычислитель; None означает «как нет», entity подставляет вызывающий"
    - "SQL, идущий от im_members, обязан фильтровать вид беседы"

key-files:
  created:
    - crates/trackly-infra/src/repos/im_access.rs
    - crates/trackly-infra/tests/im_access.rs
  modified:
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_support/mod.rs

key-decisions:
  - "A2: can_write беседы заявки = can_post_status; закрытая заявка запрещает и реакции, правку, удаление"
  - "Системная учётная запись из получателей и доступа беседы заявки не исключается"
  - "recipients_on(Request) фильтрует активных пользователей той же request_chat_can_access, без второй копии правила в SQL"

requirements-completed: []  # RCH-02 остаётся Pending: сервисы переводятся на вычислитель в планах 05-07

duration: 10min
completed: 2026-12-26
---

# Phase 55 Plan 04: Вычислитель доступа и фильтры по виду Summary

**`im_access::access_on` вычисляет доступ к беседе заявки из заявки и текущей роли без оглядки на `im_members`; личное состояние ушло в `im_reader_state`, а SQL-пути от строки членства видят только диалоги и комнаты.**

## Performance

- **Duration:** около 10 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments

- `access_on`: Dialog/Room - по строке `im_members` (включая вышедшего); Request - Администратор, Менеджер, автор, участники по данным БД, удалённая заявка и `ad_register` закрыты; Announcement - всегда `None`.
- `recipients_on` и `moderated_conversation_on`.
- `advance_read_on` и `mute_set_on` для Request пишут `im_reader_state` после проверки доступа; сигнатуры не менялись.
- Фильтр `kind IN ('dialog','room')` в `conversations_of_user_on`, обоих путях поиска, `reactions_unread_list_on`, `deleted_list_on`, фильтре расследования.

## Task Commits

1. **Task 1: вычислитель, получатели, request-беседа** - `529d0eb8` (test, RED), `f8977520` (feat, GREEN)
2. **Task 2: личное состояние и фильтры по виду** - `95ab3c41` (test, RED), `6194eae0` (feat, GREEN)

## Verification

- `cargo test -p trackly-infra --lib --test infra_tests`: 181 + 488 passed, 0 failed
- `app_gates -- im_`: 76 passed; `-- im_changed`: 47 passed
- `app_server -- im_ chatmod_`: 398 passed
- `--test stand_moderation --test chatmod_load --no-run`: компилируется
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- `create_request_conversation_on` в `crates/trackly-app/src` не встречается (D-08)

### Мутационные проверки

- Каждый из шести SQL-фильтров по очереди заменён на `1 = 1` в исходнике: `im_access` краснеет во всех шести случаях (для `conversations_of_user_on` - `stray_member_row_is_listed_only_by_kind_policy`), файлы восстановлены.
- Временный вызов `create_request_conversation_on` из `chat_service.rs`: гейт `im_changed` краснеет с этим именем, файл восстановлен.

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

None - план выполнен как написан.

## Issues Encountered

Нет.

## Known Stubs

Нет. `access_on`, `recipients_on`, `moderated_conversation_on` из сервисов пока не вызываются (кроме `access_on` внутри `im_ops`): подключение - планы 05-07.

## Next Phase Readiness

Для планов 05-07:
- `im_service` по-прежнему берёт доступ через `member_row_on` и свой `can_write_on`; перевести на `access_on`, логику записи диалога и комнаты не дублировать.
- `mark_read` и `mute` для Request готовы на уровне репозитория, но сервис до перевода может отсекать их раньше по `member_row_on`.
- `mention_unread_record_on` не менялся (упоминания в беседе заявки запрещены политикой вида).

## Self-Check: PASSED

- Файлы `crates/trackly-infra/src/repos/im_access.rs`, `crates/trackly-infra/tests/im_access.rs` на месте
- Коммиты `529d0eb8`, `f8977520`, `95ab3c41`, `6194eae0` есть в истории
