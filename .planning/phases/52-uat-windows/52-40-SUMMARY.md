---
phase: 52-uat-windows
plan: 40
subsystem: chat-moderation
tags: [session-lifecycle, investigation-mode, journal-pairing, supervisor]
requires: [52-03, 52-04]
provides:
  - закрытие режима расследования при выходе, повторном входе, потере роли и отключении учётной записи
  - тик sweep (60 с) и restore_unpaired при сборке AppCtx
  - инвентарь мест session.flush() с тестом
affects: [52-06]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_mode_pairing.rs
    - crates/trackly-app/tests/session_flush_sites.rs
  modified:
    - crates/trackly-app/src/http/auth.rs
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/src/services/supervisor.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/tests/suites/server.rs
key-decisions:
  - "Ключ режима остаётся ModKey::Session(session.id()): стабильный Option<Id> в tower-sessions 0.15 есть у любого сеанса с cookie, собственный токен не понадобился (RESEARCH A1 снят)"
  - "Единый помощник http::auth::close_session_mode(ctx, session, reason): сначала проверяет реестр в памяти и не трогает писателя, если режима нет"
requirements: [ADM-04]
duration: ~35 мин
completed: 2026-12-22
---

# Phase 52 Plan 40: жизнь сеанса и парность журнала режима Summary

Режим расследования закрывается при любом окончании сеанса записью mode_off до session.flush(), просроченный режим закрывает тик sweep, а непарные mode_on после перезапуска получают mode_off с причиной restart.

## Что сделано

- `close_session_mode` в `http/auth.rs`: берёт id сеанса до flush/cycle_id, закрывает ключ через `close_key`. Сбой журнала пишется в tracing и выходу не мешает. В данные сессии режим не пишется (T-52-40-04, проверяет тест).
- `build_auth_logout(ctx, session)`: добавлен `ctx`, обработчик получил `State(ctx)`. Других вызывающих нет.
- `establish_session`: закрывает режим прежнего сеанса до flush и cycle_id (причина logout).
- `refresh_session_role`: потеря роли администратора, отключение или удаление и несовпадение поколения закрывают режим с причиной no_admin_rights.
- `supervisor.rs`: после каждого тика (60 с) вызывается `chatmod.sweep(now)`.
- `context.rs`: `restore_unpaired()` выполняется в `AppCtx::build` до приёма запросов. Ошибка запуск не валит (warn). ModKey::Desktop закрывается тем же механизмом (D-02).

## Инвентарь session.flush() (вердикт по каждому месту)

| Место | Вердикт |
|---|---|
| http/auth.rs `establish_session` | закрывает (logout) |
| http/auth.rs `build_auth_logout` | закрывает (logout) |
| http/link.rs `handler_logout` | закрывает (logout); сеанс Link режима не несёт, вызов безвреден и единообразен |
| http/mod.rs `refresh_session_role` (2 места) | закрывает (no_admin_rights) |
| http/mod.rs `link_guard` | закрывает (no_admin_rights); тот же довод, что для Link |

Письменных обоснований «не закрывает» нет: проще и надёжнее закрывать везде. Тест `session_flush_sites` сверяет все 6 вхождений по исходнику, требует `close_session_mode` в теле функции и краснеет на неучтённом месте.

## Тесты и проверка

- `chatmod_mode_pairing`: 7 тестов (граница 3599/3600 на подменяемых часах с at_utc = last_seen + 3600, выход, потеря роли, отключение, повторный вход, рестарт включая десктоп, отсутствие режима в данных сеанса).
- `session_flush_sites`: 3 теста (инвентарь, мутация с неучтённым flush, мутация со снятым закрытием).
- Мутация на реальном исходнике (снят close_session_mode в build_auth_logout): `chatmod_pairing_logout_closes_mode_once` и `session_flush_sites_all_six...` красные, откат подтверждён. Якорь уникален (в тесте стоит assert на единственность).
- Зелёные: app_gates целиком (367), suite_wiring, смежные тесты (chatmod_mode, im_session_revocation, im_user_disable, link_revoke, auth: 88), clippy -D warnings, fmt.

## Deviations from Plan

None - plan executed exactly as written. Мелкая деталь: ключ сеанса оставлен прежним (см. key-decisions), запасной план с собственным токеном не потребовался.

## Checkpoints

Нет.

## Known Stubs

Нет.

## Threat Flags

Нет новых поверхностей.

## Commits

- 9f6a262a: feat(52-40): режим расследования закрывается жизнью сеанса, sweep и restore_unpaired

## Self-Check: PASSED
