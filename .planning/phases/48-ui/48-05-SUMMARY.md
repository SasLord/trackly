---
phase: 48-ui
plan: 05
subsystem: im-server
tags: [im, history, pagination]
requires: [48-04]
provides: [im_history]
key-files:
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/suites/server.rs
  created:
    - crates/trackly-infra/tests/im_history.rs
    - crates/trackly-app/tests/im_history.rs
requirements-completed: []
completed: 2026-12-08
---

# Phase 48 Plan 05: im_history

Маршрут `POST /api/v1/im_history {conversationId, beforeSeq?|afterSeq?|aroundSeq?, limit?}` отдаёт `{messages, hasOlder, hasNewer}` по возрастанию seq. Без указателя это последняя страница; два указателя дают 400; limit по умолчанию 50, приводится к 1..200; нечлен получает 404. `aroundSeq=S` отдаёт S и новее (половина страницы) плюс старше (остаток), у края страница добирается с другой стороны.

## Commits
- b275e5ca repo: `history_page_on`, `HistoryPointer`, `HISTORY_PAGE_DEFAULT/MAX`, 8 тестов infra
- d9f959fb маршрут, DTO, сервис `history`, реестры (parity, caller_active 15/14, NEW_ROUTES 12), 7 тестов app

## Deviations
- Окно вышедшего участника: `max_rev` из `member_window` в выборке не применяется (иначе правленное после выхода сообщение пропало бы из ленты). Вместо этого к строкам окна с `hi_seq` применяется уже существующий `left_effective_on` (снимок ревизии или надгробие). Так вышедший участник сразу не видит нового содержимого; План 6 может опираться на это.
- [Rule 3] В `im_http.rs` расширен `NEW_ROUTES` (11->12) и добавлено тело `im_history`.

## Gates
- infra_tests im_history: 8 passed; app_server im_history: 7 passed; app_server im_http: 10 passed.
- app_gates целиком: 334 passed, 0 failed (включая suite_wiring, im_caller_active, http_route_parity).
- cargo fmt --check чисто; cargo clippy --workspace --all-targets -D warnings чисто; check-privacy PASS.
- Не запускались: полный workspace-прогон, ui-гейты (UI не менялся).

## Notes for next plans
- Клиент: `aroundSeq` ставит разделитель «Новые сообщения» в верхней трети при limit около 50 (старше S около 25, S и новее около 25).
- Имена полей ответа: `hasOlder`, `hasNewer`; сообщения тем же `ImMessageDto`, что в sync (isOwn, authorFullName).
- im_history не имеет сигналов: читатель, `im_changed_gate` не затронут.

## Self-Check: PASSED
