---
phase: 52-uat-windows
plan: 47
subsystem: chat-moderation
tags: [trackly-link, moderation, svelte, gates, d-25]
requires:
  - phase: 52-uat-windows (планы 52-44, 52-45, 52-46, 52-52)
    provides: "пакет @trackly/chatmod и тексты; каркас «Модерации» в Link; видимые тосты"
provides:
  - "link-ui/src/lib/pagedList.svelte.ts: createPagedList (по 50, поиск 250 мс, поколения, reload, ресинк, без связи, очистка)"
  - "link-ui/src/components/moderation/ModTable.svelte: таблица модерации в ДС Link"
  - "вкладки «Удалённые сообщения» и «Журнал» в Link"
  - "правила LM7-LM9 гейта check-link-moderation"
affects: ["52-48", "52-49", "52-35", "52-36"]
key-files:
  created:
    - link-ui/src/lib/pagedList.svelte.ts
    - link-ui/src/components/moderation/ModTable.svelte
  modified:
    - link-ui/src/components/moderation/JournalTab.svelte
    - link-ui/src/components/moderation/DeletedTab.svelte
    - link-ui/scripts/check-link-moderation.mjs
key-decisions:
  - "registerClear стирает строки списка только при foreignRows; списки удалённых и журнала доступны без режима и при очистке не стираются, стираются раскрытые тексты и вложения"
  - "Без связи pagedList не отправляет запросы; вкладка, открытая без связи, остаётся в состоянии загрузки до восстановления"
  - "При обрыве связи открытые подтверждения закрываются"
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-23
---

# Phase 52 Plan 47: «Удалённые сообщения» и «Журнал» в Link (D-25) Summary

В «Модерации» Link заработали две вкладки и общий каркас таблицы: поиск, фильтры, страницы по 50,
«Показать»/«Скрыть», вложения и «Удалить навсегда» с подтверждением; тексты и чистые функции общие
с Trackly (`@trackly/chatmod`).

Статусы ADM-03, ADM-04 этот план не меняет: их ставит план 52-36 по живой проверке.
Приложение не запускалось, вид вкладок глазами не проверен.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 | e0efb4da | `pagedList`, `ModTable`, вкладка «Журнал» |
| 2 | 08dd5042 | вкладка «Удалённые сообщения», правила LM7-LM9 |

## Проверки

| Команда | Результат |
|---------|-----------|
| `check-link-moderation --selftest` | 36 мутантов пойманы, в том числе LM7-LM9 |
| `pnpm --dir link-ui lint`, `svelte-check`, `build` | код 0 |
| `pnpm --dir ui svelte-check`, `build` | код 0 |
| `pnpm --dir ui lint` | код 0 (вся цепочка; первый прогон упал на check-request-create-idempotency: дочерние процессы без результата при load average 27-38, повтор зелёный) |
| корневые гейты: приватность, изоляция релиза, слова канала, selftest прототипа | код 0 |

Разовый прогон `pagedList` на рантайме рун (вне репозитория, не гейт): один запрос при входе,
подгрузка без дублей, задержка поиска, отбрасывание устаревшего ответа, тишина без связи, reload,
«загрузка» после очистки, эффект не зациклен.

cargo не запускался: Rust не менялся.

## Отклонения от плана

**1. [Rule 3] Гейт `check-link-layout` [L4] запрещает `fetch(` в link-ui/src**
Свойство `createPagedList` названо `request`. Коммит e0efb4da.

**2. [Rule 2] Подтверждения закрываются при обрыве связи**
У `LkConfirm` нет отключения кнопки действия; иначе кнопка в открытом окне молча ничего не делала бы.

## Замечания для следующих планов

- **52-48, 52-49:** `createPagedList({ request(cursor, limit) -> { rows, next }, keyOf, foreignRows })`
  вызывать при инициализации компонента; курсор может быть offset. `ModTable` получает `list`,
  `columns`, `minWidth`, тексты и `footer`; строки - обычные `<tr>`, раскрытая - `class="expand-row"`,
  правое выравнивание ячейки - `td.actions`.
- **Расследование (52-49):** списку бесед нужен `foreignRows: true`; после повторного включения
  режима вкладка сама зовёт `list.reset()`.
- **Живая проверка (52-35):** открытие вложения удалённого сообщения из Link (путь файла на сервере
  здесь не исполнялся); прокрутка таблицы по горизонтали и липкая шапка на WebView2 при ширине 720px.

## Known Stubs

| Файл | Что | Кто заполняет |
|------|-----|---------------|
| `link-ui/src/components/moderation/RoomsTab.svelte` | только спиннер | 52-48 |
| `link-ui/src/components/moderation/InvestigationTab.svelte` | только спиннер | 52-49 |

## Self-Check: PASSED

- Созданные файлы на месте; коммиты e0efb4da и 08dd5042 есть в истории.
