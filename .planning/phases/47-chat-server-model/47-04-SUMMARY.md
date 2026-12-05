---
phase: 47-chat-server-model
plan: 04
subsystem: chat
tags: [typescript, parity-gate, golden-fixture, xss]
requires: [47-02]
provides:
  - "validateDoc(raw) и isAllowedHref(href) в ui/src/lib/chat/docSchema.ts — JS-зеркало im_doc/im_link"
  - "гейт ui/scripts/check-chat-doc-parity.mjs (--impl, --selftest) в pnpm lint"
affects: [49]
key-files:
  created:
    - ui/src/lib/chat/docSchema.ts
    - ui/scripts/check-chat-doc-parity.mjs
  modified:
    - ui/package.json
    - scripts/fixtures/chat-doc/cases.json
key-decisions:
  - "Одиночные суррогаты отсекаются отдельным обходом разобранного JSON: serde_json отказывает на парсинге, JSON.parse их принимает"
  - "Длина в байтах UTF-8 считается вручную (utf8Len), без глобального TextEncoder: eslint-конфиг ui его не знает (no-undef), а файл обязан быть самодостаточным"
  - "Нижнее ASCII-приведение схемы вручную (asciiLower), не toLowerCase — паритет с to_ascii_lowercase"
requirements-completed: []
completed: 2026-12-05
---

# Phase 47 Plan 04: JS-зеркало схемы документа и гейт паритета

Зеркало `validateDoc`/`isAllowedHref` написано независимо от Rust и сверяется с той же golden-фикстурой; гейт в `pnpm lint` парой `--selftest` + боевой прогон.

## Что сделано

- **Task 1** (`8d76d388`): `docSchema.ts` — один файл без `import`, строгий TS без `any`, без `\s` и `.trim()`; константы и таблица узлов/меток 1-в-1 с Rust, грамматика ссылок через явный список кодовых точек. В комментарии прямо сказано: зеркало не защита, граница доверия — сервер (T-47-17).
- **Task 2** (`1c5e5268`): `check-chat-doc-parity.mjs` — транспиляция через `typescript`, загрузка data:-URL, проверка экспортов, нижние границы фикстуры (25 ok / 60 reject / 40 href), развёртка `gen`, сверка ok/reject и plainText/plainLength. `--selftest` прогоняет 5 мутантов (схема `javascript`, снятие проверки `@`, MAX_DEPTH=99, `.length` вместо code point, `file:///`), каждый с проверкой `count === 1` якоря и контрольным зелёным запуском немутированной копии. Строка добавлена в `lint` рядом с `check-placepath-parity`.

## Проверка

- Паритет: 164 кейса документа + 77 ссылок, 0 расхождений.
- Мутация доказана: все 5 мутантов краснят гейт. Мутант `.length` изначально НЕ краснил (в фикстуре не было кейса, где code point и UTF-16 расходятся для лимитов), поэтому добавлен кейс `ok-emoji-16-astral` (16 астральных эмодзи = 16 code point, 32 единицы UTF-16). После этого `cargo test -p trackly-core --lib domain::im_` (в foreground) — 6/6 зелёные, мутант краснит.
- `pnpm lint` полностью зелёный (включая `check-lint-selftest-wiring`: 88 гейтов, W1/W2 ок); `pnpm svelte-check` (отдельная команда; скрипта `check` нет) — 537 файлов, 0 ошибок, 0 предупреждений; eslint и prettier чисто.
- Node 20.11.0 (через nvm): `--selftest` и боевой прогон зелёные. Локально Node 24.
- Privacy-хук прошёл на обоих коммитах; фикстура содержит только вымышленные данные.

## Отклонения от плана

**1. [Rule 1 - Bug] TextEncoder не определён в eslint**
- Найдено: `pnpm lint`, `no-undef` на `TextEncoder`. Заменён ручным подсчётом UTF-8 байт (`utf8Len`).
- Файл: `ui/src/lib/chat/docSchema.ts`, вошёл в коммит `8d76d388`.

**2. [Rule 2 - недостающее покрытие] Кейс фикстуры для мутанта «.length»**
- Добавлен `ok-emoji-16-astral` в `scripts/fixtures/chat-doc/cases.json` (коммит `1c5e5268`), Rust-сторона перепрогнана.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы docSchema.ts, check-chat-doc-parity.mjs, 47-04-SUMMARY.md существуют; коммиты 8d76d388 и 1c5e5268 найдены.
