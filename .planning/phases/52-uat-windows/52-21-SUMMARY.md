---
phase: 52-uat-windows
plan: 21
subsystem: privacy-tooling
tags: [privacy, audit, heuristic, script]
requirements-completed: []
key-files:
  created:
    - scripts/audit-artifacts-privacy.mjs
    - scripts/audit-artifacts-privacy.allow.json
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 21: эвристический аудит приватности артефактов Summary

Скрипт без зависимостей ловит то, чего не видит хэш-гейт: ФИО-подобные строки вне вымышленного набора, IPv4 вне документационных диапазонов, FQDN вне `*.example.local`, 40-значный hex вне git-контекста, SPN и имена ПК вне `PC-EXAMPLE-*`. Требований план не закрывает.

## Что сделано

- **Task 1** (db616595): `audit-artifacts-privacy.mjs` с режимами `--scope phase52` и явные пути (блокирующие, код 1 при находках), `--report` (только счётчики, код 0), `--selftest`. Вывод только «путь:строка — класс». Нечитаемая цель даёт код 2. Selftest использует встроенный список допустимого, а не allow.json; проверяет каждый класс, отключаемость класса, отсутствие значения в выводе и коды выхода. Мутация (отключение IPV4) краснит selftest, откат подтверждён.
- **Task 2** (45573a80): блокирующий прогон по скоупу фазы нашёл одно ложное срабатывание: обратная форма «инициалы + слово» цеплялась за слово после допустимого вымышленного имени. Исправлено вырезанием допустимых имён до проверки. После этого `--scope phase52` чист (53 файла), allow.json не расширялся.

## Отчётный прогон (--report, всё дерево, 4382 файла, не блокирует)

Счётчики по классам: FIO 616, IPV4 168, FQDN 752, HEX40 6, SPN 3, HOST 411. По верхним каталогам: .planning (FIO 226, FQDN 255, HEX40 6, HOST 397, IPV4 59), crates (FIO 353, FQDN 278, HOST 7, IPV4 88, SPN 1), docs (FIO 2, FQDN 3), link-ui (FQDN 24, HOST 2), packages (FIO 1, FQDN 24), scripts (FIO 9, FQDN 31, HOST 3, IPV4 5, SPN 2), ui (FIO 25, FQDN 137, HOST 2, IPV4 16).

Выборочное чтение: все 6 HEX40 — SHA коммитов и закрепление версии action; SPN — вымышленный тестовый и литералы selftest; выборка FIO и HOST — заведомо вымышленные тестовые имена и заглушки имён ПК. Реальных значений в выборке не найдено. Отчётный режим эвристический и шумный по определению, нулевого кода от него не ждут; полный аудит истории git вне задачи.

## Deviations from Plan

**[Rule 1 - Bug]** ложное срабатывание обратной формы ФИО (см. Task 2). Файл: scripts/audit-artifacts-privacy.mjs, коммит 45573a80.

## Проверка

selftest, `--scope phase52`, `--report` (код 0), `check-privacy.mjs --hashes scripts/privacy-tokens.sha256` — зелёные. Чекпоинтов не было. В CI скрипт не подключён намеренно; запускать вручную перед сборками (план 28) и после живой UAT (план 36).

## Known Stubs

Нет.

## Self-Check: PASSED
