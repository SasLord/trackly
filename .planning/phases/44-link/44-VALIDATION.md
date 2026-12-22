---
phase: 44
slug: link
status: validated
nyquist_compliant: true
wave_0_complete: true
created: 2026-11-27
---

# Phase 44 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.
> Источник: `44-RESEARCH.md` → `## Validation Architecture`.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (`link-app`, `link-proto`, `trackly-app` suite-бинарники `tests/suites/*.rs`, `trackly-infra --test infra_tests`); Node-гейты `ui/scripts/check-*.mjs`; `link-ui` `pnpm lint` + `svelte-check` |
| **Config file** | `crates/trackly-app/Cargo.toml` (`[[test]]`, `autotests=false`), `link-ui/package.json` |
| **Quick run command** | `cargo test -p link-app` / `cargo test -p link-proto` / `cargo test -p trackly-app --test <suite> <filter>` |
| **Full suite command** | `ci-full` (один раз на границе последней волны, в фоне; один `cargo test` одновременно) |
| **Estimated runtime** | скоуп ~30–120 с; сплошной — длинный, только в фоне |

Отдельные гейты (не входят друг в друга): `pnpm --dir link-ui lint`, `pnpm --dir link-ui svelte-check`, `pnpm --dir ui lint`, `pnpm --dir ui svelte-check`, `cargo clippy -- -D warnings`, `cargo fmt --check`, `node scripts/check-privacy.mjs`.

---

## Sampling Rate

- **After every task commit:** скоуп-тест затронутой цели + соответствующий `check-*.mjs`
- **After every plan wave:** целевые suite (`app_server`, `infra_tests`, `link-app`, `link-proto`, `http_route_parity`) + `pnpm lint`/`svelte-check` обоих UI + clippy + fmt
- **Before `/gsd-verify-work`:** сплошной `ci-full` зелёный; `check-privacy.mjs`; мутационная проверка несущих тестов (пин → `true` краснеет; снять проверку отзыва в middleware → краснеет)
- **Max feedback latency:** ~120 с на скоуп

---

## Per-Task Verification Map

