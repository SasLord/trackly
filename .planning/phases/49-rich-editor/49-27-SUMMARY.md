---
phase: 49-rich-editor
plan: 27
subsystem: ui
tags: [svelte, attachments, viewer, zoom, gate]
requires:
  - phase: 49-rich-editor
    provides: AttachmentViewer, Modal, Button
provides:
  - zoomMode.ts (ZoomMode, parseZoomMode, fitSize, loadZoomMode, saveZoomMode)
  - IconZoomMode (четыре иконки режимов) в kit
  - flex-вёрстка окна просмотра без vh и без серого фона сцены
  - гейт check-attachments-viewer (Z1-Z3, V1-V6, 13 мутантов) в pnpm lint
affects: [49-28]
key-files:
  created:
    - packages/attachments/src/zoomMode.ts
    - packages/kit/src/components/icons/IconZoomMode.svelte
    - ui/scripts/check-attachments-viewer.mjs
  modified:
    - packages/attachments/src/AttachmentViewer.svelte
    - ui/package.json
key-decisions:
  - "Режим масштаба хранится в localStorage (trackly:attachments:viewer-zoom), читается при каждом открытии; негодное значение или недоступное хранилище дают «Уместить целиком»"
  - "Сцена: flex + overflow:auto + scrollbar-gutter:stable, у img margin:auto и flex:none вместо жёсткого центрирования"
requirements-completed: [RTE-08]
completed: 2026-12-12
---

# Phase 49 Plan 27: просмотр вложений, поля и режимы масштаба (G-7, G-10) Summary

Окно просмотра изображения переведено на flex без значений в vh, серый фон сцены убран, в футере слева четыре кнопки режима масштаба (уместить целиком, по ширине, по высоте, 100%) с запоминанием выбора.

## Что сделано

- G-7: убраны `min-height: 70vh`, `max-height: 70vh`, `height: 75vh`. `.stage` теперь `flex:1; min-height:0; display:flex; overflow:auto; scrollbar-gutter:stable` без `align-items/justify-content: center`; картинка с `margin:auto; flex:none` (центрируется, пока меньше сцены, при переполнении прокручивается до верхнего левого угла). Класс `stage-scroll` и кнопка-обёртка `zoom-btn` удалены; серый фон перенесён только на блоки состояний, у PDF `height:100%`.
- G-10: размер картинки задаёт `fitSize(zoomMode, natural, stage)` из `bind:clientWidth/Height` сцены и `naturalWidth/Height`; группа из четырёх `Button ghost iconOnly` с `ariaPressed`, только для готового изображения; сохранение через `saveZoomMode`, чтение `loadZoomMode` при каждом открытии.

## Гейт

- Задача 1: гейт Z1-Z3 на настоящем zoomMode.ts, 6 мутантов (коммит e011e11e).
- Задача 2: добавлены V1-V6 по тексту AttachmentViewer.svelte, всего 13 мутантов красные под Node 24.21 и Node 20.11.0.
- Ручной откат: `min-height: 70vh` возвращён обратным Edit, гейт дал красный `[V1]`, правка снята, гейт зелёный.
- Зелёные отдельно: `pnpm --dir ui lint`, `svelte-check` (0 ошибок и предупреждений), `build`, check-attachments-block (26 мутантов), check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, privacy-гейт.

## Deviations from Plan

**1. [Rule 1 - Bug] load без try/catch не ловился**: бросающее хранилище роняло сам прогон ([CRASH]), а не кейс; вызов в гейте обёрнут в try.
**2. Футер**: вместо четырёх явных вызовов IconZoomMode один в `{#each ZOOM_MODES as m (m)}`; гейт [V3] проверяет перебор точным текстом и состав ZOOM_MODES.

Вёрстка G-7 и поведение G-10 (включая прокрутку до верхнего левого угла увеличенной картинки) в WKWebView/WebView2 НЕ проверены исполнителем (UNVERIFIED до 49-28, шаги R-14 и R-15).

## Known Stubs

Нет.

## Self-Check: PASSED
