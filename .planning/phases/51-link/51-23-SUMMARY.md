---
phase: 51-link
plan: 23
subsystem: link-app
tags: [link, state-contract]
requires: ["51-12"]
provides: ["LinkUserView.id"]
key-files:
  modified:
    - crates/link-app/src/state.rs
    - crates/link-app/src/authflow.rs
    - crates/link-app/tests/fixtures/link_state.json
    - crates/link-app/tests/state_contract.rs
    - link-ui/src/lib/linkState.ts
metrics:
  completed: 2026-12-17
---

# Phase 51 Plan 23: id пользователя в состоянии Link

LinkUserView несёт числовой id сервера (LinkUser.id); Rust, golden-фикстура и TS-зеркало согласованы, гейт check-link-state зелёный.

## Что сделано
- Task 1: поле `id: i64`, заполнение в `authflow::view`, все конструкторы (src и tests) обновлены, фикстура дополнена. Коммит e26f40a3.
- Task 2: `id: number` в TS-интерфейсе. Коммит 621b519b.

## Deviations from Plan
**[Rule 3 - Blocking]** `state_contract::commands_fixture_has_thirteen_names` был красным до плана (в фикстуре 22 команды после планов 09-13). Тест переименован в `commands_fixture_has_all_names`, ожидание 22. Вошло в коммит Task 1.

## Проверки
state_contract 5/5, build --all-targets, clippy -D warnings, fmt, check-link-state (selftest и основной), svelte-check 0 ошибок. По запросу оркестратора: `cargo test -p trackly-app --test app_auth role_endpoint_matrix` — 35 passed, 0 failed.

## Self-Check: PASSED
