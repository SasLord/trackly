---
phase: 52-uat-windows
plan: 46
subsystem: chat-moderation
tags: [trackly-link, moderation, svelte, gates, d-25]
requires:
  - phase: 52-uat-windows (планы 52-43, 52-44, 52-45)
    provides: "транспорт chatmod_* и событие link-window-hidden; пакет @trackly/chatmod; тексты «Модерации»"
provides:
  - "link-ui/src/lib/moderation.svelte.ts: состояние экрана, followLinkState, startModeration, очистка, openOwnConversation"
  - "экран «Модерация» в Link (пункт меню, полоса «К чату», четыре вкладки-каркаса, баннер режима)"
  - "clearLoaded() в @trackly/chatmod/modeStore.svelte"
  - "MODE_BANNER_TEXT, MODE_BANNER_OFF_BUTTON, TOAST_DISABLE_FAILED, FORBIDDEN_TOAST в @trackly/chatmod/texts"
  - "необязательный проп icon у LkCallout"
  - "гейт check-link-moderation (LM1-LM6, LM18); кейсы S6-S9 в check-mode-sync-effect"
affects: ["52-47", "52-48", "52-49", "52-52", "52-35", "52-36"]
key-files:
  created:
    - link-ui/src/lib/moderation.svelte.ts
    - link-ui/src/components/moderation/ (ModerationScreen, ModBanner, четыре вкладки)
    - link-ui/scripts/check-link-moderation.mjs
  modified:
    - link-ui/src/App.svelte
    - link-ui/src/components/AccountMenu.svelte
    - link-ui/src/components/ChatView.svelte
    - link-ui/src/lib/chatHost.ts
    - link-ui/package.json
    - packages/chatmod/src/modeStore.svelte.ts
    - packages/chatmod/src/texts.ts
    - packages/link-design/src/LkCallout.svelte
    - ui/src/features/layout/Layout.svelte
    - ui/scripts/check-mode-sync-effect.mjs
    - ui/scripts/check-chat-moderation.mjs
    - ui/scripts/_rune-harness.mjs
key-decisions:
  - "Пока окно в трее, тело вкладки не смонтировано (спиннер): чужих текстов нет в DOM, при показе вкладка монтируется и читает заново"
  - "После ролевого 403 пункт не возвращается, пока связь не переподключится или не будет нового входа"
  - "setModToast вызывается в installLinkChatHost (ставится при инициализации ChatView, до первой сверки), а не в main.ts"
requirements-completed: []
metrics:
  tasks: 3
  completed: 2026-12-23
---

# Phase 52 Plan 46: каркас «Модерации» в Link (D-25) Summary

У администратора в меню учётной записи Link появился пункт «Модерация»: отдельный экран с четырьмя
вкладками, баннер режима, сверка режима и очистка чужих данных. Вкладки пока пустые.

Статусы ADM-03..06 этот план не меняет: их ставит только план 52-36 по живой проверке.
Приложение не запускалось, вид экрана глазами не проверен.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | bcb4d406 | `moderation.svelte.ts`, хуки транспорта и тост, `clearLoaded`, поведенческий гейт R-1 |
| 2 | e85b3ed2 | пункт меню, экран, вкладки, баннер, offline и трей |
| 3 | 1efd7a95 | гейт `check-link-moderation`, подключён в `lint` link-ui |

## Проверки

| Команда | Результат |
|---------|-----------|
| `pnpm --dir ui lint` | код 0 |
| `pnpm --dir link-ui lint` | код 0 |
| svelte-check ui и link-ui (`--fail-on-warnings`) | код 0 |
| сборки ui и link-ui | код 0 |
| `check-mode-sync-effect` с `--selftest` и без, Node 24 и 20.11.0 | PASS, 8 мутантов |
| `check-link-moderation --selftest` | 18 мутантов пойманы |
| корневые гейты (приватность, изоляция релиза, слова канала, прототип Link) | код 0 |

cargo не запускался: Rust не менялся.

## Отклонения от плана

**1. [Rule 3] Стенд рун не видел `link-ui/src`**
`_rune-harness.mjs` получил параметр `roots`, а мутанты - поля `also` и `notExpect`. Внешний `untrack`
в Link сам по себе перекрыт внутренним в `startModeSync`, поэтому мутант «без untrack» снимает оба
слоя, а отдельный мутант доказывает, что внешний слой держит эффект без внутреннего. Коммит bcb4d406.

**2. [Замечание 52-45] Текст баннера перенесён в `texts.ts`**
`Layout.svelte` Trackly берёт его оттуда же; правило M1 переписано и получило мутант. Коммит e85b3ed2.

**3. [Rule 3] `ChatView.svelte` вне `files_modified`**
Регистрирует `ChatShell.openById` для `openOwnConversation(id)`. Коммит e85b3ed2.

**4. Вызов `startModeSync()`/`resetMode()`** вынесен в `startModeration()`; App зовёт только его.

## Замечания для следующих планов

**52-52 (чат при открытой «Модерации»):**
- стопка тостов живёт внутри `ChatShell`, который сейчас скрыт: на экране «Модерация» тосты об
  автовыключении режима и об ошибке «Выключить» не видны;
- нажатие на уведомление открывает беседу в скрытом чате и не уводит с экрана - нужно вести через
  `openOwnConversation(id)`;
- проверить, что скрытый `ChatShell` не отмечает сообщения прочитанными и не ловит Esc.

**52-47…52-49 (вкладки):**
- файлы `components/moderation/{Deleted,Rooms,Investigation,Journal}Tab.svelte` без пропов;
- поиск и фильтры хранить в `moderation.filters[вкладка]` (вкладка размонтируется);
- `moderation.reload` растёт после трея и после восстановления связи, `moderation.offline` - признак
  связи; строку «нет связи» вкладки не повторяют;
- чужие тексты регистрировать через `registerClear`: уход с экрана и трей зовут `clearLoaded()`.

**Окно:** системное «Свернуть» и Win+D чужие тексты не стирают: событие `link-window-hidden` на них не
приходит, а UI-SPEC §13.8 требует очистку только при уходе в трей.

**Живая проверка (52-35):** возврат из трея определяется событием `link-window-focus` со значением
`true` (запасной путь - DOM `focus`); убедиться, что спиннер не остаётся после показа окна.

## Known Stubs

| Файл | Что | Кто заполняет |
|------|-----|---------------|
| `link-ui/src/components/moderation/DeletedTab.svelte`, `JournalTab.svelte` | только спиннер | 52-47 |
| `link-ui/src/components/moderation/RoomsTab.svelte` | только спиннер | 52-48 |
| `link-ui/src/components/moderation/InvestigationTab.svelte` | только спиннер | 52-49 |

Заглушки предусмотрены планом; до этих планов на вкладках нельзя включить режим из Link.

## Self-Check: PASSED

- Созданные файлы на месте; коммиты bcb4d406, e85b3ed2, 1efd7a95 есть в истории.
