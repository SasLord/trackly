---
phase: 51-link
plan: 02
subsystem: link-app
tags: [link, proxy, tauri-commands, tls-pin, crit-2]
requires: []
provides:
  - "link_api: единственный путь webview Link к /api/v1/* (allowlist, закреплённый отпечаток)"
  - "link_upload: multipart-загрузка вложений через Rust"
  - "linkApi.ts: api() и upload() с ошибкой {code,message,details}"
affects: [link-ui, link-app]
tech-stack:
  added: ["reqwest feature multipart (уже подключённый крейт)"]
  patterns: ["прокси поверх LinkHttp; ошибка сервера сохраняется целиком"]
key-files:
  created:
    - crates/link-app/src/api_proxy.rs
    - crates/link-app/tests/api_proxy.rs
  modified:
    - crates/link-app/src/http_client.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/src/lib.rs
    - crates/link-app/Cargo.toml
    - crates/link-app/tests/fixtures/link_commands.json
    - link-ui/src/lib/linkApi.ts
decisions:
  - "Имя маршрута проверяется в Rust до сети: ^[a-z0-9_]+$ и префиксы im_, link_prefs_(get|set), attachments_ без трёх админских"
  - "Query загрузки собирается через Url::query_pairs_mut (feature query у reqwest не включали)"
metrics:
  tasks: 2
  completed: 2026-12-17
requirements: [LNK-01]
---

# Phase 51 Plan 02: Прокси link_api / link_upload Summary

Webview Link ходит к серверу только через команды link_api и link_upload поверх LinkHttp с закреплённым отпечатком; ошибки сервера (code, message, details) доходят до UI целыми.

## Что сделано

- `LinkHttp`: `post_json_raw` (необязательный таймаут), `post_file_raw` (multipart, поле `file`), тип `RawApiError`; существующие методы не тронуты.
- `api_proxy.rs`: `api_name_allowed`, `ProxyError`, `proxy_call`, `proxy_upload` (таймаут 120 с), без tracing.
- Команды `link_api` и `link_upload` (raw-тело + заголовки `x-att-*`, как у общего пакета вложений) зарегистрированы в COMMAND_NAMES, generate_handler! и фикстуре.
- `linkApi.ts`: `api()` и `upload()`, fetch не используется.

## Коммиты

- 0236fef5: ядро прокси, LinkHttp, тесты
- 8c902064: команды и обёртки

## Проверка

api_proxy (9 тестов) и commands_contract (10) зелёные; clippy -D warnings, fmt --check, `pnpm --dir link-ui lint` и svelte-check чистые.

## Deviations from Plan

Нет по существу. Мелкая правка: `reqwest::RequestBuilder::query` недоступен без feature `query`, поэтому query строится через Url (Rule 3).

## Known Stubs

Нет.

## Self-Check: PASSED
