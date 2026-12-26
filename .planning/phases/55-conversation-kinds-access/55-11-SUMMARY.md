---
phase: 55-conversation-kinds-access
plan: 11
subsystem: api
tags: [websocket, access-control, requests, gate]
gap_closure: true

requires:
  - phase: 55-conversation-kinds-access
    provides: доступ к беседам заявок по участию (планы 55-01..55-10)
provides:
  - событие access_changed (только пользователю, чей доступ изменился)
  - событие request_removed (Администраторы, Менеджеры, автор, участники)
  - гейт реестра мутаций доступа request_access_signal_gate
affects: [55-12, 55-13, 55-14]

tech-stack:
  added: []
  patterns:
    - единственный отправитель сигнала в services/access_broadcast.rs, вызов только после коммита

key-files:
  created:
    - crates/trackly-app/src/services/access_broadcast.rs
    - crates/trackly-app/tests/request_access_signal_gate.rs
  modified:
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/mod.rs
    - crates/trackly-app/src/http/requests.rs
    - packages/transport/src/ws.ts
    - ui/src/bindings-phase6.ts
    - crates/trackly-app/tests/suites/gates.rs
    - crates/trackly-app/tests/chat_audit_signal_inventory.rs

key-decisions:
  - "access_changed и request_removed - отдельные варианты WsEvent; entities_changed, resync_required и request_status_changed не переиспользованы"
  - "Адресаты request_removed читаются в той же транзакции, что и мягкое удаление; отправка после коммита"
  - "update_user шлёт access_changed только когда в патче есть role или is_active"

patterns-established:
  - "Гейт реестра разбирает только SET-часть UPDATE: deleted_at_utc IS NULL в условии мутацией не считается"

requirements-completed: []

duration: 25min
completed: 2026-12-26
---

# Phase 55 Plan 11: сигналы об изменении доступа к заявкам Summary

**Сервер теперь сообщает о смене роли, активности и удалении пользователя (access_changed) и о мягком удалении заявки (request_removed); реестр мест мутации удерживается гейтом.**

## Performance

- **Duration:** около 25 мин
- **Completed:** 2026-12-26
- **Tasks:** 2 из 2
- **Files modified:** 11 (2 новых)

## Accomplishments

- Два варианта `WsEvent` с серверной фильтрацией видимости и тестами видимости и формата на проводе.
- `access_changed` отправляется из update_user, delete_user, трёх force_admin_*, approve_ad_register и reject_ad_register.
- `request_removed` отправляется из `RequestService::delete`; при откате (отказ, конфликт версии) до отправки выполнение не доходит.
- Гейт `request_access_signal_gate` требует сигнал для каждой мутации users / request_participants / requests.deleted_at_utc и запрещает отправку внутри `writer.execute`.
- Из `chat_audit_signal_inventory` убрано освобождение для удаления заявки.

Серверная часть пробела из живой проверки (55-HUMAN-UAT, тест 4) закрыта. Клиент события пока не обрабатывает - это следующие планы, поэтому тест 4 и RCH-02 по этому плану не отмечаются.

## Task Commits

1. **Task 1 (RED):** `bcb4c4f7` - test(55-11): add failing tests for access_changed and request_removed events
2. **Task 1 (GREEN):** `324cbfb8` - feat(55-11): send access_changed and request_removed from every access mutation
3. **Task 2:** `c9a9fa65` - test(55-11): add inventory gate for request access signals

## Проверки

| Проверка | Результат |
|---|---|
| trackly-app --lib | 510 passed |
| app_gates | 0 failed (после него добавлен один мутационный тест; модуль гейта перепрогнан фильтром: 7 passed) |
| app_auth / app_attachments / app_server | 171 / 118 / 668 passed |
| cargo fmt --check, clippy --workspace -D warnings | чисто |
| svelte-check | 0 ошибок, 0 предупреждений |
| pnpm --dir ui lint | exit 0 |

Несущесть гейта проверена на настоящем исходнике: после удаления отправки из delete_user тест покраснел с именем функции; файл восстановлен.

Полный прогон всех целей trackly-app и остальных крейтов не запускался. Отдельного поведенческого теста, который ловит эти два события из канала после реальной мутации, нет: отправку удерживает статический гейт.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Устаревший комментарий в http/requests.rs**
- **Found during:** Task 1
- **Issue:** doc-комментарий handler_delete утверждал, что удаление заявки не шлёт WsEvent.
- **Fix:** комментарий переписан.
- **Files modified:** crates/trackly-app/src/http/requests.rs
- **Commit:** 324cbfb8

**2. [Rule 2 - Missing coverage] Мутационный случай для участников**
- **Found during:** Task 2
- **Issue:** план задавал несущие проверки для users и удаления заявки, но не для ветви участников.
- **Fix:** добавлен тест mutation_removed_participant_signal_turns_the_inventory_red и тест на отправку внутри writer.execute.
- **Commit:** c9a9fa65

**Total deviations:** 2. Объём плана не расширен.

## Issues Encountered

Нет.

## Next Phase Readiness

Планы 55-12..55-14 могут подписываться на `access_changed` и `request_removed`; типы есть в `packages/transport/src/ws.ts` и `ui/src/bindings-phase6.ts`.

## Self-Check: PASSED

Новые файлы на месте; коммиты bcb4c4f7, 324cbfb8, c9a9fa65 есть в истории.
