---
phase: 52-uat-windows
plan: 10
subsystem: chat-moderation-client
tags: [foreign-feed, injected-handlers, message-menu, readonly-bar, gate]
requires: [52-02, 52-08]
provides:
  - "режим foreign у MessageGroup, PinnedBar, ReplyQuote, MessageInfoModal, MembersPanel: внедряемые обработчики, общие сторы и getChatHost() не читаются"
  - "messageMenuItems: ветка foreign (состав §5.5) и id history"
  - "вид удалённого сообщения в чужой ленте (D-04)"
  - "ReadOnlyBar variant=inspect и иконка eye"
  - "типы ForeignHandlers, ForeignInfoSource, ForeignMember в packages/chat/src/host.ts"
affects: [52-11, 52-13]
key-files:
  modified:
    - packages/chat/src/host.ts
    - packages/chat/src/types.ts
    - packages/chat/src/policies/messageMenu.ts
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/components/PinnedBar.svelte
    - packages/chat/src/components/ReplyQuote.svelte
    - packages/chat/src/components/MessageInfoModal.svelte
    - packages/chat/src/components/MembersPanel.svelte
    - packages/chat/src/components/ReadOnlyBar.svelte
    - packages/link-design/src/icons.ts
    - ui/scripts/check-chat-moderation.mjs
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/check-chat-shell.mjs
    - ui/scripts/fixtures/chat-menu/cases.json
decisions:
  - "Заслон устроен так, чтобы его проверял текст: каждое объявление скрипта, зовущее общий стор или getChatHost(), обязано упоминать foreign (охрана return или тернар); объявления foreign* не зовут их вовсе; разметка обращается к ним только рядом с foreign; DeleteMessageModal только под !foreign"
  - "Тело удалённого: ImMessage.deletedBody (документ JSON) читается в foreign через тот же DocView, при его отсутствии bodyJson; поля deletedAtUtc, deletedByAdmin, deletedBody добавлены в ImMessage как необязательные, обычная лента их не шлёт"
  - "«Копировать текст» в foreign локален (буфер обмена, сторов не касается), остальные пункты только из ForeignHandlers; нет обработчика: пункта нет"
  - "Новые пункты и поведение чужой ленты не меняют обычную: состав messageMenuItems без foreign прежний (кейс «История правок нет даже у изменённого» в фикстуре), snippet live в MessageGroup не добавляет узлов DOM"
metrics:
  tasks: 3
  commits: 3
  completed: 2026-12-22
---

# Phase 52 Plan 10: компоненты чата в режиме «чужая лента» Summary

Готовые компоненты чата безопасно переиспользуются в чужой ленте: действия приходят только снаружи, меню и удалённое сообщение выглядят по макету, вместо редактора есть полоса «Только просмотр · режим расследования»; обычный чат не изменился.

## Commits

- 0a1e8943: foreign-режим пяти компонентов, ForeignHandlers, гейт [F1]
- 59f8a46b: ветка меню foreign и вид удалённого
- 7a4ed27a: ReadOnlyBar variant=inspect, иконка eye, гейт [F2]

## Что сделано

- **Task 1.** `foreign = false` и внедряемые обработчики у MessageGroup (меню info/history/delete, переход по цитате), PinnedBar (onJump, «Открепить» нет), ReplyQuote (onJump, без него цитата не кликается), MessageInfoModal (`foreignSource` с данными снаружи), MembersPanel (`foreignMembers`; без «Добавить», меню строк, подтверждений и «Покинуть комнату»; стор участников и подписка на кадры не трогаются). Реакции в foreign видны, `interactive=false`; «Ответить» и «☺+» нет.
- **Task 2.** `messageMenuItems` с `foreign`: обычное `[копировать, разделитель, информация, история (если правилось), разделитель, удалить]`, удалённое `[копировать, история]`, системная строка пусто. MessageContextMenu передаёт `foreign` и признак правки, облачка реакций в foreign нет. Удалённое в MessageGroup: строка метки (trash 12, «Удалено» 600, « · 05.12.2026 14:40», « · удалил администратор») и содержимое на `--lk-sunken`, `--lk-radius-md`, padding 8px 12px.
- **Task 3.** `ReadOnlyBar variant="inspect"` (иконка eye, `role="status"`, точный текст), в `icons.ts` добавлена только `eye`.

## Гейты

- check-chat-moderation: [F1] (5 мутантов: прямой вызов deleteMessage в foreign-обработчике, снятый заслон reply(), DeleteMessageModal без !foreign, getChatHost в MembersPanel, снятый заслон «Открепить») и [F2] (2 мутанта); selftest 21/21.
- check-chat-menu: 9 новых кейсов фикстуры (все строки таблицы §5.5 и «обычная лента без истории правок»), 5 новых мутантов; selftest 36/36. Якоря существующих мутантов сохранены (анкер «Удалить»+danger остался уникальным, `menuMsg` разделён на `liveMenuMsg`/`foreignMenuMsg`).
- check-chat-shell: регулярки L5 и якорь мутанта обновлены под новую форму `members`/`own` в MembersPanel, смысл сверки состава с беседой сохранён; selftest 17/17.
- Прогнано зелёным: все `check-chat-*.mjs` (без selftest), selftest для moderation, reply, pin, info, reactions, render-safety, shell, menu; check-lk-island, check-lk-tokens, `ui` svelte-check (0 ошибок/предупреждений), link-ui svelte-check, link-ui build, `pnpm --dir link-ui lint`, check-privacy.
- eslint по `ui/scripts/*` выдал 2 замечания в check-chat-moderation.mjs, оба прежние (план 06); см. deferred-items.md. Файлы `packages/*` eslint из `ui` не охватывает (вне базового пути), форматирование prettier проверено.
- Полный `pnpm --dir ui lint` не запускался (по правилам оркестратора; шёл поштучно по затронутым гейтам).

## Deviations from Plan

**1. [Rule 3 - блокировка] Правки вне перечня файлов.** `packages/chat/src/types.ts` (поля `deletedAtUtc`, `deletedByAdmin`, `deletedBody` у ImMessage), `ui/scripts/check-chat-shell.mjs` и `ui/scripts/fixtures/chat-menu/cases.json` (якоря и кейсы гейтов, читающих изменённые файлы).

**2. [Rule 1 - нюанс] «Копировать текст» в foreign не приходит снаружи.** Это локальное действие с буфером обмена, не обращающееся к сторам; оно доступно всегда, где у сообщения есть текст. Остальные пункты показываются только при переданном обработчике.

**3. Формат deletedBody.** DTO несёт строку; принято, что это документ JSON (так его кладёт `deleted_body_on`), при непарсируемом значении показывается `bodyText`. Отображение строится на стороне плана 13 (ленты), который отдаёт `deletedBody` в ImMessage.

## Checkpoints

Нет.

## Known Stubs

Нет: новые пропсы по умолчанию выключены (`foreign = false`), потребитель появится в плане 13 (чужая лента).

## Deferred Issues

- `check-chat-edit.mjs --selftest`: CRASH якоря в `stores/messages.svelte.ts` (не тронут, раньше плана 10). Записано в deferred-items.md.

## Threat Flags

Нет новой поверхности: сети и маршрутов не добавлено.

## Self-Check: PASSED

Коммиты 0a1e8943, 59f8a46b, 7a4ed27a на месте; файлы плана изменены; текст «Только просмотр · режим расследования» ровно один раз в ReadOnlyBar.svelte; слова «Создатель» в изменённых файлах нет; `{@html}` в MessageGroup нет.
