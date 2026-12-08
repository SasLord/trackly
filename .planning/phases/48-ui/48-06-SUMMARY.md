---
phase: 48-ui
plan: 06
subsystem: im-server
tags: [im, history, left-view, security]
requires: [48-05]
provides: [left_view_page_on]
key-files:
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/im_history.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_history.rs
requirements-completed: []
completed: 2026-12-08
---

# Phase 48 Plan 06: история вышедшего участника

`SqliteImRepository::left_view_page_on` отдаёт страницы Last/Before/After/Around в окне `[visible_from, left_seq]`. Содержимое правленных после выхода сообщений подставляет `left_effective_on` (снимок ревизии или надгробие). `hasNewer` всегда false. Окно без `left_seq` отвергается ошибкой Validation. Сервис `im_service::history` выбирает ветку по `left_at_utc` участника, а не по запросу (T-48-06-03).

## Commits
- 08690ec6 repo: `left_view_page_on`, 9 новых тестов infra
- 7f216244 сервис: ветка left, 4 сквозных теста app

## Deviations
- `left_view_page_on` делегирует `history_page_on`, а не дублирует выборку. Та уже применяет `left_effective_on` и границу окна с Плана 5, так что общий помощник не понадобился.
- Мутационные тесты не пересобирают исходник. Два теста показывают, что ослабленное окно (без `hi`) протекает, а настоящая страница нет, и что текущий текст отличим от снимка. Третий проверяет, что якоря защиты в исходнике уникальны.
- В сквозном тесте правки сообщения после выхода снимка нет, поэтому показывается надгробие. Главное, что текста правки в ответе нет.

## Gates
- infra_tests im_history: 16 passed; infra_tests left_view: 7 passed.
- app_server im_history: 11 passed; app_server im_read_only: 8 passed.
- cargo fmt --check чисто; clippy --workspace --all-targets -D warnings чисто; app_gates целиком 334 passed.
- check-privacy: 0 нарушений.
- Не запускалось: сплошной cargo workspace, ui-гейты (UI не менялся).
