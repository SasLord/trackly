---
phase: 45-link
plan: 03
subsystem: link
tags: [link-proto, update, minisign, signature]
requires: [45-01]
provides:
  - "link_proto::update: UpdateCheckRequest, UpdateTarget, ReleaseDescriptor, UPDATE_PUBLIC_KEYS, verify_descriptor, parse_descriptor, is_valid_version, check_target_consistency, пути маршрутов"
affects: [link-proto]
tech-stack:
  added: []
  patterns: ["одна функция проверки подписи для клиента и сервера", "ротация: любой ключ из вшитого списка"]
key-files:
  created:
    - crates/link-proto/src/update.rs
    - crates/link-proto/tests/update_verify.rs
    - crates/link-proto/tests/fixtures/update/ (9 файлов: 2 .pub, 2 .exe, 2 .json, 3 .sig)
  modified:
    - crates/link-proto/src/lib.rs
    - crates/link-proto/Cargo.toml
decisions:
  - "D-04/D-05: verify_descriptor перебирает ключи списка; пустой UPDATE_PUBLIC_KEYS отвергает всё до внесения реальных ключей (план 08)"
  - "D-13/D-14/D-12: версия только X.Y.Z; в UpdateTarget нет поля канала и признака новизны"
  - "prehashed: minisign-verify определяет алгоритм по самой подписи, allow_legacy=true как в tauri-plugin-updater"
metrics:
  completed: 2026-12-02
requirements: [UPD-02, UPD-05, UPD-01]
---

# Phase 45 Plan 03: Протокол обновления и проверка подписи Summary

Общий модуль `update.rs` в link-proto: DTO, проверка minisign-подписи дескриптора по списку ключей и сверка цели с подписанным дескриптором; подтверждено на реальных подписях tauri signer.

## Коммиты

- 857a1274: модуль update.rs, serde_json перенесён в dependencies
- 9c3b713f: фикстуры (одноразовые открытые ключи, подписи, 64-байтные «установщики»)
- c46e4c5d: тесты update_verify (10 тестов) и PartialEq/Eq у ReleaseDescriptor

## Проверки

- cargo test -p link-proto: все зелёные (12 + 6 + 10); clippy --all-targets -D warnings, fmt, check-privacy чистые.
- Закрытые ключи созданы в scratchpad вне репозитория и удалены; в фикстурах только `.pub`, `.json`, `.sig`, `.exe`.
- Мутационная проверка: единственную строку с `pk.verify(` (grep -c = 1) заменил на безусловный успех, красными стали `foreign_key_signature_rejected` и `tampered_descriptor_rejected` (2 теста). Исходник восстановлен, не коммитился.

## Deviations from Plan

**1. [Rule 3 - Blocking] PartialEq/Eq для ReleaseDescriptor**
- Найдено при компиляции тестов: `assert_eq!` над `Result<ReleaseDescriptor, _>` требует PartialEq. Добавлен derive, закоммичен вместе с тестами (c46e4c5d).

## Требования

UPD-02, UPD-05, UPD-01 оставлены Pending: этот план доставляет только общий протокол и проверку подписи. Целиком поведение закроют планы сервера/клиента (маршруты, загрузчик) и план 08 (реальные ключи в UPDATE_PUBLIC_KEYS).

## Known Stubs

`UPDATE_PUBLIC_KEYS` пуст намеренно (безопасно отвергает всё); ключи вносит план 08.

## Self-Check: PASSED

Файлы update.rs, update_verify.rs, 9 фикстур существуют; коммиты 857a1274, 9c3b713f, c46e4c5d в журнале.
