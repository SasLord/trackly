---
phase: 52-uat-windows
plan: 45
subsystem: chat-moderation
tags: [refactor, svelte, moderation, texts, gates, d-25]
requires:
  - phase: 52-uat-windows (план 52-44)
    provides: "пакет @trackly/chatmod: стор чужой ленты, modApi, стор режима, RevisionsModal"
provides:
  - "@trackly/chatmod/ForeignFeedBody.svelte: чужая лента без LkRoot и без полосы (props opened, onToast, bindable refreshing; экспорт refresh())"
  - "@trackly/chatmod/texts: тексты вкладок, окон, подтверждений, пустых состояний, ошибок и тостов «Модерации»"
affects: ["52-46..52-52", "52-35", "52-36"]
key-files:
  created:
    - packages/chatmod/src/ForeignFeedBody.svelte
    - packages/chatmod/src/texts.ts
  modified:
    - packages/chatmod/package.json
    - ui/src/features/link/moderation/ (9 компонентов)
    - ui/scripts/check-chat-moderation.mjs
key-decisions:
  - "Флаг foreignFeedUi, registerClear и страж скачивания живут в теле ленты: у Link они работают без своего кода"
  - "Строки из *View.ts (TEXT_RETRY, ARCHIVE_LABEL, ASSIGN_LABEL, UNARCHIVE_LABEL, SHOW_HINT и др.) остались на месте и в texts.ts не продублированы"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 45: общее тело чужой ленты и тексты «Модерации» (D-25) Summary

Чужая лента разделена на общее тело `ForeignFeedBody` в `@trackly/chatmod` и обёртку Trackly
(полоса, остров `LkRoot`, настройки направления, тосты kit). Тексты экранов «Модерации» собраны в
`packages/chatmod/src/texts.ts`.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Приложение не запускалось: неизменность вида и поведения Trackly подтверждена только гейтами,
svelte-check и сборкой.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | dc5a7958 | `ForeignFeedBody`, обёртка `ForeignFeed`, гейты M15, M18, M24-M26 |
| 2 | aadb0ea2 | `texts.ts`, компоненты на константах, гейты текстов и M27 |

## Перенесённые константы (88)

Все значения сверены скриптом с исходниками до переноса: каждое есть там дословно.

- Подвкладки: `MODERATION_LABEL`, `TAB_DELETED`, `TAB_ROOMS`, `TAB_INVESTIGATION`, `TAB_JOURNAL`.
- Общие: `CANCEL_BUTTON`, `BACK_BUTTON`, `LOADING_MORE`, `LOAD_MORE_FAILED`, `NOTHING_FOUND`,
  `NOTHING_FOUND_BODY`, `FILTER_ALL`, `COL_CONVERSATION`, `COL_ACTIONS`, `BADGE_ARCHIVED`.
- Режим: `ENABLE_BUTTON`, `ENABLE_CONFIRM_TITLE`, `ENABLE_CONFIRM_TEXT`, `TOAST_ENABLE_FAILED`,
  `MODE_CHECK_FAILED`, `MODE_AUTO_OFF_NOTE`, `MODE_OFF_TITLE`, `MODE_OFF_TEXT`.
- Список и промежуточный экран: `CONV_SEARCH`, `CONV_KIND_FILTER`, `COL_PARTICIPANTS`,
  `COL_LAST_MESSAGE`, `CONV_LOAD_FAILED`, `CONV_EMPTY`, `FOREIGN_BADGE`, `OPEN_TITLE`,
  `OPEN_BUTTON`, `TOAST_OPEN_LOGGED`, `TOAST_OPEN_FAILED`, `openConversationLine()`,
  `openParticipantsLine()`.
- Чужая лента: `BACK_TO_LIST`, `REFRESH_BUTTON`, `MEMBERS_BUTTON`, `FEED_LABEL`,
  `DELETE_CONFIRM_TITLE`.
- Удалённые: `DELETED_SEARCH`, `COL_AUTHOR`, `COL_DELETED_AT`, `COL_ATTACHMENTS`,
  `DELETED_LOAD_FAILED`, `DELETED_EMPTY`, `DELETED_EMPTY_BODY`, `SHOW_BUTTON`, `HIDE_BUTTON`,
  `MESSAGE_LOAD_FAILED`, `DELETED_TEXT_LABEL`, `PURGE_BUTTON`, `PURGE_CONFIRM_TITLE`,
  `PURGE_CONFIRM_TEXT`, `TOAST_PURGED`, `TOAST_ALREADY_PURGED`, `TOAST_PURGE_FAILED`.
