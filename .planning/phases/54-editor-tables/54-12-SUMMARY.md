---
phase: 54-editor-tables
plan: 12
subsystem: infra
tags: [release, release-notes, ci, gates, tables]

requires:
  - phase: 54-editor-tables (планы 02, 06, 11, 14)
    provides: завершённый код таблиц, который проходит фазовый гейт
provides:
  - "предупреждение о ручном обновлении Link на macOS/Linux в черновиках релизов сервера и Link"
  - "фазовый гейт: проверки ci-fast и сплошной cargo test зелёные на a40f2c4a"
affects: [54-13 живая проверка, выпуск v1.6]

key-files:
  modified:
    - .github/workflows/release.yml
    - .github/workflows/release-link.yml

key-decisions:
  - "54-12: в release.yml абзац задан полем body рядом с generate_release_notes, в release-link.yml дописан в --notes"

requirements-completed: []

duration: около 35 мин
completed: 2026-12-26
---

# Phase 54 Plan 12: Заметки выпуска и фазовый гейт Summary

**Черновики релизов сервера и Link получают предупреждение о ручном обновлении Link на macOS и Linux; фаза проходит гейты ci-fast локально на macOS, сплошной cargo test — 4490 passed, 0 failed.**

## Коммиты

| Задача | Коммит | Что сделано |
|--------|--------|-------------|
| 1 | a40f2c4a | абзац UI-SPEC §7 дословно в release.yml и release-link.yml |
| 2 | нет отдельного | гейт ничего красного не нашёл, файлы не менялись; результаты ниже |

## Гейты (на a40f2c4a, после них дерево чистое)

| Гейт | Результат |
|------|-----------|
| `cargo fmt --all -- --check` | PASS |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `pnpm --dir ui svelte-check` | PASS |
| `pnpm --dir ui lint` | PASS (829 с) |
| `pnpm --dir ui build` | PASS |
| `pnpm --dir link-ui lint`, `build`, `svelte-check` | PASS |
| `check-privacy.mjs --hashes` и `check-privacy.selftest.mjs` | PASS |
| `check-write-site-gate-untouched.mjs --selftest` | PASS |
| `check-release-isolation.mjs --selftest` и обычный прогон | PASS |
| `check-link-no-channel-words.mjs --selftest` и обычный прогон | PASS |
| `check-prototype.mjs`: `--selftest`, `--final`, `--contrast`, `--approval`, `--ds-coverage`, `--privacy` | PASS |
| `check-lint-selftest-wiring.mjs` | PASS, 131 гейт; `check-chat-table` подключён с `--selftest` |
| Node 20.11.0: `check-chat-{table,doc-parity,drafts,edit,editor-schema,file-transfer,linkify-editor,menu,preview,render-safety,send}`, selftest и обычный прогон | PASS |

## Сплошной прогон

`TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1`

- exit 0, 531 с;
- 55 тестовых целей (включая doc-тесты);
- **4490 passed, 0 failed, 10 ignored**.

## Deviations from Plan

None - plan executed exactly as written. Коммита задачи 2 нет: менять было нечего.

## Что не проверено

- Черновики релизов не создавались. Что GitHub ставит `body` перед сгенерированными заметками, на этом репозитории не наблюдалось. Перед тегом открыть оба черновика и убедиться, что абзац на месте.
- На Node 20 прогнаны только перечисленные гейты фазы, а не весь `pnpm lint`; весь lint прогнан на Node 24.21.0.
- Всё выше — macOS. Ubuntu, Windows и CI на GitHub не запускались: push не делался.

**RTE-16 не отмечен выполненным:** заглушка (план 05) и заметки готовы, но живая проверка — план 13, а выпуск сервера и Link одним заходом (D-17) ещё впереди.

## Checkpoints

В плане чекпоинтов нет; ничего не авто-одобрялось. Приложение не запускалось.

## Known Stubs

Нет.

## Self-Check: PASSED

Коммит a40f2c4a есть в истории; строка «Сообщения с таблицами» есть в обоих workflow.
