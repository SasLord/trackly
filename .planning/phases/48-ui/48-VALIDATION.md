---
phase: 48
slug: ui
status: complete
nyquist_compliant: true
wave_0_complete: true
created: 2026-12-08
audited: 2026-12-09
---

# Phase 48 — Validation Strategy

## Test Infrastructure

| Property | Value |
|----------|-------|
| Rust | `cargo test`, агрегаторы `app_server`, `app_gates`, `app_auth`, `infra_tests`; `link-app` — обычные `tests/*.rs` |
| JS | нет vitest/jsdom; поведенческие гейты `ui/scripts/check-*.mjs` на `_rune-harness.mjs` (+ `--selftest` мутанты) |
| Config | `ui/package.json` `lint` (цепочка `&&`), `link-ui/package.json` `lint`, `.github/workflows/ci-fast.yml` |
| Quick run | `cargo test -p trackly-app --test app_server im_` ; `node ui/scripts/check-<имя>.mjs` |
| Full suite | `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --no-fail-fast -- --test-threads=1` (раз на границе волны, в фоне); `pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir ui build && pnpm --dir link-ui build` |

## Sampling Rate

- **Per task commit:** точечный `node …check-*.mjs` для затронутого гейта и один скоупленный `cargo test … <фильтр>` (не параллельно).
- **Per wave merge:** `pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check`; `cargo test -p trackly-app --test app_gates`; для рун-гейтов — прогон под Node 20 (`PATH=~/.nvm/versions/node/v20.11.0/bin:$PATH`).
- **Phase gate:** сплошной `ci-full` (fmt + clippy + `cargo test --workspace -- --test-threads=1`) один раз, в фоне, вывод в файл вне репо; затем `/gsd-verify-work`.
- **Max feedback latency:** 180 с (точечные гейты); сплошной прогон — только граница фазы.

## Per-Requirement Verification Map

| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| CHT-07 | `unreadCount`, `authorFullName`, `peerLastReadSeq` в `im_list`/`im_sync` | integration | `cargo test -p trackly-app --test app_server im_unread` | ✅ |
| CHT-07 | превью/время/«Черновик:» (чистые функции) | JS behaviour | `node ui/scripts/check-chat-preview.mjs --selftest && node ui/scripts/check-chat-preview.mjs` | ✅ |
| CHT-07 | поиск беседы/людей, диалог «Написать», фильтр существующих диалогов | JS behaviour | `node ui/scripts/check-chat-search.mjs` | ✅ |
| CHT-08 | `im_history` before/after/around, окно видимости, вышедший | integration | `cargo test -p trackly-app --test app_server im_history` и `cargo test -p trackly-infra --test infra_tests im_history` | ✅ |
| CHT-08 | группировка (5 мин, автор, система, день), разделители, дельта при `hasNewer` | JS behaviour | `node ui/scripts/check-chat-feed.mjs` | ✅ |
| CHT-08 | `im_mark_read` монотонность, no-op для вышедшего, сигнал | integration | `cargo test -p trackly-app --test app_server im_read` | ✅ |
| D-05/D-06 | решение «прочитано» (видимость × фокус × задержка), позиция разделителя | JS behaviour | `node ui/scripts/check-chat-read-policy.mjs` | ✅ |
| CHT-09 | отправка: окно ~63 с, replay, неповторяемые коды, сверка по `clientMsgId` | JS behaviour (+ существующий `check-send-retry`) | `node ui/scripts/check-chat-send.mjs && node ui/scripts/check-send-retry.mjs` | ✅ |
| D-12 | возврат неотправленного в черновик после «перезагрузки» без дубля | JS behaviour | `node ui/scripts/check-chat-pending.mjs` | ✅ |
| CHT-10 | `im_draft_put/list`, стирание при `im_send`, права, сигнал | integration | `cargo test -p trackly-app --test app_server im_drafts` | ✅ |
| CHT-10 | локальная копия → сервер при реконнекте, очистка при смене пользователя | JS behaviour | `node ui/scripts/check-chat-drafts.mjs` | ✅ |
| D-14 | `im_hide`: только вышедшему, скрытая не в im_list/im_sync, rejoin сбрасывает, сигнал scope=list | integration | `cargo test -p trackly-app --test app_server im_hide` | ✅ |
| D-08/D-10 | `link_prefs_get/set`: умолчания, белый список, только своя строка | integration | `cargo test -p trackly-app --test app_server link_prefs` | ✅ |
| CHT-11 | маршруты `/chat` в обоих наборах, скрытие в Tauri, вкладка сотрудника | structural | `node ui/scripts/check-employee-routes.mjs && node ui/scripts/check-employee-tabs.mjs && node ui/scripts/check-sidebar-active.mjs && node ui/scripts/check-chat-section.mjs` | ✅ |
| CHT-11 | команды сотрудника ↔ фикстура | integration | `cargo test -p trackly-app --test app_auth role_endpoint_matrix::employee_allowed_fixture_sound` и `node ui/scripts/check-employee-api.mjs` | ✅ (правка) |
| Изоляция | токены только на `.lk-root`, нет `--tr-*` в острове; `islandAttrs` | structural + behaviour | `node ui/scripts/check-lk-island.mjs --selftest && node ui/scripts/check-lk-island.mjs` | ✅ |
| ДС Link | паритет `tokens.scss` ↔ прототип (имена и значения, 3×2) | structural | `node ui/scripts/check-lk-tokens.mjs --dir=.planning/phases/46-link-design-gate/prototype` | ✅ |
| Реестры | сигнал, роутинг, активность вызывающего | gates | `cargo test -p trackly-app --test app_gates im_` ; `… --test app_gates http_route_parity` ; `… suite_wiring` | ✅ (правка) |
| Миграция | V065 схема и `user_version` | infra | `cargo test -p trackly-infra --test infra_tests im_migration` | ✅ (правка) |
| WS | `im_state_changed` адресаты | integration | `cargo test -p trackly-app --test app_server im_ws_fanout` | ✅ (правка) |
| GWR-01 | ADR 0003 §7 описывает догрузку независимо от `rev` | doc review | `grep -n "независимо от" docs/adr/0003-chat-model-fts-delivery.md` | ✅ |
| LNK-13 | `link_info.computer`, трей «О программе», нет `StatusLine` | Rust + structural | `cargo test -p link-app` и `pnpm --dir link-ui lint` | ✅ (правка) |
| LNK-13 (облик) | служебные экраны и «О программе» на `--lk-*` | structural + manual | `node link-ui/scripts/check-link-layout.mjs` (+ UAT на Windows) | ✅ (правка) |
| Переименование | прототип/APPROVAL/спека | structural | `node scripts/check-prototype.mjs --selftest && node scripts/check-prototype.mjs --final --dir=.planning/phases/46-link-design-gate/prototype && node scripts/check-prototype.mjs --approval .planning/phases/46-link-design-gate/46-APPROVAL.md` | ✅ (правка) |
| Приватность | нет реквизитов/ФИО в новых файлах | gate | `node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ |

## Per-Task Verification Map

Заполнено планировщиком 2026-12-08: 33 плана, 33 волны (ревизия 1: План 24 разделён на 24–26; im_hide и V065.hidden_at_utc — планы 02, 03, 08) (parallelization=false, цепочка depends_on; номер плана = номер волны). Threat Ref — первая-третья запись реестра угроз плана (T-48-NN-0K). Живая проверка человеком — только План 33 Task 2.

| Task ID | План | Волна | Требования | Threat Ref | Тип | Команда проверки | Статус |
|---------|------|-------|------------|------------|-----|------------------|--------|
| 01-01 | 01 | 1 | CHT-07, CHT-09 | T-48-01-01 | auto | `grep -c "независимо от" docs/adr/0003-chat-model-fts-delivery.md && ! grep -n "rev <= cursor" docs/adr/0003-chat-model-fts-delivery.md && grep -c "im_state_changed" docs/adr/0003-chat-model-fts-delivery.md` | ✅ green |
| 01-02 | 01 | 1 | CHT-07, CHT-09 | T-48-01-02 | auto | `cargo test -p trackly-core room_title && cargo test -p trackly-app --test app_server im_text_hygiene` | ✅ green |
| 02-01 | 02 | 2 | CHT-10, CHT-08 | T-48-02-01 | auto | `cargo test -p trackly-infra --test infra_tests im_migration` | ✅ green |
| 02-02 | 02 | 2 | CHT-10, CHT-08 | T-48-02-02 | auto | `cargo test -p trackly-infra --test infra_tests im_client_state && cargo test -p trackly-app --test app_gates im_changed_gate` | ✅ green |
| 03-01 | 03 | 3 | CHT-07, CHT-08 | T-48-03-01 | auto | `cargo test -p trackly-app --test app_server im_unread` | ✅ green |
| 03-02 | 03 | 3 | CHT-07, CHT-08 | T-48-03-02 | auto | `cargo test -p trackly-app --test app_server im_unread && cargo test -p trackly-app --test app_server im_sync` | ✅ green |
| 04-01 | 04 | 4 | CHT-07, CHT-08 | T-48-04-01 | auto | `cargo test -p trackly-app --test app_server im_read` | ✅ green |
| 04-02 | 04 | 4 | CHT-07, CHT-08 | T-48-04-02 | auto | `cargo test -p trackly-app --test app_server im_ws_fanout && cargo test -p trackly-app --test app_gates im_ && cargo test -p trackly-app --test app_gates http_route_parity && cargo test -p trackly-app --test app_auth role_endpoint_matrix` | ✅ green |
| 05-01 | 05 | 5 | CHT-08 | T-48-05-01 | auto | `cargo test -p trackly-infra --test infra_tests im_history` | ✅ green |
| 05-02 | 05 | 5 | CHT-08 | T-48-05-02 | auto | `cargo test -p trackly-app --test app_server im_history && cargo test -p trackly-app --test app_gates im_caller_active && cargo test -p trackly-app --test app_gates http_route_parity` | ✅ green |
| 06-01 | 06 | 6 | CHT-08 | T-48-06-01 | auto | `cargo test -p trackly-infra --test infra_tests im_history && cargo test -p trackly-infra --test infra_tests left_view` | ✅ green |
| 06-02 | 06 | 6 | CHT-08 | T-48-06-02 | auto | `cargo test -p trackly-app --test app_server im_history && cargo test -p trackly-app --test app_server im_read_only` | ✅ green |
| 07-01 | 07 | 7 | CHT-10 | T-48-07-01 | auto | `cargo test -p trackly-app --test app_server im_drafts && cargo test -p trackly-app --test app_server im_idempotent_send` | ✅ green |
| 07-02 | 07 | 7 | CHT-10 | T-48-07-02 | auto | `cargo test -p trackly-app --test app_gates im_ && cargo test -p trackly-app --test app_gates http_route_parity && cargo test -p trackly-app --test app_server im_ws_fanout` | ✅ green |
| 08-01 | 08 | 8 | CHT-07, LNK-13 | T-48-08-01 | auto | `cargo test -p trackly-app --test app_server link_prefs` | ✅ green |
| 08-02 | 08 | 8 | CHT-07, LNK-13 | T-48-08-02 | auto | `cargo test -p trackly-app --test app_gates im_ && cargo test -p trackly-app --test app_gates http_route_parity && cargo test -p trackly-app --test app_server im_ws_fanout && cargo test -p trackly-app --test app_auth role_endpoint_matrix` | ✅ green |
| 08-03 | 08 | 8 | CHT-07, LNK-13 | T-48-08-03 | auto | `cargo test -p trackly-app --test app_server im_hide && cargo test -p trackly-app --test app_gates im_ && cargo test -p trackly-app --test app_gates http_route_parity && cargo test -p trackly-app --test app_server im_ws_fanout` | ✅ green |
| 09-01 | 09 | 9 | CHT-07 | T-48-09-01 | auto | `! grep -rn "Создател" .planning/phases/46-link-design-gate/46-UI-SPEC.md .planning/phases/46-link-design-gate/prototype/index.html .planning/phases/46-link-design-gate/prototype/README.md scripts/check-prototype.mjs` | ✅ green |
| 09-02 | 09 | 9 | CHT-07 | T-48-09-02 | auto | `node scripts/check-prototype.mjs --selftest && node scripts/check-prototype.mjs --final --dir=.planning/phases/46-link-design-gate/prototype && node scripts/check-prototype.mjs --contrast --final --dir=.planning/phases/46-link-design-gate/prototype && node scripts/check-prototype.mjs --approval .planning/phases/46-link-design-gate/46-APPROVAL.md && node scripts/check-prototype.mjs --privacy --dir=.planning/phases/46-link-design-gate/prototype && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ green |
| 10-01 | 10 | 10 | LNK-13, CHT-07 | T-48-10-01 | auto | `node scripts/gen-lk-tokens.mjs && git diff --exit-code packages/link-design/src/styles/tokens.scss; test -f packages/link-design/package.json && pnpm --dir ui exec prettier --check ../packages/link-design` | ✅ green |
| 10-02 | 10 | 10 | LNK-13, CHT-07 | T-48-10-02 | auto | `node ui/scripts/check-lk-tokens.mjs --selftest && node ui/scripts/check-lk-tokens.mjs --dir=.planning/phases/46-link-design-gate/prototype && node ui/scripts/check-lint-selftest-wiring.mjs && pnpm --dir ui lint` | ✅ green |
| 11-01 | 11 | 11 | CHT-07, CHT-11, LNK-13 | T-48-11-01 | auto | `node ui/scripts/check-lk-island.mjs --selftest && node ui/scripts/check-lk-island.mjs` | ✅ green |
| 11-02 | 11 | 11 | CHT-07, CHT-11, LNK-13 | T-48-11-02 | auto | `node ui/scripts/check-workspace-boundaries.mjs --selftest && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir ui build && pnpm --dir link-ui build` | ✅ green |
| 12-01 | 12 | 12 | CHT-07, LNK-13 | T-48-12-01 | auto | `node ui/scripts/check-lk-avatar.mjs --selftest && node ui/scripts/check-lk-avatar.mjs && node ui/scripts/check-lk-island.mjs` | ✅ green |
| 12-02 | 12 | 12 | CHT-07, LNK-13 | T-48-12-02 | auto | `node ui/scripts/check-tokens.mjs && node ui/scripts/check-focus-outline.mjs && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui svelte-check` | ✅ green |
| 13-01 | 13 | 13 | CHT-07 | T-48-13-01 | auto | `node ui/scripts/check-chat-preview.mjs --selftest && node ui/scripts/check-chat-preview.mjs && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 13-02 | 13 | 13 | CHT-07 | T-48-13-02 | auto | `node ui/scripts/check-chat-search.mjs --selftest && node ui/scripts/check-chat-search.mjs && pnpm --dir ui lint` | ✅ green |
| 14-01 | 14 | 14 | CHT-08 | T-48-14-01 | auto | `node ui/scripts/check-chat-feed.mjs --selftest && node ui/scripts/check-chat-feed.mjs` | ✅ green |
| 14-02 | 14 | 14 | CHT-08 | T-48-14-02 | auto | `node ui/scripts/check-chat-read-policy.mjs --selftest && node ui/scripts/check-chat-read-policy.mjs && pnpm --dir ui lint` | ✅ green |
| 15-01 | 15 | 15 | CHT-07, CHT-08 | T-48-15-01 | auto | `node ui/scripts/check-ws-resync-registry.mjs --selftest && node ui/scripts/check-ws-resync-registry.mjs && node ui/scripts/check-user-scoped-reset.mjs` | ✅ green |
| 15-02 | 15 | 15 | CHT-07, CHT-08 | T-48-15-02 | auto | `node ui/scripts/check-chat-realtime.mjs --selftest && node ui/scripts/check-chat-realtime.mjs && node ui/scripts/check-user-scoped-reset.mjs && node ui/scripts/check-ws-resync-registry.mjs` | ✅ green |
| 16-01 | 16 | 16 | CHT-08 | T-48-16-01 | auto | `node ui/scripts/check-chat-messages.mjs --selftest && node ui/scripts/check-chat-messages.mjs` | ✅ green |
| 16-02 | 16 | 16 | CHT-08 | T-48-16-02 | auto | `node ui/scripts/check-chat-messages.mjs --selftest && node ui/scripts/check-chat-messages.mjs && node ui/scripts/check-user-scoped-reset.mjs && node ui/scripts/check-ws-resync-registry.mjs && pnpm --dir ui svelte-check` | ✅ green |
| 17-01 | 17 | 17 | CHT-07, CHT-08 | T-48-17-01 | auto | `node ui/scripts/check-chat-read-tracker.mjs --selftest && node ui/scripts/check-chat-read-tracker.mjs && node ui/scripts/check-user-scoped-reset.mjs` | ✅ green |
| 17-02 | 17 | 17 | CHT-07, CHT-08 | T-48-17-02 | auto | `node ui/scripts/check-chat-read-tracker.mjs && pnpm --dir ui svelte-check && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint` | ✅ green |
| 18-01 | 18 | 18 | CHT-10, CHT-07 | T-48-18-01 | auto | `node ui/scripts/check-chat-drafts.mjs --selftest && node ui/scripts/check-chat-drafts.mjs && node ui/scripts/check-user-scoped-reset.mjs` | ✅ green |
| 18-02 | 18 | 18 | CHT-10, CHT-07 | T-48-18-02 | auto | `node ui/scripts/check-chat-realtime.mjs --selftest && node ui/scripts/check-chat-realtime.mjs && node ui/scripts/check-chat-drafts.mjs && node ui/scripts/check-ws-resync-registry.mjs` | ✅ green |
| 19-01 | 19 | 19 | CHT-09, CHT-10 | T-48-19-01 | auto | `node ui/scripts/check-chat-send.mjs --selftest && node ui/scripts/check-chat-send.mjs && node ui/scripts/check-send-retry.mjs --selftest && node ui/scripts/check-send-retry.mjs && node ui/scripts/check-user-scoped-reset.mjs` | ✅ green |
| 19-02 | 19 | 19 | CHT-09, CHT-10 | T-48-19-02 | auto | `node ui/scripts/check-chat-pending.mjs --selftest && node ui/scripts/check-chat-pending.mjs && node ui/scripts/check-chat-send.mjs && node ui/scripts/check-chat-drafts.mjs && pnpm --dir ui lint` | ✅ green |
| 20-01 | 20 | 20 | CHT-07 | T-48-20-01 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-tokens.mjs && node ui/scripts/check-focus-outline.mjs && node ui/scripts/check-workspace-boundaries.mjs` | ✅ green |
| 20-02 | 20 | 20 | CHT-07 | T-48-20-02 | auto | `node ui/scripts/check-chat-search.mjs --selftest && node ui/scripts/check-chat-search.mjs && pnpm --dir ui svelte-check && pnpm --dir ui lint` | ✅ green |
| 21-01 | 21 | 21 | CHT-07 | T-48-21-01 | auto | `node ui/scripts/check-chat-search.mjs --selftest && node ui/scripts/check-chat-search.mjs` | ✅ green |
| 21-02 | 21 | 21 | CHT-07 | T-48-21-02 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint` | ✅ green |
| 22-01 | 22 | 22 | CHT-08, CHT-09 | T-48-22-01 | auto | `node ui/scripts/check-chat-feed.mjs --selftest && node ui/scripts/check-chat-feed.mjs && pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-focus-outline.mjs` | ✅ green |
| 22-02 | 22 | 22 | CHT-08, CHT-09 | T-48-22-02 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-tokens.mjs && pnpm --dir ui lint` | ✅ green |
| 23-01 | 23 | 23 | CHT-07, CHT-08, CHT-09, CHT-10 | T-48-23-01 | auto | `node ui/scripts/check-chat-send.mjs --selftest && node ui/scripts/check-chat-send.mjs && pnpm --dir ui svelte-check && node ui/scripts/check-focus-outline.mjs` | ✅ green |
| 23-02 | 23 | 23 | CHT-07, CHT-08, CHT-09, CHT-10 | T-48-23-02 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint` | ✅ green |
| 24-01 | 24 | 24 | CHT-11, CHT-07, CHT-10 | T-48-24-01 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-page-body.mjs && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-workspace-boundaries.mjs && pnpm --dir ui lint && pnpm --dir ui build` | ✅ green |
| 24-02 | 24 | 24 | CHT-11, CHT-07, CHT-10 | T-48-24-02 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-chat-realtime.mjs && node ui/scripts/check-chat-pending.mjs` | ✅ green |
| 25-01 | 25 | 25 | CHT-11 | T-48-25-01 | auto | `pnpm --dir ui svelte-check && pnpm --dir ui build` | ✅ green |
| 25-02 | 25 | 25 | CHT-11 | T-48-25-02 | auto | `node ui/scripts/check-employee-routes.mjs --selftest && node ui/scripts/check-employee-routes.mjs && node ui/scripts/check-sidebar-active.mjs && node ui/scripts/check-groups-section.mjs && pnpm --dir ui lint` | ✅ green |
| 26-01 | 26 | 26 | CHT-11, CHT-07, CHT-08, CHT-09, CHT-10 | T-48-26-01 | auto | `node ui/scripts/check-employee-tabs.mjs --selftest && node ui/scripts/check-employee-tabs.mjs && pnpm --dir ui svelte-check` | ✅ green |
| 26-02 | 26 | 26 | CHT-11, CHT-07, CHT-08, CHT-09, CHT-10 | T-48-26-02 | auto | `cargo test -p trackly-app --test app_auth role_endpoint_matrix && node ui/scripts/check-employee-api.mjs` | ✅ green |
| 26-03 | 26 | 26 | CHT-11, CHT-07, CHT-08, CHT-09, CHT-10 | T-48-26-03 | auto | `node ui/scripts/check-chat-section.mjs --selftest && node ui/scripts/check-chat-section.mjs && pnpm --dir ui lint && pnpm --dir ui svelte-check` | ✅ green |
| 27-01 | 27 | 27 | LNK-13 | T-48-27-01 | auto | `cargo test -p link-app build_link_info && cargo test -p link-app --test commands_contract` | ✅ green |
| 27-02 | 27 | 27 | LNK-13 | T-48-27-02 | auto | `cargo test -p link-app tray && cargo test -p link-app --test commands_contract && cargo clippy -p link-app --all-targets -- -D warnings` | ✅ green |
| 28-01 | 28 | 28 | LNK-13 | T-48-28-01 | auto | `pnpm --dir link-ui svelte-check && pnpm --dir link-ui build && ! grep -rn "var(--tr-\\|@trackly/kit/components" link-ui/src` | ✅ green |
| 28-02 | 28 | 28 | LNK-13 | T-48-28-02 | auto | `node link-ui/scripts/check-link-layout.mjs --selftest && node link-ui/scripts/check-link-layout.mjs && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && node scripts/check-link-no-channel-words.mjs` | ✅ green |
| 29-01 | 29 | 29 | LNK-13 | T-48-29-01 | auto | `node link-ui/scripts/check-link-layout.mjs --selftest && node link-ui/scripts/check-link-layout.mjs && pnpm --dir link-ui svelte-check` | ✅ green |
| 29-02 | 29 | 29 | LNK-13 | T-48-29-02 | auto | `node link-ui/scripts/check-link-layout.mjs && node link-ui/scripts/check-link-state.mjs && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir link-ui build` | ✅ green |
| 30-01 | 30 | 30 | LNK-13 | T-48-30-01 | auto | `cargo test -p link-app --test link_prefs && cargo test -p link-app --test commands_contract && cargo clippy -p link-app --all-targets -- -D warnings` | ✅ green |
| 30-02 | 30 | 30 | LNK-13 | T-48-30-02 | auto | `node link-ui/scripts/check-link-state.mjs && node link-ui/scripts/check-link-layout.mjs && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir link-ui build` | ✅ green |
| 31-01 | 31 | 31 | CHT-07 | T-48-31-01 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-tokens.mjs && node ui/scripts/check-focus-outline.mjs` | ✅ green |
| 31-02 | 31 | 31 | CHT-07 | T-48-31-02 | auto | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs && pnpm --dir ui svelte-check && pnpm --dir ui lint && cargo test -p trackly-app --test app_auth role_endpoint_matrix` | ✅ green |
| 32-01 | 32 | 32 | CHT-07 | T-48-32-01 | auto | `node ui/scripts/check-chat-menu.mjs --selftest && node ui/scripts/check-chat-menu.mjs` | ✅ green |
| 32-02 | 32 | 32 | CHT-07 | T-48-32-02 | auto | `pnpm --dir ui svelte-check && node ui/scripts/check-lk-island.mjs && node ui/scripts/check-chat-section.mjs && pnpm --dir ui lint && cargo test -p trackly-app --test app_auth role_endpoint_matrix` | ✅ green |
| 33-01 | 33 | 33 | CHT-07, CHT-08, CHT-09, CHT-10, CHT-11, LNK-13 | T-48-33-01 | auto | `pnpm --dir ui lint && pnpm --dir ui svelte-check && pnpm --dir link-ui lint && pnpm --dir link-ui svelte-check && pnpm --dir ui build && pnpm --dir link-ui build && node scripts/check-privacy.mjs --hashes scripts/privacy-tokens.sha256` | ✅ green |
| 33-02 | 33 | 33 | CHT-07, CHT-08, CHT-09, CHT-10, CHT-11, LNK-13 | T-48-33-02 | chk:human-verify | человек: чек-лист пунктов 1–17 (Plan 33 Task 2, checkpoint) | ⏸ отложено (manual-only) |

## Wave 0 Requirements

Тест создаётся в том же плане, что и проверяемое поведение (отдельной нулевой волны нет).

- [x] `crates/trackly-app/tests/{im_unread,im_history,im_read,im_drafts,link_prefs}.rs` + подключение в `suites/server.rs` (и `crates/trackly-infra/tests/im_history.rs` в `suites/infra.rs`)
- [x] `ui/scripts/check-chat-{preview,search,feed,read-policy,send,pending,drafts,section}.mjs`, `check-lk-island.mjs`, `check-lk-tokens.mjs` (каждый с `--selftest`, подключены в `ui/package.json lint`; `check-lint-selftest-wiring` это проверит)
- [x] фикстура `ui/scripts/fixtures/chat-*/cases.json` (вымышленные ФИО) для политик группировки/превью/дат
- [x] Расширение `_rune-harness` стабами для `@trackly/chat` (если нужны новые) — проверить, что `inRoots` покрывает `packages/chat/src`
- [x] Генератор токенов `scripts/gen-lk-tokens.mjs` (одноразовый, коммитится) + golden `tokens.scss`

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Рендер и раскладка острова, смена темы, прокрутка и якорение в браузере по LAN | CHT-07, CHT-08, CHT-11 | Нет DOM-раннера, нужен настоящий движок | План живой UAT (последний) |
| Две вкладки/два места: черновик, прочтение, обрыв связи ~1 мин | CHT-09, CHT-10 | Нужны живой сокет и фокус окна | План живой UAT |
| Меню «⋯», панель «Участники», «Сделать Автором» | D-14 | Сквозной сценарий трёх пользователей | План живой UAT |
| Трей, «О программе», служебные экраны в WebView2 | LNK-13 | Нужен ПК с Windows | План живой UAT, до неё UNVERIFIED |

## Validation Sign-Off

- [x] All tasks have `<automated>` verify or Wave 0 dependencies
- [x] Sampling continuity: no 3 consecutive tasks without automated verify
- [x] Wave 0 covers all MISSING references
- [x] No watch-mode flags
- [x] `nyquist_compliant: true` set in frontmatter

**Approval:** approved 2026-12-09 (аудит Nyquist; живая проверка Плана 33 Task 2 — manual-only, отложена)

## Результат Плана 33, Task 1 (автоматика, 2026-12-08)

- Сплошной прогон: fmt, clippy `-D warnings` зелёные; `cargo test --workspace` — 3867 прошли, 1 упал (`link-app/state_contract`: устаревшее ожидание 11 команд, стало 12). Исправлен, цель перепрогнана зелёной; весь workspace повторно не гонялся.
- ui lint, svelte-check, build; link-ui lint, svelte-check, build — зелёные. Гейты чата и ДС Link под Node 20.11.0, TZ=UTC — зелёные. check-privacy — 0 нарушений, «Создател» в коде нет.
- Ревью: 6 CR и 17 WR исправлены (48-REVIEW-FIX.md).
- Проход оркестратора по стенду (Chromium, не замена проверки человеком): открытие на «Новых сообщениях», бейдж вне чата, обрыв связи ~10 с без дубля, меню «⋯», панель «Участники», исключение.

## Живая проверка (План 33, Task 2)

Пункты 1–17 — **отложены пользователем 2026-12-09** (ожидаются успешными, но не отмечены
прошедшими). 15–17 (Link на Windows) — UNVERIFIED. Протокол: `48-HUMAN-UAT.md`.

Предварительный просмотр 2026-12-09 на Windows в домене: исправлены ширина сообщения, двойное
кольцо фокуса, отступы поля ввода (`4a730fb8`) и текст при расхождении часов в автовходе AD
(`eae7ace8`).

Известное до проверки: исключённый участник узнаёт об исключении только после перечитывания (ADR 0003 §8, D-05 Фазы 43); тост «Соединение с сервером потеряно» накрывает правую часть поля ввода.

## Validation Audit 2026-12-09

| Metric | Count |
|--------|-------|
| Gaps found | 0 |
| Resolved | 0 |
| Escalated | 0 |

Все файлы Wave 0 существуют и подключены (`suites/server.rs`, `suites/infra.rs`, `ui/package.json lint`, 11 фикстур `ui/scripts/fixtures/chat-*`). Перепрогон 2026-12-09:
`pnpm --dir ui lint` и `pnpm --dir link-ui lint` (все `check-chat-*`, `check-lk-*`, `check-link-*` с `--selftest`) — зелёные;
`cargo test -p trackly-app --test app_server im_` 164/0, `… link_prefs` 6/0; `-p trackly-infra --test infra_tests im_` 72/0;
`-p trackly-app --test app_gates im_` 43/0; `--test app_auth role_endpoint_matrix` 35/0; `-p link-app` 216/0.
Не перепрогонялись (зелёные в сплошном прогоне Плана 33): `trackly-core room_title`, `app_gates http_route_parity`/`suite_wiring`, svelte-check, build.
Manual-only остаётся живая проверка Плана 33 Task 2 (пункты 1–17, Link на Windows — UNVERIFIED).