| Req | Behavior | Test Type | Automated Command | File Exists | Status |
|-----|----------|-----------|-------------------|-------------|--------|
| LNK-08 | SPKI совпал → ok; не совпал → отказ, ни один запрос не ушёл; имя хоста игнорируется | unit + интеграция (локальный TLS) | `cargo test -p link-app net::pin` | ✅ | ✅ green |
| LNK-08/D-06 | `spki_sha256` golden; смена SAN → тот же SPKI | unit | `cargo test -p link-proto`; `cargo test -p trackly-app --lib server::tls` | ✅ | ✅ green |
| LNK-07 | enroll: код одноразовый, срок, гонка погашения | integration | `cargo test -p trackly-app --test app_server -- link_enroll` | ✅ | ✅ green |
| LNK-07 | пароль → `device_token`; resume; logout; 429 | integration | `... -- link_auth` | ✅ | ✅ green |
| LNK-07 | отзыв устройства/пользователя/блокировка → 401 `LINK_REVOKED`, WS закрыт | integration | `... -- link_revoke` | ✅ | ✅ green |
| LNK-07 | отозванное устройство не входит ни паролем, ни SSO | integration | `... -- link_revoked_device` | ✅ | ✅ green |
| LNK-07 | миграция V060, `user_version = 60` | infra | `cargo test -p trackly-infra --test infra_tests link_migration` | ✅ | ✅ green |
| — | новые маршруты в реестрах/паритете | integration | `cargo test -p trackly-app --test app_server -- http_route_parity` | ✅ | ✅ green |
| LNK-06 | SSO-клиент: заголовок, классификация отказов, IP → без попытки | unit (`MockSso`) | `cargo test -p link-app auth::sso` | ✅ | ✅ green |
| LNK-09 | автомат связи: 5 с, backoff ≤30 с, сброс после сна, «нет связи» ≠ «вход недействителен» | unit (`tokio::time::pause`) | `cargo test -p link-app core::` | ✅ | ✅ green |
| LNK-09 | ресинк после реконнекта | integration (мок-WS) | `cargo test -p link-app net::ws` | ✅ | ✅ green |
| D-01/D-02 | конфиг: приоритет, невалидный, отсутствует | unit | `cargo test -p link-app config` | ✅ | ✅ green |
| D-03 | код-приглашение: CRC, срок, несовпадение пина → ничего не сохранено | unit + integration | `cargo test -p link-proto invite`; `cargo test -p link-app setup` | ✅ | ✅ green |
| LNK-03 | значение `Run` в кавычках; восстановление записи | unit | `cargo test -p link-app shell::autostart` | ✅ | ✅ green |
| LNK-04/LNK-11 | политика окна: трей есть/нет → hide/minimize, skip_taskbar | unit | `cargo test -p link-app shell::window` | ✅ | ✅ green |
| LNK-05 | второй запуск → show+focus | unit | `cargo test -p link-app` | ✅ | ✅ green |
| LNK-02 | модель меню трея, серая иконка | unit | `cargo test -p link-app shell::tray` | ✅ | ✅ green |
| UI | экраны Link по UI-SPEC | lint | `pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check` | ✅ | ✅ green |
| UI | раздел «Link» в Trackly | lint | `pnpm --dir ui lint && pnpm --dir ui svelte-check` | ✅ | ✅ green |
| Privacy | нет реальных реквизитов | скрипт | `node scripts/check-privacy.mjs` | ✅ | ✅ green |
| LNK-08/G-1 | неверные пути сертификата → приложение стартует, сервер нет, причина в «Настройки → Сеть»; занятый порт/плохой хост | integration | `cargo test -p trackly-app --test app_server server_start_resilience` | ✅ | ✅ green |
| LNK-07/G-2 | `link_device_status`: запрет/допуск по device_id+секрету, постоянное время, лимит | integration | `cargo test -p trackly-app --test app_server link_device_status` | ✅ | ✅ green |
| LNK-09/G-2 | клиент в Revoked опрашивает статус 30→60 с, «Проверить сейчас», выход из отзыва | unit (`tokio::time::pause`) | `cargo test -p link-app --test connection_loop` | ✅ | ✅ green |
| LNK-07/G-3 | `ban_device` в любой момент (без входа/офлайн), список всех устройств, `used_by_device_id` | integration | `cargo test -p trackly-app --test app_server link_service` / `link_admin` | ✅ | ✅ green |
| LNK-07/G-3 | вкладка «Компьютеры», «Запретить компьютер» в кодах | node-гейт + мутанты | `node ui/scripts/check-link-section.mjs --selftest` (в `pnpm --dir ui lint`) | ✅ | ✅ green |
| LNK-07/G-4 | сброс подключения: стирает link.toml/state.toml/секрет/токен → NeedsSetup; запрет при машинном конфиге | unit + integration | `cargo test -p link-app --test enroll_flow --test state_contract` | ✅ | ✅ green |
| LNK-07/G-4 | зеркало контракта `reset_available`/`link_reset_enrollment` в link-ui | node-гейт + мутанты | `node link-ui/scripts/check-link-state.mjs --selftest` | ✅ | ✅ green |
| LNK-06/G-5 | адрес в коде-приглашении = первое DNS-имя SAN (не localhost/IP/wildcard), иначе прежний | unit + integration | `cargo test -p trackly-app --lib invite_host`; `... --test app_server link_admin` | ✅ | ✅ green |
| LNK-10/G-6 | все страницы на PageBody, стандартный отступ, вкладки Link внутри тела | node-гейт + мутанты | `node ui/scripts/check-page-body.mjs --selftest` (в `pnpm --dir ui lint`) | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky*

---

## Wave 0 Requirements

- [x] `crates/link-proto` (+ golden-фикстура PEM, `tests/`)
- [x] фикстура локального TLS-сервера для `net::pin` (rcgen)
- [x] `MockSso`, `InMemoryStore` (keyring-трейт), фейковый `ConfigSource`
- [x] suite-файл серверных тестов Link в `tests/suites/` + регистрация в `suite_wiring`
- [x] human-verify чекпоинт на установку новых крейтов (slopcheck не запускался)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Автовход на доменном ПК по DNS-имени; по IP → форма с причиной; без SPN; расхождение часов | LNK-06 | нет AD на dev macOS | Windows-ПК в домене |
| Иконка в трее, клики, «Закрыть», перезапуск Explorer, DPI | LNK-02, LNK-04 | реальная оболочка Windows | Windows |
| Автозапуск после перезагрузки, путь с пробелом, восстановление записи | LNK-03 | реестр Windows | Windows |
| RDS: два пользователя — два экземпляра | LNK-05 | терминальный сервер | Windows RDS |
| Отзыв из раздела «Link» и карточки пользователя | LNK-07 | сквозной сценарий | Trackly + Link |
| Подмена сертификата → экран ошибки, ни одного запроса в журнале сервера | LNK-08 | сквозной сценарий | Trackly + Link |
| Сон/пробуждение, отключение сети, перезапуск сервера | LNK-09 | реальная ОС | Windows |
| GNOME без AppIndicator — окно доступно | LNK-11 | Linux-ВМ | Ubuntu GNOME |
| Keyring: Credential Manager / Keychain / без Secret Service | LNK-07 | хранилища ОС | все ОС |
| Обёртка `Runtime::reset_enrollment` (логика покрыта через `reset_local_enrollment`) и «Подключиться заново» вживую | LNK-07/G-4 | нужен Tauri AppHandle | Link на Windows, 44-HUMAN-UAT |
| Внешний вид PageBody на всех страницах | LNK-10/G-6 | визуальная проверка в WKWebView/WebView2 | десктоп Trackly |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] Feedback latency < 120s
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** автоматика зелёная 2026-11-28 и подтверждена повторно 2026-12-22 (план 52-29); статус `approved` - только после живой проверки, раздел Manual-Only (план 52-34)

