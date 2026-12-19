---
phase: 52
slug: uat-windows
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-19
---

# Phase 52 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution. Source: 52-RESEARCH.md §Validation Architecture.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| Framework | Rust: `cargo test` (suite-бинарники `autotests=false`); UI: Node-гейты `ui/scripts/check-*.mjs` на рун-стенде `_rune-harness.mjs`; `svelte-check` |
| Config file | `crates/trackly-app/Cargo.toml` (`[[test]]`, `tests/suites/*.rs`), `ui/package.json` (`lint`) |
| Quick run command | `DEVELOPER_DIR=/Library/Developer/CommandLineTools TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test app_server -- chatmod_` (скоуп по фильтру; один `cargo test` одновременно) |
| Full suite command | команда CI из `docs/TESTING.md`: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` — **раз на границе волны, в фоне**; нужен собранный `ui/dist` (`pnpm --dir ui build`) |

Цели: `app_server` (im_*, chatmod_*), `app_gates` (гейты + `suite_wiring`), `app_auth` (`role_endpoint_matrix`), `app_attachments` (выдача файла), `infra_tests` (`-p trackly-infra --test infra_tests -- im_`/миграции), `export_bindings` (`cargo test -p trackly-app --test export_bindings`), `trackly-core` (`cargo test -p trackly-core`). Env: `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`; на macOS — `DEVELOPER_DIR=/Library/Developer/CommandLineTools` (память `xcode_license_linker_workaround`). UI: `pnpm --dir ui lint` (~10 мин; **не** включает svelte-check), `pnpm --dir ui exec svelte-check`, `pnpm --dir link-ui lint`/`build`/`svelte-check`; локально Node 24, для CI-паритета Node 20.11 через nvm.

Одновременно выполняется только один `cargo test`. Полный прогон — раз на границе волны, в фоне.

---

## Sampling Rate

- **Per task commit:** точечный `cargo test -p trackly-app --test <suite> -- <фильтр>` (одна цель) + соответствующий `node ui/scripts/check-*.mjs [--selftest]`.
- **Per wave merge:** `app_server`, `app_gates`, `app_auth`, `infra_tests`, `trackly-core`, `export_bindings`; `pnpm --dir ui lint` + `svelte-check` + `link-ui` (отдельные команды); полный `cargo test --workspace` — один раз в фоне на границе волны.
- **Phase gate:** сплошной прогон зелёный, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `check-privacy` на HEAD, затем остановка D-20 → сборки → UAT → `/gsd-verify-work`.

---

## Requirement → Test Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| ADM-04 | режим выключен → чтение чужого = `InvestigationOff` (409), включён → читает; админ без режима по-прежнему не читает | integration | `cargo test -p trackly-app --test app_server -- chatmod_mode` | ❌ Wave 0 (`tests/chatmod_mode.rs`) |
| ADM-04 | таймаут 1 ч / выход / потеря роли / рестарт → `mode_off` с причиной, парность в журнале | integration (часы подменяемы `Clock`) | `… -- chatmod_mode_pairing` | ❌ Wave 0 |
| ADM-04 | просмотр не двигает `last_read_seq`, `im_read_advances`, не виден в `message_info` | integration | `… -- chatmod_no_read_effect` | ❌ Wave 0 |
| ADM-04 | журнал: «Открыть беседу» = одна запись, история/догрузка — ноль | integration | `… -- chatmod_log_counts` | ❌ Wave 0 |
| ADM-03 | «Показать» без режима → отказ; с режимом → текст из снимка и вложения, запись журнала | integration | `… -- chatmod_deleted_show` | ❌ Wave 0 |
| ADM-03 | стирание: тело/версии/вложения/blob, копия-пересылка нетронута, цитата `deleted`, журнал без текста | integration + `app_attachments` | `… -- chatmod_purge` | ❌ Wave 0 |
| ADM-03 | доставка: онлайн-член получает `im_changed`; офлайн-курсор получает `purged` в дельте; reload-страница без надгробия; вышедший не видит снимка | integration (`im_support`, настоящий WS) | `… -- chatmod_purge_delivery` | ❌ Wave 0 |
| ADM-03 | удаление чужого (D-12): архивная комната, диалог с отключённым; `deleted_by≠author` | integration | `… -- chatmod_admin_delete` | ❌ Wave 0 |
| ADM-05 | история правок: дедупликация по `edited_at_utc`, вложения версий, «Убрано при правке» | integration | `… -- chatmod_revisions` | ❌ Wave 0 |
| ADM-06 | assign Author: неучастник — две строки, прежний остаётся участником, исключены system/отключённые | integration | `… -- chatmod_author_assign` | ❌ Wave 0 |
| ADM-06 | archive/unarchive, обязательный Автор без активного Автора, гонка → «нужен Автор» | integration | `… -- chatmod_room_archive` | ❌ Wave 0 |
| D-08 | `UPDATE/DELETE im_moderation_log` → ABORT; мутация «снять триггер» краснит тест | infra | `cargo test -p trackly-infra --test infra_tests -- im_moderation` | ❌ Wave 0 |
| все | роли: без сессии 401, Manager/Employee 403, Admin 200; Tauri-путь | `app_auth` | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` | ✅ расширить |
| все | паритет команд/маршрутов, `chatmod_*` не проходит Link-прокси | `app_gates` | `cargo test -p trackly-app --test app_gates -- http_route_parity` / `cargo test -p link-app api_name` | ✅ расширить |
| все | инвентари `im_changed`/`im_caller_active` охватывают новый файл | `app_gates` | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` | ✅ расширить |
| D-18 | каждая «take»-позиция долга | по месту (UI-гейты, `app_server`) | см. F6 | частично ✅ |
| D-24 | нагрузка 300 подключений / 50k | `#[ignore]` | `cargo test -p trackly-app --test chatmod_load --release -- --ignored --nocapture` | ❌ Wave 0 |
| SC-4 | живая UAT | manual-only (Windows/RDS/macOS) | чек-лист `52-UAT-CHECKLIST.md` | ❌ создаётся в фазе |

---

## Per-Task Verification Map

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky. Строки заполняются после создания планов.*

---

## Wave 0 Requirements

- [ ] `crates/trackly-app/tests/chatmod_*.rs` (см. таблицу) + подключение в `tests/suites/server.rs`; `chatmod_load.rs` — отдельный `[[test]]`
- [ ] расширение `im_changed_gate`/`im_caller_active_gate` на список файлов
- [ ] `crates/trackly-infra/tests/` тест V072 (по образцу `im_notify_migration.rs`) и триггеров журнала
- [ ] фикстура DTO `purged` для `ui/scripts/fixtures/chat-messages/dto-visibility.json` + `im_dto_golden.rs`
- [ ] UI: `check-chat-moderation.mjs` (мутационные кейсы: чужая лента не касается общих сторов; баннер сверяет режим; 409 ≠ onForbidden) + подключение в `pnpm lint`/`check-lint-selftest-wiring`
- [ ] Framework install: не требуется

Тесты создаются в том же плане, что и проверяемый код (до реализации внутри задачи).

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Экраны «Модерации» до сборок (D-20): показать D-07, D-09, D-12, D-16 | ADM-03…06 | Визуальная приёмка пользователем | Браузер на Mac, свежий `ui/dist` |
| Сквозная проверка: домен, вне домена, GPO, подпись, автовход, чат, уведомления, обновление, откат, RDS, автозапуск, macOS | SC-4, LNK-03/05/13, DST-01…06, UPD-04, CHT-07…11 | Нужны живые Windows-ПК, AD, RDS | `52-UAT-CHECKLIST.md`, результаты только обезличенно |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
