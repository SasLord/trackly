---
phase: 56
slug: request-chat-im
status: approved
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-28
audited: 2026-12-31
---

# Phase 56 — Validation Strategy

> Контракт проверок на время исполнения. Источник: `56-RESEARCH.md` §«Validation Architecture».

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | `cargo test` (suite-бинарники), гейты Node в `ui/scripts/*.mjs` |
| **Config file** | `crates/*/Cargo.toml` `[[test]]`, `docs/TESTING.md` |
| **Quick run command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p <crate> --test <suite> <файл>:: -- --test-threads=1` |
| **Full suite command** | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1`; `pnpm --dir ui svelte-check`; `pnpm --dir ui lint`; `pnpm --dir link-ui lint` |
| **Estimated runtime** | точечный набор — минуты; полный прогон частями (план 36) — около 5 минут после сборки |

## Sampling Rate

- **After every task commit:** файл тестов задачи и затронутый гейт
- **After every plan wave:** `app_chat`, `app_gates`, `infra_tests`, `pnpm --dir ui svelte-check`, `pnpm --dir ui lint`
- **Before `/gsd-verify-work`:** полный прогон зелёный
- **Одновременно — один `cargo test`**, без запуска в фоне исполнителем

## Per-Requirement Verification Map

«30/2» - план 56-30, задача 2. Колонка «Есть?» — состояние на момент планирования.

