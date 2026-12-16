---
phase: 51-link
plan: 03
subsystem: ui-packages
tags: [transport, attachments, link]
requires: []
provides: [setApiTransport, AttachmentsHost.uploadCommand, AttachmentsHost.fileUrl]
affects: [packages/transport, packages/attachments]
key-files:
  modified:
    - packages/transport/src/client.ts
    - packages/attachments/src/host.ts
    - packages/attachments/src/api.ts
    - ui/scripts/check-transport-tauri.mjs
requirements: [LNK-01]
completed: 2026-12-17
---

# Phase 51 Plan 03: внедряемые транспорт и хост вложений Summary

setApiTransport во внедряемой Tauri-ветке apiCall и необязательные uploadCommand/fileUrl в AttachmentsHost; поведение Trackly по умолчанию не изменено.

## Выполнено

- Задача 1: `setApiTransport` в client.ts (null = прежний `invoke(name, args)`); разбор ошибок и хуки 401/403 общие для обеих веток. Гейт check-transport-tauri: кейсы C5 (внедрение, хук) и C6 (сброс), мутант «внедрение игнорируется» (11 мутантов красные).
- Задача 2: `uploadCommand()` и `fileUrlOverride()` в host.ts; api.ts использует их в `uploadAttachment` и `attachmentUrl`. Литерал `'attachments_upload'` остался только по умолчанию в host.ts.

## Проверка

check-transport-tauri (боевой и --selftest), check-transport-hooks, check-chat-file-transfer, svelte-check (0 ошибок), `pnpm --dir ui lint` зелёные.

## Отклонения

Prettier-форматирование check-transport-tauri.mjs (требовал lint). Иначе по плану.

## Self-Check: PASSED
