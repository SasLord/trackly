---
phase: 53
slug: debt-overlay-spike
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-25
validated: 2026-12-26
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
| DBT-01 | расхождение любой из трёх копий версии WS-протокола краснит | gate + selftest | `node ui/scripts/check-ws-protocol-version.mjs --selftest && node ui/scripts/check-ws-protocol-version.mjs` | ✅ | ✅ green (4 мутанта красные) |
| DBT-02 | откат настроек сети, AD, бэкапа, реквизитов | integration | `cargo test -p trackly-app --test app_server tx_rollback` | ✅ `tx_rollback_settings.rs` | ✅ green |
| DBT-02 | откат перехода заявки (accept / complete / reject не-AD), без WS-события; контроль без триггера | integration | `cargo test -p trackly-app --test app_server tx_rollback` | ✅ `tx_rollback_requests.rs` (аудит 2026-12-26) | ✅ green (15 в фильтре) |
| DBT-02 | откат пользователей, входов Link, отклонения AD-заявки, supervisor | integration | `cargo test -p trackly-app --test app_auth tx_rollback` | ✅ `tx_rollback_accounts.rs` | ✅ green (11) |
| DBT-02 | откат операций с местами | integration | `cargo test -p trackly-app --test app_places tx_rollback` | ✅ `tx_rollback_places.rs` | ✅ green (8) |
| DBT-02 | нет новых неатомарных мест; освобождения двух категорий (D-13) | gate | `cargo test -p trackly-app --test app_gates tx_atomicity` | ✅ `tx_atomicity_gate.rs` | ✅ green (13) |
| DBT-02 / D-14 | приём принтеров возвращает частичный результат | integration | `cargo test -p trackly-app --test app_cartridges printers_admit` | ✅ `printers_admit.rs` | ✅ green (9) |
| D-11 / D-15 | остановка сервера дожидается начатых запросов и очереди писателя | integration | `cargo test -p trackly-app --test app_server server_drain` | ✅ `server_drain_on_stop.rs` | ✅ green (6); путь `RunEvent::Exit` — вручную |
| DBT-03 | фраза атрибуции Twemoji в UI «О программе» | gate + selftest | `node ui/scripts/check-about-attribution.mjs --selftest && node ui/scripts/check-about-attribution.mjs` | ✅ | ✅ green (5 мутантов красные) |
| Спайк | флаг выключен по умолчанию; команды только из `announce-*`; метки исключены из window-state; лог состояний | unit | `cargo test -p link-app` | ✅ `overlay.rs`, `os_state.rs` | ✅ green |
| Спайк | права окон `announce-*` = только `core:default`, другие capability их не захватывают | contract + мутации | `cargo test -p link-app --test capabilities_contract` | ✅ `capabilities_contract.rs` (аудит 2026-12-26) | ✅ green (4; 9 мутаций красные) |
| Спайк | link-ui собирается | build | `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check` | ✅ | ✅ green (ci-fast на `a51ce63c`) |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `crates/trackly-app/tests/tx_atomicity_gate.rs` + строка в `tests/suites/gates.rs`
- [x] тесты отката (новый файл + строка в suite)
- [x] `ui/scripts/check-ws-protocol-version.mjs`, `ui/scripts/check-about-attribution.mjs` + вызовы в `lint`
- [x] `53-HUMAN-UAT.md`: macOS, Windows, RDS, остановка сервера по LAN, «О программе»

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Окно «поверх всех» по сценариям × ОС | спайк / PRS-10 | поведение оконного менеджера живой ОС | `53-HUMAN-UAT.md`, таблица результата спайка |
| Отложенный показ (блокировка, презентация, демонстрация, D3D, RDS-lock) | PRS-06 (D-04) | состояние ОС | `53-HUMAN-UAT.md` |
| Остановка сервера во время создания акта по LAN | D-11 | живая сеть Windows | `53-HUMAN-UAT.md` |
| Атрибуция видна в «Настройки → О программе» | DBT-03 | визуально в приложении | `53-HUMAN-UAT.md` |
| Выход приложения (`RunEvent::Exit` → `drain_before_exit`) и перезапуск сервера во время записи | D-15 | связка с жизненным циклом Tauri автотестом не покрыта | `53-HUMAN-UAT.md`, блок E |
| Составная операция UI «установить картридж из заявки» (два запроса) | SC-2 | решение об объёме критерия, не пробел теста | `53-VERIFICATION.md`, оговорка по SC-2 |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-26

---

## Validation Audit 2026-12-26

| Metric | Count |
|--------|-------|
| Gaps found | 2 |
| Resolved | 2 |
| Escalated | 0 |

- G-1 (DBT-02): не было теста отката для `RequestService::transition` → `tx_rollback_requests.rs` (4 теста; мутация «две транзакции» валит 3 из них, контроль зелёный). Мутация «событие до коммита» отдельно не доказана.
- G-2 (спайк): не была закреплена область прав окон `announce-*` → `capabilities_contract.rs` (4 теста, 9 мутаций копий JSON красные). Сопоставитель шаблонов не разбирает классы `[...]`; таких шаблонов в каталоге нет.
- Повторный прогон существующих тестов фазы: все зелёные. Коммит тестов `4b39baa3`.
