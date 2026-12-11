---
phase: 49-rich-editor
plan: 26
subsystem: ui
tags: [svelte, chat, rich-editor, drag-drop, paste, gate]
requires:
  - phase: 49-rich-editor
    provides: DropOverlay, Composer, pasteClean.isInternalPaste
provides:
  - политика fileTransfer (isInternalDrag, shouldAcceptDroppedFiles, shouldAcceptPastedFiles)
  - проводка в DropOverlay (dragstart capture) и Composer.onPaste
  - гейт check-chat-file-transfer (F1-F4, 6 мутантов) в pnpm lint
affects: [49-28]
key-files:
  created:
    - packages/chat/src/policies/fileTransfer.ts
    - ui/scripts/check-chat-file-transfer.mjs
  modified:
    - packages/chat/src/editor/DropOverlay.svelte
    - packages/chat/src/components/Composer.svelte
    - ui/package.json
key-decisions:
  - "Различаем источник (внутреннее перемещение или копия из редактора против внешнего файла), а не имя файла: фильтра по `thumb.jpg` нет"
  - "Критерий внутренней вставки один: pasteClean.isInternalPaste (`data-pm-slice`); `data-attachment-id` маркером не считается"
requirements-completed: [RTE-04, RTE-08]
completed: 2026-12-12
---

# Phase 49 Plan 26: лишние вложения thumb.jpg (G-9) Summary

Перемещение и копирование картинки внутри текста больше не заводит вложение: политика fileTransfer отличает внутренний источник от внешнего файла. Второй симптом (после «Вставить в текст») этим планом НЕ объяснён.

ВАЖНО: поведение Windows (WebView2) подтверждено только чтением кода и симуляцией политики на настоящем коде, не наблюдением. Статус G-9 на Windows: UNVERIFIED до шага R-17 плана 49-28.

## Диагноз

Путь внешних файлов один для drag и paste. DropOverlay слушает drop на контейнере и при `types` с 'Files' делает preventDefault и addFiles. Composer.onPaste (onpastecapture) берёт `filesFromClipboard` и при наличии файлов делает preventDefault и addFiles. Картинка в тексте это `img` с `draggable: true` (extensions/image.ts), src = `attachmentUrl(id, 'thumb')`. Гипотеза: Chromium на Windows прикладывает перетаскиваемый или копируемый img как файл (имя по последнему сегменту адреса плюс расширение, отсюда `thumb.jpg`), `types` содержит 'Files', и оба обработчика принимали его за внешний файл, пока ProseMirror сам перемещал узел. На macOS (WKWebView) файла нет, поэтому там не воспроизводилось. Гипотеза подтверждена только чтением кода.

## Трассировка первого симптома (`thumb.jpg` сразу после «Вставить в текст»)

Вызыватели addFiles (grep по packages/chat и ui): DropOverlay.drop, Composer.onPaste, Composer.pickFiles (выбор через скрепку, событие `change` input); ui/src/features/requests/chat/* и UploadBuildModal относятся к другим экранам. Путь «Вставить в текст»: AttachmentChips кнопка onclick -> onInsertImage -> `api.insertImage(id)` -> `ed.chain().focus().insertAttachmentImage(id).run()` -> `commands.insertContent`. Это чистая транзакция ProseMirror; программных drop/paste она не порождает. Плитка (`li.chip`) не draggable, у неё нет ondragstart/onmousedown, у кнопки только onclick. Синхронизация onDoc -> черновик не вызывает addFiles. В Editor.svelte нет handleDrop/handlePaste и файловых обработчиков.

Вывод: путь от щелчка по «Вставить в текст» к addFiles чтением кода не найден (ветка iv плана). Первый симптом НЕ объяснён, статус UNVERIFIED. Возможные причины вне прочитанного: наблюдение пользователя было уже после перетаскивания картинки (тогда закрыто политикой), либо поведение WebView2, невидимое из исходников. R-17 в 49-28 должен фиксировать первый симптом отдельным pass/fail; если воспроизведётся, нужен лог источника вызова addFiles на Windows.

## Гейт

- После задачи 1 гейт был красным ТОЛЬКО по [F4] (проводки нет), F1-F3 зелёные (коммит c5319c20).
- После проводки: selftest зелёный под Node 24.21 и Node 20.11.0, 6 мутантов красные (drop всегда принимает, paste без html, маркер data-attachment-id, isInternalDrag всегда false, удалён вызов в Composer, удалён dragstart).
- Ручной откат: вызов shouldAcceptPastedFiles в Composer заменён, гейт покраснел (`[F4] Composer.onPaste не вызывает shouldAcceptPastedFiles`); файл возвращён, гейт зелёный.
- Внешний drop из проводника и скриншот из буфера сохранены логикой политики (кейсы F1/F2, в том числе чужой `<img src=https>`). Поведение WebView2 НЕ проверено, подтверждение Windows-only в 49-28 (шаг R-17).

## Deviations from Plan

**1. [Rule 1 - Bug] lint-ошибки в новом коде**: `no-regex-spaces` в гейте и `no-undef` для `Element` в DropOverlay; исправлены (`{2}`, `globalThis.Element`).
**2. Мутант Composer**: первый вариант (`false && ...`) не ловился текстовым F4; заменён на подмену вызова.

## Не проверено

Видимое поведение на Windows (перетаскивание и копирование картинки, подложка не появляется при внутреннем перетаскивании) и первый симптом. Закрывает человек в 49-28.

## Commits

- c5319c20: test(49-26): политика fileTransfer и гейт
- проводка и SUMMARY: см. git log

## Self-Check: PASSED
