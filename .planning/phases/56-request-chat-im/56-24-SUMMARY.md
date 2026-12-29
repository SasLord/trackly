---
phase: 56-request-chat-im
plan: 24
subsystem: ui
tags: [chat, requests, menu, info, forward, gate]
requires:
  - phase: 56-13
    provides: "ImMessageAttachment.deleted"
  - phase: 56-09
    provides: "legend, isDesktopAdmin, movedFromRequestId, readOnlyReason = request_closed"
  - phase: 56-21
    provides: "isRequest, openContext"
provides:
  - "canForward и deleteFilesNote у Feed и MessageGroup, canForward в MessageMenuCtx"
  - "note у ForwardModal, filesNote у DeleteMessageModal"
  - "«Информация» для заявки: пояснения галочек и пустые состояния"
  - "ReadOnlyBar: причина request_closed"
  - "authorLabel (policies/author.ts)"
affects: [56-25, 56-26, 56-36]
tech-stack:
  added: []
  patterns:
    - "Гейты меню, «Информации» и пересылки монтируют настоящие компоненты через _component-harness"
key-files:
  created:
    - packages/chat/src/policies/author.ts
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/components/MessageInfoModal.svelte
    - packages/chat/src/components/ForwardModal.svelte
    - packages/chat/src/components/DeleteMessageModal.svelte
    - packages/chat/src/components/ReadOnlyBar.svelte
    - packages/chat/src/components/ReplyQuote.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/editor/AttachmentChips.svelte
    - packages/chat/src/render/MessageMedia.svelte
    - packages/chat/src/policies/messageMenu.ts
    - packages/chat/src/policies/infoPolicy.ts
    - packages/chat/src/policies/forwardPolicy.ts
    - packages/chat/src/policies/feed.ts
    - packages/chat/src/policies/replyPolicy.ts
    - packages/chat/src/stores/edit.svelte.ts
    - packages/chat/src/types.ts
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/check-chat-info.mjs
    - ui/scripts/check-chat-forward.mjs
    - ui/scripts/check-chat-feed.mjs
    - ui/scripts/check-chat-media.mjs
    - ui/scripts/check-chat-reply.mjs
key-decisions:
  - "Сообщение без автора в ленте заявки не правит и не удаляет никто; «Удалить» в режиме расследования для него осталось"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 24: сообщение заявки в ленте Summary

**Метки «из заявки №N», «Пользователь удалён» и «Файл удалён», меню по таблице §6.1, «Информация», «Переслать» и «Удалить» для заявки в тех же компонентах, что и у чата.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `400d98fc` | метки, меню, плитка удалённого файла, `ReadOnlyBar`, строка о файлах в удалении |
| 2 | `effa1ae4` | «Информация» и «Переслать» |

## Проверки

- `check-chat-menu` (72 мутанта), `check-chat-info` (16), `check-chat-forward` (15), `check-chat-media` (31), `check-chat-feed` (29), `check-chat-reply` (12): зелёные в обеих формах, также под Node 20.11.0. Таблица §6.1 (4 столбца, 9 действий) проверяется правым щелчком по настоящим `MessageGroup` и `MessageContextMenu` в подставной DOM.
- `svelte-check` `ui` и `link-ui`: 0 ошибок и предупреждений. Сборка `ui` прошла.
- Все 290 шагов `pnpm --dir ui lint` выполнены по отдельности. Красными были `prettier` (исправлено, повтор зелёный) и два запуска `check-request-statebar`, см. ниже.

## Найдено, не исправлено

**`check-request-statebar` красный, поэтому `pnpm lint` не проходит.** Гейт [C1] ждёт в записи аудита `action: значение`, а `attachment_service.rs:1668` пишет сокращённо `action,`. Строку добавил план 56-13 (`4c7e44c3`), этот план Rust и гейт не менял. Исправить до плана 36: `action: action` clippy не пропустит, поэтому научить гейт сокращённой записи. Её коды он уже собирает по `"custom:attachment_…"`.

## Deviations from Plan

1. **[Rule 3] `Feed.svelte` нет в списке плана:** через него `canForward` и `deleteFilesNote` доходят до группы, иначе плану 25 нечем их передать.
2. **[Rule 2] Чип правки (`AttachmentChips`, `edit.svelte.ts`):** удалённый файл показан как «Файл удалён», без размера и «Вставить в текст». Это просил план 23.
3. **[Rule 2] `replyPolicy.ts`:** полоса ответа и пересобранная цитата не называют удалённый файл и подписывают сообщение без автора, как это делает сервер.
4. **Сообщение без автора в расследовании:** «Изменить» и «Удалить» убраны в ленте при любой роли, а в режиме расследования «Удалить» осталось. §4.1 («ни у кого») и §6.1 («Расследование: да») расходятся; выбрана таблица и D-17, чтобы не отнимать модерацию.
5. **Изменены якоря прежних мутантов** там, где изменился код. Мутант `ForwardModal` со своим `$state` теперь заменяет строку, а не добавляет вторую: компонент компилируется.

## Для следующих планов

- **25:** `Feed` принимает `canForward` и `deleteFilesNote`, `ForwardModal` - `note`. В `MessageInfoModal` передать `conversations={[conversation]}`: без сводки заявка покажет тексты комнаты. `ForwardModal` берёт цели из переданного списка бесед.
- **26:** `canForward` = не десктоп. Тексты: «Получатели увидят сообщение, даже если у них нет доступа к заявке.» и «Файлы останутся во «Вложениях» заявки.»
- **25:** меню, облачко и подтверждение удаления при закрытии заявки сами не закрываются (§7.2): меню лишь теряет пункты.
- Пересылка сообщения с удалённым файлом: пункт есть (§6.1), сервер отказывает, окно пишет «Сообщение нельзя переслать.»

## Не проверено

- Живое приложение: чат заявки ещё не открывается (планы 25, 26, 28). Цвета, отступы и вид плитки не смотрели.
- Удалённая картинка внутри текста в самом редакторе при правке: её рисует узел редактора, он не менялся.
- Rust не менялся, cargo не запускался.
- RCH-04, RCH-05, RCH-11 не отмечены Complete.

## Self-Check: PASSED

`policies/author.ts` и оба коммита на месте.
