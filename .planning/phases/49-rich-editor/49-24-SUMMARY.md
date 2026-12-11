---
phase: 49-rich-editor
plan: 24
subsystem: ui
tags: [svelte, design-tokens, chat, rich-editor, gate]
requires:
  - phase: 49-rich-editor
    provides: editor, toolbar, DocView
provides:
  - токены шкалы заголовков --lk-h1..h6-fs / -lh
  - единая шкала H1-H6 в поле ввода, меню «Обычный текст» и ленте
  - гейт [L5] в check-chat-markup.mjs
affects: [49-28]
tech-stack:
  added: []
  patterns: [единый источник шкалы в tokens.scss, потребители только через var()]
key-files:
  created: []
  modified:
    - packages/link-design/src/styles/tokens.scss
    - packages/link-design/src/LkMenu.svelte
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/editor/Toolbar.svelte
    - packages/chat/src/render/DocView.svelte
    - ui/scripts/check-chat-markup.mjs
    - ui/scripts/check-lk-tokens.mjs
key-decisions:
  - "Шкала 26/22/18/16/15/14 px (lh 32/28/24/22/20/20); H5/H6 не ниже обычного текста 14px"
  - "check-lk-tokens допускает токены --lk-h[1-6]-(fs|lh) сверх прототипа Фазы 46 через EXTRA_TOKENS; значения держит [L5]"
requirements-completed: [RTE-01]
duration: 40min
completed: 2026-12-12
---

# Phase 49 Plan 24: единая шкала заголовков (G-6) Summary

Размеры H1-H6 заданы токенами в одном месте (tokens.scss), поле ввода, меню стилей и лента берут их через var(), шкалу держит гейт [L5].

## Что сделано

- tokens.scss: 12 токенов шкалы 26/22/18/16/15/14 px и line-height.
- Editor.svelte: правила `.ProseMirror h1..h6` на токенах. Важно: это меняет сам редактор, раньше там действовали браузерные умолчания (H1 около 28px, H5/H6 меньше 14px).
- DocView.svelte: `.h1..h6` по отдельным правилам на токенах (было 22/18/16/14/14/14).
- LkMenu.svelte: у пункта добавлены `fontWeight` и `lineHeight`.
- Toolbar.svelte: `styleItems()` для уровней 1..6 передаёт размер, жирность 600 и высоту строки своего уровня; «Обычный текст» без стилей.
- Задача 2: гейт [L5] (токены, Editor, DocView, Toolbar) и 4 мутанта в --selftest (всего 16).

## Проверка «красный при откате»

Вручную в DocView `.h1` возвращён `font-size: 22px`: гейт покраснел с `[L5] DocView: у заголовка H1 нет font-size: var(--lk-h1-fs)` и `[L5] ... литеральный font-size`. Файл возвращён, `git diff` по нему пуст. Selftest зелёный под Node 24.21 и Node 20.11.0.

## Deviations from Plan

**1. [Rule 3 - Blocking] check-lk-tokens.mjs краснел на новых токенах**
- Проблема: гейт требует точного паритета с прототипом Фазы 46, 12 токенов были «лишними».
- Фикс: `EXTRA_TOKENS = /^--lk-h[1-6]-(fs|lh)$/` исключает их из проверки «лишний токен»; остальные проверки и selftest не ослаблены.
- Файл: ui/scripts/check-lk-tokens.mjs (в коммите задачи 1).

## Не проверено

Видимый результат (совпадение размеров на глаз в WKWebView/WebView2, высота пунктов меню) не проверялся: svelte-check/eslint/build вёрстку не видят. Закрывает план 49-28.

## Commits

- d2e8cb1e: feat(49-24): единая шкала заголовков H1-H6 (задача 1)
- 89737eef: test(49-24): гейт [L5] (задача 2)

## Self-Check: PASSED
