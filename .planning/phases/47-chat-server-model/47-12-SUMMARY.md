---
phase: 47-chat-server-model
plan: 12
subsystem: chat/service
tags: [gap-closure, CR-01, IN-04, defence-in-depth, gate]
requires: [47-11]
provides:
  - "im_ops::require_active_caller_on: активный и не удалённый вызывающий, иначе Unauthorized"
  - "Проверка первым действием во всех 12 caller-методах ImService (send освобождён: делегирует в send_request)"
  - "open_dialog_on возвращает существующий диалог с отключённым собеседником (IN-04)"
  - "Позиционный гейт im_caller_active_gate с пятью мутационными доказательствами"
affects:
  - crates/trackly-infra/src/repos/im_ops.rs
  - crates/trackly-app/src/services/im_service.rs
key-files:
  created:
    - crates/trackly-app/tests/im_caller_active.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_read_only.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/suites/gates.rs
decisions:
  - "Отключённый вызывающий получает Unauthorized даже на replay send_request (D-11 про replay относится к исключённым из комнаты)"
  - "Системный пользователь проходит require_active_caller_on (он активен); запрет чата для него остаётся правилом D-07 в поиске"
requirements: [CHT-01, CHT-12, CHT-13]
metrics:
  completed: 2026-12-08
---

# Phase 47 Plan 12: эшелон 2 защиты CR-01 и IN-04

Прямой вызов любого caller-метода ImService отключённым или удалённым пользователем (мимо HTTP) отвечает `Unauthorized` и ничего не меняет. Правило держит позиционный гейт.

## Коммиты

- a6811e60 `require_active_caller_on`, `open_dialog_on` с поиском существующего диалога до проверки годности собеседника
- 0a60b0a7 вызовы во всех caller-методах ImService, поведенческие тесты
- bfebe410 позиционный гейт и мутации

## Тесты (запущено, счётчики)

- `cargo test -p trackly-infra --test infra_tests im_ops`: 18 passed (2 новых: `require_active_caller_rules`, `open_dialog_existing_with_disabled_peer_is_returned`).
- `cargo test -p trackly-app --test app_server im_`: 104 passed, 0 failed (4 новых `im_caller_active::*`, выполнены, не 0).
- `cargo test -p trackly-app --test app_gates im_`: 35 passed (6 новых `im_caller_active_gate::*`: гейт на реальном исходнике + 5 мутантов).
- `cargo fmt --check` и `cargo clippy -p trackly-infra -p trackly-app --all-targets -- -D warnings`: зелёные.
- Не запускалось: полный набор `app_server` и весь workspace (по правилам плана только скоупленные цели).

## Мутации гейта

Мутации применяются к исходнику в памяти (файл на диске не менялся), каждый якорь проверяется на уникальность (`matches().count() == 1`): (1) удаление вызова в `sync`, (2) в `send_request`, (3) перестановка вызова после `repo.` в `pin`, (4) новая `probe(&self, caller: &Identity)` без проверки, (5) `send` перестаёт вызывать `send_request(`. Все пять краснят гейт, немутированный исходник зелёный. Инвентарь точный: 13 / 12 / 1.

## Отклонения

- **Намеренное изменение поведения.** В `open_dialog_on` отключённый вызывающий теперь `Unauthorized`, а не `NotFound` (прежняя проверка `user_not_found(caller)` заменена хелпером). Существующих тестов с таким ожиданием в infra не было.
- **`im_read_only::dialog_with_disabled_peer_is_read_only_both_ways_and_recovers`:** запись отключённого `b` как вызывающего теперь 401 (раньше 403); активный `a` пишет отключённому собеседнику по-прежнему 403. Ожидание обновлено по плану.
- **TDD, честно:** красная фаза не прогонялась отдельно. Тесты infra импортируют новую функцию, поэтому до кода они не компилировались; код и тесты писались в одном проходе, красное состояние по отдельности не фиксировалось. Гейт доказан мутациями.
- `self_active` в `send_request` оставлен как есть: он нужен формуле `can_post_in` для диалога.
- ROADMAP.md не менялся: планы 47-11..47-18 в нём не перечислены (план этого не просил). STATE.md не трогался. Требования не отмечались Complete.

## Открытые вопросы

Нет. TOCTOU между проверкой и следующим запросом принят (T-47-12-04), закрывается middleware из 47-11.

## Self-Check: PASSED
