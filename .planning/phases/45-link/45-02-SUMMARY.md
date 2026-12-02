---
phase: 45-link
plan: 02
subsystem: release-tooling
tags: [authenticode, tauri, nsis, ci-gate, link]
requires: []
provides:
  - scripts/link-sign.ps1 (подпись из env, безопасный пропуск без секретов)
  - scripts/link-make-cert.ps1 (проектный самоподписанный сертификат)
  - scripts/link-release-descriptor.mjs (дескриптор {version,file,sha256,size})
  - bundle.windows.signCommand и allowDowngrades в crates/link-app/tauri.conf.json
  - правило I4 гейта изоляции, допускающее публикацию только из job publish под link-v*
affects: [45-04, 45-06]
tech-stack:
  added: []
  patterns: [signCommand объектом {cmd,args}, мутационный selftest с проверкой уникальности якоря]
key-files:
  created:
    - scripts/link-sign.ps1
    - scripts/link-make-cert.ps1
    - scripts/link-release-descriptor.mjs
    - scripts/link-release-descriptor.selftest.mjs
  modified:
    - crates/link-app/tauri.conf.json
    - scripts/check-release-isolation.mjs
key-decisions:
  - "Путь signCommand ../../scripts/link-sign.ps1 (допущение A2) проверит спайк плана 06 по строке «link-sign: вызван»"
  - "Публикация вне job publish (в т.ч. на верхнем уровне workflow) тоже краснит I4"
requirements-completed: []
duration: 15min
completed: 2026-12-02
---

# Phase 45 Plan 02: Подпись, дескриптор и гейт изоляции Summary

Скрипты Authenticode-подписи и дескриптора сборки Link, подпись и даунгрейд в tauri.conf.json, гейт I4 переписан под публикацию только из job publish по тегу link-v*.

## Задачи

1. Скрипты link-sign.ps1, link-make-cert.ps1 (UTF-8 BOM), link-release-descriptor.mjs + selftest: коммит 5406b85c.
2. tauri.conf.json: allowDowngrades=true, signCommand объектом {cmd,args}: коммит 94c1c5be. `commands_contract` 9/9 зелёный.
3. Правило I4: коммит 8b793c08. Selftest: 15 проверок, 7 новых для публикации (корректный fixture зелёный, 6 мутантов красные, якорь проверяется на ровно одно вхождение), плюс мутант на реальном файле.

## Проверка по приёмке

- Временная правка реального release-link.yml (`contents: write` в job build): гейт дал красный `[I4] ... вне job publish (job «build»)`, rc=1; файл восстановлен через git checkout, не закоммичен.
- release.yml не затронут. check-privacy: 0 нарушений.

## Deviations from Plan

**1. [Rule 2 - пробел] Публикация на верхнем уровне workflow**
- Найдено при selftest: проверка по job'ам не видела `gh release`/`tagName` вне `jobs:`.
- Исправлено: верхний уровень тоже проверяется. Файл: scripts/check-release-isolation.mjs (входит в коммит 8b793c08).

Иначе план выполнен как написан.

## Требования

DST-03, UPD-07, UPD-02 оставлены Pending: этот план даёт инструменты и гейт, а поведение (подписанный релиз, публикация, дескриптор в выпуске) доставляют планы 04 и 06.

## Known Stubs

Нет. Реальный запуск signtool проверяется только в CI (план 04) и спайке (план 06); на macOS не проверялся.

## Self-Check: PASSED

Файлы и коммиты 5406b85c, 94c1c5be, 8b793c08 существуют.
