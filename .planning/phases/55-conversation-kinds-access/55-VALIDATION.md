---
phase: 55
slug: conversation-kinds-access
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-26
validated: 2026-12-27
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
| 1 | RCH-02 | таблица истинности правила (роль × автор × участник × активность × тип × статус) | unit | `cargo test -p trackly-core chat` | ✅ `domain/chat.rs` | ✅ green |
| 1 | RCH-02 | смена роли/блокировка/участник меняют доступ без правки состава; подброшенная `im_members` не даёт доступа | integration | `cargo test -p trackly-infra --test infra_tests -- im_access` | ✅ | ✅ green |
| 2 | RCH-02 | «чужая» == «нет такой» на всех `im_*`, вложениях, файле/миниатюре; WS-получатели | integration | `cargo test -p trackly-app --test app_server -- im_conv_access` | ✅ | ✅ green |
| 2 | RCH-02 | `chat_*` 404 на HTTP и сервисе (путь Tauri) | integration | `cargo test -p trackly-app --test app_chat` ; `cargo test -p trackly-app --test app_auth -- chat_role_matrix_http` | ✅ | ✅ green |
| 2 | RCH-02 | вложения и `trackly-att` | integration | `cargo test -p trackly-app --test app_attachments` | ✅ | ✅ green |
| 3 / D-09 | RCH-02 | матрица вид × операция, exhaustive match + инвентарь маршрутов `http/im.rs` | integration | `cargo test -p trackly-app --test app_server -- im_kind_matrix` | ✅ | ✅ green |
| 3 | RCH-02 | V075 на непустой БД: построчная сверка, `sqlite_sequence`, `user_version` | integration | `cargo test -p trackly-infra --test infra_tests -- im_kinds_migration` | ✅ | ✅ green |
| 3 | RCH-02 | прежнее поведение dialog/room | regression | `cargo test -p trackly-app --test app_server -- im_` ; `-- chatmod_` | ✅ | ✅ green |
| D-09 | RCH-02 | гейт: нет прямых `member_row_on` для авторизации в `trackly-app/src` | gate | `cargo test -p trackly-app --test app_gates` | ✅ `im_access_gate.rs` | ✅ green |
| D-05 | RCH-02 | UI трактует NOT_FOUND как «Нет доступа» | gate | `pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir ui build` | ✅ | ✅ green |
| G-4 (55-11..14) | RCH-02 | смена роли/активности/удаления заявки шлёт сигнал доступа; WS-сокет перечитывает роль и закрывается при отзыве | integration | `cargo test -p trackly-app --test app_server -- request_access_ws` | ✅ | ✅ green |
| G-4 (55-11..14) | RCH-02 | реестр мутаций доступа: каждый write-site вызывает сигнал | gate | `cargo test -p trackly-app --test app_gates -- request_access_signal_gate` | ✅ | ✅ green |
| G-4 (55-11..14) | RCH-02 | клиент: список/карточка/счётчики реагируют на потерю и получение доступа (12 мутантов) | gate | `node ui/scripts/check-request-access.mjs --selftest && node ui/scripts/check-request-access.mjs` (в `pnpm lint`) | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `crates/trackly-infra/tests/im_kinds_migration.rs`, `im_access.rs` + строки в `tests/suites/infra.rs`
- [x] `crates/trackly-app/tests/im_conv_access.rs`, `im_kind_matrix.rs` + строки в `tests/suites/server.rs`
- [x] хелпер создания request-/announcement-бесед в `tests/im_support/mod.rs` (вымышленные ФИО)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Чат заявки в UI для постороннего показывает «Нет доступа» | RCH-02 / D-05 | WKWebView/WebView2 рантайм не покрыт гейтами | открыть чужую заявку под сотрудником без доступа по LAN и в десктопе |
| Обновление реальной dev-БД с историей v1.5 | RCH-02 крит. 3 | живые данные | запустить приложение на копии dev-БД, пройти диалоги/комнаты/поиск/модерацию (пройдено в 55-10; отправка файла не подтверждена) |
| Реактивное скрытие/появление заявки при смене доступа | RCH-02 / G-4 | рантайм WebView | 55-HUMAN-UAT тест 4, пункты A–F — пройдено 2026-12-27 |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 300s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-27

---

## Validation Audit 2026-12-27

| Metric | Count |
|--------|-------|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

Прогон после быстрой задачи 261227-1st (все цели по очереди, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`):

| Цель | Результат |
|------|-----------|
| `trackly-core --lib chat` | 10 passed |
| `infra_tests -- im_access im_kinds_migration` | 23 passed |
| `app_server -- im_ request_access_ws chatmod_` | 431 passed |
| `app_gates` | 394 passed, 1 ignored |
| `app_chat` | 51 passed |
| `app_auth -- chat_role_matrix_http` | 1 passed |
| `app_attachments` | 118 passed |
| `pnpm --dir ui lint` (вкл. `check-request-access`) | OK |
| `svelte-check` | 0 errors, 0 warnings (1496 файлов) |

`pnpm build`, clippy, fmt и сплошной прогон в этом аудите не повторялись (зелёные в 55-14).
