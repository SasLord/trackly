---
phase: 52-uat-windows
plan: 49
subsystem: chat-moderation
tags: [trackly-link, moderation, investigation, svelte, gates, d-25]
requires:
  - phase: 52-uat-windows (планы 52-45..52-48, 52-52)
    provides: "ForeignFeedBody, тексты, createPagedList, ModTable, каркас «Модерации»"
provides:
  - "вкладка «Расследование» в Link: режим, список бесед, промежуточный экран, чужая лента"
  - "проп disabled у ForeignFeedBody; foreignDisabled у MessageGroup и MessageContextMenu"
  - "ModBadge - общие метки таблиц «Модерации» в Link"
  - "правила LM13-LM15 гейта check-link-moderation"
affects: ["52-35", "52-36"]
key-files:
  created:
    - link-ui/src/components/moderation/ConversationsList.svelte
    - link-ui/src/components/moderation/OpenConversationCard.svelte
    - link-ui/src/components/moderation/ForeignFeedScreen.svelte
    - link-ui/src/components/moderation/ModBadge.svelte
  modified:
    - link-ui/src/components/moderation/InvestigationTab.svelte
    - link-ui/src/components/moderation/ModerationScreen.svelte
    - link-ui/src/components/moderation/RoomsTab.svelte
    - link-ui/scripts/check-link-moderation.mjs
    - packages/chatmod/src/ForeignFeedBody.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/link-design/src/LkMenu.svelte
    - ui/scripts/check-chat-moderation.mjs
key-decisions:
  - "Без связи пункты меню сообщения видны, но неактивны (а не убраны): для этого проп проведён до MessageContextMenu"
  - "После восстановления связи открытая чужая лента перечитывается по moderation.reload; записи в журнал это не создаёт"
  - "Список бесед монтируется только при включённом режиме, поэтому после повторного включения читается заново без list.reset()"
  - "Фильтр «Тип» работает по загруженным строкам: пока он включён, страницы дочитываются"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 49: «Расследование» и чужая лента в Link (D-25) Summary

В «Модерации» Link заработала последняя вкладка: карточка режима с подтверждением без причины,
список бесед с меткой «Чужая беседа», промежуточный экран, чужая лента на общей `ForeignFeedBody` с
меню, «Информацией», «Историей правок», удалением и скачиванием с записью в журнал. Своя беседа
открывается на экране чата Link. `conversationOpen` вызывается в `link-ui/src` ровно в одном месте.

Статусы ADM-04, ADM-05 этот план не меняет: их ставит план 52-36 по живой проверке. Приложение не
запускалось, вид вкладки и ленты глазами не проверен.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | b9e3d449 | режим, список бесед, промежуточный экран, `ModBadge` |
| 2 | f17fa5d8 | `ForeignFeedScreen`, `disabled` у ленты, правила LM13-LM15 |

## Проверки

| Команда | Результат |
|---------|-----------|
| `check-link-moderation --selftest` | 54 мутанта пойманы, в том числе LM13-LM15 |
| `pnpm --dir link-ui lint`, `svelte-check`, `build` | код 0 |
| `pnpm --dir ui svelte-check`, `build` | код 0 |
| `pnpm --dir ui lint` | код 0 (вся цепочка, после последней правки) |
| `check-chat-moderation --selftest` | 78 мутантов |
| корневые гейты: приватность и selftest, write-site, изоляция релиза, слова канала, selftest прототипа | код 0 |
| `grep -rn "conversationOpen(" link-ui/src` | одно место |

cargo не запускался: Rust не менялся. Рун-харнессы не добавлялись и не менялись.

## Отклонения от плана

**1. [Rule 2] «Неактивны», а не скрыты.** Проп `disabled` у `ForeignFeedBody` проведён через
`MessageGroup` до `MessageContextMenu` (файлы вне `files_modified`). Trackly его не передаёт.

**2. [Rule 1] `LkMenu` с одними неактивными пунктами не брал фокус**, и Esc его не закрывал
(удалённое или пустое по тексту сообщение без связи). Фокус теперь уходит на само меню.

**3. [Rule 3] Якорь мутанта `m18-foreign`** в `ui/scripts/check-chat-moderation.mjs` перестал
совпадать после переноса атрибутов `MessageGroup` на отдельные строки; якорь обновлён, правило не
менялось.

**4. `ModBadge.svelte`** вместо копии стилей `.lk-badge` из `RoomsTab` (замечание 52-48).

## Для живой проверки (52-35)

- Фокус: после включения режима - в поиске бесед; на промежуточном экране - на заголовке, Enter
  беседу не открывает; Esc и «Назад» возвращают фокус на название, поиск и прокрутка целы.
- Одно нажатие «Открыть беседу» - одна запись журнала, в том числе при быстром двойном щелчке.
- Чужая лента: прочтения, черновики, счётчики и открытая беседа чата Link не меняются.
- Меню, «Информация», «История правок», «Удалить»; «Участники» поверх ленты.
- Картинки и файлы чужой беседы открываются; «Скачать» даёт системное окно и запись в журнале; путь
  UNC - «Открыть в Проводнике».
- Обрыв связи: пункты меню, кроме «Копировать текст», неактивны; после возврата лента перечиталась.
- Автовыключение режима и трей: чужое исчезает.
- Ширина 720px: путь в полосе скрыт, таблица прокручивается внутри рамки; темы и направления А/Б/В.

## Known Stubs

Нет.

## Self-Check: PASSED

- Созданные файлы на месте; коммиты b9e3d449 и f17fa5d8 есть в истории.
