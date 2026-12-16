---
phase: 51-link
plan: 06
subsystem: link-app
tags: [attachments, uri-scheme, csp]
requires: [51-02]
provides: [trackly-att scheme in Link]
key-files:
  created: [crates/link-app/src/att_protocol.rs]
  modified: [crates/link-app/src/lib.rs, crates/link-app/src/main.rs, crates/link-app/src/http_client.rs, crates/link-app/tauri.conf.json, crates/link-app/Cargo.toml]
requirements: [LNK-01]
duration: short
completed: 2026-12-17
---

# Phase 51 Plan 06: схема trackly-att в Link

Схема `trackly-att` в Link отдаёт файл и миниатюру вложения через `LinkHttp` с закреплённым отпечатком. Строгий парсер URI, безопасные заголовки, проброс Range.

## Что сделано
- `att_protocol.rs`: `parse_uri` (только `/<цифры>/file|thumb`), `content_disposition`, `safe_mime`, `fetch` (GET `/api/v1/attachments/{id}/file|thumb`, таймаут 120 с, потолок 100 МБ), обработчик. Без сессии отдаёт 403, 404 и 403 сервера сохраняются, остальное 500. Во всех ответах есть nosniff. thumb: `private, max-age=3600`, file: `private, no-store`. Журнала с путями нет. 7 юнит-тестов.
- `main.rs`: регистрация `register_asynchronous_uri_scheme_protocol("trackly-att", ...)`.
- CSP: `trackly-att:` и `http://trackly-att.localhost` добавлены в img-src, connect-src, frame-src и media-src (плюс blob:/data:). Общий connect-src, https:, wss: и unsafe-eval не добавлялись.
- AttachmentViewer использует img, iframe (PDF) и fetch (проба Range 0-0), поэтому других директив не нужно (A12).

## Deviations
- [Rule 3] В `http_client.rs` (вне списка файлов плана) добавлен `get_stream_range`: `get_stream` не умел передавать Range. В `Cargo.toml` link-app добавлен `percent-encoding` (workspace).

## Verification
cargo test -p link-app --lib att_protocol, commands_contract, build, clippy -D warnings, fmt: зелёные. Живая проверка в Link не проводилась.

## Self-Check: PASSED
