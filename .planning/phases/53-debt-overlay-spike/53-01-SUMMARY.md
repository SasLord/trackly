---
phase: 53-debt-overlay-spike
plan: 01
subsystem: infra
tags: [websocket, protocol-version, ci-gate, link-proto]

requires: []
provides:
  - "Единый Rust-источник версии WS-протокола: link_proto::SUPPORTED_WS_PROTOCOL"
  - "Гейт check-ws-protocol-version (сверка трёх копий, --selftest) в pnpm lint"
affects: [расширение WS-протокола, фазы 54-61]

tech-stack:
  added: []
  patterns:
    - "Текстовый гейт Rust против TS на gateMain: якоря мутантов строятся от текущего значения константы"

key-files:
  created:
    - ui/scripts/check-ws-protocol-version.mjs
  modified:
    - crates/trackly-app/src/http/ws.rs
    - ui/package.json

key-decisions:
  - "TS-копию из Rust не генерируем: литерал в ws.ts остаётся, расхождение ловит гейт"
  - "Якоря мутантов вычисляются из update.rs, чтобы законный подъём версии не ломал selftest"

patterns-established:
  - "Отсутствие файла или значения в гейте сверки — нарушение, не SKIP"

requirements-completed: [DBT-01]

duration: 17min
completed: 2026-12-25
---

# Phase 53 Plan 01: Единый источник версии WS-протокола Summary

**Сервер берёт версию WS-протокола из `link_proto::SUPPORTED_WS_PROTOCOL` (та же константа, что у Link), а расхождение с литералом в TS-клиенте валит `pnpm lint`.**

## Performance

- **Duration:** около 17 мин (большая часть — прогон `pnpm lint`)
- **Started:** 2026-12-25T06:36Z
- **Completed:** 2026-12-25T06:53Z
- **Tasks:** 1 из 1
- **Files modified:** 3

## Accomplishments

- `ws.rs`: `pub const WS_PROTOCOL_VERSION: u32 = link_proto::SUPPORTED_WS_PROTOCOL;` — `link_device_ws.rs` не менялся.
- Новый гейт с правилами V1 (нет файла или значения), V2 (числа в `update.rs` и `ws.ts` различаются), V3 (в `ws.rs` не алиас).
- `packages/transport/src/ws.ts` не изменён, якорь мутанта в `check-ws-resync.mjs` цел.

## Task Commits

1. **Task 1: Алиас версии в Rust и гейт трёх копий** - `ae97bc5c` (feat)

## Проверки

| Команда | Результат |
|---------|-----------|
| `check-ws-protocol-version.mjs` до правки `ws.rs` | красный, V3 (ожидаемо) |
| `check-ws-protocol-version.mjs --selftest` и простой прогон | зелёный, 4 мутанта из 4 обнаружены |
| тот же selftest на Node 20.11.0 (версия CI) | зелёный |
| `check-ws-resync.mjs --selftest` | зелёный |
| `check-lint-selftest-wiring.mjs` | зелёный, 129 гейтов |
| `check-gate-coverage.mjs` | зелёный |
| `pnpm --dir ui lint` целиком (Node 24) | код 0 |
| `cargo clippy -p trackly-app --all-targets -- -D warnings` | зелёный |
| `cargo fmt --all -- --check` | зелёный |
| `check-privacy` (pre-commit) | 0 нарушений |

`cargo test` по условию плана не запускался. `svelte-check` не запускался: исходники UI не менялись. CI на GitHub не прогонялся.

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

`pnpm lint` идёт дольше трёх минут и был автоматически переведён в фон; результат дождался, код выхода 0. Ненулевой статус той фоновой команды дал дополнительный вызов prettier из корня репозитория (плагин не резолвится из корня); из `ui/` проверка тех же файлов зелёная.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

Критерий 1 ROADMAP фазы 53 выполнен. При следующем изменении версии править `link-proto/src/update.rs` и `packages/transport/src/ws.ts`.

## Self-Check: PASSED

- FOUND: `ui/scripts/check-ws-protocol-version.mjs`
- FOUND: коммит `ae97bc5c`
