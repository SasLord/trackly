---
phase: 49-rich-editor
plan: 22
subsystem: chat-editor
tags: [gap-closure, G-1, G-3, placeholder, numbering]
requires: [49-19, 49-20]
provides: [область .surface с плейсхолдером, нумерация 1.1 в поле ввода, гейт [L3]/[L4]]
key-files:
  modified:
    - packages/chat/src/editor/Editor.svelte
    - ui/scripts/check-chat-markup.mjs
requirements: [RTE-01, RTE-02]
metrics:
  completed: 2026-12-11
---

# Фаза 49 План 22: плейсхолдер и нумерация в редакторе (G-1, G-3) Summary

Плейсхолдер теперь отсчитывается от области текста, а не от `.wrap` с панелью «Aa»; вложенные нумерованные списки в поле ввода нумеруются 1., 1.1., 1.2., 2. тем же CSS-счётчиком, что и лента.

## Что сделано

- **Задача 1 (G-1).** В `Editor.svelte` `host` и `.ph` обёрнуты в `<div class="surface">` (`position: relative`); Toolbar стоит до него. Обработчик клавиш и режим Enter (план 49-19) не тронуты. Гейт [L3]: `.ph` внутри `.surface`, у `.surface` `position: relative`, Toolbar до `.surface`.
- **Задача 2 (G-3, редактор).** Правило `ul, ol` разделено; у `ol` `list-style: none`, `padding-left: 32px` (как в DocView), `ol > li` с `display: list-item`, `li::before` с `counters(list-item, '.') '.'`. Гейт [L4]: один `counters(list-item, ".")`, `list-style: none`, у li нет иного display, отступ совпадает с лентой.
- Мутанты: 6 новых (.ph вне surface, surface static, counter, без list-style, расхождение отступа, li block); всего 12, все красные на Node 20.11.0 и 24. Один мутант сначала не ловился (проверка «ph до FloatingMenu» была слишком слабой), гейт усилен проверкой по закрывающему `</div>` surface.

## Deviations from Plan

- Задачи 1 и 2 сделаны одним коммитом 080cdb55: обе правят одни и те же два файла.

## Проверки

`pnpm --dir ui lint` (включая check-chat-markup, check-chat-send, render-safety), `svelte-check` (0 ошибок), `build`, privacy `--hashes` зелёные. Rust не менялся.

## Ограничения

Гейт проверяет структуру и текст CSS, не пиксели. Само наложение плейсхолдера на панель и вид номеров в поле и ленте (в том числе нумерованный список внутри маркированного, дающий «1.1.») закрывает UAT плана 49-23. G-1 и G-3 не объявлены закрытыми до этой проверки.

## Self-Check: PASSED
