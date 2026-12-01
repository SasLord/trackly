---
phase: 44-link
plan: 21
subsystem: server-lifecycle
tags: [gap-closure, G-1, tls, startup]
requires: []
provides:
  - start_configured_server (lib): server start errors never abort app startup
  - AppCtx.server_last_error slot, server_error in NetworkSettingsDto / ServerStatusDto
affects: [Settings -> Network]
key-files:
  created:
    - crates/trackly-app/tests/server_start_resilience.rs
  modified:
    - crates/trackly-app/src/main.rs
    - crates/trackly-app/src/server/mod.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/dto/auth.rs
    - crates/trackly-app/src/http/settings.rs
    - crates/trackly-app/src/tauri_cmds/auth.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/src/features/settings/NetworkSettings.svelte
decisions:
  - "Failure to load custom cert never falls back to self-signed silently (D-06)"
  - "bind happens before tokio::spawn in the startup helper so bind errors reach the slot"
metrics:
  tasks: 2
  completed: 2026-12-01
---

# Phase 44 Plan 21: G-1 server start resilience Summary

Startup server block moved from `main.rs` into `server::start_configured_server`, which returns `()`: cert, address and bind errors are stored in `AppCtx.server_last_error` and shown in Settings -> Network instead of aborting the application.

## Tasks

1. Startup helper + slot + tests — commit db7f74a7
2. `server_error` in DTOs, toggle records/clears reason, UI error block — commit 97be5679

## Verification

- `cargo test -p trackly-app --test app_server server_start_resilience` — 4/4 (missing cert, self-signed start + error clear, bad host, busy port).
- `cargo fmt --check`, `cargo clippy -p trackly-app --all-targets -D warnings`, `svelte-check` (0/0), `pnpm lint`, `pnpm build`, privacy gate — green.

## Deviations from Plan

1. **[Rule 3 - Blocking]** Test targets are suite binaries (`autotests = false`); the new test file is wired into `tests/suites/server.rs` (target `app_server`), not a standalone `--test server_start_resilience`.
2. **[Rule 3 - Blocking]** `server_last_error` added to every `AppCtx` struct literal (health.rs x2, six test fixtures).
3. Test 1 "mutation" check is structural: the helper returns `()`, so a stray `?` no longer compiles; not run as a runtime mutation.
4. The toggle path (HTTP and Tauri) was wrapped (`*_inner` + `record_server_start_result`) rather than edited; its bind-inside-spawn behavior is unchanged (out of plan scope, bind failures there still only log).
5. `pnpm --dir ui <script>` failed in this environment; gates were run from `ui/` directly.
6. `ui/src/bindings.ts` is gitignored; regenerated locally, not committed.

## Known Stubs

None.

## Self-Check: PASSED