---

## Закрытие пробелов G-1..G-6 (план 44-31, 2026-12-01)

Сплошной прогон по набору ci-full, по крейтам/сюитам в foreground, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`, `--test-threads=1`.

| Шаг | Результат |
|-----|-----------|
| check-privacy (+selftest), check-write-site-gate-untouched --selftest, check-release-isolation (+selftest) | зелёный |
| `pnpm install --frozen-lockfile` | зелёный |
| `pnpm --dir ui svelte-check` (0 ошибок / 0 предупреждений), `pnpm --dir ui build`, `pnpm --dir ui lint` | зелёный |
| `pnpm --dir ui lint` на Node 20.11.0 (как в CI) | зелёный |
| `pnpm --dir link-ui lint` / `svelte-check` / `build` | зелёный |
| `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` | зелёный |
| `cargo test -p link-proto`, `-p trackly-core`, `-p trackly-infra`, `-p link-app` | зелёный |
| `cargo test -p trackly-app`: `--lib --bins` (466), все 18 сюит (app_acts, app_attachments, app_auth, app_cartridges, app_chat, app_devices, app_gates, app_groups, app_places, app_repairs, app_reports, app_server, attachments_heic, export_bindings, health_smoke, phase06_stubs, template_edit, templates_status, stand_ui_move) | зелёный, 0 failed |
| Живая проверка G-1..G-6 на Windows | ожидает пользователя (см. 44-HUMAN-UAT.md) |

Замечание: в плане указан `pnpm build` и `pnpm --dir ui check` в корне; таких скриптов нет, использованы фактические `pnpm --dir ui build` и `pnpm --dir ui svelte-check`.

---

## Validation Audit 2026-12-01

В карте не было строк для доработок G-1..G-6 (планы 44-21..44-30) и для LNK-10. Для каждой нашлись тесты из SUMMARY, они перезапущены точечно и прошли: `server_start_resilience` 4/4, `link_device_status` 5/5, `link_service` 17/17, `link_admin` 23/23, `link_revoke` 13/13, `invite_host` 4/4, `cargo test -p link-app` целиком, selftest гейтов `check-page-body`, `check-link-section`, `check-link-state`. Новые тесты не понадобились.

| Metric | Count |
|--------|-------|
| Gaps found | 0 (9 строк карты дописаны, тесты уже были) |
| Resolved | 0 |
| Escalated | 0 (2 пункта добавлены в Manual-Only) |

---

## Аудит Nyquist 2026-12-22 (план 52-29)

Повторно выполнены на HEAD, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`: `cargo test -p link-proto` (15+6+4 passed), `cargo test -p link-app` (все наборы зелёные, 114 в основном), `cargo test -p trackly-infra --test infra_tests -- link_migration im_migration` (20 passed). Остальные строки карты (серверные `link_*`, `http_route_parity`, `server::tls`, node-гейты, lint/svelte-check обоих UI, privacy) покрыты сплошным прогоном рубежа 52-28 (`52-BOUNDARY-RUN.md`: `cargo test --workspace` passed 4380, failed 0; `pnpm --dir ui lint` и `pnpm --dir link-ui lint` код 0 на Node 24 и Node 20.11).

## Что не покрыто

Раздел Manual-Only целиком: автовход по DNS-имени и SPN, трей и оболочка Windows, автозапуск (LNK-03), RDS (LNK-05), GNOME без AppIndicator (LNK-11, Linux), keyring на всех ОС, подмена сертификата и сон/пробуждение вживую, обёртка `Runtime::reset_enrollment`, внешний вид PageBody. Автоматика зелёная, поэтому `status: validated`; `approved` выставляется после живой проверки плана 52-34.
