---
phase: 57
slug: link-requests
status: draft
nyquist_compliant: true
wave_0_complete: true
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
- **Phase gate:** полный прогон. Готовые бинарники тестов в 4 потока - около 4 минут, `ui lint:pool` - 10, `link-ui lint` - 3;
  запускать отдельным процессом, вывод - в файл вне репозитория.

---

## Per-Task Verification Map

Строка на задачу: `57-NN-T` - план и номер задачи. Статусы - по полному прогону плана 35 на коммите `3f7b76b2`
(тесты Rust запускались готовыми бинарниками, гейты - внутри `lint`). Для `trackly-app` к командам `cargo test`
добавить `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`.

| Задача | Требования | Поведение | Вид | Команда | Статус |
|--------|------------|-----------|-----|---------|--------|
| 57-01-1 | LRQ-08, LRQ-05 | V081: девять поводов, перенос реакций, прочие данные целы | integration | `cargo test -p trackly-infra --test infra_tests -- request_notify_prefs_migration:: im_migration:: im_client_state:: im_notify_migration:: && cargo test -p trackly-infra --lib migrat` | ✅ green |
| 57-01-2 | LRQ-08, LRQ-05 | поводы в `link_prefs_get/set`, старый клиент не теряет чужие поля | integration | `cargo test -p trackly-app --test app_server -- link_prefs:: --test-threads=1 && cargo test -p trackly-app --test export_bindings` | ✅ green |
| 57-01-3 | LRQ-08, LRQ-05 | клиентское зеркало настроек совпадает с сервером и V081 | harness | `node ui/scripts/check-link-prefs-mirror.mjs --selftest && node ui/scripts/check-link-prefs-mirror.mjs && cargo test -p link-app --test link_prefs && pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check && pnpm --dir ui lint:pool` | ✅ green |
| 57-02-1 | LRQ-05 | события заявок несут автора и повод, видны кому положено | unit, integration | `cargo test -p trackly-app --lib dto::printer && cargo test -p trackly-app --test app_server -- ws_broadcast_fanout:: request_access_ws:: --test-threads=1 && cargo test -p trackly-app --test app_gates -- entities_changed_ws:: request_access_signal_gate:: --test-threads=1 && cargo clippy -p trackly-app --all-targets -- -D warnings` | ✅ green |
| 57-02-2 | LRQ-05 | клиентский тип события совпадает с сервером | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check && pnpm --dir ui lint:pool` | ✅ green |
| 57-03-1 | LRQ-01, LRQ-06 | выборка ленты собирается без предупреждений; поведение - следующая строка | static | `cargo clippy -p trackly-infra --all-targets -- -D warnings` | ✅ green |
| 57-03-2 | LRQ-01, LRQ-06 | порядок, группы, страницы, предпросмотр, черновик, без `ad_register` | integration | `cargo test -p trackly-infra --test infra_tests -- request_feed_sql::` | ✅ green |
| 57-04-1 | LRQ-01, LRQ-06 | лента: сервис, HTTP и Tauri, `bindings.ts` без расхождений | static, integration | `cargo clippy -p trackly-app --all-targets -- -D warnings && cargo test -p trackly-app --test export_bindings` | ✅ green |
| 57-04-2 | LRQ-01, LRQ-06 | лента по HTTP тремя ролями | integration | `cargo test -p trackly-app --test app_server -- requests_feed:: --test-threads=1` | ✅ green |
| 57-04-3 | LRQ-01, LRQ-06 | роли на маршруте, HTTP и Tauri совпадают, инвентари полны | integration, static | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix:: --test-threads=1 && cargo test -p trackly-app --test app_gates -- --test-threads=1 && cargo test -p trackly-app --test app_server -- im_kind_matrix:: --test-threads=1 && node ui/scripts/check-employee-api.mjs --selftest && node ui/scripts/check-employee-api.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-05-1 | LRQ-07, LRQ-06 | поиск: выборка и сервис; поведение - 57-05-3 | static | `cargo clippy -p trackly-infra -p trackly-app --all-targets -- -D warnings` | ✅ green |
| 57-05-2 | LRQ-07, LRQ-06 | маршрут и команды поиска в матрицах | integration | `cargo test -p trackly-app --test export_bindings && cargo test -p trackly-app --test app_auth -- role_endpoint_matrix:: --test-threads=1 && cargo test -p trackly-app --test app_gates -- --test-threads=1 && cargo test -p trackly-app --test app_server -- im_kind_matrix:: --test-threads=1 && node ui/scripts/check-employee-api.mjs` | ✅ green |
| 57-05-3 | LRQ-07, LRQ-06 | поля, кириллица, доступ, страницы поиска | integration | `cargo test -p trackly-app --test app_server -- requests_search:: request_chat_search:: --test-threads=1 && cargo test -p trackly-app --test app_chat -- request_chat_desktop:: --test-threads=1 && pnpm --dir ui lint:pool` | ✅ green |
| 57-06-1 | LRQ-05 | непрочитанное с упоминаниями, реакциями и заглушением: DTO | static, integration | `cargo clippy -p trackly-infra -p trackly-app --all-targets -- -D warnings && cargo test -p trackly-app --test export_bindings` | ✅ green |
| 57-06-2 | LRQ-05 | счётчики по заявкам и их потребители в Trackly | integration, harness | `cargo test -p trackly-app --test app_chat -- request_chat_reads:: --test-threads=1 && node ui/scripts/check-unread-store-behavior.mjs --selftest && node ui/scripts/check-unread-store-behavior.mjs && pnpm --dir ui svelte-check && pnpm --dir ui lint:pool` | ✅ green |
| 57-07-1 | LRQ-06, LRQ-05, RCH-07 | прокси Link пропускает маршруты заявок и закрывает остальное | unit, integration | `cargo test -p link-app --lib api_proxy && cargo test -p link-app --test api_proxy` | ✅ green |
| 57-07-2 | LRQ-06, LRQ-05, RCH-07 | стирание вложения заявки: отказ по ролям | integration | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix:: --test-threads=1` | ✅ green |
| 57-07-3 | LRQ-06, LRQ-05, RCH-07 | подсказка трея: беседы и заявки | unit | `cargo test -p link-app --lib tray && cargo clippy -p link-app --all-targets -- -D warnings` | ✅ green |
| 57-08-1 | LRQ-01 | иконки из SVG | static | `node scripts/gen-lk-icons.mjs && pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check` | ✅ green |
| 57-08-2 | LRQ-01 | `icons.ts` совпадает с SVG-файлами | static | `node ui/scripts/check-lk-icons.mjs --selftest && node ui/scripts/check-lk-icons.mjs && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-09-1 | LRQ-01, LRQ-02 | сегмент, многострочное поле, кнопка подачи в ДС Link | static | `pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir link-ui lint` | ✅ green |
| 57-09-2 | LRQ-01, LRQ-02 | `LkCombobox`: типы; поведение - следующая строка | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-09-3 | LRQ-01, LRQ-02 | клавиатура, фокус, выбор и поиск в компонентах | harness | `node ui/scripts/check-lk-controls.mjs --selftest && node ui/scripts/check-lk-controls.mjs && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-10-1 | LRQ-01, RCH-07 | лента помнит владельца, скрытая не читается | harness | `node ui/scripts/check-chat-read-tracker.mjs --selftest && node ui/scripts/check-chat-read-tracker.mjs && node link-ui/scripts/check-link-moderation.mjs --selftest && node ui/scripts/check-thread-session.mjs` | ✅ green |
| 57-10-2 | LRQ-01, RCH-07 | приостановка и возврат места в ленте | harness | `pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check && node ui/scripts/check-thread-session.mjs --selftest && node ui/scripts/check-request-chat-tab.mjs` | ✅ green |
| 57-10-3 | LRQ-01, RCH-07 | две ленты не мешают друг другу (предпосылка A2) | harness | `node link-ui/scripts/check-link-two-threads.mjs --selftest && node link-ui/scripts/check-link-two-threads.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool && grep -qx 'A2: подтверждено' .planning/phases/57-link-requests/57-10-SUMMARY.md` | ✅ green |
| 57-11-1 | LRQ-01 | пакет `@trackly/requests` ставится из lock-файла | static | `pnpm install --frozen-lockfile && node -e "require('fs').accessSync('packages/requests/package.json')"` | ✅ green |
| 57-11-2 | LRQ-01 | границы пакета заявок | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs --selftest && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-11-3 | LRQ-01 | гейты читают переехавшие файлы, охват не упал | harness, static | `node ui/scripts/check-gate-coverage.mjs --selftest && node ui/scripts/check-gate-coverage.mjs && node ui/scripts/check-history-labels.mjs && node ui/scripts/check-request-statebar.mjs && node ui/scripts/check-request-notify.mjs && node ui/scripts/check-request-create-idempotency.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-12-1 | LRQ-01 | типы пакета сверены с сервером | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check` | ✅ green |
| 57-12-2 | LRQ-01 | адаптер приложения Trackly | static | `pnpm --dir ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-13-1 | LRQ-01, LRQ-06 | зависимости развязаны без нарушения границ | static | `pnpm --dir ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-13-2 | LRQ-01, LRQ-06 | вызовы и правила доступа в пакете | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-13-3 | LRQ-01, LRQ-06 | доступ, адреса, формы ответов, модерация - прежние | harness | `node ui/scripts/check-employee-api.mjs && node ui/scripts/check-request-access.mjs && node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-request-chat-tab.mjs --selftest && node ui/scripts/check-request-chat-tab.mjs && node ui/scripts/check-avatar-ui.mjs && node ui/scripts/check-device-status-labels.mjs --selftest && node ui/scripts/check-gate-coverage.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-14-1 | LRQ-01, LRQ-05, RCH-07 | сторы чата заявки в пакете | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-14-2 | LRQ-01, LRQ-05, RCH-07 | счётчики и сброс при смене пользователя | harness | `node ui/scripts/check-unread-store-behavior.mjs --selftest && node ui/scripts/check-unread-store-behavior.mjs && node ui/scripts/check-user-scoped-reset.mjs --selftest && node ui/scripts/check-user-scoped-reset.mjs && node ui/scripts/check-gate-coverage.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-15-1 | LRQ-02, LRQ-01 | тип, статус и предмет из одного места | harness, static | `pnpm --dir ui svelte-check && node ui/scripts/check-request-statebar.mjs && node ui/scripts/check-device-status-labels.mjs` | ✅ green |
| 57-15-2 | LRQ-02, LRQ-01 | форма Trackly на общих правилах, повтор не создаёт дубль | harness | `pnpm --dir ui svelte-check && node ui/scripts/check-request-create-idempotency.mjs && node ui/scripts/check-request-prefill.mjs` | ✅ green |
| 57-15-3 | LRQ-02, LRQ-01 | правила формы RF1-RF8 | harness | `node ui/scripts/check-request-form-rules.mjs --selftest && node ui/scripts/check-request-form-rules.mjs && node ui/scripts/check-request-create-idempotency.mjs --selftest && node ui/scripts/check-gate-coverage.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-16-1 | LRQ-01, LRQ-05 | стор ленты: типы и границы | static | `pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-16-2 | LRQ-01, LRQ-05 | перестановка, подгрузка, ресинк, фильтры стора | harness | `node ui/scripts/check-requests-feed-store.mjs --selftest && node ui/scripts/check-requests-feed-store.mjs && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-17-1 | LRQ-07 | стор поиска из двух секций: типы | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check` | ✅ green |
| 57-17-2 | LRQ-07 | гонки, страницы, сбои и порог поиска | harness | `node ui/scripts/check-request-search-store.mjs --selftest && node ui/scripts/check-request-search-store.mjs && node ui/scripts/check-request-search.mjs && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-18-1 | LRQ-01 | хост и навигация заявок в Link | static, harness | `grep -qx 'A2: подтверждено' .planning/phases/57-link-requests/57-10-SUMMARY.md && pnpm --dir link-ui svelte-check && node link-ui/scripts/check-link-moderation.mjs` | ✅ green |
| 57-18-2 | LRQ-01 | вкладки «Чат» и «Заявки» живут вместе | static, harness | `pnpm --dir link-ui svelte-check && pnpm --dir link-ui build && node link-ui/scripts/check-link-two-threads.mjs` | ✅ green |
| 57-18-3 | LRQ-01 | переключение вкладок сохраняет состояние | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && node link-ui/scripts/check-link-moderation.mjs --selftest && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-19-1 | LRQ-01, LRQ-05 | строка заявки: типы; поведение - 57-19-3 | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-19-2 | LRQ-01, LRQ-05 | панель и состояния списка | static, harness | `pnpm --dir link-ui svelte-check && pnpm --dir link-ui lint` | ✅ green |
| 57-19-3 | LRQ-01, LRQ-05 | список: порядок, метки, пустые состояния, ошибки | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-20-1 | LRQ-01, LRQ-06 | карточка: типы; поведение - 57-20-3 | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-20-2 | LRQ-01, LRQ-06 | поля и действия: типы; поведение - 57-20-3 | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-20-3 | LRQ-01, LRQ-06 | карточка трёх типов, история, заходы в сервис, права | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-21-1 | LRQ-01, LRQ-06 | общая очередь приёма файлов | static, harness | `pnpm --dir ui svelte-check && pnpm --dir ui lint:pool` | ✅ green |
| 57-21-2 | LRQ-01, LRQ-06 | вложения в Link: типы; поведение - следующая строка | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-21-3 | LRQ-01, LRQ-06 | приём, просмотр, удаление, восстановление по ролям | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir link-ui lint` | ✅ green |
| 57-22-1 | RCH-07, LRQ-01 | обёртка ленты: типы; поведение - 57-22-3 | static | `pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check` | ✅ green |
| 57-22-2 | RCH-07, LRQ-01 | слова чата заявки общие с Trackly | harness | `node ui/scripts/check-request-chat-tab.mjs --selftest && node ui/scripts/check-request-chat-tab.mjs && pnpm --dir ui svelte-check` | ✅ green |
| 57-22-3 | RCH-07, LRQ-01 | чат заявки в Link, две ленты; сервер - WS и десктоп | harness, integration | `node link-ui/scripts/check-link-two-threads.mjs --selftest && node link-ui/scripts/check-link-two-threads.mjs && node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && cargo test -p trackly-app --test app_chat -- request_chat_ws:: request_chat_desktop:: --test-threads=1 && pnpm --dir ui lint:pool` | ✅ green |
| 57-23-1 | LRQ-02, LRQ-01 | окно подачи: типы; поведение - 57-23-3 | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-23-2 | LRQ-02, LRQ-01 | открытие окна и результат: сборка; поведение - 57-23-3 | static | `pnpm --dir link-ui svelte-check && pnpm --dir link-ui build` | ✅ green |
| 57-23-3 | LRQ-02, LRQ-01 | три типа заявки, ошибки, обрыв, присоединение | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-24-1 | LRQ-02, LRQ-05, LRQ-06 | отмена: типы; поведение - 57-24-3 | static | `pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check` | ✅ green |
| 57-24-2 | LRQ-02, LRQ-05, LRQ-06 | заглушение: типы; поведение - 57-24-3 | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-24-3 | LRQ-02, LRQ-05, LRQ-06 | отменяет только автор, заглушение общее | harness, integration | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && node ui/scripts/check-request-flow.mjs && cargo test -p trackly-app --test app_auth -- role_endpoint_matrix:: --test-threads=1 && pnpm --dir ui lint:pool` | ✅ green |
| 57-25-1 | LRQ-07, LRQ-06 | результаты поиска: типы; поведение - следующая строка | static | `pnpm --dir link-ui svelte-check` | ✅ green |
| 57-25-2 | LRQ-07, LRQ-06 | поиск в Link: секции, переход к сообщению, сбои | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-26-1 | LRQ-07 | поиск в Trackly: типы и формат | static | `pnpm --dir ui svelte-check && pnpm --dir ui exec prettier --check src/features/requests` | ✅ green |
| 57-26-2 | LRQ-07 | поиск в Trackly, без запроса раздел прежний | harness | `node ui/scripts/check-trackly-request-search.mjs --selftest && node ui/scripts/check-trackly-request-search.mjs && node ui/scripts/check-employee-api.mjs && node ui/scripts/check-my-requests-compact.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-27-1 | LRQ-07 | секция заявок убрана из поиска «Чата» | static | `pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check` | ✅ green |
| 57-27-2 | LRQ-07 | в поиске «Чата» заявок нет в обоих приложениях | harness | `node ui/scripts/check-request-search.mjs --selftest && node ui/scripts/check-request-search.mjs && node ui/scripts/check-gate-coverage.mjs && pnpm --dir ui lint:pool && pnpm --dir link-ui lint` | ✅ green |
| 57-28-1 | LRQ-05, LRQ-08 | политика уведомлений по девяти поводам | harness | `node ui/scripts/check-chat-notify-policy.mjs --selftest && node ui/scripts/check-chat-notify-policy.mjs && node ui/scripts/check-chat-notifier-behavior.mjs --selftest && node ui/scripts/check-chat-notifier-behavior.mjs && node ui/scripts/check-chat-open-context.mjs --selftest && node ui/scripts/check-chat-open-context.mjs && node ui/scripts/check-request-notify.mjs --selftest && node ui/scripts/check-request-notify.mjs && node ui/scripts/check-avatar-notice.mjs && pnpm --dir ui svelte-check && pnpm --dir link-ui svelte-check` | ✅ green |
| 57-28-2 | LRQ-05, LRQ-08 | карточки, складывание и тексты | harness | `node ui/scripts/check-chat-notify-policy.mjs --selftest && node ui/scripts/check-chat-notify-policy.mjs && node ui/scripts/check-chat-browser-notify.mjs && node ui/scripts/check-avatar-notice.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-29-1 | LRQ-05 | повод сообщения и реакции | harness | `node ui/scripts/check-request-notify.mjs --selftest && node ui/scripts/check-request-notify.mjs && node ui/scripts/check-chat-notifier-behavior.mjs && pnpm --dir ui svelte-check` | ✅ green |
| 57-29-2 | LRQ-05 | источник заявок: типы и границы | static | `pnpm --dir link-ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 57-29-3 | LRQ-05 | источник: поводы, повторы, заглушение, свои действия | harness | `node ui/scripts/check-link-request-notify.mjs --selftest && node ui/scripts/check-link-request-notify.mjs && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-30-1 | LRQ-05 | мост: источник запущен раз, цель щелчка одна | harness, static | `pnpm --dir link-ui svelte-check && node link-ui/scripts/check-link-notify.mjs && node link-ui/scripts/check-link-moderation.mjs` | ✅ green |
| 57-30-2 | LRQ-05 | общее число трея и сводка после обрыва | harness | `pnpm --dir link-ui svelte-check && node ui/scripts/check-chat-notifier-behavior.mjs` | ✅ green |
| 57-30-3 | LRQ-05 | гейты моста и подсказка трея | harness, unit | `node ui/scripts/check-link-request-notify.mjs --selftest && node ui/scripts/check-link-request-notify.mjs && node link-ui/scripts/check-link-notify.mjs --selftest && pnpm --dir link-ui lint && cargo test -p link-app --lib tray && pnpm --dir ui lint:pool` | ✅ green |
| 57-31-1 | LRQ-08 | раздел «Уведомления»: сборка; поведение - следующая строка | static | `pnpm --dir link-ui svelte-check && pnpm --dir link-ui build` | ✅ green |
| 57-31-2 | LRQ-08 | две группы поводов, каждый пишет своё поле | harness | `node link-ui/scripts/check-link-requests.mjs --selftest && node link-ui/scripts/check-link-requests.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool` | ✅ green |
| 57-32-1 | LRQ-08, LRQ-05 | тосты заявок читают настройки: типы | static | `pnpm --dir ui svelte-check` | ✅ green |
| 57-32-2 | LRQ-08, LRQ-05 | выключенный повод молчит в Trackly, о своём не уведомляет | harness | `node ui/scripts/check-employee-status-toast.mjs --selftest && node ui/scripts/check-employee-status-toast.mjs && node ui/scripts/check-request-notify.mjs --selftest && node ui/scripts/check-request-notify.mjs && node ui/scripts/check-new-request-toast.mjs --selftest && node ui/scripts/check-new-request-toast.mjs && pnpm --dir ui lint:pool` | ✅ green |
| 57-33-1 | LRQ-01, LRQ-05, LRQ-06 | доступ, удаление, обрыв, смена пользователя LL1-LL9 | harness | `node link-ui/scripts/check-link-requests-lifecycle.mjs --selftest` | ✅ green |
| 57-33-2 | LRQ-01, LRQ-05, LRQ-06 | чужих данных на экране не остаётся | harness, static | `node link-ui/scripts/check-link-requests-lifecycle.mjs && pnpm --dir link-ui lint && pnpm --dir ui lint:pool && pnpm --dir link-ui svelte-check && pnpm --dir ui svelte-check` | ✅ green |
| 57-34-1 | LRQ-01, LRQ-06, LRQ-07, RCH-07 | лента, поиск и счётчики на 20 000 заявок до 300 мс | замер | `cargo test --release -p trackly-app --test stand_chat_access -- --ignored --nocapture feed_and_search_speed && cargo clippy -p trackly-app --all-targets -- -D warnings` | ✅ green |
| 57-34-2 | LRQ-01, LRQ-06, LRQ-07, RCH-07 | проход двух приложений на стенде записан без реальных данных | static | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 && test -s .planning/phases/57-link-requests/57-STAND-CHECK.md` | ✅ green |
| 57-34-3 | LRQ-01, LRQ-06, LRQ-07, RCH-07 | документы без реальных данных | static | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ green |

