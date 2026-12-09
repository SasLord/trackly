---
phase: 45
slug: link
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-02
validated: 2026-12-10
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
- **After every plan wave:** `cargo test -p link-app`, `cargo test -p trackly-app --test app_server`, `--test app_gates`, `pnpm --dir ui lint && pnpm --dir ui svelte-check`, `pnpm --dir link-ui lint`
- **Before `/gsd-verify-work`:** полный прогон зелёный + живой UAT на Windows (D-23)
- **Max feedback latency:** 300 s (целевые тесты)

---

## Per-Task Verification Map

> Сверено с итоговыми планами 45-01..45-17 (ревизия 2026-12-02). Тип «manual» = обоснованный чекпоинт
> (D-23: живая проверка на Windows/домене; мок не считается проверкой) либо шаг с участием человека.

| Plan / Task | Wave | Requirement | Behavior | Automated Command | Status |
|-------------|------|-------------|----------|-------------------|--------|
| 01-T1 | 1 | UPD-02, DST-05 | легитимность minisign-verify и winreg | manual (checkpoint: аудит пакетов, T-45-SC) | 🖐 manual (D-23) |
| 01-T2 | 1 | UPD-02, DST-05 | зависимости в манифестах | `cargo check -p link-proto -p link-app` | ✅ green |
| 02-T1 | 1 | DST-03, UPD-07 | скрипты подписи и дескриптор | `node scripts/link-release-descriptor.selftest.mjs && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ green |
| 02-T2 | 1 | DST-03 | allowDowngrades, signCommand | `jq -e '.bundle.windows.allowDowngrades == true ...' crates/link-app/tauri.conf.json` | ✅ green |
| 02-T3 | 1 | UPD-07 | гейт изоляции релизов | `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs` | ✅ green |
| 03-T1 | 2 | UPD-02, UPD-05 | протокол update.rs, verify_descriptor | `cargo check -p link-proto && cargo clippy -p link-proto -- -D warnings` | ✅ green |
| 03-T2 | 2 | UPD-02 | фикстуры подписи (Wave 0), без закрытых ключей | `find ... -name '*.key'` пусто + privacy-гейт | ✅ green |
| 03-T3 | 2 | UPD-02, UPD-05 | подпись: свой ключ принят, чужой/битый/искажённый отвергнут, ротация, мутационная проверка | `cargo test -p link-proto --test update_verify` | ✅ green |
| 04-T1..T3 | 2 | DST-03, DST-04, UPD-07 | workflow release-link: подпись, Authenticode, DMG/AppImage, черновик релиза | `node scripts/check-release-isolation.mjs --selftest && node scripts/check-release-isolation.mjs` (+ разбор YAML) | ✅ green |
| 05-T1 | 2 | DST-05 | `PolicyConfigSource`: значения, приоритет, невалидное = Invalid | `cargo test -p link-app --lib config::` | ✅ green |
| 05-T2 | 2 | DST-05, DST-01 | политика в runtime | `cargo test -p link-app -- --test-threads=1` | ✅ green |
| 06-T1 | 3 | UPD-01, DST-03 | скрипт спайка, signCommand | `jq -e '.bundle.windows.signCommand.cmd == "pwsh"' ...` + privacy-гейт | ✅ green |
| 06-T2 | 3 | UPD-01, UPD-06, DST-01 | тихая установка, даунгрейд, скрытый релонч (A2-A4) | manual (checkpoint, Windows без прав админа, D-23) | 🖐 manual (D-23) |
| 06-T3 | 3 | UPD-01 | 45-SPIKE.md | `test -f 45-SPIKE.md && grep -c "Итоговые аргументы установщика" ...` | ✅ green |
| 07-T1 | 3 | UPD-03 | V061, `PRAGMA user_version = 61` | `cargo test -p trackly-infra --test infra_tests link_migration` | ✅ green |
| 07-T2 | 3 | UPD-03..06 | LinkBuildService | `cargo clippy -p trackly-app --lib -- -D warnings` | ✅ green |
| 07-T3 | 3 | UPD-02..06 | загрузка, идемпотентность, резолвер (в т.ч. D-24: компьютер=stable бьёт пользователь=test), откат, мутационная проверка подписи | `cargo test -p trackly-app --test app_server link_build_service::` | ✅ green |
| 08-T1 | 3 | UPD-02, DST-03 | ключи и сертификат, секреты CI | manual (human-action: приватные ключи только у владельца) | 🖐 manual (D-23) |
| 08-T2 | 3 | UPD-02, DST-03 | вшитые ключи и .cer | `cargo test -p link-proto && node scripts/check-privacy.mjs ...` | ✅ green |
| 09-T1 | 4 | UPD-01 | адресные сигналы update_hint | `cargo test -p trackly-app --lib link_hub` | ✅ green |
| 09-T2 | 4 | UPD-01, UPD-05 | маршруты check/download | `cargo clippy -p trackly-app --lib -- -D warnings` | ✅ green |
| 09-T3 | 4 | UPD-05, UPD-06 | ответы без упоминаний канала, чужой sha → 404 | `cargo test -p trackly-app --test app_server link_update_isolation::` | ✅ green |
| 10-T1/T2 | 4 | UPD-01, UPD-02 | загрузка с пином, verify, установщик, BusyGuard | `cargo clippy -p link-app -- -D warnings` | ✅ green |
| 10-T3 | 4 | UPD-01, UPD-02 | update_flow: отказ при неверном пине/подписи/sha, ожидание простоя | `cargo test -p link-app --test update_flow` | ✅ green |
| 11-T1 | 4 | DST-01, DST-02 | скрипт входа (BOM), пример политики | privacy-гейт + `node ui/scripts/check-ps1-bom.mjs --selftest && node ui/scripts/check-ps1-bom.mjs` | ✅ green |
| 11-T2/T3 | 4 | DST-01..05, UPD-07 | LINK-DEPLOY.md, ADR 0004, REQUIREMENTS | privacy-гейт + grep по обязательным разделам | ✅ green |
| 12-T1/T2 | 5 | UPD-03, UPD-04, UPD-06, ADM-01, DST-02 | админ-команды и маршруты (в т.ч. D-24 `link_builds_device_pin`) | `cargo clippy -p trackly-app -- -D warnings` | ✅ green |
| 12-T3 | 5 | UPD-03, UPD-04, UPD-06, ADM-01 | 401/403 на всех маршрутах, загрузка, откат, hint, D-24 | `cargo test -p trackly-app --test app_server link_builds_admin::`; `--test app_gates`; `--test export_bindings` | ✅ green |
| 13-T1/T2 | 5 | UPD-01, UPD-05 | update_hint в WS-клиенте, UpdateChecker | `cargo test -p link-app --lib ws_client`; `cargo test -p link-app --test update_checker` | ✅ green |
| 13-T3 | 5 | UPD-05 | гейт «в клиенте нет слов о каналах» (Wave 0) | `node scripts/check-link-no-channel-words.mjs --selftest && node scripts/check-link-no-channel-words.mjs` | ✅ green |
| 14-T1/T2 | 6 | ADM-02 | канал, источник, целевая версия в списке компьютеров (в т.ч. закрепление D-24) | `cargo test -p trackly-app --test app_server link_devices_channel::`; `link_admin::` | ✅ green |
| 15-T1 | 7 | ADM-01, UPD-03 | JS-кадр загрузки = Rust-разбор (golden) | `node ui/scripts/check-link-frame.mjs --selftest && node ui/scripts/check-link-frame.mjs && pnpm --dir ui svelte-check` (и под Node 20.11.0) | ✅ green |
| 15-T2 | 7 | ADM-01, ADM-02 | BuildsTab, столбцы и действие D-24 в ComputersTab | `pnpm --dir ui svelte-check && node ui/scripts/check-link-section.mjs --selftest && node ui/scripts/check-link-section.mjs` | ✅ green |
| 15-T3 | 7 | ADM-01, UPD-04 | TestMembers | `pnpm --dir ui svelte-check && pnpm --dir ui lint` | ✅ green |
| 16-T1/T2 | 8 | ADM-01, ADM-02, UPD-02, UPD-03, UPD-06 | модалки, LinkPage, обработчик закрепления D-24 | `pnpm --dir ui svelte-check && pnpm --dir ui lint && pnpm --dir ui build` | ✅ green |
| 17-T1 | 9 | все | автоматические гейты, подписанные тестовые релизы | privacy + release-isolation + no-channel-words (+ сборка/тесты) | ✅ green |
| 17-T2..T5 | 9 | ADM-01/02, UPD-01/02/05/06, DST-01..05 | живая проверка UI, автообновление/откат, закрепление D-24, GPO, DMG/AppImage | manual (checkpoint, D-23: только живьём; мок не считается проверкой) | 🖐 manual (D-23) |
| 17-T6 | 9 | все | обезличенный протокол | privacy-гейт + `test -f 45-HUMAN-UAT.md` | ✅ green |
| сквозной | — | — | реестровые гейты, версия миграции | `cargo test -p trackly-app --test app_gates`; `cargo test -p trackly-infra --test infra_tests` | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky · 🖐 manual (живая проверка, D-23)*

Каждая задача либо имеет `<automated>`, либо является обоснованным manual-чекпоинтом (01-T1, 06-T2, 08-T1, 17-T2..T5); трёх подряд задач без автоматической проверки нет.

---

## Wave 0 Requirements

- [x] Спайк Windows (план 06, в порядке волн идёт после 03/07: формат подписи от него не зависит, триггер пересмотра записан в планах 03 и 07): `workflow_dispatch` собирает 0.0.1 и 0.0.2 с тестовыми ключом/сертификатом — подтвердить A1–A4
- [x] Фикстуры подписи и тесты `update_verify` (план 03-T2/T3); `update_flow`/`update_checker` (планы 10-T3, 13-T2)
- [x] `link_build_service`, `link_update_isolation`, `link_builds_admin`, `link_devices_channel` подключены в `tests/suites/server.rs` (планы 07-T3, 09-T3, 12-T3, 14-T2; алфавитный порядок, гейт suite_wiring)
- [x] Мутационная проверка: снять проверку подписи → тест краснеет (уникальные якоря: `pk.verify(` в плане 03, `verify_descriptor(` в плане 07)
- [x] Скрипт `scripts/check-link-no-channel-words.mjs` + selftest + подключение в ci-fast (план 13-T3)
- [x] Обновление `scripts/check-release-isolation.mjs` и его selftest (план 02-T3)
- [x] Гейт `ui/scripts/check-link-frame.mjs` с golden-вектором (план 15-T1) и расширенный `check-link-section.mjs` (планы 15-T2, 16-T2)
- [x] BOM-гейт `ui/scripts/check-ps1-bom.mjs` покрывает `docs/link/*.ps1` (план 11-T1; гейт обходит весь репозиторий)
- [x] Фикстуры «канал vs stable» расходятся до/после фикса (не вакуумный тест; планы 07-T3, 12-T3, 14-T2)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Автообновление 0.0.1→0.0.2→0.0.1 без прав админа | UPD-01, UPD-06 (D-23) | Нужен Windows-ПК | Установить 0.0.1, загрузить 0.0.2 в «Сборки», назначить stable, дождаться обновления; откатить канал |
| GPO-раскатка на доменные ПК; ручная установка вне домена | DST-01, DST-02 | Нужен домен AD | По инструкции раскатки; проверить адрес сервера/отпечаток из политики |
| Тосты/AUMID после установки и обновления | DST-01 | Только живой Windows | Получить уведомление после `/UPDATE` |
| _Статус живых проверок на 2026-12-10 (45-HUMAN-UAT.md): сквозной цикл обновления/отката на Windows пройден; GPO/вне домена и DMG/AppImage — UNVERIFIED по решению пользователя, переносятся в UAT 45.1_ | DST-01..05, LNK-03/05/11 | — | — |
| Закрепление компьютера за стабильным (D-24): тестовый пользователь на закреплённом ПК остаётся на стабильной | UPD-04 | Нужен Windows-ПК и вход под тестовым пользователем | Сценарий Д2 плана 17 |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or justified manual checkpoint
- [x] Sampling continuity: единственная серия без автоматической проверки — живые чекпоинты 17-T2..T5, обязательные по D-23 (автоматические гейты стоят в 17-T1 до них)
- [x] Wave 0 covers all MISSING references (план-источник указан у каждого пункта)
- [x] No watch-mode flags
- [x] Feedback latency < 300s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** план-уровень согласован 2026-12-02; ретроаудит 2026-12-10 — все автоматические проверки зелёные, Wave 0 исполнен

---

## Validation Audit 2026-12-10

| Metric | Count |
|--------|-------|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

Состояние A (ретроаудит существующего VALIDATION.md). Все 32 автоматические строки карты прогнаны и зелёные:

- cargo: `link-proto`, `link-app` (`--test-threads=1`), `trackly-app --lib link_hub`, `--test app_server link_`, `--test app_gates`, `--test export_bindings`: 749 passed / 0 failed; `trackly-infra --test infra_tests link_migration`: 7/7
- clippy `-D warnings`: `link-proto`, `link-app`, `trackly-app`
- node-гейты: link-release-descriptor selftest, check-release-isolation, check-link-no-channel-words, check-link-frame, check-link-section, check-ps1-bom, check-privacy (все с selftest, где он есть)
- UI: `pnpm --dir ui svelte-check` (0 ошибок/0 предупреждений), `pnpm --dir ui lint`, `pnpm --dir link-ui lint`

Исправлены устаревшие команды карты (тесты, а не код): `--test link_migration` → `--test infra_tests link_migration` (suite-бинарник); `pnpm --dir ui check` → `pnpm --dir ui svelte-check`.
4 manual-строки (01-T1, 06-T2, 08-T1, 17-T2..T5) остаются ручными по D-23. Полный сплошной прогон (ci-full) в этом аудите не запускался.

