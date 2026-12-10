---
phase: 49-rich-editor
plan: 13
subsystem: chat-render
tags: [svelte, chat, render, security, gates]
requires: [49-05, 49-06, 49-08, 49-09, 49-11]
provides:
  - рендер документа сообщения без innerHTML (DocView)
  - подтверждение ссылок и UNC/file (LinkConfirm, IN-01)
  - блок кода с копированием, чипы упоминаний, эмодзи-картинки, вложения по attachments[]
  - mediaPreview (D-06) и гейты check-chat-preview / check-chat-render-safety
affects: [49-14, 51]
tech-stack:
  added: []
  patterns: [рекурсивный компонент через self-import, греп-гейт с мутациями и перестановкой]
key-files:
  created:
    - packages/chat/src/render/DocView.svelte
    - packages/chat/src/render/CodeBlockView.svelte
    - packages/chat/src/render/LinkConfirm.svelte
    - packages/chat/src/render/MessageMedia.svelte
    - packages/chat/src/render/copyText.ts
    - ui/scripts/check-chat-render-safety.mjs
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/host.ts
    - packages/chat/src/types.ts
    - packages/chat/src/policies/preview.ts
    - ui/scripts/check-chat-preview.mjs
    - ui/package.json
    - scripts/fixtures/chat-preview/cases.json
key-decisions:
  - "Задачи 1 и 2 закоммичены вместе: DocView импортирует MessageMedia, раздельно они не собираются."
  - "Запасной путь копирования вставляет textarea в .lk-root, а не в document.body (гейт check-lk-island)."
  - "Внешний контейнер текста сообщения стал div вместо p: внутри документа есть блочные элементы."
  - "--lk-mention-soft в токенах нет: чип «моё» берёт его с запасным значением из --lk-accent."
requirements-completed: [RTE-01, RTE-02, RTE-03, RTE-04, RTE-05, RTE-07, RTE-08]
duration: ~50 мин
completed: 2026-12-10
---

# Phase 49 Plan 13: рендер сообщения Summary

Читатель видит форматированное сообщение (списки, цитаты, заголовки, метки, код, чипы @, эмодзи Twemoji, вложения) без единого innerHTML; ссылки на UNC и file:// не имеют href и открываются только через диалог с полным адресом.

## Что сделано

- DocView: рекурсивный рендер по `type`; web/mail ссылка это `<a href target=_blank rel="noopener noreferrer" title>`, при расхождении текста и адреса (needsLinkConfirm) клик перехватывается диалогом; UNC/file это `<span role="link">` без href. Эмодзи 20 px, при 1-3 без текста 32 px, alt равен символу.
- LinkConfirm: полный адрес, «Скопировать путь», при наличии хоста `openPath` «Открыть в Проводнике», `openExternal` для web. В host.ts оба метода необязательные.
- CodeBlockView: моноширинный без подсветки, «Скопировать код», подпись «Скопировано» 2 с; copyText с запасным путём через execCommand.
- MessageMedia: метаданные только из attachments[]; id без записи даёт «Файл недоступен» без запроса; image в тексте до 360x240, картинки блоков сеткой, файлы плитками 280x56; просмотр через существующий AttachmentViewer.
- MessageGroup: DocView при валидном `bodyJson`, иначе прежний `bodyText`.
- preview.ts: `mediaPreview` (зеркало Rust `media_preview`), previewLine использует его при пустом тексте и известных вложениях. В фикстуру добавлен кейс «длинное имя у картинки»; Rust-тест фикстуры зелёный.
- Гейты: check-chat-preview (+4 мутанта, включая перестановку усечения и проверки картинки; всего 13), check-chat-render-safety (6 мутантов: {@html}, innerHTML, href у UNC, нет rel, расширенное условие, перестановка веток). Оба подключены в `pnpm lint`; проходят под Node 20.11.0.

## Deviations from Plan

**1. [Rule 3 - Blocking] Задачи 1 и 2 одним коммитом.** Причина указана в key-decisions.

**2. [Rule 1 - Bug] check-lk-island запретил document.body в copyText.** Запасной textarea перенесён в `.lk-root`.

**3. [Rule 2] `<p class="text">` заменён на `<div>`**: вложенные блоки в `<p>` невалидны.

## Known Stubs

Нет. `openExternal`/`openPath` необязательны, их подставит Link в Фазе 51; в браузере работают window.open и «Скопировать путь».

## Для UAT (не проверено в приложении)

Поведение ссылок, диалога, копирования по http в LAN и просмотра вложений проверяется только живой UAT (план 17); гейты текстовые.

## Self-Check: PASSED