RCH-07 целиком (три клиента вместе) проверяет человек, см. «Manual-Only Verifications».

---

## Wave 0 Requirements

- [x] `crates/trackly-app/tests/requests_feed.rs` - LRQ-01
- [x] `crates/trackly-app/tests/requests_search.rs` - LRQ-07
- [x] `crates/trackly-infra/tests/request_notify_prefs_migration.rs` - LRQ-08
- [x] подключение новых файлов (ещё `request_feed_sql.rs`) в `tests/suites/server.rs` и `tests/suites/infra.rs`
- [x] `link-ui/scripts/check-link-two-threads.mjs`, `check-link-requests.mjs` и их вызов в `lint` link-ui
- [x] гейт «`icons.ts` совпадает с SVG-файлами» с `--selftest` в `ui` lint

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Чат одной заявки в Link, браузере и десктопе | RCH-07 | нужны три живых клиента и AD | сообщение из каждого клиента появляется в двух других |
| Вид в трёх направлениях и двух темах | LRQ-01 | гейты не видят отрисовки в WebView2 | сверить с `57-MOCKUP.html` |
| Окно уведомления над треем, системное уведомление, звук | LRQ-05, LRQ-08 | только сборка Windows | новая заявка, сообщение, смена статуса, прочие события при окне в трее |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** автоматическая часть зелёная 2026-12-31; ручные строки ждут живой проверки (план 36)
