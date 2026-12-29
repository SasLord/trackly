---
phase: 56-request-chat-im
plan: 23
subsystem: ui
tags: [chat, requests, composer, mentions, edit, gate]
requires:
  - phase: 56-22
    provides: "лента ветки с событиями"
  - phase: 56-05
    provides: "проверка упоминаний заявки на сервере"
provides:
  - "ThreadPerson, PeopleSource, filterPeopleItems, pickableIndex, mentionSections (policies/mentionList.ts)"
  - "Editor и Composer: mentions, peopleSource"
  - "Composer: placeholder, removedFileHint"
  - "hasRemovedSourceFile (stores/edit.svelte.ts), editErrorText (policies/editPolicy.ts)"
  - "гейт check-chat-mention-people"
affects: [56-25, 56-26]
tech-stack:
  added: []
  patterns:
    - "Подписи групп и тексты про заявку приходят в пакет чата снаружи"
key-files:
  created:
    - ui/scripts/check-chat-mention-people.mjs
  modified:
    - packages/chat/src/policies/mentionList.ts
    - packages/chat/src/policies/editPolicy.ts
    - packages/chat/src/editor/MentionList.svelte
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/editor/extensions/mentionSuggest.ts
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/stores/edit.svelte.ts
    - ui/scripts/check-chat-edit.mjs
    - ui/package.json
key-decisions:
  - "Подпись группы - пункт списка kind 'group': выбор её пропускает, вставка для неё ничего не делает"
  - "Подсказка об убранном файле считается от файлов, с которыми сообщение вошло в правку; уже удалённые не в счёт"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 23: поле ввода ветки Summary

**`Composer` принимает людей для «@» из внешнего источника и показывает их двумя группами без «@все», а при правке предупреждает, что убранный файл исчезнет. О заявках он не знает: подписи и тексты приходят снаружи.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `c479b253` | список «@» с группами, `mentions`, `peopleSource`, `placeholder`, новый гейт |
| 2 | `f2748d8a` | `removedFileHint`, понятный отказ правки, кейсы E17 и E18 |

## Проверки

- `check-chat-mention-people`: зелёный, 14 мутантов пойманы, в том числе четыре из плана (порядок групп, предел 6, «@все» при источнике, выбор подписи).
- `check-chat-edit`: зелёный, 37 мутантов (6 новых). Прежние кейсы не менялись.
- `check-chat-editor-schema` и `check-chat-table`: зелёные; их `--selftest` прошёл после задачи 1.
- Остальные `check-chat-*`, а также `check-thread-events`, `check-lk-*`, `check-gate-coverage`, `check-lint-selftest-wiring`, `check-workspace-boundaries`: 52 гейта, 104 прогона вместе с `--selftest`, все зелёные.
- Под Node 20.11.0 с `--selftest`: `check-chat-mention-people`, `check-chat-edit`.
- `svelte-check` `ui` и `link-ui`: 0 ошибок и предупреждений. eslint, prettier, `link-ui lint`, сборка обоих приложений: чисто.
- `filterMentionItems` не изменена, список комнаты прежний.

## Deviations from Plan

1. **Понятный отказ правки (от плана 05, по просьбе оркестратора).** Если в сообщении упомянут человек, потерявший доступ, тост говорит убрать упоминание. Раньше он советовал попробовать ещё раз, а повтор не помогал. Своего кода у отказа нет, он узнаётся по тексту сервера; гейт сверяет этот текст с `im_service.rs`. Предупреждения до сохранения нет.
2. **`filterPeopleItems` получила четвёртый параметр** - подписи групп: в самом пакете их нет.
3. **`mentions`, `peopleSource` и `placeholder` в `Composer` вошли в коммит задачи 1:** новый гейт проверяет проводку целиком.
4. **`EDIT_ERROR_TEXT` переехал** из `edit.svelte.ts` в `editPolicy.ts`; этот файл в списке плана не значился.
5. **Не менялись** `EditBar.svelte`, `check-chat-menu.mjs` и `gate-coverage.baseline.json`: подсказка стоит под файлами, а не в строке правки; кнопку «Упомянуть» проверяет новый гейт; гейту на `_rune-harness.mjs` строка в baseline не нужна.
6. **Список с группами выше обычного** (306px вместо 264px): шесть человек и две подписи видны без прокрутки. Высота списка комнаты прежняя.

## Для следующих планов

- **25:** в `Composer` передать `mentions`, `peopleSource`, `placeholder={texts.placeholder}`, `removedFileHint={texts.removedFileHint}` и `typingNames`. `roomTitle` оставить `null`. `peopleSource` читается один раз при монтировании, поэтому нужен `{#key}` по беседе.
- **26:** источник строится из `request_chat_people`: `group = involved ? 0 : 1`, порядок сервера сохранить. `groups`: «Участвуют в заявке», «Другие специалисты». `emptyText`: «Никого не найдено среди тех, у кого есть доступ к заявке». `load()` при сбое возвращает `null`, остаётся прежний список; брошенная ошибка обрабатывается так же.
- **26:** список людей перечитывается по кадру `im_changed` этой беседы и по ресинку. Если смена исполнителя или участников такого кадра не даёт, список обновится только при следующем открытии.
- **24:** файл с `deleted: true` при правке показан обычной плиткой; у стёртого навсегда имя пустое.

## Не проверено

- Живое приложение: `Composer` с источником ещё никто не открывает (план 25). Вид групп, стрелки, фокус, экранный диктор и подсказка об убранном файле проверены только политиками, разбором исходника, типами и сборкой.
- Пока список людей не загрузился, «@» показывает текст «Никого не найдено…». В комнатах так же.
- Вставка чипа «@все» из комнаты в поле заявки клиентом не блокируется: отказывает сервер (план 05).
- Полный `pnpm lint` (план 36). Rust не менялся, cargo не запускался.
- RCH-01 не отмечен Complete: им заняты следующие планы.

## Self-Check: PASSED

Созданный файл и оба коммита на месте.