| План/задача | Req | Поведение | Тип | Команда (сокращённо) | Есть? | Status |
|---|-----|-----------|-----|----------------------|-------|--------|
| 01/1-2 | RCH-06 | команды `chatmod_*` принимают плоские аргументы | gate | `--test app_gates -- tauri_flat_args_gate::` | новый | ✅ green |
| 02/1 | RCH-03 | V080, `user_version`, повторный запуск | integration | `--test infra_tests -- request_chat_migration:: migration_idempotency::` | новый | ✅ green |
| 02/2, 09/1 | RCH-05 | курсор событий, таблица «другой стороны» | integration | `--test infra_tests -- request_chat_repo::` | новый | ✅ green |
| 03/1-3, 04/1-2 | RCH-03 | перенос, инварианты, откат при порче, `chat_*` без изменений, 20k; разделённое сообщение - одно непрочитанное (D-32) | integration | `--test infra_tests -- request_chat_backfill:: request_chat_backfill_verify::` | новый | ✅ green |
| 30/2 | RCH-03 | сбой переноса: приложение работает, `not_migrated`, следующий запуск переносит | integration | `--test app_chat -- request_chat_migration_state::` | новый | ✅ green |
| 31/2 | RCH-03 | в `chat_*` пишут только два места (D-31, D-33) | gate | `--test app_gates -- legacy_chat_write_gate::` | новый | ✅ green |
| 05/2, 10/2 | RCH-01 | отправка, ответ, реакция, правка, удаление, @ | integration | `--test app_chat -- request_chat_ops::` | новый | ✅ green |
| 08/2, 38/1 | RCH-01 | открытие, события, непрочитанное, люди, `not_migrated` | integration | `--test app_chat -- request_chat_open::` | новый | ✅ green |
| 12/2 | RCH-01 | операции от системного «Администратора» | integration | `--test app_chat -- request_chat_desktop::` | новый | ✅ green |
| 38/1, 12/1, 16/1, 39/1, 30/1 | RCH-01 | каждая команда имеет маршрут | gate | `--test app_gates -- http_route_parity::` | есть, изменить | ✅ green |
| 10/2 | RCH-04 | перенесённое правит только автор; NULL-автора никто | integration | `--test app_chat -- request_chat_ops::migrated_` | новый | ✅ green |
| 21/1 | RCH-05 | ✓✓ и право закрепа для вида request | node gate | `node ui/scripts/check-chat-kinds.mjs --selftest`; `node ui/scripts/check-chat-pin.mjs --selftest`; `node ui/scripts/check-chat-feed.mjs --selftest` | есть, расширить | ✅ green |
| 38/2, 16/1, 39/2 | RCH-01, RCH-06, RCH-12 | матрица ролей; Link операций заявок не видит | integration | `--test app_auth -- role_endpoint_matrix::request_chat role_endpoint_matrix::chatmod`; `-p link-app --test api_proxy`; `-p link-app --lib api_proxy::` | есть, расширить | ✅ green |
| 05/1, 17/1 | RCH-06 | вид request: не в списке бесед, открывается по id, есть в «Удалённых» | integration | `--test infra_tests -- im_access::` | есть, изменить | ✅ green |
| 02-18, 38, 39 (последняя задача) | все | реестры писателей, публикаций, проверок доступа и маршрутов | gate | `--test app_gates -- im_changed_gate:: entities_changed_gate:: im_caller_active_gate:: im_disable_paths_gate:: im_access_gate:: suite_wiring:: tx_atomicity_gate:: attachments_changed_gate:: chat_audit_signal_inventory:: request_access_signal_gate::` | есть, расширить | ✅ green |
| 09/2 | RCH-05 | участвующие, «время неизвестно», системный | integration | `--test app_chat -- request_chat_reads::` | новый | ✅ green |
| 17/2, 39/2 | RCH-06 | список, открытие, удалённая заявка, журнал, Link без списка | integration | `--test app_server -- chatmod_requests::` | новый | ✅ green |
| 18/2 | RCH-06 | после стирания текста нет ни в одной таблице (D-31) | integration | `--test app_server -- chatmod_requests_purge::` | новый | ✅ green |
| 33/1-2, 34/2 | RCH-06 | экраны расследования, удалённых и журнала | node gate | `node ui/scripts/check-chat-moderation.mjs --selftest`; `node link-ui/scripts/check-link-moderation.mjs --selftest` | есть, расширить | ✅ green |
| 20/3 | RCH-08 | выбор события, `custom:complete`, цвета и уровни, полнота кодов | node gate | `node ui/scripts/check-request-statebar.mjs --selftest` | новый | ✅ green |
| 13/3 | RCH-09 | видео в черновик, Range 206 на двух транспортах | integration | `--test app_chat -- request_chat_media::` | новый | ✅ green |
| 13/2 | RCH-01 | файл сообщения и «Вложения» (D-18, D-19); после удаления сообщения второй файл остаётся | integration | `--test app_chat -- request_chat_files::` | новый | ✅ green |
| 05/2 | RCH-10 | закреп: Manager да, сотрудник 403, закрытая 403 | integration | `--test app_chat -- request_chat_ops::pin_` | новый | ✅ green |
| 05/2 | RCH-11 | из заявки можно, в заявку нельзя | integration | `--test app_server -- im_forward::` | есть, расширить | ✅ green |
| 16/2 | RCH-12 | только доступные, без удалённых и `ad_register`; `im_search` прежний | integration | `--test app_server -- request_chat_search:: im_search::` | новый | ✅ green |
| 32/2 | RCH-12 | секция «Заявки», независимость, нет в Link | node gate | `node ui/scripts/check-request-search.mjs --selftest` | новый | ✅ green |
| 10/1 | RCH-13 | черновик по заявке, нет в `im_draft_list` | integration | `--test app_chat -- request_chat_drafts::` | новый | ✅ green |
| 14/2 | RCH-13 | черновики стёрты всеми путями закрытия; гейт записи статуса | integration, gate | `--test app_chat -- request_chat_lifecycle::`; `--test app_gates -- request_status_write_gate::` | новый | ✅ green |
| 25/2 | RCH-13 | переход А, Б, А; черновик с другого ПК | node gate | `node ui/scripts/check-chat-drafts.mjs --selftest` | есть, расширить | ✅ green |
| 07/3 | все | видимость по ролям; `ImHub` по заявке молчит | integration, gate | `--test app_chat -- request_chat_ws::`; `--test app_gates -- im_changed_gate::` | новый | ✅ green |
| 15/1-2 | RCH-01, RCH-03 | объединение, в том числе до переноса (D-33); ревизии длинного источника целы | integration | `--test infra_tests -- request_chat_merge::`; `--test app_repairs -- repair_chat_merge::` | есть, переписать | ✅ green |
| 21/2, 40/2 | RCH-01 | список «Чат» не загрязняется | node gate | `node ui/scripts/check-chat-open-context.mjs --selftest` | новый | ✅ green |
| 22/1 | RCH-08 | слияние событий с окном ленты | node gate | `node ui/scripts/check-thread-events.mjs --selftest` | новый | ✅ green |
| 22/2, 28/2 | RCH-05 | прочтение по видимости, счётчик убывает | node gate | `node ui/scripts/check-chat-read-policy.mjs --selftest`; `node ui/scripts/check-unread-store-behavior.mjs --selftest` | есть, расширить | ✅ green |
| 23/1 | RCH-01 | список @: группы, предел, нет «@все» | node gate | `node ui/scripts/check-chat-mention-people.mjs --selftest` | новый | ✅ green |
| 24/1-2 | RCH-04, RCH-05, RCH-11 | меню, «Информация», цели пересылки | node gate | `node ui/scripts/check-chat-menu.mjs --selftest`; `node ui/scripts/check-chat-info.mjs --selftest`; `node ui/scripts/check-chat-forward.mjs --selftest` | есть, расширить | ✅ green |
| 25/1 | RCH-01 | порядок открытия и закрытия ветки | node gate | `node ui/scripts/check-thread-session.mjs --selftest` | новый | ✅ green |
| 26/1 | RCH-01 | `WsEvent` -> кадр чата | node gate | `node ui/scripts/check-request-chat-frames.mjs --selftest` | новый | ✅ green |
| 27/2 | RCH-01 | поводы, тексты и снятие уведомлений | node gate | `node ui/scripts/check-request-notify.mjs --selftest` | новый | ✅ green |
| ревью BE-WR-01, quick r56, e56, prg | RCH-06, RCH-01 | «Удалить навсегда» и правка у заявок, объединённых до переноса; имя файла стирается из «Истории», у живого файла другой части остаётся; запись о стирании в «Истории» не видна | integration | `--test app_server -- chatmod_requests_purge::`; `--test app_chat -- request_chat_files::`; `--test infra_tests -- request_chat_repo::` | расширен | ✅ green |
| ревью BE-WR-02 | RCH-01, RCH-13 | файл, догрузившийся после закрытия заявки, не остаётся; такой же файл в другом месте цел | integration | `--test app_attachments -- attachments_draft::` | расширен | ✅ green |
| ревью BE-WR-03 | RCH-01 | правка с упоминанием потерявшего доступ | integration | `--test app_chat -- request_chat_ops::edit_keeps_mention` | новый | ✅ green |
| ревью BE-IN-01, BE-IN-02 | RCH-01 | повтор отправки после объединения; «История» перенесённых файлов | integration | `--test app_repairs -- repair_chat_merge::` | расширен | ✅ green |
| ревью FE-WR-01, FE-WR-02, FE-IN-01..03 | RCH-01, RCH-13 | правка при объединении, неотправленное в закрытой заявке, реакции, список черновиков, «колокольчик» | node gate | `node ui/scripts/<гейт>.mjs --selftest`: `check-request-chat-frames`, `check-chat-pending`, `check-request-notify`, `check-thread-session`, `check-unread-store-behavior` | расширен | ✅ green |
| quick r56 | RCH-01 | «принята в работу» только при смене статуса | integration, node gate | `--test app_repairs -- repair_ws_signals:: repair_merge::`; `node ui/scripts/check-employee-status-toast.mjs --selftest` | новый | ✅ green |
| quick r56 | RCH-12 | «Показать ещё» не повторяет запрос | node gate | `node ui/scripts/check-chat-search.mjs --selftest`; `node ui/scripts/check-request-search.mjs --selftest` | расширен | ✅ green |
| quick r56, e56 | RCH-01, RCH-06 | высота «Мои заявки»; строки «Истории» о файлах; нет «Восстановить» у убранного правкой | node gate | `node ui/scripts/<гейт>.mjs --selftest`: `check-my-requests-compact`, `check-attachment-history`, `check-attachment-tile` | новый | ✅ green |
| quick lnk | RCH-01 | ссылки из чата открываются в Link и Trackly | contract, gate | `-p link-app --test commands_contract`; `--test app_gates -- tauri_shell_scope::`; `node ui/scripts/check-chat-linkify-editor.mjs`; `node link-ui/scripts/check-link-state.mjs --selftest` | расширен | ✅ green |
| U-1 (56-SECURITY) | RCH-08 | каждый код события сервера подписан и в «Истории» заявки | node gate | `node ui/scripts/check-history-labels.mjs --selftest`; `node ui/scripts/check-request-statebar.mjs --selftest` [C2] | расширен | ✅ green |

