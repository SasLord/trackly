---
phase: quick-261227-1st
plan: 01
subsystem: requests-access
tags: [authorization, BOLA, websocket, ad_register]
requires: [55-13]
provides:
  - "Серверный отказ по типу ad_register на путях по id заявки для не-администраторов"
  - "new_request и request_removed по ad_register только администратору"
key-files:
  modified:
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/src/services/access_broadcast.rs
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/tests/request_access_ws.rs
    - crates/trackly-app/tests/chat_desktop_bridge.rs
    - ui/src/features/requests/requestsAccess.ts
    - ui/src/features/requests/RequestsPage.svelte
    - ui/scripts/check-request-access.mjs
key-decisions:
  - "Accept/Complete отказывают внутри транзакции писателя до записи: отказ в последующем get пришёл бы после коммита"
  - "RequestRemoved.admin_only помечен serde(skip): это только маршрутизация, формат на проводе не изменился"
  - "Автор-сотрудник тоже получает 403 на свою ad_register (чтение и отмена): изменение поведения по плану"
requirements-completed: [REQ-06, CR-01, WR-01]
completed: 2026-12-27
---

# Quick 261227-1st: закрытие доступа к заявкам ad_register по id (CR-01, WR-01)

Не-администратор больше не читает и не меняет заявку `ad_register` по id и не получает событий о её создании и удалении; клиентское правило по типу заявки удалено.

## Коммиты

| Что | Коммит |
|-----|--------|
| План | cadce878 |
| Задача 1: CR-01 | 7f9191f8 |
| Задача 2: WR-01 | db33f922 |
| Задача 3: клиент и гейт | 10534472 |

## Доказательство «красное до правки»

Тесты запускались на неизменённом коде сервера.

| Тест | Что показал старый код |
|------|------------------------|
| ad_register_is_not_readable_by_id_for_manager | (200, 200) вместо (403, 403) |
| ad_register_is_closed_to_a_demoted_admin | (200, 200) вместо (403, 403) |
| ad_register_cannot_be_accepted_or_completed_by_manager | строка стала ("in_progress", 2, 1) вместо ("open", 1, 0) |
| ad_register_cannot_be_cancelled_by_its_employee_author | строка стала ("cancelled", 2, 1) вместо ("open", 1, 0) |
| ad_register_attachments_are_closed_to_manager | list вернул Ok с can_attach и can_delete_any |
| ad_register_events_reach_only_the_administrator | Менеджер получил new_request и request_removed, автор получил request_removed |

Два промежуточных красных прогона были из-за ошибок в самих тестах (неверное поле тела `requests_get_history`; понижение единственного администратора). Тесты исправлены и перезапущены на старом коде до правки; в таблице только результаты после исправления.

Unit-тесты в `dto/printer.rs` добавлены вместе с правкой, на старом коде они не запускались (`admin_only` там не существует).

## Вердикты по путям

| Путь | Итог |
|------|------|
| requests_get | исправлен (`RequestService::get`) |
| requests_get_history | закрыт через get |
| requests_transition Reject | закрыт через get |
| requests_transition Accept/Complete | исправлен в замыкании писателя |
| requests_cancel | закрыт через get |
| вложения и их история (Request, MessageDraft) | исправлен `AttachmentService::authorize` |
| approve/reject ad_register, delete | без изменений (ManageUsers) |
| чат (feed, mark_read, set_muted, drafts, send) | без изменений: проверка типа в `ChatService` |
| repairs_*, list, counts, отчёты, виджет сотрудника | без изменений |

Повторный grep по `services`, `http`, `tauri_cmds` новых путей по id сверх таблицы плана не выявил (чтения в `auth.rs` относятся к регистрации AD, в `dashboard_service.rs` это агрегаты).

## Гейты

| Гейт | Результат |
|------|-----------|
| cargo fmt --all -- --check | пройден |
| cargo clippy --workspace --all-targets -- -D warnings | пройден |
| app_server | 681 passed |
| app_gates | 394 passed, 1 ignored |
| app_auth | 171 passed |
| app_attachments | 118 passed |
| app_chat | 51 passed |
| --lib dto::printer | 27 passed |
| pnpm --dir ui svelte-check | 0 ошибок, 0 предупреждений |
| pnpm --dir ui lint | пройден |
| check-request-access --selftest | 12 мутантов красные |
| pnpm --dir ui build | пройден (после правки клиента; наборы тестов шли до пересборки) |

Живая проверка в приложении и браузере не проводилась. Остальные unit-тесты `--lib` и тесты других крейтов не запускались.

## Отклонения от плана

Изменений объёма нет.

## Вне объёма (не исправлено)

- `request_status_changed` по `ad_register` уходит Менеджерам (id и статус).
- `attachments_changed` по заявке `ad_register` (когда администратор меняет её вложения) тоже уходит Менеджерам: вариант события не знает типа заявки. В плане этот случай не был перечислен; сами вложения теперь отдают 403.
- Агрегатные счётчики заявок в администраторском виджете дашборда (`dashboard_service.rs`, DASH-04 без `ad_register_predicate`).
- WR-02..WR-07 и IN-* из 55-REVIEW-GAPS.md.

## Self-Check: PASSED

Коммиты cadce878, 7f9191f8, db33f922, 10534472 есть в git log; все изменённые файлы вошли в них.
