---
phase: 55-conversation-kinds-access
plan: 05
subsystem: chat
tags: [rust, im, chat, access-control, websocket, idor]

requires:
  - phase: 55-04
    provides: "im_access::access_on и recipients_on"
provides:
  - "history, message_info, send, edit, delete, react, message_pin, forward, mark_read и conversation_dto_on берут доступ из access_on"
  - "получатели сигналов этих путей - recipients_on; адресный сигнал реакции только получателю"
  - "require_access_on, require_can_write, saved_dto_on в im_service; can_write_on/require_can_write_on удалены"
  - "тест im_conv_access: чужая беседа == несуществующая, получатели WS"
affects: [55-06..55-10, 56]

tech-stack:
  added: []
  patterns:
    - "Порядок на пути: доступ (NotFound), политика вида, прочие проверки"
    - "Сигнал публикуется после коммита до разбора результата сборки DTO"

key-files:
  created:
    - crates/trackly-app/tests/im_conv_access.rs
  modified:
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/suites/server.rs

key-decisions:
  - "Отзыв доступа между коммитом и сборкой ответа даёт NotFound пути, но сигналы всё равно уходят; в forward у такой цели ok=true без message"
  - "A1 (нет readers/unread у заявки) и A2 (закрытая заявка только на чтение) записаны в doc-комментариях как допущения до UAT"

requirements-completed: []  # RCH-02 остаётся Pending: пути состояния, состава и вложения - планы 06-08

duration: 12min
completed: 2026-12-26
---

# Phase 55 Plan 05: Пути сообщений на едином вычислителе Summary

**Все пути сообщений `ImService` берут доступ из `access_on`, а сигналы из `recipients_on`: чужая беседа заявки и объявление отвечают так же, как несуществующая.**

## Performance

- **Duration:** около 12 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- Доступ перепроверяется внутри замыкания писателя и при сборке DTO после коммита.
- Автор заявки без строки членства отправляет, правит, реагирует и получает 200.
- Снятый участник получает 404 и ни одного сигнала, включая реакцию на своё прежнее сообщение.
- Для беседы заявки запрещены пересылка из неё и в неё, закреп сообщения и упоминания.

## Task Commits

1. **Task 1: тест неотличимости и получателей (RED)** - `1932723f` (test): 6 из 7 красные
2. **Task 2: пути сообщений на access_on и recipients_on (GREEN)** - `0fff819e` (feat)

## Verification

- `cargo test -p trackly-app --test app_server -- im_ chatmod_`: 405 passed, 0 failed
- `cargo test -p trackly-app --test app_gates -- im_`: 77 passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`: чисто
- `member_row_on(` в перечисленных функциях нет; остаётся в `resolve_mentions_on` (проверка упомянутого) и в путях плана 06 (reactions_seen, mentions_seen, members_list, pin, hide)

### Мутационные проверки (на реальном исходнике, файлы восстановлены)

- Без маркера `access_on(` в `im_caller_active_gate` тест `mutant_access_before_active_check_in_send_request_is_red` краснеет.
- Без `recipients.contains(o)` в `react` краснеет `removed_participant_loses_access_and_signals`: снятый получает `StateChanged scope=reaction`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] draft_put и draft_list тоже переведены на access_on**
- **Found during:** Task 2
- **Issue:** эти пути (план 06) использовали удаляемые `can_write_on`/`require_can_write_on`.
- **Fix:** право записи берётся из `access_on`; тестов для беседы заявки на черновиках здесь нет, их пишет план 06.
- **Committed in:** `0fff819e`

**2. [Test bug] Счётчик сообщений комнаты**
- **Found during:** Task 2
- **Issue:** RED-тест ожидал одну системную строку в новой комнате, их две.
- **Fix:** сравнение счётчика до и после пересылки.
- **Committed in:** `0fff819e`

## Issues Encountered

Нет.

## Known Stubs

Нет.

## Next Phase Readiness

- План 06: `require_access_on` уже есть в `im_service`; черновики осталось покрыть тестами.
- Для плана 06 / Фазы 56: `ImConversationDto.readOnly` у закрытой заявки (ответ `mark_read`) остаётся `false` - сводка строится по `read_only_reason`, а не по `can_write`. Запись при этом запрещена сервером.
- Вложения сообщений новых видов - план 08.

## Self-Check: PASSED

- Файл `crates/trackly-app/tests/im_conv_access.rs` на месте
- Коммиты `1932723f`, `0fff819e` есть в истории
