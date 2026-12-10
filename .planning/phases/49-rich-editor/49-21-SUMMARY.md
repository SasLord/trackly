---
phase: 49-rich-editor
plan: 21
subsystem: chat-ui
tags: [chat, toolbar, responsive, gap-closure, G-5]
requires: []
provides: [трёхступенчатый overflowGroups с NARROW_WIDTH, перенос строки панели «Aa», гейт ступеней и разметки]
affects: [packages/chat/src/policies/toolbarModel.ts, packages/chat/src/editor/Toolbar.svelte, ui/scripts/check-chat-editor-schema.mjs]
key-files:
  modified:
    - packages/chat/src/policies/toolbarModel.ts
    - packages/chat/src/editor/Toolbar.svelte
    - ui/scripts/check-chat-editor-schema.mjs
requirements: [RTE-01, RTE-02, RTE-03]
metrics:
  completed: 2026-12-11
---

# Фаза 49 План 21: адаптивная панель «Aa» (G-5) Summary

Панель «Aa» больше не обрезает кнопки на узкой ширине: введена ступень NARROW_WIDTH, ушедшие группы доступны через «Ещё», а `.bar` переносится на вторую строку как последний предохранитель.

## Что сделано

- **Задача 1 (c8e2b0b4).** `toolbarModel.ts`: экспорт `NARROW_WIDTH = 400`, `overflowGroups` даёт три ступени: от 560 все группы в ленте; от 400 до 559 в ленте «Обычный текст» и «Начертание», «Блоки» и «Вставка» в «Ещё»; ниже 400 в ленте только «Обычный текст». Прежние кейсы 559/560/720 не менялись. Гейт: кейсы 0/399/400, инвариант «объединение групп равно четырём без повторов и перестановок» по ширинам 0..800, проверка NARROW_WIDTH < OVERFLOW_WIDTH, три новых мутанта.
- **Задача 2 (0adbab26).** `Toolbar.svelte`: у `.bar` добавлены `flex-wrap: wrap`, `min-width: 0`, `row-gap`; `moreItems()` явно пропускает группу `style`. Измерение по ширине самой панели (ResizeObserver) уже было, так что поведение одинаково в десктопе, LAN-браузере и узкой колонке. Гейт: текстовая проверка Toolbar.svelte (flex-wrap в правиле .bar, `overflowGroups(width)`, пропуск style) и два мутанта; ограничение записано в шапке гейта.

## Важно: что не проверено

- **NARROW_WIDTH = 400 не измерен** в живом приложении (расчётное значение: около 150 px «Обычный текст» + около 210 px «Начертание» + «Ещё» с запасом). Проверяет шаг R-10 плана 49-23; при расхождении значение правится в следующем раунде.
- Гейт проверяет модель и текст исходника; реальный перенос и отсутствие обрезки закрывает UAT 49-23.
- Косметика переноса принята: при переносе на вторую строку у первой группы строки может остаться вертикальная черта `.group + .group`. Обрезки нет.
- Состояние «нажато» в меню «Ещё» не показывается (у LkMenu нет такого поля); оно видно в плавающем меню и в тексте.

## Проверки

Гейт `check-chat-editor-schema` (обычный и `--selftest`, 37 мутантов) зелёный на Node 24 и Node 20.11.0; `pnpm --dir ui lint`, `svelte-check`, `build` зелёные; privacy с `--hashes` без нарушений.

## Deviations from Plan

**1. [Rule 1 - Bug] Ошибка lint `no-const-assign` в новых кейсах гейта**
- **Found during:** Задача 2 (pnpm lint)
- **Issue:** в `runToolbarCases` `bad` это массив, а я присваивал `bad = true`.
- **Fix:** заменено на `bad.push(...)`.
- **Commit:** 0adbab26

В остальном план выполнен как написан.

## Self-Check: PASSED
