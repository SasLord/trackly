---
phase: 49-rich-editor
plan: 12
subsystem: chat-ui
tags: [chat, attachments, drafts, svelte5, runes]
requires: [49-02, 49-04, 49-05]
provides:
  - checkAddFiles (клиентская подсказка лимитов файлов черновика)
  - chatDraftFiles (стор чипов по беседе: addFiles, remove, retry, loadForConversation, readyIds, clearAfterSend)
  - AttachmentChips.svelte, DropOverlay.svelte, filesFromClipboard
affects: [49-14]
tech-stack:
  added: []
  patterns: [серверный источник правды для файлов черновика, охрана формы ответа в модуле без рун]
key-files:
  created:
    - packages/chat/src/policies/attachmentLimits.ts
    - packages/chat/src/stores/draftFiles.svelte.ts
    - packages/chat/src/stores/draftFilesApi.ts
    - packages/chat/src/editor/AttachmentChips.svelte
    - packages/chat/src/editor/DropOverlay.svelte
  modified:
    - packages/chat/src/types.ts
    - packages/chat/package.json
    - pnpm-lock.yaml
    - ui/scripts/check-chat-drafts.mjs
key-decisions:
  - "Пакет чата получил workspace-зависимость на @trackly/attachments (uploadAttachment, rejectLine)"
  - "Чтение списка im_draft вынесено в draftFilesApi.ts с охраной формы ответа: иначе гейт check-store-response-shape [S8] краснит стор"
  - "Клиент не шлёт сигнал прогресса: транспорт не отдаёт долю байтов, полоса 2px бегущая"
requirements-completed: [RTE-08, RTE-04]
duration: ~1 ч
completed: 2026-12-10
---

# Phase 49 Plan 12: файлы черновика Summary

Клиентский слой файлов черновика чата: политика лимитов 10 файлов и размера, стор чипов с загрузкой не более чем по 3 и восстановлением с сервера, чипы 200x48 и подложка перетаскивания.

## Что сделано

- **Task 1.** `checkAddFiles`: размер и пустота проверяются раньше количества, лишние сверх лимита с учётом уже загруженных отклоняются кодом `too_many`. Гейт `check-chat-drafts` расширен кейсами T11 и четырьмя мутантами (27 мутантов красные). Проверено под Node 20.11.0 и 24.
- **Task 2.** Стор `chatDraftFiles`: D-03 (серверный список `im_draft`, без браузерного хранилища), D-04 (крестик удаляет вложение на сервере, отправка очищает локально), ресинк перечитывает файлы открытой беседы, сброс при смене пользователя.
- **Task 3.** `AttachmentChips` (иконка, имя, размер, крестик, прогресс, ошибка с «Повторить», «Вставить в текст» / «В тексте» для картинок, D-05) и `DropOverlay` (подложка `--lk-overlay`, рамка 2px пунктиром, `filesFromClipboard`).

## Deviations from Plan

**1. [Rule 3 - Blocking] Зависимость @trackly/attachments у пакета чата**
- Причина: стор импортирует `uploadAttachment`/`rejectLine`, а в `packages/chat/package.json` зависимости не было. Добавлена workspace-ссылка, `pnpm install --offline`, обновлён lockfile. Новых внешних пакетов нет.

**2. [Rule 3 - Blocking] Гейт check-store-response-shape [S8]**
- Причина: стор на рунах, зовущий `attachments.list`, краснил гейт. Чтение вынесено в `draftFilesApi.ts` (без `$state`) с охраной формы ответа (`items` — массив, поля id/имя/размер проверяются). Реестр гейта не менялся.

**3. [Rule 1 - Bug] Токен-гейт**
- Hex `#fff` в подложке заменён на пилюлю `--lk-surface` с `--lk-text`.

Чипы, отклонённые клиентом, показываются как чипы с ошибкой (D-01), «Повторить» у них нет (нечего повторять; `canRetry`).

## Known Stubs

Нет. Монтаж в Composer и сборка редактора — план 14.

## Верификация

`pnpm --dir ui lint` (полный), `pnpm --dir ui svelte-check`, `pnpm --dir ui build` зелёные; `check-user-scoped-reset`, `check-workspace-boundaries`, `check-store-response-shape` зелёные. Поведение в WebView (drag-and-drop, вставка из буфера, вид чипов) не проверено: UNVERIFIED до UAT (план 17).

## Commits

- c69ae312 feat(49-12): attachmentLimits и гейт T11
- 097a9bba feat(49-12): стор draftFiles
- bb257d6a feat(49-12): AttachmentChips и DropOverlay

## Self-Check: PASSED
