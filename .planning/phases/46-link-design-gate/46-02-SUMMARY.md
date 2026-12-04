---
phase: 46-link-design-gate
plan: 02
subsystem: tooling
tags: [node, gate, selftest, mutation, ci, prototype]
requires: [46-01]
provides:
  - "selftest гейта check-prototype: чистая база + 27 мутантов + контр-мутанты"
  - "подключение в ci-fast.yml (Root gate selftests)"
  - "README каталога prototype/"
affects: [46-03, 46-13]
key-files:
  created: [.planning/phases/46-link-design-gate/prototype/README.md]
  modified: [scripts/check-prototype.mjs, .github/workflows/ci-fast.yml, .planning/phases/46-link-design-gate/46-VALIDATION.md]
key-decisions:
  - "Чистая база index/rubezh собирается кодом (selftestBaseIndex/Rubezh), мутанты правят её по слотам <i data-slot> и уникальным якорям"
  - "Мутант засчитан только если нужное правило дало ошибку уровня error; все мутанты идут в режиме final"
  - "Мутант e-mail использует разрешённый хост, чтобы его ловило именно правило e-mail, а не хост-правило"
requirements-completed: []
duration: 30min
completed: 2026-12-05
---

# Фаза 46 План 02: selftest гейта, CI, README Summary

`node scripts/check-prototype.mjs --selftest` проверяет, что гейт не вакуумный: 27 мутантов краснеют нужными правилами V-01…V-15, чистая база и контр-мутанты проходят; шаг подключён в CI.

## Что сделано

- Задача 1 (f1fbec56): `selftest()`. Проверки: база не даёт ошибок в final и не-final; 24 правки-мутанта по правилам V-01 (script src, fetch, @import, внешний img, data:-img, iframe), V-02 (дубль id, синтаксис, незакрытый тег), V-03 (S-12, SCREEN_MAP S-07, R1-3), V-04 (нет тёмного блока, нет переключателя, нет направления V), V-05, V-07 (ФИО, e-mail, IPv4), V-08 (about и S-19), V-09, V-10 (дубль symbol, нет атрибуции); плюс V-11 (png в каталоге), V-14 (нет «утверждаю»), V-15 (токен не описан) и интеграция `main()` на временном каталоге. Контр-мутанты: URL в комментарии, https в placeholder, вымышленное ФИО. Якорь с `count !== 1` даёт «нужно ровно 1». В VALIDATION выставлены `wave_0_complete`, `nyquist_compliant`, `status: approved`.
- Задача 2 (a903a4c5): строка `check-prototype.mjs --selftest && ... --all` в «Root gate selftests», название шага дополнено; `package.json` не тронуты.
- Задача 3: README (карта S-01…S-23, R1-1…R1-4, ограничения guide, атрибуция, проверки, приватность).

## Проверка несущей способности

Копия скрипта с поломанным правилом (selftest краснеет): V-01 fetch, V-09 сравнение, V-08 regex, V-10 дубль, V-14, V-03 SCREEN_MAP, V-11, а также V-07 e-mail / IPv4 / ФИО. Неуникальный якорь (`id="uniq-`, 2 вхождения) валит selftest сообщением «нужно ровно 1». Оригинал восстановлен (правки делались только в копии вне репозитория).

## Deviations from Plan

**1. [Rule 2 - приватность] Фикстура ФИО.** План называл «Рыжов С.Н.»; по жёсткому правилу приватности взято заведомо вымышленное «Образцов О.О.». Пункт acceptance про grep «Рыжов» не выполняется намеренно.

**2. [Rule 1 - найденный дефект selftest] Мутант e-mail** сначала использовал чужой хост и ловился хост-правилом, а не e-mail; переведён на `trackly.example.local`, после чего поломка правила e-mail краснит selftest.

**3. Мутант «нет CC-BY 4.0»** требует две правки (комментарий и видимая строка about), потому что обе содержат подстроку; каждая правка со своим уникальным якорем.

Не проверено: запуск на Node 20 (локально Node 24, нестандартных API нет); ссылка на текст MIT Fluent добавится в плане 46-03.

## Known Stubs

None.

## Self-Check: PASSED

- scripts/check-prototype.mjs, prototype/README.md, 46-02-SUMMARY.md: найдены
- коммиты f1fbec56, a903a4c5 и 9e8db6e8 (README): найдены
