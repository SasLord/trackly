---
phase: 48-ui
plan: 10
subsystem: link-design
tags: [link, tokens, gate]
requires: [48-09]
provides:
  - пакет @trackly/link-design (source-пакет, wildcard-exports)
  - сгенерированные токены --lk-* (3 направления x 2 темы, общие по теме, шкала)
  - гейт check-lk-tokens.mjs (паритет с прототипом + изоляция на .lk-root)
affects: [48-11 и далее: компоненты Link импортируют токены из @trackly/link-design]
key-files:
  created:
    - packages/link-design/package.json
    - packages/link-design/src/styles/tokens.scss
    - packages/link-design/src/styles/global.scss
    - scripts/gen-lk-tokens.mjs
    - ui/scripts/check-lk-tokens.mjs
  modified:
    - ui/package.json
    - pnpm-lock.yaml
decisions:
  - "Гейт нормализует регистр hex, кавычки и ведущий ноль десятичных: prettier переписывает их в tokens.scss, значения при этом те же"
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 10: токены ДС Link Summary

Токены `--lk-*` переносятся из утверждённого прототипа генератором, а паритет охраняет гейт с четырьмя мутантами.

## Commits
- 978ec9f0: пакет link-design и генератор
- 0e13aa65: гейт check-lk-tokens и запись в lint
- коммит lock: запись `packages/link-design: {}` в pnpm-lock.yaml

## Что сделано
- `scripts/gen-lk-tokens.mjs` берёт блок `@section: tokens`, оставляет 9 правил `.lk-root…`, форматирует prettier. Повторный запуск ничего не меняет.
- `tokens.scss`: на `:root`, `html`, `body` правил нет; `--tr-` нет.
- `check-lk-tokens.mjs`: точное совпадение селекторов, имён и значений; запрет `--lk-*` вне `.lk-root`. `--selftest`: мутанты «значение», «удалён токен», «токен на :root», «удалено направление», все краснеют; якорь каждого встречается ровно один раз.
- Подключён в `lint` после `check-tokens`; `check-lint-selftest-wiring` видит 89 гейтов.

## Deviations from Plan
- [Rule 3] pnpm-lock.yaml получил строку `packages/link-design: {}` (workspace-glob `packages/*` подхватил пакет); план ожидал неизменный lock. Закоммичено отдельно.
- [Rule 1] Первый прогон гейта краснел на `.12` против `0.12` (prettier добавляет ноль); нормализация добавлена в гейт.

## Verification
- `pnpm --dir ui lint`: зелёный (Node 24 локально).
- `check-lk-tokens.mjs --selftest` и `check-lint-selftest-wiring.mjs` под Node 20.11.0: зелёные.
- `prettier --check ../packages/link-design`: зелёный; `check-privacy`: 0 нарушений.
- Не запускалось: svelte-check и build (Svelte-кода в плане нет), cargo (Rust не затронут).

## Для следующего плана
- Токены меняются только через заморозку прототипа: правка `index.html` -> `node scripts/gen-lk-tokens.mjs` -> коммит.
- Имена в tokens.scss в нижнем регистре hex (после prettier); гейт это учитывает.

## Known Stubs
Нет.

## Self-Check: PASSED
