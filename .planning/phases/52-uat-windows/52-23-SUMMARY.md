---
phase: 52-uat-windows
plan: 23
subsystem: link
tags: [link, protocol, contract, debt]
requires: [52-22]
provides: [общие константы путей Link, сверка протокола, no_proxy, проверка владельца устройства]
affects: [link-proto, link-app, trackly-app, link-ui]
key-files:
  created:
    - crates/trackly-app/tests/link_contract_paths.rs
    - crates/trackly-app/tests/link_device_status_owner.rs
    - crates/link-app/tests/http_no_proxy.rs
    - link-ui/src/components/UpdateRequiredBanner.svelte
  modified:
    - crates/link-proto/src/update.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/src/services/link_service.rs
    - crates/link-app/src/{connection,ws_client,http_client,state,runtime}.rs
    - link-ui/src/App.svelte
    - link-ui/src/lib/linkState.ts
requirements-completed: []
metrics:
  tasks: 3
completed: 2026-12-22
---

# Phase 52 Plan 23: долг Link W-1..W-4 Summary

Пути Link заданы один раз в link_proto и используются клиентом и сервером; несовместимый протокол из hello даёт плашку и запрос обновления; HTTP-клиент не ходит через системный прокси; устройство отключённого или удалённого владельца получает ответ «запрещено».

## Выполнено

- **W-1** (db77bbc4): константы `PATH_*` и `SUPPORTED_WS_PROTOCOL` в `link_proto::update`; сервер регистрирует маршруты по ним, link-app литералов `/api/v1/link_*` не содержит (кроме динамического `api_proxy`). Тест `link_contract_paths` бьёт каждый путь клиента по настоящему `build_router` и отличает маршрут от `spa_fallback`. Мутация (переименован маршрут `link_device_status`) краснит тест, откат подтверждён.
- **W-2, W-4** (d56cf7e7): `WsFrame::Hello` несёт `protocol`; `Machine::set_update_required` и поле `LinkEvent.update_required`; при несовпадении один раз вызывается `update_hint` (штатная проверка обновления), соединение не рвётся; совместимый hello флаг снимает; нет поля у старого сервера считается совместимым. В link-ui плашка `UpdateRequiredBanner` на `LkCallout` с текстом «Версия Link не подходит к серверу. Обновите Link.». `reqwest` собирается с `.no_proxy()`; тест `http_no_proxy` ставит `HTTPS_PROXY` на локальный слушатель и проверяет, что запрос туда не уходит (без `.no_proxy()` тест краснеет, проверено мутацией).
- **W-3** (ce082745): `LinkService::device_owner_blocked`: у устройства есть действующие входы и ни один владелец не активен и не удалён. `handler_device_status` отвечает `banned: true`, как для запрещённого устройства; ошибка БД даёт ошибку, а не пропуск. Тесты: активный, без владельца, отключён (и возврат после включения), удалён. Инверсия проверки `is_active` краснит тесты, откат подтверждён.

## Отклонения от плана

- **[Rule 3]** `http_route_parity.rs` собирает маршруты регулярным выражением по литералам `.route("/api/v1/...")`; после перехода на константы 10 маршрутов Link выпали из его инвентаря. Добавлено раскрытие `link_proto::PATH_*` в значения (`link_path_const`), без этого гейт молча слабел бы. Файл не был в списке плана.
- **[Rule 3]** `LinkEvent` получил поле `update_required`: обновлены golden-фикстура `link_state.json`, `state_contract.rs`, тесты с `WsFrame::Hello` (`protocol`), пин-тесты ждут `Some(1)`.
- Wire-формат не менялся: поле `protocol` в hello у сервера уже было, константы путей равны прежним строкам.

## Проверки

- `cargo test -p link-proto`, `-p link-app`: зелёные.
- `cargo test -p trackly-app --test app_server -- link_`: 160 passed; `--test app_gates`: 367 passed (включая suite_wiring, http_route_parity).
- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`: чисто.
- link-ui: `svelte-check` 0 ошибок, `pnpm build`, `pnpm lint` (три check-link-* с selftest) зелёные; prettier на изменённых файлах чист. eslint в link-ui не установлен.
- Полный `ui/scripts/check-*.mjs` не гонялся: `ui/` и `packages/` не менялись.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет.

## Self-Check: PASSED