Фильтр `cargo test`, под который не попал ни один тест, завершается с кодом 0: строка считается зелёной, только если в выводе есть `test <фильтр>… ok`.

Прогон 2026-12-30 на коммите `9cd7a147` (план 36): каждая команда карты запущена, под каждый фильтр попал хотя бы один прошедший тест, упавших нет. Тест на 20 тысяч сообщений (`request_chat_backfill_verify::load_20k`) помечен `#[ignore]` и запущен отдельно в `--release`: перенос со сверкой 1,99 с. Гейты Node зелёные под Node 24.21 и 20.11. Команда прокси Link исправлена: прежний фильтр по имени `api_proxy` не запускал набор `tests/api_proxy.rs`.

## Wave 0 Requirements

- [x] (план 03) `trackly-infra/tests/request_chat_backfill.rs` + построитель старой базы через `migrations::run_up_to(conn, 79)` (Pitfall 4); строка в `suites/infra.rs`
- [x] (план 05) `trackly-app/tests/request_chat_support/` на основе `im_support`, `chat_support`
- [x] (каждый план с новым тестом) новые файлы в `suites/chat.rs`, `suites/server.rs` (иначе красный `suite_wiring`)
- [x] (план 35) расширение `stand_chat_access.rs` (или новый `#[ignore]`-стенд) для проверки в браузере

