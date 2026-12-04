---
phase: 46-link-design-gate
plan: 01
subsystem: tooling
tags: [node, gate, prototype, privacy, contrast]
requires: []
provides:
  - "scripts/check-prototype.mjs: гейт структуры, автономности и приватности прототипа Link"
affects: [46-02, 46-03, 46-14]
tech-stack:
  added: []
  patterns: ["zero-dep Node 20 гейт по каркасу check-link-no-channel-words", "белый список приватности"]
key-files:
  created: [scripts/check-prototype.mjs]
  modified: []
key-decisions:
  - "Обе задачи плана собраны в одном коммите: оба затрагивают один файл, скрипт писался целиком"
  - "V-07 без аргументов проверяет только артефакты фазы, а не PLAN/RESEARCH/UI-SPEC/CONTEXT/PATTERNS/VALIDATION: они словами описывают мутанты и примеры нарушений"
  - "Секция icons исключена из V-07 наравне с emoji-*: числа в пути SVG могут выглядеть как IPv4"
  - "Отсутствие токена или экрана вне --final только предупреждение; нарушение контраста красное всегда"
requirements-completed: []
duration: 25min
completed: 2026-12-05
---

# Фаза 46 План 01: гейт прототипа Summary

Zero-dependency Node-гейт `scripts/check-prototype.mjs` с правилами V-01…V-05, V-07…V-11, V-14, V-15 и контрактом разметки в шапке для планов 03–14.

## Что сделано

- Каркас по `check-link-no-channel-words.mjs`: `stripComments` (сохраняет длину и нумерацию строк), `sectionRange`, `checkSource`, `scanFiles`, `report`, `main`; exit 0/1/2.
- Правила с устойчивыми идентификаторами:
  - V-01: внешние хосты, fetch/XHR/WebSocket/sendBeacon, @import, script src, module, iframe, data:-URI, протокол-относительные ссылки;
  - V-02: дубли id, баланс тегов, `node --check` на склеенном inline-скрипте, парность маркеров секций;
  - V-03: S-01…S-23 и R1-1…R1-4 в `data-screen` и в `SCREEN_MAP`, без `--final` предупреждение;
  - V-04: пары light/dark на каждое направление, переключатель темы, одно направление в index и А/Б/В в rubezh;
  - V-05: ключевые строки (только `--final`);
  - V-07: белый список ФИО, e-mail, IPv4, UNC, 10/12-значные числа, хосты, PC-имена, `C:\Users`, фразы в «…» секции mocks;
  - V-08: слова UPD-05 в about и на S-19;
  - V-09: пары контраста §5.4, режим `--contrast` печатает минимальные запасы;
  - V-10: уникальные tw-/fl- symbol и атрибуция;
  - V-11: бинарные файлы и размер html (hard 16 MiB, предупреждение 2 MiB).
- Режимы `--approval` (V-14), `--ds-coverage` (V-15), `--privacy`, `--contrast`, `--final`, `--dir=` для selftest.

## Проверка

- `node --check`, `--all` без prototype/ даёт PASS и 0, `--bogus` даёт 2.
- Файл со `<script src>` даёт 1 и `[V-01]`; ФИО вне списка даёт `[V-07]`, разрешённые ФИО и `trackly.example.local` проходят.
- Синтетический index.html с токенами направления Б из UI-SPEC проходит контраст без нарушений.
- `check-privacy` по скрипту: 0 нарушений.

## Deviations from Plan

**1. [Организационное] Один коммит вместо двух.** Оба задания меняют один файл, скрипт написан целиком. Коммит 8bc3d1b1.

**2. [Rule 2 - защита] Расширения правил.**
- V-01 дополнительно ловит `href="data:`, `<object|embed|base`, `src="//…"`.
- V-07 дополнительно ловит полное ФИО (имя и отчество).
- Без аргументов `--privacy` исключает планировочные входы фазы (см. решения).

Не проверено: работа на реальном прототипе (его ещё нет) и мутанты, это план 46-02.

## Known Stubs

None.

## Self-Check: PASSED

- scripts/check-prototype.mjs: найден
- коммит 8bc3d1b1: найден
