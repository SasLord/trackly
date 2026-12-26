---
phase: 55-conversation-kinds-access
plan: 12
subsystem: api
tags: [websocket, access-control, requests, desktop-bridge]
gap_closure: true

requires:
  - phase: 55-conversation-kinds-access
    provides: события access_changed и request_removed (план 55-11)
provides:
  - живой WS-сокет обновляет роль без переподключения
  - сокет отключённого или удалённого закрывается сразу после access_changed
  - стенд участников шлёт access_changed и имеет учётку uat_admin
affects: [55-13, 55-14]

tech-stack:
  added: []
  patterns:
    - личность долгоживущего соединения перечитывается по адресному событию, при Lagged и на ping

key-files:
  created:
    - crates/trackly-app/tests/request_access_ws.rs
  modified:
    - crates/trackly-app/src/http/ws.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/chat_desktop_bridge.rs
    - crates/trackly-app/tests/stand_chat_access.rs

key-decisions:
  - "Отозванное Link-соединение всегда закрывается кодом 4401, какая бы ветвь ws_loop ни заметила отзыв первой"
  - "Нераспознанная роль в БД закрывает сокет; прочие ошибки чтения БД ничего не меняют"

requirements-completed: []

duration: 30min
completed: 2026-12-27
---

# Phase 55 Plan 12: обновление личности живого сокета Summary

**Открытый WebSocket после `access_changed` фильтрует события по новой роли, а сокет отключённого или удалённого пользователя закрывается сразу.**

## Performance

- **Tasks:** 2 из 2
- **Files modified:** 5 (1 новый)

## Accomplishments

- `AccessCheck::is_revoked` заменён на `refresh`: он записывает актуальную роль в личность сокета или сообщает об отзыве. Вызывается после кадра `access_changed`, при `Lagged` общего канала и на `ping_tick`.
- Семь сквозных тестов на настоящем сервере: понижение, повышение, отключение, удаление, присоединение к ремонтной заявке, удаление заявки, подтверждение регистрации AD.
- Тест моста десктопа: `request_removed` и свой `access_changed` проходят при выключенной и включённой блокировке, чужой `access_changed` - нет.
- Стенд: изменение состава участников шлёт `access_changed`, засеян вымышленный администратор.

Клиент эти события пока не обрабатывает (планы 55-13, 55-14), поэтому RCH-02 и тест 4 из 55-HUMAN-UAT не отмечаются.

## Task Commits

1. **Task 1 (RED):** `0ac6b8d2` - test(55-12): add failing socket tests for access gain and loss
2. **Task 1 (GREEN):** `45c90a41` - feat(55-12): refresh WebSocket identity on access changes
3. **Task 2:** `f54db9e5` - test(55-12): cover access signals in desktop bridge and stand

## Мутационная проверка

До исправления и при снятом обновлении в ветви `AccessChanged` краснеют одни и те же пять тестов:

- `demoted_manager_stops_receiving_foreign_requests`
- `promoted_employee_starts_receiving_requests`
- `disabled_user_gets_the_signal_and_is_disconnected`
- `deleted_user_gets_the_signal_and_is_disconnected`
- `ad_approval_with_role_refreshes_the_socket`

`joined_participant_is_notified_and_sees_the_request` и `request_removed_reaches_only_those_with_access` зелены и без исправления: их поведение обеспечено планом 55-11 и прежним кодом. Проверки HTTP (`requests_list`, `requests_get`) тоже работали и раньше - роль в HTTP-сессии обновляет `refresh_session_role`.

Мутация не проверяла вызовы на `Lagged` и на `ping_tick` для смены роли: отдельных тестов на них нет.

## Проверки

| Проверка | Результат |
|---|---|
| app_server (целиком) | 675 passed, 0 failed |
| app_gates (целиком) | 394 passed, 0 failed, 1 ignored |
| app_chat, фильтр chat_desktop_bridge | 3 passed |
| stand_chat_access --no-run | компилируется; стенд не запускался |
| cargo fmt --all -- --check | чисто |
| cargo clippy --workspace --all-targets -- -D warnings | чисто |

Остальные наборы trackly-app (lib, app_auth, app_attachments и прочие) и другие крейты после этого плана не запускались.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Отзыв Link-соединения терял код 4401**
- **Found during:** Task 1, `link_revoke::blocking_user_revokes_logins_but_not_device_and_closes_ws`
- **Issue:** сервис шлёт `access_changed` до отмены токена в `LinkHub`, и сокет закрывался обычным Close раньше, чем срабатывала ветвь 4401 (D-14).
- **Fix:** общий `send_revoked_close` отправляет Link-соединению код 4401 на всех путях отзыва (включая прежнюю проверку на `ping_tick`).
- **Files modified:** crates/trackly-app/src/http/ws.rs
- **Commit:** 45c90a41

**2. [Rule 3 - Blocking] Участник в тесте удаления заявки засеян напрямую**
- **Found during:** Task 1
- **Issue:** ремонтную заявку `RequestService::delete` не удаляет, а участников других типов приложение не добавляет.
- **Fix:** обычная заявка и прямая вставка в `request_participants`.
- **Commit:** 45c90a41 (тест добавлен в 0ac6b8d2)

**Total deviations:** 2. Объём плана не расширен.

## Issues Encountered

Нет.

## Next Phase Readiness

Сервер и мост десктопа готовы; планы 55-13 и 55-14 обрабатывают события на клиенте. Для живой проверки есть стенд `stand_chat_access`.

## Self-Check: PASSED

Файл `request_access_ws.rs` на месте; коммиты 0ac6b8d2, 45c90a41, f54db9e5 есть в истории.
