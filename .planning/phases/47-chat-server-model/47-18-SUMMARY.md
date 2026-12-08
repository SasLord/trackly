---
phase: 47-chat-server-model
plan: 18
subsystem: planning
tags: [gap-closure, roadmap, boundary-check]
requires: [47-11, 47-12, 47-13, 47-14, 47-15, 47-16, 47-17]
provides:
  - входные условия Фаз 49 и 50 (WR-03, IN-01, WR-06, IN-03) в ROADMAP
  - условие клиента Фазы 48 по сигналу im_changed диалога
  - граничная проверка пакета 47-11..47-17
key-files:
  modified: [.planning/ROADMAP.md]
requirements-completed: []
duration: ~25 мин
completed: 2026-12-08
---

# Phase 47 Plan 18: граничная проверка и входные условия Фаз 49/50

Отложенные WR-03, WR-06, IN-01 и IN-03 записаны в ROADMAP как входные условия Фаз 49 и 50, а пакет 47-11..47-17 проверен гейтами и целевыми прогонами. Все они зелёные.

## Task 1: ROADMAP

- В Phase 49 добавлен абзац «Входные условия (из Фазы 47)». Он содержит WR-03 (привязка attachmentId к беседе и автору), IN-01 (UNC/file:// и href через DOM) и апостроф по грамматике 47-13.
- В Phase 50 добавлен абзац «Входные условия (из Фазы 47)». Он содержит WR-06 (поле удалённости, `left_effective_on`, ADR 0003), IN-03 (FTS) и слой видимости.
- В Phase 48 добавлена отдельная строка «Условие клиента (из Фазы 47)». Сигнал im_changed по диалогу при отключении/включении собеседника несёт `rev = last_seq`, поэтому клиент не должен отбрасывать его по `rev <= известного`; истина — ответ sync.
- В Phase 47 строка «Plans» обновлена до 18 планов. Добавлена группа «Gap closure (47-11..47-18)», пункты отмечены `[x]`.
- `grep -c "Входные условия (из Фазы 47)"` даёт 2.
- Коммит: a15a873a.

### Подтверждение отсутствия путей IN-03

Команда: `grep -rn "UPDATE im_messages\|DELETE FROM im_messages\|im_messages_fts" crates/*/src`

Результат (3 строки):
- `im_sqlite.rs:627` — `INSERT INTO im_messages_fts` (только при вставке)
- `im_sqlite.rs:643` — `UPDATE im_messages SET reply_to_id` (единственный допустимый UPDATE)

Путей UPDATE тела, DELETE или purge нет, поэтому IN-03 остаётся отложенным до Фазы 50.

## Task 2: граничные прогоны (по одному процессу cargo, последовательно)

| Пункт | Результат |
|---|---|
| cargo fmt --all -- --check | чисто |
| cargo clippy --workspace --all-targets -- -D warnings | rc=0 |
| trackly-core --lib | 219 passed, 0 failed |
| trackly-infra --test infra_tests | 350 passed, 0 failed |
| trackly-app --test app_chat | 50 passed, 0 failed |
| trackly-app --test app_gates | 334 passed, 0 failed, 1 ignored |
| trackly-app --test app_server | 323 passed, 0 failed (112 тестов с `im_` в имени, база 94) |
| pnpm --dir ui build | собрано |
| pnpm --dir ui lint | зелёный, 88 гейтов подключены |
| pnpm --dir ui exec svelte-check | 537 файлов, 0 ошибок, 0 предупреждений |
| privacy (full-HEAD) | PASS, 0 нарушений |

Прогоны шли с TRACKLY_AD_MOCK=1, TRACKLY_SNMP_MOCK=1 и `--test-threads=1`. Параллельно cargo не запускался.

Полный прогон workspace: выполняет оркестратор после плана, здесь не запускался.

## Deviations from Plan

- Полный прогон workspace (Task 2 п. 5) не выполнялся, по указанию оркестратора.
- Коммиты сделал исполнитель, а не оркестратор, по указанию оркестратора.
- `pnpm check` в ui отсутствует, использован `pnpm --dir ui exec svelte-check`.
- В Phase 48 добавлена строка с условием клиента, по указанию оркестратора.
- STATE.md и REQUIREMENTS.md не менялись.

## Self-Check: PASSED
