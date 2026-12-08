---
phase: 48-ui
plan: 30
requirements: [LNK-13]
key-files:
  created:
    - crates/link-app/tests/link_prefs.rs
    - link-ui/src/lib/linkPrefs.ts
  modified:
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tests/fixtures/link_commands.json
    - link-ui/src/lib/linkApi.ts
    - link-ui/src/App.svelte
    - link-ui/scripts/check-link-state.mjs
    - link-ui/scripts/check-link-layout.mjs
---

# Фаза 48 План 30: серверная настройка оформления в Link — Summary

После входа Link читает направление (A|B|V) и значок (1..3) командой Rust `link_get_prefs` и красит `LkRoot` и `LinkMark`; до входа и при любой ошибке действуют умолчания A и 3.

## Что сделано

- Rust: `LinkPrefs`, `normalize_prefs` (белый список, поля нормализуются независимо), `fetch_prefs` (POST `/api/v1/link_prefs_get`, любая ошибка -> умолчания), команда `link_get_prefs` (нет сессии -> умолчания). Команда внесена в `COMMAND_NAMES`, фикстуру и `generate_handler!`. Капабилити не менялись.
- `tests/link_prefs.rs` (6 тестов): белый список, мусор, независимость полей, чтение значения с мок-сервера, 401 и не-JSON, недоступная сеть.
- link-ui: `linkGetPrefs()` (вне Tauri и при ошибке `null`), стор `linkPrefs` (refresh с отбрасыванием устаревшего ответа, reset) с `normalizePrefs` из link-design; `App.svelte` подаёт `$linkPrefs.direction` в `LkRoot` и `$linkPrefs.icon` в `LinkMark`, перечитывает при `connected`, сбрасывает при needs_setup/needs_login/revoked (offline сохраняет). Выбора в UI нет.
- `check-link-state`: правило [S6] (проводка в App.svelte, нормализация, нет выбора направления) и 8 мутантов, все пойманы; [L1]-мутант в `check-link-layout` обновлён под новый якорь.

## Отклонения

- Команда возвращает `Result<LinkPrefs, ()>` (async-команда с `State` обязана вернуть Result), ошибки не бывает.
- Мутанты [S3] добавлены явно: сам [S3] уже общий и подхватил команду без правок.

## Проверки

cargo test link_prefs и commands_contract, clippy -D warnings, fmt; link-ui lint (и под Node v20.11.0, TZ=UTC), svelte-check, build; check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-privacy зелёные. Реальное чтение с сервера и смена цвета в живом Link: UNVERIFIED (План 33).

## Для следующих планов

- Новых .svelte нет ([L8] не затронуто). Перечитывания по сигналу `im_state_changed scope=prefs` в Link нет: настройка читается при входе (Фаза 51 добавит выбор и обновление).

## Self-Check: PASSED
