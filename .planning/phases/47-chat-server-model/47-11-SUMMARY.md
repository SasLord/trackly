---
phase: 47-chat-server-model
plan: 11
subsystem: auth/http
tags: [gap-closure, CR-01, session-revocation, chat]
requires: []
provides:
  - "refresh_session_role отзывает сессию отключённого/удалённого пользователя"
affects: [crates/trackly-app/src/http/mod.rs]
key-files:
  created: [crates/trackly-app/tests/im_session_revocation.rs]
  modified: [crates/trackly-app/src/http/mod.rs, crates/trackly-app/tests/suites/server.rs]
decisions:
  - "Сессия сбрасывается (flush), запрос идёт дальше без identity: защищённые обработчики отвечают 401 через session_identity, публичные работают"
requirements: [CHT-01, CHT-12, CHT-13]
metrics:
  completed: 2026-12-08
---

# Phase 47 Plan 11: отзыв сессии отключённого/удалённого (CR-01)

`refresh_session_role` теперь разбирает результат `get_user_by_id`: `is_active == false` или `NotFound` (удалён) приводят к `session.flush()` и продолжению запроса без identity; любой иной сбой БД сессию не трогает; активный пользователь и смена роли работают как раньше.

## Задачи

1. Тесты (красные) и правка middleware. Одним коммитом: тесты + код.
2. Мутационная проверка и регрессия (без изменений кода).

## Тесты

- До правки: красными были 4 из 6 (`disabled_user_session_is_revoked`, `deleted_user_session_is_revoked`, `revoked_cookie_stays_dead_after_reenable`, `public_route_not_broken_by_stale_cookie`: отключённый получал 200 и `user` в auth_status). Зелёными были `active_user_has_access` и `no_user_session_and_role_change_unaffected`.
- После правки: `im_session_revocation` 6/6 (выполнено 6, не 0).
- Мутация «if false && !user.is_active» (якорь встречался 1 раз): красные disabled, revoked_cookie_stays_dead, public_route; deleted остался зелёным (ожидаемо, это другая ветка).
- Мутация ветки NotFound (`... if false =>`, якорь 1 раз): красный `deleted_user_session_is_revoked`.
- Обе мутации откатены, `grep -c 'if false'` = 0, diff по файлу равен правке задачи 1.
- Регрессия: весь `app_server` 311/311 (это покрывает фильтры auth/session/link/sso/im_), `app_gates` 320 passed, 1 ignored (ignored был и ранее).
- `cargo fmt --check` и `cargo clippy -p trackly-app --all-targets -- -D warnings` зелёные.

## Проверка побочных путей

- Десктоп: src-tauri не использует `session_identity` и сессионный middleware; системный «Администратор» (`is_system`, всегда активен) не затронут.
- Вход AD/SSO выдаёт сессию только активным; Link-сессии идут через внешний `link_guard`, не затронуты.
- Flush в том же запросе действительно скрывает identity от обработчика (подтверждено тестами; запасной вариант с явным 401 не понадобился).

## Отклонения

Тест Test 6 разнесён: сессия без user_id проверена как «не 200 и не сбрасывается» (im_list для неё отвечает отказом и до правки), роль меняется через `update_user` и проверяется 200 на 5 маршрутах. Прочих отклонений нет.

## Открытые вопросы

Нет по этому плану. WS-соединение отключённого живёт до разрыва (T-47-11-04, принято).

## Self-Check: PASSED
