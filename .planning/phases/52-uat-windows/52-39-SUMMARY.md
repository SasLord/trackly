---
phase: 52-uat-windows
plan: 39
subsystem: chat-moderation-ui
tags: [revisions, download-log, investigation-mode, svelte]
requires: [52-13, 52-16, 52-37]
provides:
  - "RevisionsModal: окно «История правок» чужого сообщения"
  - "setDownloadGuard/allowDownload в packages/attachments: страж скачивания до сохранения"
  - "гейты M24-M26 в check-chat-moderation"
affects: [52-36]
key-files:
  created:
    - ui/src/features/link/moderation/RevisionsModal.svelte
  modified:
    - ui/src/features/link/moderation/ForeignFeed.svelte
    - ui/src/features/link/moderation/foreignFeedStore.svelte.ts
    - ui/src/features/link/moderation/foreignFeedView.ts
    - packages/attachments/src/host.ts
    - packages/attachments/src/AttachmentViewer.svelte
    - ui/scripts/check-chat-moderation.mjs
decisions:
  - "Страж скачивания живёт в host вложений (глобальный реестр), ForeignFeed ставит его при монтировании и снимает при закрытии: saveFile не знает id вложения"
  - "Отказ журнала (любая ошибка) отменяет сохранение файла, просмотр остаётся; 409 тоста не даёт (его уже показал транспорт)"
metrics:
  tasks: 1
  completed: 2026-12-22
---

# Phase 52 Plan 39: история правок, запись скачивания, закрытие ленты Summary

«История правок» открывается из меню чужого сообщения, «Скачать» в просмотре вложения чужой беседы сначала пишет `chatmod_file_download_log`, выключение режима стирает чужие тексты, включая версии правок.

## Что сделано

- **RevisionsModal**: LkModal width 480, версии от новой к исходной, подписи «изменено 5 декабря 2026, 14:40» и «Исходный текст · …», тело через DocView, плитки вложений (открываются в просмотрщике), «Убрано при правке» 12px под убранным, «{имя} · Файл недоступен», спиннер, ошибка с «Повторить», «Закрыть».
- **foreignFeedStore**: `state.revisions`, `openRevisions/closeRevisions/retryRevisions`; `clear()` стирает версии и закрывает окно; 409 при загрузке очищает стор.
- **Скачивание**: `AttachmentViewer.download()` вызывает `allowDownload(id)` до `fetchAttachmentBytes` и сохранения; ForeignFeed регистрирует `logDownload` (ищет сообщение по id вложения в ленте или в открытом окне правок). Просмотр отдельной записи не создаётся.
- **Выключение режима (D-01)**: ForeignFeed регистрирует `registerClear` (закрывает подтверждение, участников, историю правок); InvestigationTab уже сбрасывал беседу и показывал карточку «Режим расследования выключен» с фокусом на «Включить режим» (в этом плане не менялся).
- **Гейт**: M24 (окно, порядок и подписи версий по golden-примерам), M25 (страж пишет в журнал; в `download()` стоит раньше сохранения; отказ отменяет сохранение), M26 (clear стирает версии, registerClear закрывает окна, InvestigationTab сбрасывает беседу). 9 новых мутантов, selftest 55/55. Порог M16 (409 очищает состояние) поднят с 4 до 5 вызовов.

## Deviations from Plan

**1. [Rule 3] Затронут packages/attachments (host.ts, AttachmentViewer.svelte), которых нет в files_modified.** Обёртка saveFile не знает id вложения и сообщение; единственное чистое место для «записи до сохранения» - страж в host вложений. Без него M18 плана нельзя выполнить.

**2. [Нумерация гейта] Правила названы M24-M26, а не M17-M19:** M17 и M18 уже заняты планом 16.

**3. [Решение] Отказ журнала скачивания отменяет сохранение** (план говорил лишь «не блокирует просмотр»): для аудита файл без записи недопустим; просмотр остаётся открытым, показан тост.

**4. InvestigationTab не изменялся:** нужное поведение (сброс беседы, карточка, фокус) уже было; гейт M26 теперь его закрепляет.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет.

## Verification

- `node ui/scripts/check-chat-moderation.mjs --selftest` и без флага; все `ui/scripts/check-*.mjs` (selftest + прогон) без падений; `svelte-check` в ui и link-ui (0 ошибок); eslint и prettier по изменённым файлам; `check-privacy` PASS.
- Полный `pnpm --dir ui lint` не запускался (по правилам оркестратора).
- NOT observed live: окно «История правок», запись скачивания и закрытие ленты не проверялись на стенде или в приложении; просмотрщик вложений поверх окна острова (два модальных слоя, фокус) - на живой UAT (план 52-36).

## Threat Flags

Нет новой поверхности сверх плана (T-52-39-01: clear + гейт M26; T-52-39-02: страж + гейт M25).

## Self-Check: PASSED

Файлы созданы, коммит 1f796ad1 существует.
