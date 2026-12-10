---
phase: 49-rich-editor
plan: 14
subsystem: chat-editor
tags: [tiptap, svelte5, drafts, composer, rte]
requires: [49-04, 49-07, 49-09, 49-10, 49-11, 49-12, 49-13]
provides:
  - Editor.svelte (TipTap, $state.raw, destroy в cleanup)
  - MentionList.svelte, EmojiSuggestList.svelte
  - draftDoc.ts (тело черновика как документ, mergeRestore, canSendDoc-база)
  - Composer на редакторе (компактный вид §9.1)
affects: [49-15, 49-16, 49-17]
key-files:
  created:
    - packages/chat/src/policies/draftDoc.ts
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/editor/MentionList.svelte
    - packages/chat/src/editor/EmojiSuggestList.svelte
  modified:
    - packages/chat/src/stores/drafts.svelte.ts
    - packages/chat/src/stores/pending.svelte.ts
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/PendingMessage.svelte
    - packages/link-design/src/icons.ts
    - ui/scripts/check-chat-drafts.mjs
    - ui/scripts/check-chat-send.mjs
key-decisions:
  - "Тело черновика в сторе остаётся строкой: обёртка документа с отсортированными ключами или прежний текст. Протокол Фазы 48 (stamp, tails, clearedAt, hydrated) не тронут."
  - "Редактор кладёт в стор результат toWireDoc; пустой документ даёт пустую строку; отказ зеркала (too_long) не меняет тело, а длина для счётчика считается по живому JSON."
  - "Файлы-чипы не пишутся в черновик: send(id, {attachmentIds, onSent}); очистка чипов по хуку после подтверждения сервера, pending не импортирует draftFiles."
metrics:
  tasks: 3
  completed: 2026-12-10
---

# Phase 49 Plan 14: сборка редактора Summary

Поле ввода Фазы 48 заменено TipTap-редактором: черновики и отправка идут документом (toWireDoc перед im_send), подключены все расширения планов 09/10, окно эмодзи, чипы файлов, подложка и подсказки @ и «:».

## Что сделано

- **Task 1 (4d50e002).** `draftDoc.ts`: канонизация (сортировка ключей, как у сервера), `bodyToDoc` (text читается через textToDoc), `editorJsonToBody`, `buildSendWire`, `mergeRestore`, `bodyPlain`. `drafts`: `setDoc`, формат put `doc`/`text` по телу, каноническое тело серверных документов, превью сайдбара по проекции, `beginSend(conv, sendBody)`. `pending.send(id, opts)`: toWireDoc до beginSend, при отказе поле не очищается и `chatPending.sendError` несёт «Не удалось подготовить сообщение»; im_send получает `doc`; PendingMessage показывает `previewText`. `composerKeys`: `canSendDoc`, `composerHint`, `counterText`. Гейты: T12 (drafts) и S15 (send) и 9 новых мутантов, включая перестановку очистки поля до проверки документа.
- **Task 2.** `Editor.svelte`: `new Editor` в onMount, `$state.raw`, `destroy` в cleanup; зарегистрированы buildExtensions, Linkify, Paste, PhysicalKeys, Limits, EmojiAutoReplace, EmojiSystem, EmojiSuggest, mentionSuggest (только комната); эмодзи и картинки в тексте получают адреса (Twemoji, превью вложения); Enter/Ctrl+Enter через composerKeyAction, IME-защита; плейсхолдер отдельным слоем (пакет Placeholder не добавлялся). Списки @ и эмодзи со стрелками/Enter/Tab/Esc.
- **Task 3.** `Composer.svelte` без textarea: «Aa» (состояние в хранилище, панель в плане 15), скрепка, смайлик, «@» только при `roomTitle !== null` (D-20), самолётик 32x32, чипы, подложка, вставка файлов из буфера, подсказка по контексту (⌘ на macOS), счётчик с 90% (D-13), рост до 40% высоты области. Добавлены иконки `smile`, `at`.

## Deviations from Plan

- **[Rule 3] Иконки smile/at** добавлены в `icons.ts` (нужных не было).
- **Аватар в списке @ 32 px**, а не 28: Avatar поддерживает только 20/32/40.
- **«@все» разрешён только Автору комнаты** (роль creator): роль администратора клиенту недоступна, окончательно решает сервер.
- **Нет box-shadow у списков подсказок**: токена тени в ДС нет, check-tokens запрещает rgb().
- **Подложка перетаскивания** слушает область беседы, но рисуется в границах композера (позиционируется относительно него).
- Файлы check-chat-drafts/send причёсаны prettier отдельным коммитом после первого.

## Открытый долг

- Набор эмодзи (~135 КБ) не вынесен в ленивую загрузку: он нужен редактору сразу (конверсия, «:»-подсказка); пакет `index` ~2,4 МБ, предупреждение Vite о размере чанка прежнее.
- Ctrl+K (`onLinkShortcut`), панель «Aa» и плавающее меню — план 15; ответ — план 16.
- Chips-only сообщение, не дошедшее до сервера, после сверки вернёт в черновик документ с блоками attachment.

## Проверки

`pnpm --dir ui lint` (полный), `svelte-check` 0/0, `pnpm --dir ui build` зелёные. Гейты drafts/send/pending/pending-behavior/user-scoped-reset/realtime/effects зелёные, selftest drafts и send зелёные под Node 20.11.0.

**Живая проверка в приложении НЕ выполнялась.** Поведение редактора в WebView (IME, вставка Word, Ctrl+V файлов из Проводника — результат зависит от движка, наблюдения нет, подсказки @ и «:», позиционирование списков, рост поля, фокус) — UAT плана 17. Гейты текстовые и доказывают только чистую логику и проводку; рантайм-ошибок рун они не видят.

## Known Stubs

Нет.

## Self-Check: PASSED (после финального lint, см. коммиты)
