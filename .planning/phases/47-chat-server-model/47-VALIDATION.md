---
phase: 47
slug: chat-server-model
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-05
---

# Phase 47 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (Rust, tokio-тесты на `AppCtx`/`build_router` + `oneshot`); Node-скрипты `check-*.mjs` |
| **Config file** | `crates/trackly-app/tests/im_support/mod.rs`, `crates/trackly-infra::test_support::test_db` |
| **Quick run command** | `cargo test -p trackly-core --lib domain::im_doc` / точечный `cargo test -p <crate> --test <файл>` |
| **Full suite command** | один прогон `ci-full` на границе волны, в фоне, одним процессом (сплошной cargo локально не гонять) |
| **Estimated runtime** | точечный тест ~60–180 с (холодная линковка trackly-app дольше) |

---

## Sampling Rate

- **After every task commit:** точечный `cargo test -p <crate> --test <файл>` по затронутому; `node ui/scripts/check-chat-doc-parity.mjs` при правке схемы документа
- **After every plan wave:** все `im_*` тесты `trackly-app` по одному (`--test` по очереди), `cargo test -p trackly-core --lib`, `cargo test -p trackly-infra --test im_repo --test im_migration`
- **Before `/gsd-verify-work`:** `ci-full` зелёный; `cargo fmt --check`, `cargo clippy -D warnings`, `pnpm --dir ui lint`, `pnpm --dir ui check` — каждая команда отдельно
- **Max feedback latency:** ~180 секунд на точечный тест

---

## Per-Task Verification Map

Заполняется по планам (ID задач — `47-NN-MM`). Карта «требование → команда» — опорная:

| Requirement | Behavior | Test Type | Automated Command | File Exists | Status |
|-------------|----------|-----------|-------------------|-------------|--------|
| CHT-01 | поиск людей (фильтры D-07, регистр/ё), self-диалог 400, дедуп диалога | router + unit | `cargo test -p trackly-app --test im_people` | ❌ W0 | ⬜ pending |
| CHT-02 | создание комнаты: название 1…80, участники, системные строки | integration | `cargo test -p trackly-app --test im_rooms` | ❌ W0 | ⬜ pending |
| CHT-03 | add/remove/leave: права Автора, вся история видна | integration | `cargo test -p trackly-app --test im_membership` | ✅ (править `last+1`→0) | ⬜ pending |
| CHT-04 | авто/ручная передача роли, один Автор (UNIQUE) | integration + repo | `cargo test -p trackly-app --test im_author_role`; `cargo test -p trackly-infra --test im_repo` | ❌ W0 / ✅ | ⬜ pending |
| CHT-05 | тексты D-06, порядок системных строк | integration | `cargo test -p trackly-app --test im_system_messages` | ❌ W0 | ⬜ pending |
| CHT-06 | вернувшийся видит всё; снимок ревизии для исключённого | repo + integration | `cargo test -p trackly-infra --test im_repo`; `cargo test -p trackly-app --test im_sync` | ✅ расширить | ⬜ pending |
| CHT-12 | отключение (3 пути) → вывод из комнат + передача; диалог read-only; автоархив | integration | `cargo test -p trackly-app --test im_user_disable` | ❌ W0 | ⬜ pending |
| CHT-12 (гейт) | каждый путь отключения вызывает `detach_user_on` | source gate | `cargo test -p trackly-app --test im_disable_paths_gate` | ❌ W0 | ⬜ pending |
| CHT-13 | закреп, лимит, порядок `im_list` | router | `cargo test -p trackly-app --test im_pins` | ❌ W0 | ⬜ pending |
| RTE-09 | валидатор по golden-фикстуре | unit | `cargo test -p trackly-core --lib domain::im_doc` | ❌ W0 | ⬜ pending |
| RTE-09 | XSS-корпус через `im_send`: 400 и строк не прибавилось | router | `cargo test -p trackly-app --test im_doc_xss` | ❌ W0 | ⬜ pending |
| RTE-09 | паритет JS↔Rust | node | `node ui/scripts/check-chat-doc-parity.mjs --selftest && node ui/scripts/check-chat-doc-parity.mjs` | ❌ W0 | ⬜ pending |
| схема | V063: `user_version=63`, FTS5 trigram, колонки, индексы | migration | `cargo test -p trackly-infra --test im_migration` | ✅ расширить | ⬜ pending |
| сигналы | im_changed после каждого мутатора; нет при отказе | integration + gate | `cargo test -p trackly-app --test im_ws_fanout`; `--test im_changed_gate` | ✅ / ❌ W0 | ⬜ pending |
| маршруты | каждый новый `/api/v1/im_*` — JSON, 401/403 | router | `cargo test -p trackly-app --test im_http` | ✅ расширить | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] `scripts/fixtures/chat-doc/cases.json` — golden + XSS-корпус (RTE-09), только вымышленные имена/хосты
- [ ] `crates/trackly-core/src/domain/im_doc.rs` с тестом по фикстуре
- [ ] `ui/scripts/check-chat-doc-parity.mjs` + JS-зеркало + строка в `ui/package.json` `lint` (+ `--selftest`)
- [ ] тест-файлы `im_people`, `im_rooms`, `im_author_role`, `im_system_messages`, `im_user_disable`, `im_pins`, `im_doc_xss`; гейты `im_disable_paths_gate`, `im_changed_gate`
- [ ] хелперы `im_support` (`seed_user` с `is_active`, `seed_room`, чтение системных сообщений)
- [ ] мутационная проверка гейтов на реальном исходнике (якорь уникален, `count == 1`)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| — | — | Видимое поведение — Фаза 48; в 47 всё проверяется через API и тесты | — |

*All phase behaviors have automated verification.*

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 180s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