- Комнаты: `ROOMS_SEARCH`, `ROOMS_STATE_FILTER`, `COL_ROOM`, `COL_MEMBER_COUNT`, `COL_STATE`,
  `ROOMS_LOAD_FAILED`, `ROOMS_EMPTY`, `ROOMS_EMPTY_BODY`, `NO_AUTHOR_BADGE`,
  `roomActionsLabel()`, `ARCHIVE_CONFIRM_TITLE`, `archiveConfirmText()`, `TOAST_ARCHIVED`,
  `TOAST_ARCHIVE_FAILED`, `TOAST_UNARCHIVED`, `TOAST_UNARCHIVE_FAILED`, `TOAST_ROOM_CHANGED`,
  `ASSIGN_BUTTON`, `AUTHOR_FIELD`, `NEW_AUTHOR_FIELD`, `AUTHOR_PLACEHOLDER`,
  `PEOPLE_LOAD_FAILED`, `TOAST_AUTHOR_ASSIGNED`, `TOAST_ASSIGN_FAILED`.
- Журнал: `COL_WHEN`, `COL_WHO`, `COL_ACTION`, `JOURNAL_LOAD_FAILED`, `JOURNAL_EMPTY`,
  `JOURNAL_EMPTY_BODY`.

## Гейт check-chat-moderation

Мутантов: 65 до плана, 70 после задачи 1, 77 после задачи 2. Ни одно правило не удалено и не
ослаблено; минимум файлов пакета поднят с 9 до 11.

- M15, M18, M24-M26 проверяют тело ленты, а правила про полосу и остров - обёртку. Новые мутанты:
  остров без `LkRoot`, «Обновить» мимо тела, нет `bind:refreshing`, не передан `onToast`, токены
  `--tr-*` в теле.
- M4, M5, M9, M12, M14, M18, M21, M26 требуют строку ровно один раз в `texts.ts` и константу в
  компоненте. Мутант «строка подтверждения изменена в texts.ts» краснеет.
- M8 и M15 дополнительно ловят подписи действий, принесённые константами из `texts.ts`.
- Новое правило M27: в компонентах модерации и в теле ленты нет набранных русских строк.

## Прогоны

- `pnpm --dir ui lint`, `pnpm --dir link-ui lint` - код 0;
- `svelte-check` ui (`--fail-on-warnings`) и link-ui - 0 ошибок, 0 предупреждений;
- `pnpm --dir ui exec vite build`, `pnpm --dir link-ui build` - код 0;
- `check-workspace-boundaries` - PASS; `grep -c LkRoot` в теле ленты - 0;
- корневые гейты: приватность и её selftest, write-site, изоляция релиза, слова канала,
  `check-prototype --selftest` - код 0. Строгие шаги замороженного прототипа не запускались:
  прототип не менялся.

cargo не запускался: Rust не менялся.

## Отклонения от плана

1. **[Rule 3] `exports` пакета.** В `packages/chatmod/package.json` добавлен
   `./ForeignFeedBody.svelte` (файла нет в списке плана). Коммит dc5a7958.
2. **[Rule 3] eslint.** `no-useless-assignment` не видит чтение `refreshing` через
   `bind:`; поставлено точечное отключение с пояснением. Коммит aadb0ea2.
3. **[Rule 2] Гейты сверх плана.** Кроме M4, M9, M18, M21 переписаны M5, M12, M14, M26 (они тоже
   искали дословный текст) и добавлено M27. Коммит aadb0ea2.

## Для следующих планов (Link)

- Тело ленты монтируется внутри `LkRoot` клиента. Полоса, «Обновить» (`bind:this` + `refresh()`,
  `bind:refreshing`) и `onToast(kind, text)` - на стороне клиента.
- Тело использует компоненты чата в режиме foreign и `setDownloadGuard`; свойства `disabled` для
  офлайна у него нет (его при необходимости добавляет 52-49).
- В `texts.ts` не попали строки вне каталога модерации: текст баннера режима в `Layout.svelte`
  («Режим расследования включён» и кнопка выключения) и вкладка «Модерация» в `LinkPage.svelte`.
  Плану 52-46 (баннер Link) стоит вынести текст баннера в `texts.ts` и перенацелить M1.
- «Закрыть» в `RevisionsModal` осталась в самом компоненте: он уже общий.
- `PATH_TEXT` в `foreignFeedView` - путь Trackly («Link · Модерация · Расследование»); у Link по
  плану 52-49 путь другой.

## Known Stubs

Нет.

## Self-Check: PASSED

- `packages/chatmod/src/ForeignFeedBody.svelte` и `packages/chatmod/src/texts.ts` существуют.
- Коммиты dc5a7958 и aadb0ea2 есть в истории.
