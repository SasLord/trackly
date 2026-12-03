---
phase: 45-link
plan: 08
subsystem: link-update-signing
tags: [link, update, minisign, authenticode, keys]
requires: [45-03, 45-04]
provides:
  - UPDATE_PUBLIC_KEYS с двумя боевыми открытыми ключами (K1 текущий, K2 следующий)
  - публичный сертификат docs/link/trackly-link-signing.cer
affects: [45-17]
key-files:
  created:
    - crates/link-proto/tests/update_keys.rs
    - docs/link/trackly-link-signing.cer
  modified:
    - crates/link-proto/src/update.rs
decisions:
  - "Формат ключа в списке: base64 всего текста .pub (как печатает tauri signer), совпадает с фикстурами"
metrics:
  tasks: 2
  completed: 2026-12-03
---

# Phase 45 Plan 08: Церемония ключей Summary

Боевые открытые ключи обновлений K1 и K2 вшиты в `UPDATE_PUBLIC_KEYS`, публичный сертификат проекта (CN=Trackly Link) лежит в `docs/link/`.

## Выполнено

- Task 1 (checkpoint:human-action): пользователь создал ключи K1/K2, сертификат и секреты CI (TAURI_SIGNING_PRIVATE_KEY(+_PASSWORD), LINK_SIGN_PFX_BASE64/PASSWORD). Закрытые файлы агентом не читались. K2 в CI не положен (задумано).
- Task 2, коммит bdf57d71: список ключей, `docs/link/trackly-link-signing.cer`, тест `update_keys.rs`.
  - Subject и issuer сертификата: только `CN=Trackly Link`.
  - Тесты: длина 2, ключи различны, оба декодируются (base64 + minisign), не совпадают с фикстурами pub-a/pub-b, чужая подпись даёт `BadSignature`, а не `Format` (значит список разобран целиком).
- Проверки: `cargo test -p link-proto` зелёный, clippy `-D warnings` и fmt чисты, check-privacy PASS, `git ls-files | grep -E '\.(key|pfx|b64)$'` пусто.

## Не проверено

Подпись реальным закрытым ключом K1 здесь не проверялась (закрытого ключа у агента нет и быть не должно). Соответствие K1 секрету CI подтвердит живой релиз в плане 45-17.

## Deviations from Plan

None - plan executed exactly as written.

## Requirements

UPD-02, DST-03, UPD-07: Pending до живой проверки подписи релиза в 45-17.

## Self-Check: PASSED

Файлы существуют, коммит bdf57d71 в истории.
