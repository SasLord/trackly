---
phase: 55
slug: conversation-kinds-access
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-26
---

# Phase 55 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (suite-бинарники, `[[test]]` в `Cargo.toml`) + pnpm-гейты UI |
| **Config file** | `crates/*/Cargo.toml`, `tests/suites/*.rs`; env `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1` |
| **Quick run command** | `cargo test -p trackly-app --test app_server -- im_` |
| **Full suite command** | `cargo test --workspace --no-fail-fast -- --test-threads=1` (часы; один раз на границе волны, в фоне; никогда параллельно) |
| **Estimated runtime** | quick ~2–5 мин; full — часы |

---

## Sampling Rate

- **After every task commit:** соответствующая скоупленная цель из карты ниже
- **After every plan wave:** `app_server`, `app_chat`, `app_gates`, `app_attachments`, `infra_tests` по очереди + `cargo clippy --workspace --all-targets -- -D warnings` + `cargo fmt --all -- --check`
- **Before `/gsd-verify-work`:** Full suite must be green
- **Max feedback latency:** ~300 seconds (скоупленные цели)

---

## Per-Task Verification Map

| Крит. | Requirement | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---|---|---|---|---|---|---|
| 1 | RCH-02 | таблица истинности правила (роль × автор × участник × активность × тип × статус) | unit | `cargo test -p trackly-core chat` | дополнить `domain/chat.rs` | ⬜ pending |
| 1 | RCH-02 | смена роли/блокировка/участник меняют доступ без правки состава; подброшенная `im_members` не даёт доступа | integration | `cargo test -p trackly-infra --test infra_tests -- im_access` | ❌ W0 | ⬜ pending |
| 2 | RCH-02 | «чужая» == «нет такой» на всех `im_*`, вложениях, файле/миниатюре; WS-получатели | integration | `cargo test -p trackly-app --test app_server -- im_conv_access` | ❌ W0 | ⬜ pending |
| 2 | RCH-02 | `chat_*` 404 на HTTP и сервисе (путь Tauri) | integration | `cargo test -p trackly-app --test app_chat` ; `cargo test -p trackly-app --test app_auth -- chat_role_matrix_http` | ✅ обновить | ⬜ pending |
| 2 | RCH-02 | вложения и `trackly-att` | integration | `cargo test -p trackly-app --test app_attachments` | ✅ дополнить | ⬜ pending |
| 3 / D-09 | RCH-02 | матрица вид × операция, exhaustive match + инвентарь маршрутов `http/im.rs` | integration | `cargo test -p trackly-app --test app_server -- im_kind_matrix` | ❌ W0 | ⬜ pending |
| 3 | RCH-02 | V075 на непустой БД: построчная сверка, `sqlite_sequence`, `user_version` | integration | `cargo test -p trackly-infra --test infra_tests -- im_kinds_migration` | ❌ W0 | ⬜ pending |
| 3 | RCH-02 | прежнее поведение dialog/room | regression | `cargo test -p trackly-app --test app_server -- im_` ; `-- chatmod_` | ✅ | ⬜ pending |
| D-09 | RCH-02 | гейт: нет прямых `member_row_on` для авторизации в `trackly-app/src` | gate | `cargo test -p trackly-app --test app_gates` | дополнить | ⬜ pending |
| D-05 | RCH-02 | UI трактует NOT_FOUND как «Нет доступа» | gate | `pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir ui build` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `crates/trackly-infra/tests/im_kinds_migration.rs`, `im_access.rs` + строки в `tests/suites/infra.rs`
- [ ] `crates/trackly-app/tests/im_conv_access.rs`, `im_kind_matrix.rs` + строки в `tests/suites/server.rs`
- [ ] хелпер создания request-/announcement-бесед в `tests/im_support/mod.rs` (вымышленные ФИО)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Чат заявки в UI для постороннего показывает «Нет доступа» | RCH-02 / D-05 | WKWebView/WebView2 рантайм не покрыт гейтами | открыть чужую заявку под сотрудником без доступа по LAN и в десктопе |
| Обновление реальной dev-БД с историей v1.5 | RCH-02 крит. 3 | живые данные | запустить приложение на копии dev-БД, пройти диалоги/комнаты/поиск/модерацию |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
