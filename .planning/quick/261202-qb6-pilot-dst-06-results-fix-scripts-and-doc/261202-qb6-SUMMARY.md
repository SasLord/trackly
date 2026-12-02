---
phase: quick-261202-qb6
plan: 01
subsystem: pilot-docs
tags: [dst-06, powershell, pilot, adr]
requirements: [DST-06]
key-files:
  created: [ui/scripts/check-ps1-bom.mjs]
  modified:
    - docs/pilot/diag.ps1
    - docs/pilot/install-silent.ps1
    - .editorconfig
    - ui/package.json
    - docs/pilot/WINDOWS-NETWORK-GUIDE.md
    - docs/pilot/README.md
    - docs/pilot/RESULT.md
    - docs/adr/0004-updates-distribution-rds.md
    - docs/adr/0005-install-path-and-user-data.md
    - docs/adr/README.md
    - .planning/REQUIREMENTS.md
    - .planning/phases/42-link-monorepo-foundation/42-HUMAN-UAT.md
completed: 2026-12-02
---

# Quick 261202-qb6: итог пилота DST-06 и исправление скриптов

Оба .ps1 получили BOM и защищены гейтом `check-ps1-bom` в `pnpm lint`. Документы, ADR и требования приведены к фактам пилота 2026-12-02. DST-06 = Partial.

## Коммиты
- 36e1efb7: скрипты, BOM-гейт, .editorconfig
- 13684d75: руководство и README пилота
- db691c6b: RESULT.md, ADR 0004/0005, REQUIREMENTS, UAT

## Что сделано
- install-silent.ps1: каталог по умолчанию, без `/D=`, `.Trim('"')` для InstallLocation, Write-Warning с Unblock-File при Zone.Identifier.
- diag.ps1: тип сеанса по id сеанса и WTSGetActiveConsoleSessionId (SESSIONNAME лишь подсказка), поля `sessionId`, `zoneIdentifier`, `installerZone` (параметр `-Installer`); устаревший кандидат `Programs\Trackly Link` убран.
- check-ps1-bom.mjs: [B0] пустой набор, [B1] нет BOM; selftest с тремя мутантами; подключён парой в lint.
- Руководство: имя сервера без точек, подраздел 2.3.1 Unblock-File, напоминание в 4.2, пояснение что подпись окно не убирает.
- RESULT.md заполнен обезличенно; непроверено: RDS, GPO, чистый ПК без WebView2.
- ADR 0005 Accepted; ADR 0004 Accepted (provisional по RDS); UAT п.1 и п.4 с результатом 2026-12-02.

## Отклонения
- [Rule 3] В check-ps1-bom.mjs добавлен `import { Buffer } from 'node:buffer'` (eslint no-undef) и прогон prettier.
- UAT: итоговые счётчики пересчитаны (passed 6, skipped 0), `status: complete`; п.1 засчитан passed частично, как предписано планом.
- Чекпоинт п.8 RESULT.md отмечен NOT TESTED (повторная проверка -Uninstall после правки не проводилась).

## Проверка
- `pnpm --dir ui lint`: exit 0 (foreground).
- BOM (xxd): `efbbbf` у обоих .ps1.
- check-privacy в pre-commit: 0 нарушений (3 коммита).
- Греп `Programs\Trackly Link` по docs и UAT: пусто.
- Cargo-тесты не запускались (Rust не менялся). Скрипты PowerShell на Windows не запускались.

## Self-Check: PASSED
