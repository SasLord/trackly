---
phase: 44-link
plan: 29
subsystem: link
tags: [link, tls, san, invite, gap-closure]
requires: [44-21, 44-25]
provides:
  - link_proto::san_dns_names
  - TlsInfo::invite_host
  - NetworkSettingsDto.san_dns_names / invite_host
affects: [InviteModal, link_invites_create]
key-files:
  modified:
    - crates/link-proto/src/spki.rs
    - crates/link-proto/src/lib.rs
    - crates/trackly-app/src/server/tls.rs
    - crates/trackly-app/src/server/mod.rs
    - crates/trackly-app/src/dto/auth.rs
    - crates/trackly-app/src/http/settings.rs
    - crates/trackly-app/src/tauri_cmds/auth.rs
    - crates/trackly-app/src/tauri_cmds/link.rs
    - crates/trackly-app/tests/link_admin.rs
    - ui/src/features/link/InviteModal.svelte
requirements: [LNK-06, LNK-08]
completed: 2026-12-01
---

# Phase 44 Plan 29: G-5, адрес кода по умолчанию из SAN

Окно выпуска кода и серверный fallback берут первое DNS-имя из SAN работающего сертификата (не localhost, не IP, не wildcard); иначе прежнее поведение.

## Что сделано

- `link_proto::san_dns_names(cert_der)` читает DNS-имена листа на x509_parser; `TlsBundle` и `TlsInfo` хранят `san_dns_names`; `TlsInfo::invite_host()` выбирает имя. Пин (SPKI) не менялся.
- `NetworkSettingsDto` получил `san_dns_names` и `invite_host` (оба транспорта). `ServerStatusDto` не менялся (по плану необязательно).
- `build_link_invites_create` при пустом host берёт `invite_host()`, затем `display_host`; явный host не перезаписывается.
- `InviteModal` предзаполняет host из `invite_host`, иначе из `server_url`; поле редактируемое.

## Коммиты

- 5c63b27d: SAN в TlsBundle/TlsInfo, invite_host
- b0eecf9e: DTO, fallback, InviteModal

## Проверки

- `cargo test -p link-proto` зелёный; `cargo test -p trackly-app --lib server::` 25/25 и `invite_host` 2/2.
- `cargo test -p trackly-app --test app_server link_admin`: 23/23 (3 новых теста + тест настроек сети).
- Мутация: возврат безусловного `display_host` краснит `invite_empty_host_takes_san_dns_name`; откат выполнен.
- `cargo clippy -D warnings` (trackly-app, link-proto) и `cargo fmt --check` зелёные.
- `pnpm svelte-check` 0 ошибок, `pnpm lint` exit 0, `pnpm build` зелёный; `export_bindings` перегенерирован (bindings.ts в git не входит).
- check-privacy в обоих коммитах PASS; в тестах только trackly.example.local и 192.0.2.x.

## Отклонения

Новых маршрутов нет, поэтому `app_gates`/`app_auth` не гонялись (плановое условие не сработало). Тесты 1-4 задачи 1 про TlsInfo: сертификат с DNS SAN проверен на уровне `san_dns_names`; в интеграционных тестах SAN подставлены прямо в `TlsInfo` (fake_server_with_sans), без rcgen. Задача 2 не проверена живым запуском окна в приложении (UNVERIFIED визуально).

## Self-Check: PASSED
