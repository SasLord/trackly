---
phase: 52
slug: uat-windows
status: complete
nyquist_compliant: true
wave_0_complete: true
validated: 2026-12-25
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
| ADM-04 | режим выключен → чтение чужого = `InvestigationOff` (409), включён → читает; админ без режима по-прежнему не читает | integration | `cargo test -p trackly-app --test app_server -- chatmod_mode` | ✅ `tests/chatmod_mode.rs` |
| ADM-04 | таймаут 1 ч / выход / потеря роли / рестарт → `mode_off` с причиной, парность в журнале | integration (часы подменяемы `Clock`) | `… -- chatmod_mode_pairing` | ✅ `tests/chatmod_mode_pairing.rs` |
| ADM-04 | просмотр не двигает `last_read_seq`, `im_read_advances`, не виден в `message_info` | integration | `… -- chatmod_no_read_effect` | ✅ `tests/chatmod_no_read_effect.rs` |
| ADM-04 | журнал: «Открыть беседу» = одна запись, история/догрузка — ноль | integration | `… -- chatmod_log_counts` | ✅ `tests/chatmod_log_counts.rs` |
| ADM-03 | «Показать» без режима → отказ; с режимом → текст из снимка и вложения, запись журнала | integration | `… -- chatmod_deleted_show` | ✅ `tests/chatmod_deleted_show.rs` |
| ADM-03 | стирание: тело/версии/вложения/blob, копия-пересылка нетронута, цитата `deleted`, журнал без текста | integration + `app_attachments` | `… -- chatmod_purge` | ✅ `tests/chatmod_purge.rs` |
| ADM-03 | доставка: онлайн-член получает `im_changed`; офлайн-курсор получает `purged` в дельте; reload-страница без надгробия; вышедший не видит снимка | integration (`im_support`, настоящий WS) | `… -- chatmod_purge_delivery` | ✅ `tests/chatmod_purge_delivery.rs` |
| ADM-03 | удаление чужого (D-12): архивная комната, диалог с отключённым; `deleted_by≠author` | integration | `… -- chatmod_admin_delete` | ✅ `tests/chatmod_admin_delete.rs` |
| ADM-05 | история правок: дедупликация по `edited_at_utc`, вложения версий, «Убрано при правке» | integration | `… -- chatmod_revisions` | ✅ `tests/chatmod_revisions.rs` |
| ADM-06 | assign Author: неучастник — две строки, прежний остаётся участником, исключены system/отключённые | integration | `… -- chatmod_author_assign` | ✅ `tests/chatmod_author_assign.rs` |
| ADM-06 | archive/unarchive, обязательный Автор без активного Автора, гонка → «нужен Автор» | integration | `… -- chatmod_room_archive` | ✅ `tests/chatmod_room_archive.rs` |
| D-08 | `UPDATE/DELETE im_moderation_log` → ABORT; мутация «снять триггер» краснит тест | infra | `cargo test -p trackly-infra --test infra_tests -- im_moderation` | ✅ `trackly-infra/tests/im_moderation_migration.rs` (`v072_log_is_append_only`) |
| все | роли: без сессии 401, Manager/Employee 403, Admin 200; Tauri-путь | `app_auth` | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` | ✅ расширено |
| все | паритет команд/маршрутов, `chatmod_*` не проходит Link-прокси | `app_gates` | `cargo test -p trackly-app --test app_gates -- http_route_parity` / `cargo test -p link-app api_name` | ✅ расширено |
| все | инвентари `im_changed`/`im_caller_active` охватывают новый файл | `app_gates` | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` | ✅ расширено |
| D-18 | каждая «take»-позиция долга | по месту (UI-гейты, `app_server`) | см. F6 | ✅ (`52-DEBT-DISPOSITION.md`) |
| D-24 | нагрузка 300 подключений / 50k | `#[ignore]` | `cargo test -p trackly-app --test chatmod_load --release -- --ignored --nocapture` | ✅ `tests/chatmod_load.rs` (`52-LOAD-RESULT.md`) |
| SC-4 | живая UAT | manual-only (Windows/RDS/macOS) | чек-лист `52-UAT-CHECKLIST.md` | ✅ `52-UAT-CHECKLIST.md` (UAT 9/9, `52-UAT-RESULTS.md`) |

---

## Per-Task Verification Map

