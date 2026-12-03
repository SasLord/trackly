---
phase: 45-link
plan: 11
subsystem: docs
tags: [link, gpo, deploy, keys, rotation, adr]
requires: [45-04, 45-05, 45-06, 45-08]
provides:
  - docs/LINK-DEPLOY.md (раскатка, политика HKLM, доверие к .cer, AppLocker, ключи и ротация)
  - docs/link/logon-install.ps1 (скрипт входа GPO)
  - docs/link/policy-example.reg (вымышленные значения политики)
key-files:
  created:
    - docs/LINK-DEPLOY.md
    - docs/link/logon-install.ps1
    - docs/link/policy-example.reg
  modified:
    - docs/adr/0004-updates-distribution-rds.md
    - .planning/REQUIREMENTS.md
decisions:
  - "Факты берутся из реализованного: аргумент /S скрипта входа, Windows PowerShell 5.1, BOM, Unblock-File, K1 в CI и K2 офлайн в списке UPDATE_PUBLIC_KEYS"
metrics:
  tasks: 3
  completed: 2026-12-03
requirements: [DST-01, DST-02, DST-03, DST-04, DST-05, UPD-07]
---

# Phase 45 Plan 11: Документация раскатки и ключей Link Summary

Администратор может раскатить Link по GPO (шара, скрипт входа, политика HKLM), раздать доверие к публичному сертификату, обновлять Link через раздел «Link» и ротировать ключи по схеме [текущий, следующий]; ADR 0004 и DST-03 приведены в соответствие с решениями D-12 и D-02.

## Задачи

1. Скрипт входа и пример политики: 32ba1348. Скрипт в UTF-8 с BOM, работает в Windows PowerShell 5.1, копирует установщик в %TEMP%, делает Unblock-File, запускает `/S`, ждёт до 180 с, пишет одну строку в лог без имени пользователя. Проверка BOM-гейта: файл попал в набор (6 файлов), без BOM гейт краснеет [B1], BOM возвращён.
2. docs/LINK-DEPLOY.md (9 разделов): 8706376f.
3. ADR 0004 (раздел «Изменение 2026-12-02», даунгрейд разрешён, откат = назначение прежней сборки) и строка DST-03: 2f735321.

## Проверки

- check-privacy: PASS 0 нарушений на всех коммитах. Ручная вычитка: только example.local, PC-EXAMPLE, `\\fileserver\trackly-link$`, реальных имён, адресов, организации и ФИО нет; ссылок на .planning в документах нет.
- Пример PinSha256 проверен правилами `parse_colon_hex` (spki.rs): после удаления двоеточий 64 hex-символа, декодируется в 32 байта (проверено скриптом на python, cargo не запускался).
- Приёмка по grep: разделов 9, ключ политики 1, Unblock-File/Gatekeeper/AppLocker/ротаци 10, placeholder'ы 3.

## Deviations from Plan

- Скрипту вместо `Start-Process -Wait` дан `WaitForExit(timeout)`, чтобы выдержать лимит 180 с (план требует ожидания до 180 с).
- .reg содержит кириллицу в комментариях в UTF-8: файл задуман как пример для переноса значений в GPO, а не для импорта (сказано в заголовке).

## Не проверено

- Скрипт входа не запускался на Windows (локально macOS): проверит живая раскатка GPO (план 45-17).
- Шаги GPO/AppLocker описаны по пилоту и 45-SPIKE, живьём в этом плане не повторялись.

## Требования

DST-03 переформулирован (D-02). Статусы DST-01..05 и UPD-07 оставлены Pending: документация доставлена, но поведение (раскатка GPO, подпись выпуска, ротация) подтвердит живая UAT 45-17.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы и коммиты 32ba1348, 8706376f, 2f735321 существуют.
