---
phase: 53
slug: debt-overlay-spike
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-25
---

# Phase 53 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: `53-RESEARCH.md` §Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (suite-бинарники `tests/suites/*.rs`), `check-*.mjs` в `pnpm lint`, `svelte-check`, clippy, fmt |
| **Config file** | `crates/trackly-app/Cargo.toml` `[[test]]`, `ui/package.json`, `link-ui/package.json`, `.github/workflows/ci-fast.yml` |
| **Quick run command** | `cargo test -p trackly-app --test app_gates tx_atomicity` (или suite затронутой области) |
| **Full suite command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` (долго; один раз на границе волны, в фоне, не параллельно с другим cargo test) |
| **Estimated runtime** | quick ~60–120 s; full — часы |

---

## Sampling Rate

- **After every task commit:** quick-команда затронутой области + `cargo fmt --all -- --check`
- **After every plan wave:** `cargo clippy --workspace --all-targets -- -D warnings`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint`, `pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir link-ui build` (разные гейты: `lint` не включает `svelte-check`)
- **Before `/gsd-verify-work`:** полный набор ci-fast зелёный (CI на Node 20)
- **Max feedback latency:** ~120 s для quick

---

## Per-Task Verification Map

| Req | Behavior | Test Type | Automated Command | File Exists | Status |
|-----|----------|-----------|-------------------|-------------|--------|
| DBT-01 | расхождение любой из трёх копий версии WS-протокола краснит | gate + selftest | `node ui/scripts/check-ws-protocol-version.mjs --selftest && node ui/scripts/check-ws-protocol-version.mjs` | ❌ W0 | ⬜ pending |
| DBT-02 | откат многошаговых записей (таблицы A/B инвентаря) | integration | `cargo test -p trackly-app --test <suite области> tx_rollback` | ❌ W0 | ⬜ pending |
| DBT-02 | нет новых неатомарных мест; освобождения двух категорий (D-13) | gate | `cargo test -p trackly-app --test app_gates tx_atomicity` | ❌ W0 | ⬜ pending |
| DBT-02 / D-14 | приём принтеров возвращает частичный результат | integration | `cargo test -p trackly-app --test <suite printers> admit_partial` | ❌ W0 | ⬜ pending |
| D-11 / D-15 | остановка сервера и выход дожидаются записей | integration | `cargo test -p trackly-app --test app_server server_drain_on_stop` | ⚠ дополнить | ⬜ pending |
| DBT-03 | фраза атрибуции Twemoji в UI «О программе» | gate + selftest | `node ui/scripts/check-about-attribution.mjs --selftest && node ui/scripts/check-about-attribution.mjs` | ❌ W0 | ⬜ pending |
| Спайк | флаг выключен по умолчанию; метки `announce-*` исключены из window-state; права окна | unit | `cargo test -p link-app` | ⚠ дополнить | ⬜ pending |
| Спайк | link-ui собирается | build | `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/trackly-app/tests/tx_atomicity_gate.rs` + строка в `tests/suites/gates.rs`
- [ ] тесты отката (новый файл + строка в suite)
- [ ] `ui/scripts/check-ws-protocol-version.mjs`, `ui/scripts/check-about-attribution.mjs` + вызовы в `lint`
- [ ] `53-HUMAN-UAT.md`: macOS, Windows, RDS, остановка сервера по LAN, «О программе»

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Окно «поверх всех» по сценариям × ОС | спайк / PRS-10 | поведение оконного менеджера живой ОС | `53-HUMAN-UAT.md`, таблица результата спайка |
| Отложенный показ (блокировка, презентация, демонстрация, D3D, RDS-lock) | PRS-06 (D-04) | состояние ОС | `53-HUMAN-UAT.md` |
| Остановка сервера во время создания акта по LAN | D-11 | живая сеть Windows | `53-HUMAN-UAT.md` |
| Атрибуция видна в «Настройки → О программе» | DBT-03 | визуально в приложении | `53-HUMAN-UAT.md` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 120s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
