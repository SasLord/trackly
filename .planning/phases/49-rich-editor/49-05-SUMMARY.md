---
phase: 49-rich-editor
plan: 05
subsystem: chat-editor
tags: [tiptap, wire-doc, schema-gate, hostile-input, gwr-03]
requires: [49-01]
provides:
  - "toWireDoc(json, {attachmentIds}) -> {ok, wire, plainText, attachmentIds} | {ok:false, reason}: единственный путь документа из редактора на сервер"
  - "textToDoc(text): текст черновика Фазы 48 -> документ редактора"
  - "plainProjection(wireJson): проекция в обычный текст, совпадающая с validateDoc().plainText"
  - "plural / pluralFiles в packages/chat/src/policies/plural.ts"
  - "гейт check-chat-editor-schema (часть A) в pnpm lint"
affects: [49-07, 49-14]
tech-stack:
  added: ["@tiptap/core, pm, starter-kit, suggestion, extension-subscript, extension-superscript, extension-text-align: 3.35.0 (точная фиксация)"]
  patterns: ["чистка документа по серверному whitelist с проверкой зеркалом на выходе", "гейт с мутантами по реальному исходнику, якорь count===1"]
key-files:
  created:
    - packages/chat/src/doc/wireDoc.ts
    - packages/chat/src/doc/textToDoc.ts
    - packages/chat/src/doc/plainProjection.ts
    - packages/chat/src/policies/plural.ts
    - ui/scripts/check-chat-editor-schema.mjs
  modified:
    - packages/chat/package.json
    - pnpm-lock.yaml
    - ui/package.json
decisions:
  - "Неизвестный узел или метка даёт ok:false (unknown_node/unknown_mark), а не молчаливое удаление; link без href снимается, текст остаётся"
  - "textToDoc: пустая строка делит абзацы, одиночный перевод строки внутри абзаца даёт hardBreak (две формулировки плана совмещены)"
  - "plural для дробных чисел берёт форму «2-4»; pluralFiles возвращает фразу с числом («3 файла»)"
metrics:
  tasks: 3
  commits: [15b9467f, 53e18cd5, 05e3daf6]
completed: 2026-12-10
---

# Phase 49 Plan 05: клиентский слой документа Summary

toWireDoc приводит getJSON редактора к серверной схеме (whitelist attrs, чистка null, ссылки только с href, GWR-03, нормализация CRLF, слияние соседних text, чипы файлов блоками attachment) и перепроверяет результат зеркалом validateDoc: при отказе документ на сервер не уходит.

## Что сделано

- **Task 1:** семь пакетов TipTap 3.35.0 с точной фиксацией (`-E`), версии 3.35.1/3.35.2 не брались; exports пакета расширены записями `./doc/*`, `./editor/*`, `./render/*`, `./emoji/*`, `./policies/*`. check-workspace-boundaries зелёный.
- **Task 2:** wireDoc.ts (без импортов @tiptap), textToDoc.ts, plainProjection.ts, plural.ts.
- **Task 3:** гейт check-chat-editor-schema: 25 враждебных входов (orderedList type:null, link с target/rel/class, horizontalRule, CRLF, U+202A, U+3164, пустые text, justify, indent 0, heading level 7 и др.), сверка plainProjection с зеркалом на 45 валидных кейсах golden-фикстуры, проверка текста черновика через textToDoc. Selftest: 11 мутантов по реальному wireDoc.ts, каждый краснит гейт; включая перестановку (push id до проверки дубля).

## Deviations from Plan

**1. [Rule 1 - Bug гейта] Мутант «пустые text-узлы остаются» сначала не краснил гейт**
- **Found during:** Task 3 (selftest)
- **Issue:** при слиянии соседей пустой text растворялся в соседнем, мутант был невидим.
- **Fix:** добавлен кейс «пустой text-узел между разными метками».
- **Commit:** 05e3daf6

**2. [Rule 3] Невидимые символы в исходнике гейта** — литералы U+202A/U+3164/U+200B срабатывали на `no-irregular-whitespace`; заменены escape-последовательностями и RegExp из строки.

**3. baseline gate-coverage не менялся.** Новый гейт не использует `_roots.mjs`, check-gate-coverage и check-lint-selftest-wiring остались зелёными без правки baseline (файл из files_modified плана не тронут).

## Проверки

- `pnpm --dir ui lint` зелёный (105 гейтов), `pnpm --dir ui svelte-check` 0 ошибок.
- Гейт check-chat-editor-schema (проверка и selftest) зелёный на Node 24 и на Node 20.11.0.
- check-privacy: 0 нарушений на каждом коммите.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы wireDoc.ts, textToDoc.ts, plainProjection.ts, plural.ts, check-chat-editor-schema.mjs существуют; коммиты 15b9467f, 53e18cd5, 05e3daf6 в git log.
