---
phase: 45
slug: link
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-02
---

# Phase 45 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: раздел «Validation Architecture» в `45-RESEARCH.md`.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo test (suite-бинарники) + node-гейты (`scripts/*.mjs`) + svelte-check / eslint (UI) |
| **Config file** | `docs/TESTING.md`; тесты `crates/link-app/tests/`, `crates/trackly-app/tests/suites/*.rs` |
| **Quick run command** | `DEVELOPER_DIR=/Library/Developer/CommandLineTools TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p link-app -- --test-threads=1` |
| **Full suite command** | команда ci-full из `docs/TESTING.md` (один `cargo test` одновременно, в фоне, раз на границе волны) |
| **Estimated runtime** | quick ~120 s; full — см. `docs/TESTING.md` |

---

## Sampling Rate

- **After every task commit:** целевой тест затронутого модуля (`cargo test -p <crate> <имя>`); при правке workflow — `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs`
- **After every plan wave:** `cargo test -p link-app`, `cargo test -p trackly-app --test app_server`, `--test app_gates`, `pnpm --dir ui lint && pnpm --dir ui check`, `pnpm --dir link-ui lint`
- **Before `/gsd-verify-work`:** полный прогон зелёный + живой UAT на Windows (D-23)
- **Max feedback latency:** 300 s (целевые тесты)

---

## Per-Task Verification Map

> Заполняется планировщиком/исполнителем по ID задач. Карта требований → тестов:

| Requirement | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|-------------|-----------------|-----------|-------------------|-------------|--------|
| UPD-02 | Подпись дескриптора: ключ из списка принят; чужой/битый отвергнут; sha256-несовпадение отвергнуто | unit | `cargo test -p link-app update::verify`; `cargo test -p trackly-app --test app_server link_builds::` | ❌ W0 | ⬜ pending |
| UPD-02 | Подпись `tauri signer sign` проверяется `minisign-verify` (тестовая пара ключей) | unit | `cargo test -p link-app update::verify::fixture_from_tauri_cli` | ❌ W0 | ⬜ pending |
| UPD-03 | Загрузка → список → назначение канала; повтор идемпотентен; не X.Y.Z отклонена | integration | `cargo test -p trackly-app --test app_server link_builds::` | ❌ W0 | ⬜ pending |
| UPD-04 | Резолвер: устройство > пользователь > stable; пустой тест → stable | unit | `cargo test -p trackly-app link_build_service::resolve` | ❌ W0 | ⬜ pending |
| UPD-05 | Ответы check/скачивания без упоминаний канала; чужой sha → 404 | integration | `cargo test -p trackly-app --test app_server link_update_isolation::` | ❌ W0 | ⬜ pending |
| UPD-06 | Откат: прежняя сборка назначена → check отдаёт её | integration | `cargo test -p trackly-app --test app_server link_builds::rollback` | ❌ W0 | ⬜ pending |
| UPD-01 | Триггеры (старт/hint/опрос), jitter, отказ при неверном пине/подписи, ожидание простоя | unit | `cargo test -p link-app --test update_flow` | ❌ W0 | ⬜ pending |
| DST-05 | `PolicyConfigSource`: значения, приоритет, невалидное = Invalid | unit | `cargo test -p link-app config::policy` | ❌ W0 | ⬜ pending |
| DST-03 | Authenticode на exe/установщике | CI | шаг workflow `Verify Authenticode` | ❌ W0 | ⬜ pending |
| DST-04 | DMG/AppImage собираются | CI | `gh workflow run release-link.yml` (dry-run) | ❌ | ⬜ pending |
| UPD-07 | Изоляция релизов Link от Trackly | node gate | `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs` | ✅ (править) | ⬜ pending |
| ADM-01/02 | Вкладка «Сборки», столбцы «Канал», «Версия → целевая»; DTO | svelte-check / lint / specta | `pnpm --dir ui check`; `pnpm --dir ui lint`; `cargo test -p trackly-app --test export_bindings` | частично ✅ | ⬜ pending |
| — | Реестровые гейты, версия миграции (`PRAGMA user_version`) | gate | `cargo test -p trackly-app --test app_gates`; `cargo test -p trackly-infra --test infra_tests` | ✅ | ⬜ pending |
| — | Приватность | gate | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ⬜ pending |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [ ] Спайк Windows: `workflow_dispatch` собирает 0.0.1 и 0.0.2 с тестовыми ключом/сертификатом — подтвердить A1–A4 (тихая установка, даунгрейд, релонч скрытым)
- [ ] `crates/link-app/tests/update_flow.rs`, юнит-тесты `update::verify`, фикстура подписи (тестовая пара minisign)
- [ ] `crates/trackly-app/tests/link_builds.rs`, `link_update_isolation.rs` + подключение в `tests/suites/app_server.rs`
- [ ] Мутационная проверка: снять проверку подписи в сервисе → тест краснеет (уникальный якорь)
- [ ] Обновление `scripts/check-release-isolation.mjs` и его selftest
- [ ] Фикстуры канал vs stable расходятся до/после фикса (не вакуумный тест)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Автообновление 0.0.1→0.0.2→0.0.1 без прав админа | UPD-01, UPD-06 (D-23) | Нужен Windows-ПК | Установить 0.0.1, загрузить 0.0.2 в «Сборки», назначить stable, дождаться обновления; откатить канал |
| GPO-раскатка на доменные ПК; ручная установка вне домена | DST-01, DST-02 | Нужен домен AD | По инструкции раскатки; проверить адрес сервера/отпечаток из политики |
| Тосты/AUMID после установки и обновления | DST-01 | Только живой Windows | Получить уведомление после `/UPDATE` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Feedback latency < 300s
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
