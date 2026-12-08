---
phase: 47-chat-server-model
plan: 16
subsystem: chat
tags: [im, gap-closure, wr-07, test-helpers, gates]
requires: [47-15]
provides:
  - "ImService без публичных обходных мутаторов состава (create_conversation/add_member/remove_member)"
  - "тестовые помощники в im_support"
  - "гейт отсутствия мутаторов + мутационное доказательство"
affects: [crates/trackly-app]
key-files:
  modified:
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_support/mod.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_sync.rs
    - crates/trackly-app/tests/im_membership.rs
    - crates/trackly-app/tests/im_idempotent_send.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_read_only.rs
    - crates/trackly-app/tests/im_ws_fanout.rs
    - crates/trackly-app/tests/im_doc_xss.rs
    - crates/trackly-app/tests/im_user_disable.rs
decisions:
  - "Помощники возвращают Result, чтобы на местах вызова остался .await.unwrap()"
metrics:
  completed: 2026-12-08
  tasks: 2
  commits: 1
---

# Phase 47 Plan 16: вынос тестовых мутаторов из ImService (WR-07)

Три «только для тестов» публичных метода ImService (`create_conversation`, `add_member`, `remove_member`) удалены из продакшн-крейта и перенесены в `im_support` поверх `ctx.writer` и `SqliteImRepository`. Поведение сохранено: идемпотентность диалога по `dialog_key`, роль creator, возврат вышедшего с полной историей (D-11).

## Выполнено

- Задачи 1 и 2 сделаны одним коммитом (по плану компиляция суит-бинарников была красной между ними): `63ce65f9`.
- Мигрировано 48 вызовов в 8 файлах (im_sync 20, im_membership 13, im_idempotent_send 5, im_http 3, im_ws_fanout 3, im_read_only 2, im_doc_xss 1, im_user_disable 1); остаточный grep пуст.
- Удалён ставший лишним импорт `dialog_key` в im_service.rs.
- Гейт `im_changed_gate`: из VERDICTS убраны три записи; добавлены `gate_no_bypass_mutators_in_production_service` и `mutation_returned_bypass_mutator_is_red`. Мутация вставляет каждую из трёх функций как `pub async fn` перед уникальным якорем (`replace_once` проверяет уникальность), гейт краснеет. Исходник не правился, мутации идут по копии в памяти.
- Тест «инвентарь не вакуумен» сравнивает с `VERDICTS.len()`, константу править не пришлось; поправлен только комментарий.

## Проверки (запущено)

- `cargo test -p trackly-app --test app_server im_`: 106 passed, 0 failed.
- `cargo test -p trackly-app --test app_gates im_`: 37 passed, 0 failed (+2 новых теста гейта).
- `cargo fmt --check`: чисто. `cargo clippy -p trackly-app --all-targets -- -D warnings`: чисто.
- Число im_-тестов в app_server не уменьшилось: в диффе тестов не добавлялось и не удалялось ни одного атрибута `#[test]`/`#[tokio::test]`. Абсолютная базовая линия до правки отдельным прогоном не снималась (прогон до изменений не делался), сравнение косвенное, по диффу.
- Сплошной прогон workspace не запускался (по условию плана).

## Отклонения

Нет. Коммит один вместо двух: план это допускает.

## Открытые вопросы

Нет. Требования в REQUIREMENTS.md не отмечались, STATE.md не правился.

## Self-Check: PASSED

Коммит `63ce65f9` существует; SUMMARY создан.
