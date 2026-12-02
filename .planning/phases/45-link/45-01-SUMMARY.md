---
phase: 45-link
plan: 01
subsystem: link
tags: [dependencies, minisign-verify, winreg, supply-chain]
requires: []
provides:
  - "minisign-verify 0.3 в link-proto"
  - "winreg 0.56 под cfg(windows) в link-app"
affects: [link-proto, link-app]
tech-stack:
  added: [minisign-verify 0.3.0, winreg 0.56 (уже был в Cargo.lock)]
  patterns: [workspace.dependencies]
key-files:
  modified: [Cargo.toml, Cargo.lock, crates/link-proto/Cargo.toml, crates/link-app/Cargo.toml]
decisions:
  - "D-04: подпись обновлений проверяется библиотекой minisign-verify, своей криптографии нет"
  - "D-19: winreg подключён только под cfg(windows)"
metrics:
  duration: "~5 мин"
  completed: 2026-12-02
requirements: [UPD-02, DST-05]
---

# Phase 45 Plan 01: Зависимости minisign-verify и winreg Summary

Две новые зависимости добавлены после ручного одобрения легитимности (minisign-verify 0.3 в link-proto, winreg 0.56 только под cfg(windows) в link-app).

## Task 1: чекпоинт легитимности (пройден)

Оркестратор показал пользователю: minisign-verify 0.3.0 (владелец jedisct1, MIT, около 25,5 млн загрузок, у версии 0.3.0 нет зависимостей, та же запись `minisign-verify = "0.3"` в plugins/updater/Cargo.toml официального plugins-workspace, ветка v2); winreg 0.56.0 (gentoo90/winreg-rs, MIT, уже в Cargo.lock). Пользователь сначала усомнился в minisign-verify, после дополнительной проверки ответил дословно: "approved".

## Task 2: манифесты (коммит ce4f0971)

- Корневой Cargo.toml: записи в `[workspace.dependencies]`.
- link-proto: `minisign-verify = { workspace = true }`.
- link-app: `winreg` в `[target.'cfg(windows)'.dependencies]`.
- Cargo.lock: добавлен только крейт minisign-verify 0.3.0 (без транзитивных) и ссылка winreg у link-app.
- `cargo check -p link-proto -p link-app` — код 0.

## Deviations from Plan

None - plan executed exactly as written.

## Self-Check: PASSED

Коммит ce4f0971 существует, check-privacy пройден.
