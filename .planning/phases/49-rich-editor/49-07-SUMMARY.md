---
phase: 49-rich-editor
plan: 07
subsystem: chat-editor
tags: [tiptap, schema, extensions, schema-gate, rte-01]
requires: [49-05]
provides:
  - "buildExtensions({isRoom}) в packages/chat/src/editor/extensions/schema.ts: набор расширений TipTap, схема которого внутри серверной im_doc.rs"
  - "SafeLink (isAllowedUri = isAllowedHref), Indent (0..4, команды indent/outdent), Mention, Emoji, AttachmentImage (команда insertAttachmentImage), Attachment"
  - "гейт check-chat-editor-schema, часть B: схема редактора подмножество серверной; перечень читается из im_doc.rs"
affects: [49-08, 49-09, 49-10, 49-12, 49-14]
tech-stack:
  added: ["@tiptap/extension-link 3.35.0, @tiptap/extension-ordered-list 3.35.0 (точная фиксация, уже были в дереве через starter-kit)"]
  patterns: ["схема редактора проверяется по Rust-исходнику, а не по копии в гейте", "гейт грузит TS через граф импортов от schema.ts во временный каталог внутри packages/chat"]
key-files:
  created:
    - packages/chat/src/editor/extensions/schema.ts
    - packages/chat/src/editor/extensions/safeLink.ts
    - packages/chat/src/editor/extensions/indent.ts
    - packages/chat/src/editor/extensions/mention.ts
    - packages/chat/src/editor/extensions/emoji.ts
    - packages/chat/src/editor/extensions/image.ts
    - packages/chat/src/editor/extensions/attachment.ts
  modified:
    - ui/scripts/check-chat-editor-schema.mjs
    - packages/chat/package.json
    - pnpm-lock.yaml
    - .gitignore
decisions:
  - "StarterKit с link:false, orderedList:false, horizontalRule:false; нумерованный список и ссылка подключаются отдельно с урезанными attrs (start / href)"
  - "image и emoji и mention: inline-атомы; attachment: блочный атом; для image нет правила разбора произвольного img, только img[data-attachment-id] (D-05)"
  - "Тип attrs sub/sup: взаимное исключение через excludes в обе стороны"
metrics:
  tasks: 3
  commits: [d4fc3e94, b4ba4608, 0ed5772f]
completed: 2026-12-10
---

# Phase 49 Plan 07: расширения TipTap и гейт схемы Summary

Набор расширений редактора выдаёт документ строго внутри серверной схемы: нет horizontalRule, у orderedList только start, у link только href, TextAlign left/center/right, sub/sup взаимоисключающие, внешний img не разбирается. Гейт часть B доказывает это мутациями по реальным исходникам.

## Что сделано

- **Task 1:** schema.ts (buildExtensions), safeLink.ts, indent.ts. Ссылка: openOnClick/autolink/linkOnPaste выключены, isAllowedUri делегирует isAllowedHref. Indent: глобальный атрибут 0..4 на paragraph и heading, Tab/Shift+Tab в списках остаются вложенностью.
- **Task 2:** узлы mention (kind/userId/label, у `all` userId нет), emoji (char), image (attachmentId, без правила для внешнего img), attachment (блочный атом).
- **Task 3:** гейт часть B. Из im_doc.rs читаются Kind::parse, allowed_attrs и ветка меток (в т.ч. атрибуты link); проверяются узлы, метки, атрибуты, дубли расширений, атомарность, D-10 (language остаётся), TextAlign, excludes sub/sup, грамматика ссылок, запрет разбора внешнего img. Selftest: 9 новых мутантов (всего 20, из них 11 части A), SELFTEST PASS на Node 24 и 20.11.0.

## Deviations from Plan

**1. [Rule 3 - Blocking] Добавлены прямые зависимости @tiptap/extension-link и @tiptap/extension-ordered-list**
- **Issue:** SafeLink и SafeOrderedList расширяют штатные классы, а StarterKit v3 их не реэкспортирует.
- **Fix:** `pnpm add -E` в @trackly/chat на версию 3.35.0 (та же, что у starter-kit; пакеты официальные и уже лежали в дереве).
- **Commit:** d4fc3e94

**2. [Rule 1 - Bug] Гейт сначала перечислял каталог через readdirSync**
- **Issue:** check-gate-coverage [C6] счёл это локальным обходом src в обход _roots.mjs.
- **Fix:** файлы берутся по графу импортов от schema.ts, каталог не перечисляется.
- **Commit:** 0ed5772f

**3. [Rule 1 - Bug] indent.ts содержал any** (eslint no-explicit-any, pnpm lint); заменено на CommandProps и Node из @tiptap/pm/model. Commit 0ed5772f.

**4.** Мутант «штатный Link после SafeLink (дубль имени)» реализован как снятие `link: false` у StarterKit (ровно так дубль и возникает); отдельная проверка дублей имён по flattenExtensions.

## Known Stubs

Emoji.resolveUrl по умолчанию возвращает пустой адрес: реальную подстановку делает EmojiNodeView (план 14), в схеме важны только имена атрибутов (задумано планом).

## Self-Check: PASSED

Файлы extensions/*.ts и 49-07 гейт на месте; коммиты d4fc3e94, b4ba4608, 0ed5772f в git log; pnpm lint и svelte-check зелёные, гейт зелёный под Node 24 и 20.11.0.
