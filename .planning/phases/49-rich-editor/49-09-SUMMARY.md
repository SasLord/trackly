---
phase: 49-rich-editor
plan: 09
subsystem: chat-editor
tags: [tiptap, linkify, paste, keyboard, gates]
requires: [49-07]
provides:
  - linkPolicy (classifyHref, linkCandidate, needsLinkConfirm)
  - расширения TipTap Linkify, Paste, PhysicalKeys, Limits
  - composerKeyAction с контекстом, physicalShortcut
  - гейт check-chat-linkify-editor, расширенный check-chat-send
affects: [49-13, 49-15]
tech-stack:
  added: []
  patterns:
    - "чистая политика + исполняющий гейт с мутантами по реальному исходнику (рун-харнесс)"
key-files:
  created:
    - packages/chat/src/policies/linkPolicy.ts
    - packages/chat/src/policies/pasteClean.ts
    - packages/chat/src/editor/extensions/linkify.ts
    - packages/chat/src/editor/extensions/paste.ts
    - packages/chat/src/editor/extensions/physicalKeys.ts
    - packages/chat/src/editor/extensions/limits.ts
    - ui/scripts/check-chat-linkify-editor.mjs
  modified:
    - packages/chat/src/policies/composerKeys.ts
    - ui/scripts/check-chat-send.mjs
    - ui/package.json
key-decisions:
  - "linkCandidate принимает одно слово без пробельных символов; пути с пробелами задаются через Ctrl+K"
  - "картинка из буфера: допустимый адрес превращается в текстовую ссылку, иначе отбрасывается"
  - "вставка из самого редактора (data-pm-slice) не очищается"
  - "Ctrl+Shift+V обеспечивает сам ProseMirror (preferPlain -> clipboardTextParser)"
requirements-completed: [RTE-01, RTE-02, RTE-03]
duration: n/a
completed: 2026-12-10
---

# Phase 49 Plan 09: Поведения редактора A Summary

Автоссылки (http/https/mailto/UNC/file:// только через isAllowedHref), очистка вставки Word/Outlook чистой строковой функцией, клавиши по event.code на кириллице, Enter/Ctrl+Enter с контекстом и лимиты глубины/узлов; всё, что можно, вынесено в чистые политики и закрыто гейтами с мутантами.

## Что сделано

- **Task 1-2.** `linkPolicy.ts` (classifyHref, linkCandidate, needsLinkConfirm), `linkify.ts` (плагин: пробел, Enter, appendTransaction для вставки), `pasteClean.ts` (комментарии и условные блоки Word, `o:p`, style/script/meta, картинки, таблицы в строки с табуляцией, списки MsoListParagraph, снятие атрибутов, href через isAllowedHref), `paste.ts` (transformPastedHTML, clipboardTextParser). Гейт `check-chat-linkify-editor`: все 111 hrefCases фикстуры, таблица пунктуации и подтверждений, 12 фрагментов вставки, 13 мутантов (включая две перестановки).
- **Task 3.** `composerKeyAction(e, ctx?)` (continue/suggest), `physicalShortcut`, расширения `PhysicalKeys` и `Limits` (MAX_DEPTH 12, MAX_NODES 5000, зеркало im_doc.rs). В `check-chat-send` добавлены S11 (контекст), S13 (физические клавиши), S14 (addInputRules у bold/italic/code/strike/списков/heading/blockquote/codeBlock, D-08); мутантов стало 31.

## Deviations from Plan

- Задачи 1 и 2 используют один гейт-файл и закоммичены одним коммитом.
- `linkPolicy`/расширения пока не подключены в `buildExtensions` (schema.ts не входит в files_modified): подключение — в плане сборки редактора.
- В гейте linkify число сообщений об ошибках ограничено 5 на код: на Node 20 длинный JSON в pipe обрезался `process.exit` (мутант L1 давал >100 нарушений).

## Не проверено (UAT плана 17)

Поведение ProseMirror-плагинов (linkify, paste, physicalKeys, limits) и реальный буфер WebView2/WKWebView, Ctrl+Shift+V, markdown-сокращения в живом редакторе: harness доказывает только чистую логику.

## Known Stubs

Нет.

## Self-Check: PASSED