Команды сокращены: префикс `DEVELOPER_DIR=/Library/Developer/CommandLineTools TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1` (macOS) опущен; один `cargo` одновременно; полный `cargo test --workspace` — только в плане 28 и в фоне. Для задач-чекпоинтов (32, 34, 35) основная проверка — прямой ответ пользователя; автокоманда лишь проверяет приватность записи. Задачи плана 20 и 21 исполняются в волне 1 (независимы), остальной порядок — по волнам.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 01-01 | 01 | 1 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-01-01…04 | Журнал существует, неизменяем на уровне БД, миграция заканчивается user_versi… | cargo | `cargo test -p trackly-infra --test infra_tests -- im_moderation` | ✅ | ✅ green |
| 01-02 | 01 | 1 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-01-01…04 | Право, ошибка и события существуют во всех слоях; клиент отличит 409 от 403. | cargo | `cargo test -p trackly-core && node ui/scripts/check-transport-tauri.mjs` | ✅ | ✅ green |
| 02-01 | 02 | 2 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-02-01…03 | Контракт зафиксирован, каркасы подключены, проект собирается. | cargo | `cargo check -p trackly-app` | ✅ | ✅ green |
| 02-02 | 02 | 2 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-02-01…03 | Новые файлы под наблюдением гейтов раньше, чем в них появится логика. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 03-01 | 03 | 3 | ADM-04 | T-52-03-01…04 | Журнал читается и пишется через единый репозиторий; парность вычисляется запросом. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_moderation_repo` | ✅ | ✅ green |
| 03-02 | 03 | 3 | ADM-04 | T-52-03-01…04 | Режим включается, продлевается, истекает и закрывается через единый сервис; журнал парный. | cargo | `cargo test -p trackly-app --lib im_moderation_service && cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate entities_changed_gate` | ✅ | ✅ green |
| 04-01 | 04 | 4 | ADM-04 | T-52-04-01…04 | Сервис умеет отдавать состояние режима и читать журнал с подписями. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` | ✅ | ✅ green |
| 04-02 | 04 | 4 | ADM-04 | T-52-04-01…04 | Администратор включает и выключает режим по HTTP; роли закрыты матрицей. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_mode && cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` | ✅ | ✅ green |
| 04-03 | 04 | 4 | ADM-04 | T-52-04-01…04 | Состав и неизменяемость журнала закреплены тестами. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_mode` | ✅ | ✅ green |
| 05-01 | 05 | 5 | ADM-03 | T-52-05-01…04 | Надгробие невидимо страницам и видно дельте; DTO несёт purged. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_purge && cargo test -p trackly-app --test app_server -- im_dto_golden` | ✅ | ✅ green |
| 05-02 | 05 | 5 | ADM-03 | T-52-05-01…04 | Стирание уничтожает текст, версии, файлы и FTS, сохраняя надгробие для доставки. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_purge && cargo test -p trackly-app --test app_gates -- im_changed_gate` | ✅ | ✅ green |
| 05-03 | 05 | 5 | ADM-03 | T-52-05-01…04 | Поведение надгробия задокументировано и подтверждено тестами доставки. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_purge && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 06-01 | 06 | 5 | ADM-04 | T-52-06-01…04 | Клиентская логика режима готова и не путает 409 с 403. | node-гейт / svelte-check | `node ui/scripts/check-ws-resync-registry.mjs && node ui/scripts/check-transport-hooks.mjs && node ui/scripts/check-transport-tauri.mjs && pnpm --di…` | ✅ | ✅ green |
| 06-02 | 06 | 5 | ADM-04 | T-52-06-01…04 | Баннер виден на любом экране Trackly при включённом режиме и не ломает высоты. | node-гейт / svelte-check | `pnpm --dir ui exec svelte-check && node ui/scripts/check-tokens.mjs && node ui/scripts/check-contrast.mjs` | ✅ | ✅ green |
| 06-03 | 06 | 5 | ADM-04 | T-52-06-01…04 | Администратор видит вкладку «Модерация», включает и выключает режим; остально… | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lint-selftest-wiring.mjs…` | ✅ | ✅ green |
| 07-01 | 07 | 6 | ADM-03 | T-52-07-01…04 | Одно ядро удаления, две обёртки; поведение автора не изменилось. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_ && cargo test -p trackly-app --test app_server -- im_delete` | ✅ | ✅ green |
| 07-02 | 07 | 6 | ADM-03 | T-52-07-01…04 | Два маршрута работают, проверены ролями и гейтами. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 07-03 | 07 | 6 | ADM-03 | T-52-07-01…04 | Стирание и удаление чужого подтверждены на уровне сервиса, диска и WS. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_purge chatmod_admin_delete` | ✅ | ✅ green |
| 08-01 | 08 | 6 | ADM-03 | T-52-08-01…03 | Стёртое сообщение исчезает из клиентского состояния и из всех производных (от… | node-гейт / svelte-check | `node ui/scripts/check-chat-messages.mjs --selftest && node ui/scripts/check-chat-messages.mjs && node ui/scripts/check-chat-preview.mjs && node ui/…` | ✅ | ✅ green |
| 08-02 | 08 | 6 | ADM-03 | T-52-08-01…03 | Позиция чтения и фокус устойчивы при исчезновении строки. | node-гейт / svelte-check | `node ui/scripts/check-chat-feed.mjs --selftest && node ui/scripts/check-chat-feed.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 08-03 | 08 | 6 | ADM-03 | T-52-08-01…03 | Link не оставляет карточку стёртого сообщения и не шумит. | node-гейт / svelte-check | `node ui/scripts/check-chat-notifier-behavior.mjs && node ui/scripts/check-chat-notify-behavior.mjs && pnpm --dir link-ui exec svelte-check && pnpm …` | ✅ | ✅ green |
| 09-01 | 09 | 7 | ADM-03 | T-52-09-01…04 | Данные для вкладки «Удалённые сообщения» доступны запросами. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_deleted im_purge` | ✅ | ✅ green |
| 09-02 | 09 | 7 | ADM-03 | T-52-09-01…04 | Список доступен всегда, «Показать» — только в режиме. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 09-03 | 09 | 7 | ADM-03 | T-52-09-01…04 | Правило D-09 подтверждено тестами: обхода режима нет. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_deleted_show` | ✅ | ✅ green |
| 10-01 | 10 | 7 | ADM-04,ADM-05 | T-52-10-01…03 | Компоненты работают в foreign без доступа к общим сторам; обычный чат не изме… | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-chat-reply.mjs && node u…` | ✅ | ✅ green |
| 10-02 | 10 | 7 | ADM-04,ADM-05 | T-52-10-01…03 | Меню и вид удалённого в чужой ленте соответствуют макету; обычная лента без и… | node-гейт / svelte-check | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs && node ui/scripts/check-chat-render-safety.mjs && node ui/sc…` | ✅ | ✅ green |
| 10-03 | 10 | 7 | ADM-04,ADM-05 | T-52-10-01…03 | Вместо редактора в чужой ленте — полоса «Только просмотр». | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lk-island.mjs && node ui…` | ✅ | ✅ green |
| 11-01 | 11 | 8 | ADM-04 | T-52-11-01…05 | Данные чужих бесед читаются без побочных эффектов. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_foreign` | ✅ | ✅ green |
| 11-02 | 11 | 8 | ADM-04 | T-52-11-01…05 | Четыре операции чтения чужого доступны и закрыты ролями и режимом. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 11-03 | 11 | 8 | ADM-04 | T-52-11-01…05 | Невидимость просмотра и счёт записей доказаны. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_no_read_effect chatmod_log_counts` | ✅ | ✅ green |
| 12-01 | 12 | 8 | ADM-03,ADM-04 | T-52-12-01…03 | Вкладка реализует D-09, D-10, D-13, D-14. | node-гейт / svelte-check | `node ui/scripts/check-ws-resync-registry.mjs && node ui/scripts/check-link-section.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 12-02 | 12 | 8 | ADM-03,ADM-04 | T-52-12-01…03 | Журнал читается с фильтрами, без возможности изменений. | node-гейт / svelte-check | `node ui/scripts/check-ws-resync-registry.mjs && node ui/scripts/check-link-section.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 12-03 | 12 | 8 | ADM-03,ADM-04 | T-52-12-01…03 | Правила вкладок закреплены гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lint-selftest-wiring.mjs` | ✅ | ✅ green |
| 13-01 | 13 | 9 | ADM-05 | T-52-13-01…02 | История правок доступна в режиме и пишется в журнал. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_revisions && cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity` | ✅ | ✅ green |
| 13-02 | 13 | 9 | ADM-05 | T-52-13-01…02 | История правок подтверждена тестами. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_revisions` | ✅ | ✅ green |
| 14-01 | 14 | 9 | ADM-04 | T-52-14-01…03 | Список бесед с метками и фильтрами работает. | node-гейт / svelte-check | `node ui/scripts/check-link-section.mjs && node ui/scripts/check-ws-resync-registry.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 14-02 | 14 | 9 | ADM-04 | T-52-14-01…03 | Случайный вход в чужую беседу исключён: нужно явное нажатие, оно единственное… | node-гейт / svelte-check | `node ui/scripts/check-link-section.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 14-03 | 14 | 9 | ADM-04 | T-52-14-01…03 | Инварианты D-05 и O-11 закреплены гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lint-selftest-wiring.mjs` | ✅ | ✅ green |
| 15-01 | 15 | 11 | ADM-06 | T-52-15-01…03 | Добавление участника — одна переиспользуемая функция. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_ && cargo test -p trackly-app --test app_server -- im_members` | ✅ | ✅ green |
| 15-02 | 15 | 11 | ADM-06 | T-52-15-01…03 | Операции над комнатами реализованы и подчиняются инварианту одного Автора. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_rooms_admin && cargo test -p trackly-app --test app_gates -- im_changed_gate` | ✅ | ✅ green |
| 15-03 | 15 | 11 | ADM-06 | T-52-15-01…03 | Поведение комнат подтверждено на уровне данных. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_rooms_admin` | ✅ | ✅ green |
| 16-01 | 16 | 11 | ADM-04,ADM-03 | T-52-16-01…03 | Чужая лента хранит данные в собственном сторе, очищаемом при выключении режима. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 16-02 | 16 | 11 | ADM-04,ADM-03 | T-52-16-01…03 | Лента открывается, читается, обновляется и допускает удаление чужого сообщения. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-lk-tokens.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 17-01 | 17 | 12 | ADM-06 | T-52-17-01…04 | Данные вкладки «Комнаты» и поиск людей доступны. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 17-02 | 17 | 12 | ADM-06 | T-52-17-01…04 | Три мутации комнат доступны администратору и публикуют сигнал участникам. | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate && cargo test -p trackly-app --test app_auth -- role_endpoint_m…` | ✅ | ✅ green |
| 17-03 | 17 | 12 | ADM-06 | T-52-17-01…04 | Правила D-15 и D-16 подтверждены по HTTP и доставке. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_author_assign chatmod_room_archive` | ✅ | ✅ green |
| 18-01 | 18 | 13 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-18-01…03 | Все операции модерации имеют команды десктопа без собственной логики. | cargo | `cargo check -p trackly-app` | ✅ | ✅ green |
| 18-02 | 18 | 13 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-18-01…03 | Команды зарегистрированы, типы на клиенте перегенерированы, паритет зелёный. | cargo | `cargo test -p trackly-app --test export_bindings && cargo test -p trackly-app --test app_gates -- http_route_parity && node ui/scripts/check-employ…` | ✅ | ✅ green |
| 18-03 | 18 | 13 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-18-01…03 | Десктопный канал подтверждён: ключ, подпись, отказ без user_id, рестарт. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_desktop` | ✅ | ✅ green |
| 19-01 | 19 | 13 | ADM-06 | T-52-19-01…03 | Таблица комнат с меню действий, архивированием и обычным возвратом работает. | node-гейт / svelte-check | `node ui/scripts/check-ws-resync-registry.mjs && node ui/scripts/check-link-section.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 19-02 | 19 | 13 | ADM-06 | T-52-19-01…03 | Окно выбора Автора реализует D-15 и D-16. | node-гейт / svelte-check | `node ui/scripts/check-link-section.mjs && node ui/scripts/check-tokens.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 19-03 | 19 | 13 | ADM-06 | T-52-19-01…03 | Правила вкладки закреплены гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-lint-selftest-wiring.mjs` | ✅ | ✅ green |
| 20-01 | 20 | 1 | — (долг/нагрузка; requirements-completed пуст) | T-52-20-01…02 | WR-01 закрыт и закреплён гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-pending-behavior.mjs --selftest && node ui/scripts/check-chat-pending-behavior.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 20-02 | 20 | 1 | — (долг/нагрузка; requirements-completed пуст) | T-52-20-01…02 | WR-02 закрыт и закреплён гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-pending-behavior.mjs --selftest && node ui/scripts/check-chat-pending-behavior.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 20-03 | 20 | 1 | — (долг/нагрузка; requirements-completed пуст) | T-52-20-01…02 | WR-03 закрыт и закреплён гейтом. | node-гейт / svelte-check | `node ui/scripts/check-chat-pending-behavior.mjs --selftest && node ui/scripts/check-chat-pending-behavior.mjs && node ui/scripts/check-chat-pending…` | ✅ | ✅ green |
| 21-01 | 21 | 1 | — (долг/нагрузка; requirements-completed пуст) | T-52-21-01…03 | Эвристический аудит готов и проверен на синтетике. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs --selftest && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 21-02 | 21 | 1 | — (долг/нагрузка; requirements-completed пуст) | T-52-21-01…03 | Текущие артефакты чисты; инструмент готов к повторным прогонам (планы 28 и 36). | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows .planning/v1.5-WINDOWS-UAT docs && node scripts/check-privacy.mjs --hashes…` | ✅ | ✅ green |
| 22-01 | 22 | 14 | — (долг/нагрузка; requirements-completed пуст) | T-52-22-01…03 | S-IN-04 закрыт на сервере. | cargo | `cargo test -p trackly-app --test app_server -- im_search_has_more im_search` | ✅ | ✅ green |
| 22-02 | 22 | 14 | — (долг/нагрузка; requirements-completed пуст) | T-52-22-01…03 | Сервер сообщает клиенту, что данные заморожены. | cargo | `cargo test -p trackly-app --test app_server -- im_info_frozen im_dto_golden im_message_info` | ✅ | ✅ green |
| 22-03 | 22 | 14 | — (долг/нагрузка; requirements-completed пуст) | T-52-22-01…03 | GIN-01 и GWR-04 подтверждены тестами. | cargo | `cargo test -p trackly-app --test app_server -- im_system_admin_dialog im_text_hygiene && cargo test -p trackly-app --test app_gates -- suite_wiring` | ✅ | ✅ green |
| 23-01 | 23 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-23-01…04 | W-1 закрыт: пути едины и проверены против настоящего роутера. | cargo | `cargo test -p link-proto && cargo test -p trackly-app --test app_server -- link_contract_paths` | ✅ | ✅ green |
| 23-02 | 23 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-23-01…04 | W-2 и W-4 закрыты. | cargo | `cargo test -p link-app && pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build` | ✅ | ✅ green |
| 23-03 | 23 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-23-01…04 | W-3 закрыт: отключённый владелец не получает статус через устройство. | cargo | `cargo test -p trackly-app --test app_server -- link_device` | ✅ | ✅ green |
| 24-01 | 24 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-24-01…03 | C-IN-02 и C-IN-03 закрыты. | node-гейт / svelte-check | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs && node ui/scripts/check-chat-forward.mjs --selftest && node …` | ✅ | ✅ green |
| 24-02 | 24 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-24-01…03 | Три видимых дефекта чата закрыты и защищены. | node-гейт / svelte-check | `node ui/scripts/check-chat-info.mjs --selftest && node ui/scripts/check-chat-info.mjs && node ui/scripts/check-chat-search.mjs --selftest && node u…` | ✅ | ✅ green |
| 24-03 | 24 | 15 | — (долг/нагрузка; requirements-completed пуст) | T-52-24-01…03 | CHT-11 остаток закрыт: «/chat» недостижим в десктопе. | node-гейт / svelte-check | `node ui/scripts/check-chat-section.mjs --selftest && node ui/scripts/check-chat-section.mjs && node ui/scripts/check-employee-api.mjs && pnpm --dir…` | ✅ | ✅ green |
| 25-01 | 25 | 16 | — (долг/нагрузка, SUMMARY requirements-completed пуст) | T-52-25-01…03 | Схема V073 готова и проверена. | cargo | `cargo test -p trackly-infra --test infra_tests -- im_mention_unread_migration im_moderation_migration` | ✅ | ✅ green |
| 25-02 | 25 | 16 | — (долг/нагрузка, SUMMARY requirements-completed пуст) | T-52-25-01…03 | Упоминание от правки учитывается серверным счётчиком и снимается явным сигналом (тесты п… | cargo | `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity && cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` | ✅ | ✅ green |
| 26-01 | 26 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-26-01…02 | Клиент умеет сообщать серверу «упоминание увидено». | node-гейт / svelte-check | `node ui/scripts/check-chat-read-tracker.mjs --selftest && node ui/scripts/check-chat-read-tracker.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 26-02 | 26 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-26-01…02 | Сигнал защищён гейтом, совместимым с CI. | node-гейт / svelte-check | `node ui/scripts/check-chat-mention-seen.mjs --selftest && node ui/scripts/check-chat-mention-seen.mjs && node ui/scripts/check-lint-selftest-wiring…` | ✅ | ✅ green |
| 26-03 | 26 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-26-01…02 | Счётчики Link и чата согласованы после «увидел». | node-гейт / svelte-check | `node ui/scripts/check-chat-read-tracker.mjs && node ui/scripts/check-chat-notifier-behavior.mjs && node ui/scripts/check-chat-notify-behavior.mjs &…` | ✅ | ✅ green |
| 27-01 | 27 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-27-01…03 | Оснастка собирается и не попадает в обычный прогон. | cargo | `cargo test -p trackly-app --test chatmod_load --no-run` | ✅ | ✅ green |
| 27-02 | 27 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-27-01…03 | Тест измеряет всё, что требует D-24, и печатает цифры до проверки порогов. | cargo | `cargo test -p trackly-app --test chatmod_load --no-run && cargo fmt --all -- --check` | ✅ | ✅ green |
| 27-03 | 27 | 17 | — (долг/нагрузка; requirements-completed пуст) | T-52-27-01…03 | Цифры нагрузки на 300 подключений зафиксированы обезличенно. | node-гейт / svelte-check | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 && node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows` | ✅ | ✅ green |
| 28-01 | 28 | 18 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-28-01…03 | Клиентские и приватностные гейты зелёные. | node-гейт / svelte-check | `pnpm --dir ui exec svelte-check && pnpm --dir link-ui exec svelte-check && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (52-BOUNDARY-RUN: вердикт «Зелёный») |
| 28-02 | 28 | 18 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-28-01…03 | Сплошной прогон выполнен целиком и записан в протокол. | script | `cargo fmt --all -- --check` | ✅ | ✅ green (52-BOUNDARY-RUN: вердикт «Зелёный») |
| 28-03 | 28 | 18 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-28-01…03 | Пакет зелёный целиком; можно строить стенд D-20. | node-гейт / svelte-check | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (52-BOUNDARY-RUN: вердикт «Зелёный») |
| 29-01 | 29 | 19 | — (долг/нагрузка; requirements-completed пуст) | T-52-29-01…03 | Все позиции долга имеют итог и доказательство. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 29-02 | 29 | 19 | — (долг/нагрузка; requirements-completed пуст) | T-52-29-01…03 | Бумажный долг закрыт честно: статусы отражают факты. | node-гейт / svelte-check | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 30-01 | 30 | 20 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-30-01…03 | Стенд собирается и содержит данные для всех 12 пунктов. | cargo | `cargo test -p trackly-app --test stand_moderation --no-run` | ✅ | ✅ green |
| 30-02 | 30 | 20 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-30-01…03 | Стенд запущен и описан; пользователь может начинать остановку D-20. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 31-01 | 31 | 21 | ADM-03… | T-52-31-01…03 | Видно, что включено, что исключено и почему. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 31-02 | 31 | 21 | ADM-03… | T-52-31-01…03 | Блок A готов к исполнению планом 34. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 31-03 | 31 | 21 | ADM-03… | T-52-31-01…03 | Блок B готов к исполнению планом 35; чек-лист целиком готов. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 32-01 | 32 | 21 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-32-01…02 | Решение пользователя по облику «Модерации» записано; при «одобрено» можно зап… | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 33-01 | 33 | 22 | LNK-03… | T-52-33-01…04 | Условия сборки проверены; перечень версий определён. | node-гейт / svelte-check | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 && git status --porcelain \| wc -l` | ✅ | ✅ green (сборки в 52-BUILDS.md; ci-fast снят по таймауту без упавших шагов, ci-full зелёный) |
| 33-02 | 33 | 22 | LNK-03… | T-52-33-01…04 | Сборки готовы и записаны. | gh | `gh run list --workflow release.yml --limit 3 && gh run list --workflow release-link.yml --limit 5` | ✅ | ✅ green (сборки в 52-BUILDS.md; ci-fast снят по таймауту без упавших шагов, ci-full зелёный) |
| 33-03 | 33 | 22 | LNK-03… | T-52-33-01…04 | Артефакты и суммы готовы к передаче на машины проверки. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (сборки в 52-BUILDS.md; ci-fast снят по таймауту без упавших шагов, ci-full зелёный) |
| 34-01 | 34 | 23 | LNK-03,LNK-05,UPD-04 | T-52-34-01…03 | Результаты проверки на доменном ПК записаны. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 34-02 | 34 | 23 | LNK-03,LNK-05,UPD-04 | T-52-34-01…03 | Результаты проверки вне домена, автозапуска и RDS записаны. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 34-03 | 34 | 23 | LNK-03,LNK-05,UPD-04 | T-52-34-01…03 | Блок A проверен целиком; провалы (если есть) перечислены. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 35-01 | 35 | 24 | ADM-03… | T-52-35-01…03 | Чат и обрыв связи проверены вживую. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 35-02 | 35 | 24 | ADM-03… | T-52-35-01…03 | Модерация проверена в браузере живьём. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 35-03 | 35 | 24 | ADM-03… | T-52-35-01…03 | Десктопная модерация проверена живьём; блок B завершён. | manual (человек) + audit | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (automated: аудит приватности; живая часть — пройдена пользователем, 52-UAT-RESULTS) |
| 36-01 | 36 | 25 | ADM-03… | T-52-36-01…03 | Итог живой проверки зафиксирован обезличенно. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows .planning/v1.5-WINDOWS-UAT docs && node scripts/check-privacy.mjs --hashes…` | ✅ | ✅ green (выполнено этим планом 2026-12-25) |
| 36-02 | 36 | 25 | ADM-03… | T-52-36-01…03 | Статусы требований и прежних UAT согласованы с фактическими результатами. | node-гейт / svelte-check | `node scripts/audit-artifacts-privacy.mjs .planning && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (выполнено этим планом 2026-12-25) |
| 36-03 | 36 | 25 | ADM-03… | T-52-36-01…03 | Валидация фазы подведена, оркестратор имеет всё для верификации. | node-гейт / svelte-check | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256 && node scripts/audit-artifacts-privacy.mjs .planning/phases/52-uat-windows` | ✅ | ✅ green (выполнено этим планом 2026-12-25) |
| 37-01 | 37 | 10 | ADM-04 | T-52-37-01…04 | Файлы чужих бесед отдаются только в режиме администратору; скачивание фиксируется. | cargo | `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix && cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity` | ✅ | ✅ green |
| 37-02 | 37 | 10 | ADM-04 | T-52-37-01…04 | Выдача файлов чужих бесед подтверждена на /file и /thumb, существующая выдача не ослабле… | cargo | `cargo test -p trackly-app --test app_attachments -- chatmod_attachments` | ✅ | ✅ green |
| 38-01 | 38 | 17 | — (долг/нагрузка, SUMMARY requirements-completed пуст) | T-52-38-01…03 | R-WR-04 (сервер) и S-WR-02 закрыты и подтверждены тестами. | cargo | `cargo test -p trackly-app --test app_server -- im_mentions_edit im_message_info` | ✅ | ✅ green |
| 39-01 | 39 | 12 | ADM-05,ADM-04 | T-52-39-01…02 | История правок, запись скачивания и закрытие ленты при выключении режима работают и закр… | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-chat-moderation.mjs && node ui/scripts/check-chat-render-safety.mjs && node ui/scripts/check-lk-island.mjs && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 40-01 | 40 | 5 | ADM-04 | T-52-40-01…04 | Режим закрывается при любом способе окончания сеанса; журнал парный после рестарта. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_mode_pairing session_flush_sites` | ✅ | ✅ green |
| 41-01 | 41 | 22 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-41-01…03 | Журнал принимает канал link; миграция V074 ставит user_version. | cargo | `cargo test -p trackly-infra --test infra_tests -- moderation` | ✅ | ✅ green |
| 41-02 | 41 | 22 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-41-01…03 | Режим Link имеет свой ключ, в журнале подпись «ФИО (Link)», пары закрываются. | cargo | `cargo test -p trackly-app --lib im_moderation && cargo test -p trackly-app --test app_gates` | ✅ | ✅ green |
| 42-01 | 42 | 23 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-42-01…04 | Ключ режима строится по сеансу; прежний запуск Link закрывает свой режим. | cargo | `cargo test -p link-proto && cargo clippy -p trackly-app --all-targets -- -D warnings` | ✅ | ✅ green |
| 42-02 | 42 | 23 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-42-01…04 | Канал Link проверен через настоящий роутер, режимы каналов независимы. | cargo | `cargo test -p trackly-app --test app_server -- chatmod_ && cargo test -p trackly-app --test app_server -- link_ && cargo test -p trackly-app --test app_gates` | ✅ | ✅ green |
| 43-01 | 43 | 24 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-43-01…03 | Прокси Link пропускает только явный список chatmod_*. | cargo | `cargo test -p link-app --lib api_proxy` | ✅ | ✅ green |
| 43-02 | 43 | 24 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-43-01…03 | Link знает право модерации, шлёт отметку запуска и событие ухода в трей. | cargo / node-гейт | `cargo test -p link-app && node link-ui/scripts/check-link-state.mjs --selftest && cargo clippy -p link-app --all-targets -- -D warnings` | ✅ | ✅ green |
| 44-01 | 44 | 25 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-44-01…02 | Одна копия логики модерации в пакете @trackly/chatmod. | svelte-check / сборка | `pnpm --dir ui exec svelte-check && pnpm --dir ui exec vite build && pnpm --dir link-ui build` | ✅ | ✅ green |
| 44-02 | 44 | 25 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-44-01…02 | Гейты смотрят на пакет и краснеют на мутантах. | node-гейт | `pnpm --dir ui lint && node ui/scripts/check-chat-moderation.mjs --selftest && node ui/scripts/check-mode-sync-effect.mjs --selftest` | ✅ | ✅ green |
| 45-01 | 45 | 26 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-45-01…02 | Чужая лента общая для Trackly и Link, не связана со сторами чата. | node-гейт / svelte-check | `node ui/scripts/check-chat-moderation.mjs --selftest && pnpm --dir ui exec svelte-check && node ui/scripts/check-workspace-boundaries.mjs` | ✅ | ✅ green |
| 45-02 | 45 | 26 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-45-01…02 | Тексты «Модерации» берутся из одного места. | node-гейт / svelte-check | `pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir ui exec vite build` | ✅ | ✅ green |
| 46-01 | 46 | 27 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-46-01…03 | Сверка режима в Link не зацикливает эффект (R-1). | node-гейт | `node ui/scripts/check-mode-sync-effect.mjs --selftest` | ✅ | ✅ green |
| 46-02 | 46 | 27 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-46-01…03 | Экран виден только администратору; уход и трей стирают чужое. | node-гейт / svelte-check | `pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint && pnpm --dir ui lint && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 46-03 | 46 | 27 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-46-01…03 | Правила экрана удерживаются гейтом с мутантами. | node-гейт | `node link-ui/scripts/check-link-moderation.mjs --selftest && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 47-01 | 47 | 29 | ADM-03,ADM-04 | T-52-47-01…02 | Таблица и постраничная загрузка; «Журнал» в Link. | node-гейт / svelte-check | `pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 47-02 | 47 | 29 | ADM-03,ADM-04 | T-52-47-01…02 | «Показать» только в режиме; тексты стираются при очистке. | node-гейт / svelte-check | `node link-ui/scripts/check-link-moderation.mjs --selftest && pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 48-01 | 48 | 30 | ADM-06 | T-52-48-01…02 | Комнаты: меню строки и подтверждения. | node-гейт / svelte-check | `pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 48-02 | 48 | 30 | ADM-06 | T-52-48-01…02 | Выбор Автора: серверный поиск, один выбранный. | node-гейт / svelte-check | `node link-ui/scripts/check-link-moderation.mjs --selftest && pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 49-01 | 49 | 31 | ADM-04,ADM-05 | T-52-49-01…03 | Чужая беседа открывается только через промежуточный экран. | node-гейт / svelte-check | `pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 49-02 | 49 | 31 | ADM-04,ADM-05 | T-52-49-01…03 | Лента не трогает чат; без связи действия неактивны. | node-гейт / svelte-check | `node link-ui/scripts/check-link-moderation.mjs --selftest && pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint && pnpm --dir ui lint && pnpm --dir ui exec svelte-check` | ✅ | ✅ green |
| 50-01 | 50 | 32 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-50-01 | Пункты B-27…B-36 в чек-листе обезличены, результаты пустые. | node-гейт | `node scripts/audit-artifacts-privacy.mjs --scope phase52 && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green |
| 50-02 | 50 | 32 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-50-01 | Карта валидации содержит планы D-25. | node-гейт | `node scripts/audit-artifacts-privacy.mjs --scope phase52` | ✅ | ✅ green |
| 51-01 | 51 | 33 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-51-01…02 | Не-cargo гейты зелёные после D-25. | node-гейт / svelte-check | `pnpm --dir ui lint && pnpm --dir ui exec svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ | ✅ green (52-BOUNDARY-RUN: вердикт «Зелёный») |
| 51-02 | 51 | 33 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-51-01…02 | Сплошной прогон после D-25 записан в протокол. | cargo | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace` | ✅ | ✅ green (52-BOUNDARY-RUN: вердикт «Зелёный») |
| 52-01 | 52 | 28 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-52-01…02 | Скрытый чат не подавляет уведомления и не отмечает прочитанным. | node-гейт / svelte-check | `pnpm --dir ui lint && pnpm --dir link-ui exec svelte-check && pnpm --dir link-ui build && pnpm --dir link-ui lint` | ✅ | ✅ green |
| 52-02 | 52 | 28 | ADM-03,ADM-04,ADM-05,ADM-06 | T-52-52-01…02 | Правила скрытого чата удерживаются гейтом. | node-гейт | `node link-ui/scripts/check-link-moderation.mjs --selftest && node link-ui/scripts/check-link-moderation.mjs` | ✅ | ✅ green |

*Status: ⬜ pending · ✅ green · ❌ red · ⚠️ flaky. Статусы обновлены планом 52-36 (2026-12-25) по фактическим SUMMARY (Self-Check: PASSED у всех планов с автоматикой) и протоколу рубежа 52-BOUNDARY-RUN.md (сплошной прогон после D-25: passed 4402, failed 0, ignored 10). Красных и flaky строк нет.*

---

## Wave 0 Requirements

- [x] `crates/trackly-app/tests/chatmod_*.rs` (см. таблицу) + подключение в `tests/suites/server.rs`; `chatmod_load.rs` — отдельный `[[test]]`
- [x] расширение `im_changed_gate`/`im_caller_active_gate` на список файлов
- [x] `crates/trackly-infra/tests/` тест V072 (по образцу `im_notify_migration.rs`) и триггеров журнала
- [x] фикстура DTO `purged` для `ui/scripts/fixtures/chat-messages/dto-visibility.json` + `im_dto_golden.rs`
- [x] UI: `check-chat-moderation.mjs` (мутационные кейсы: чужая лента не касается общих сторов; баннер сверяет режим; 409 ≠ onForbidden) + подключение в `pnpm lint`/`check-lint-selftest-wiring`
- [x] Framework install: не требуется

Тесты создаются в том же плане, что и проверяемый код (до реализации внутри задачи).

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Экраны «Модерации» до сборок (D-20): показать D-07, D-09, D-12, D-16 | ADM-03…06 | Визуальная приёмка пользователем | Браузер на Mac, свежий `ui/dist` |
| Сквозная проверка: домен, вне домена, GPO, подпись, автовход, чат, уведомления, обновление, откат, RDS, автозапуск, macOS | SC-4, LNK-03/05/13, DST-01…06, UPD-04, CHT-07…11 | Нужны живые Windows-ПК, AD, RDS | `52-UAT-CHECKLIST.md`, результаты только обезличенно |

---

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-25 (план 52-36)

Пояснения к Sign-Off:
- Все задачи имеют `<automated>`-проверку — да: у задач живой проверки (32, 34, 35) автоматическая часть — блокирующий аудит приватности, ручная часть отражена в Manual-Only Verifications.
- Трёх подряд задач без автоматической проверки нет — да.
- Wave 0 покрыт — да: 16 файлов `chatmod_*` в `crates/trackly-app/tests/`, `chatmod_load` отдельным `[[test]]`, миграционные тесты журнала в `trackly-infra/tests/`, фикстура `purged`, `check-chat-moderation.mjs` в `pnpm lint`.
- Watch-режима нет — да.
- Ручные проверки: показ «Модерации» (D-20) одобрен пользователем 2026-12-23 (52-D20-REVIEW.md); сквозная живая проверка — «Весь чек-лист пройден» 2026-12-25 (52-UAT-RESULTS.md), дефектов нет.

## Итог валидации (52-36, 2026-12-25)

- Per-Task Verification Map: строк «⬜ pending» нет; красных нет.
- `nyquist_compliant: true`, `wave_0_complete: true`.
- Не проверено вживую и перенесено долгом (на nyquist не влияет — это не автоматические проверки задач): LNK-11 и Linux-часть DST-04 (D-23); UPD-04 (A-23 снят пользователем 2026-12-23).

### Сверка решений D-01…D-25

Все 25 решений цитируются в планах фазы (число планов, где встречается решение): D-01 13, D-02 9, D-03 3, D-04 10, D-05 3, D-06 10, D-07 7, D-08 8, D-09 5, D-10 7, D-11 5, D-12 4, D-13 4, D-14 3, D-15 4, D-16 6, D-17 6, D-18 8, D-19 3, D-20 5, D-21 5, D-22 4, D-23 5, D-24 1, D-25 14. Непокрытых нет.

### Для `/gsd-verify-work 52`

- Протокол рубежа: `.planning/phases/52-uat-windows/52-BOUNDARY-RUN.md`
- Нагрузка (D-24): `.planning/phases/52-uat-windows/52-LOAD-RESULT.md`
- Живая проверка: `.planning/phases/52-uat-windows/52-UAT-RESULTS.md`, чек-лист `52-UAT-CHECKLIST.md`
- Долг: `.planning/phases/52-uat-windows/52-DEBT-DISPOSITION.md`, раздел «Фаза 52: итог долга» в `.planning/v1.5-MILESTONE-AUDIT.md`
- Сборки: `.planning/phases/52-uat-windows/52-BUILDS.md` (Trackly 1.5.0-phase52, черновик без тега; Link 0.0.13, следующий номер ≥ 0.0.14)

## Validation Audit 2026-12-25

| Metric | Count |
|--------|-------|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

Повторный аудит `/gsd-validate-phase 52` (состояние A). Все 18 строк «Requirement → Test Map» сопоставлены с существующими тестами (14 файлов `crates/trackly-app/tests/chatmod_*.rs`, `trackly-infra/tests/im_moderation_*.rs`, расширенные `app_auth`/`app_gates`); колонка «File Exists?» обновлена — до аудита она оставалась в состоянии планирования («❌ Wave 0»). После рубежа `52-BOUNDARY-RUN.md` (passed 4402, failed 0) в код попал один коммит 0cd94b82 — только фронтенд (Link/Trackly «Расследование»), закреплён гейтами `check-chat-moderation` (selftest 78 мутантов) и `check-link-moderation` (selftest 54 мутанта); оба перепрогнаны при аудите — PASS. Ручная проверка — только SC-4 (живая UAT, пройдена 9/9). `nyquist_compliant: true` подтверждён.
