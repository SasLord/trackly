---
created: 2026-12-14T12:00:00.000Z
title: Атрибуция Twemoji (CC-BY 4.0) в Trackly — где показывать
area: compliance
milestone: v1.5
resolves_phase: 53
files:
  - ui/src
  - link-ui/src/components/AboutModal.svelte
---

## Problem

Фаза 49 встроила набор Twemoji (лицензия графики CC-BY 4.0, требует указания авторства).
Атрибуция показывается только в окне «О программе» у Link. В Trackly (десктоп и LAN-браузер)
такого окна нет; гейт проверяет лишь наличие файла лицензии, а не видимую атрибуцию.
Источник: замечание З-2 в `.planning/phases/49-rich-editor/49-SECURITY.md`.

## Decision so far

2026-12-14: пользователь решил отложить. Варианты на будущее: раздел «Настройки» → «О программе»,
подвал окна эмодзи, отдельная страница лицензий.

## Done when

В Trackly есть видимое место с атрибуцией Twemoji (текст как в Link AboutModal) и гейт,
который проверяет наличие этой фразы в UI Trackly.
