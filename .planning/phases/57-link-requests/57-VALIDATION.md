---
phase: 57
slug: link-requests
status: draft
nyquist_compliant: false
wave_0_complete: false
created: 2026-12-31
---

# Phase 57 — Validation Strategy

> Контракт проверок на время исполнения. Источник - `57-RESEARCH.md` §Validation Architecture.

---

## Test Infrastructure

| Свойство | Значение |
|----------|----------|
| Rust | `cargo test`, по одному запуску за раз; для `trackly-app` нужны `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1` |
| Интерфейс | гейты `ui/scripts/check-*.mjs` и `link-ui/scripts/check-*.mjs` с `--selftest` (рун- и компонентный харнессы) |
| Быстрый запуск | один гейт или `cargo test -p <crate> --test <suite> <файл>::` |
| Полный прогон | `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --no-fail-fast -- --test-threads=1`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint:pool`, `pnpm --dir link-ui lint`, `pnpm --dir link-ui build`, `pnpm --dir link-ui svelte-check` |

**Тесты `trackly-app` и `trackly-infra` собраны в suite-бинарники** (`autotests = false`): `--test <имя файла>` для
большинства из них не существует. Новый файл обязательно подключить парой `#[path]` / `mod` в
`tests/suites/*.rs`, иначе он молча не соберётся; следит `suite_wiring` [VERIFIED: tests/suite_wiring.rs:1-16,
trackly-app/Cargo.toml:12]. У `link-app` тесты обычные, по файлу.

---

## Sampling Rate

- **Per task commit:** гейты и тесты изменённых файлов, `cargo fmt --check`.
- **Per wave merge:** `cargo build --workspace --tests`, `svelte-check` обоих приложений, `pnpm --dir ui lint:pool`,
  `pnpm --dir link-ui lint`. Параллельный lint не совмещать с cargo.
- **Phase gate:** полный прогон. Он идёт часами, запускать отдельно от сессии, вывод - в файл вне репозитория.

---

## Per-Task Verification Map

Привязка к задачам заполняется по планам (`/gsd-validate-phase 57`); до этого карта ведётся по требованиям.

| Req | Поведение | Вид | Команда | Файл |
|-----|-----------|-----|---------|------|
| LRQ-01 | порядок, группы, страницы, предпросмотр, черновик, без `ad_register` | integration | `cargo test -p trackly-app --test app_server requests_feed::` | ❌ Wave 0 |
| LRQ-01 | вкладки сохраняют состояние, одна живая лента | harness | `node link-ui/scripts/check-link-two-threads.mjs` | ❌ Wave 0 |
| LRQ-01 | поведение ленты: перестановка, состояния, подгрузка | harness | `node link-ui/scripts/check-link-requests.mjs` | ❌ Wave 0 |
| LRQ-01 | границы пакета | static | `node ui/scripts/check-workspace-boundaries.mjs --selftest` | ✅ дополнить |
| LRQ-02 | правила формы и повтор отправки | harness | `node ui/scripts/check-request-create-idempotency.mjs` | ✅ перенацелить |
| LRQ-02 | участник не отменяет чужую | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::` | ✅ |
| LRQ-05 | поводы, повторы, заглушение, сводка | harness | `node link-ui/scripts/check-link-notify.mjs` | ✅ дополнить |
| LRQ-05 | кому видны события, новые поля | unit | `cargo test -p trackly-app --lib dto::printer` | ✅ дополнить |
| LRQ-05 | подсказка трея | unit | `cargo test -p link-app --lib tray` | ✅ изменить |
| LRQ-06 | прокси = сервер минус закрытое | unit | `cargo test -p link-app --lib api_proxy` | ✅ заменить тест |
| LRQ-06 | роли на новых маршрутах; HTTP и Tauri | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::`, `--test app_gates http_route_parity::` | ✅ дополнить |
| LRQ-07 | поиск по данным: поля, кириллица, доступ | integration | `cargo test -p trackly-app --test app_server requests_search::` | ❌ Wave 0 |
| LRQ-07 | секции в Link и Trackly, в чате секции нет | harness | `node ui/scripts/check-request-search.mjs` | ✅ перенацелить |
| LRQ-08 | перенос реакций, версия 81 | integration | `cargo test -p trackly-infra --test infra_tests request_notify_prefs_migration::` | ❌ Wave 0 |
| LRQ-08 | зеркало настроек | static, unit | `node ui/scripts/check-link-prefs-mirror.mjs`; `cargo test -p link-app --test link_prefs` | ✅ дополнить |
| LRQ-08 | выключатели в Trackly | harness | `check-request-notify`, `check-employee-status-toast` | ✅ дополнить |
| RCH-07 | чат заявки в десктопе и по WS | integration | `cargo test -p trackly-app --test app_chat request_chat_desktop::`, `--test app_chat request_chat_ws::` | ✅ |
| RCH-07 | три клиента вместе | manual | живая проверка: Link, браузер, десктоп | человек |

---

## Wave 0 Requirements

- [ ] `crates/trackly-app/tests/requests_feed.rs` - LRQ-01
- [ ] `crates/trackly-app/tests/requests_search.rs` - LRQ-07
- [ ] `crates/trackly-infra/tests/request_notify_prefs_migration.rs` - LRQ-08
- [ ] подключение трёх новых файлов в `tests/suites/server.rs` и `tests/suites/infra.rs`
- [ ] `link-ui/scripts/check-link-two-threads.mjs`, `check-link-requests.mjs` и их вызов в `lint` link-ui
- [ ] гейт «`icons.ts` совпадает с SVG-файлами» с `--selftest` в `ui` lint

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Чат одной заявки в Link, браузере и десктопе | RCH-07 | нужны три живых клиента и AD | сообщение из каждого клиента появляется в двух других |
| Вид в трёх направлениях и двух темах | LRQ-01 | гейты не видят отрисовки в WebView2 | сверить с `57-MOCKUP.html` |
| Окно уведомления над треем, системное уведомление, звук | LRQ-05, LRQ-08 | только сборка Windows | новая заявка, сообщение, смена статуса, прочие события при окне в трее |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