## Manual-Only Verifications

Сначала исполнитель проходит путь браузера на стенде (план 35), затем пользователь - Windows и десктоп (план 37).

| Behavior | Requirement | Why Manual | Test Instructions | Пункт 56-HUMAN-UAT | Status |
|----------|-------------|------------|-------------------|--------------------|--------|
| Раскладка полосы состояния и закрепа на малой высоте | RCH-08, RCH-10 | рендер движка webview | открыть чат заявки в низком окне в браузере и десктопе | 7 | одобрено пользователем 2026-12-30 |
| Остров `.lk-root` в карточке заявки, темы и направления | RCH-01 | рендер | сменить тему и оформление, сверить с 56-UI-SPEC | 8 | одобрено пользователем 2026-12-30 |
| Прокрутка к событию по щелчку на полосе | RCH-08 | рендер | щёлкнуть по полосе в длинной ленте | 6 | одобрено пользователем 2026-12-30 |
| Видео в десктопе у предела размера | RCH-09 | WebView2 на Windows | отправить и проиграть файл у предела | 15 | одобрено пользователем 2026-12-30 |
| Обновление непустой базы | RCH-03 | рабочая база есть только у пользователя | поставить Windows-сборку на копию базы, сверить переписку | 1-3 | одобрено пользователем 2026-12-30 |
| Один черновик на двух компьютерах | RCH-13 | два клиента | написать на одном, открыть на другом | 18 | одобрено пользователем 2026-12-30 |

## Validation Sign-Off

- [x] У каждой задачи есть `<automated>` или зависимость от Wave 0
- [x] Нет трёх задач подряд без автоматической проверки
- [x] Wave 0 закрывает все отсутствующие файлы
- [x] Нет watch-режимов
- [x] `nyquist_compliant: true` выставлен после исполнения

**Approval:** автоматическая часть зелёная, повторно проверена 2026-12-31; ручные строки одобрены пользователем 2026-12-30 общим ответом по `56-HUMAN-UAT.md`

## Validation Audit 2026-12-31

| Metric | Count |
|--------|-------|
| Gaps found | 3 |
| Resolved | 3 |
| Escalated | 0 |

Карта была снята на `9cd7a147`, до исправлений ревью и доработок. Проверен `a7632cfd`, строки о них добавлены.

**Прогон на `a7632cfd`:** infra_tests 606, app_chat 137, app_gates 437, app_server 782, app_auth 176, app_repairs 151, app_attachments 220, link-app целиком - упавших нет. `load_20k` в `--release`: 1 прошёл, 2,22 с на весь тест. `ui` lint 300 шагов из 300, `svelte-check` 0 ошибок, `link-ui` lint зелёный (Node 24.21). Остальные наборы workspace не запускались.

**Мутации серверного кода, изменённого после карты:** 23 одиночных и одна парная. Пойманы 15, прошли 8 одиночных и парная.

| Пробел | Чем закрыт |
|--------|------------|
| Отказ в загрузке мог бы стереть с диска такой же файл, приложенный в другом месте | `attachments_draft::refused_upload_keeps_the_same_file_attached_elsewhere` |
| Стирание части разделённого сообщения могло бы стереть имя живого файла другой части (парная мутация двух защит) | `chatmod_requests_purge::purge_of_one_part_keeps_the_names_of_the_other`, добавлен живой файл |
| Новый код события сервера мог остаться без подписи в «Истории» (так возникла U-1) | `check-request-statebar` [C2], 2 мутанта |

Код программы не менялся: ошибок в нём эти тесты не нашли. Обе мутации с новыми тестами красные.

Семь прошедших одиночных мутаций тестов не получили: по чтению кода поведение они не меняют, то же условие проверяется ещё раз. Это две защиты имени файла по отдельности (`any_in_message_on`, `NOT EXISTS`), автор сохранённых упоминаний и `absent.push` при правке (`im_service.rs`), `!f.purged` и `manage_deleted` в `request_files_view_on`, `keep_referenced_files_on` при объединении.

**Не проверено автоматически:** скорость счётчиков непрочитанного на большой базе (BE-IN-03), порог не задан.
