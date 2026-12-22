---
phase: 52-uat-windows
plan: 19
subsystem: chat-moderation-ui
tags: [svelte, rooms, author, archive, combobox, gate]
requires: [52-06, 52-17]
provides:
  - "RoomsTab: таблица комнат, фильтр состояния, меню действий, подтверждение архивирования, возврат из архива"
  - "AssignAuthorModal: выбор Автора для «Назначить Автора» и «Вернуть из архива» (серверный поиск)"
  - "roomsView.ts: чистые правила меню, порядка, секций и разбора ошибок сервера"
  - "check-chat-moderation: правила M20-M22 и 4 новых мутанта"
affects: [52-36]
key-files:
  created:
    - ui/src/features/link/moderation/AssignAuthorModal.svelte
    - ui/src/features/link/moderation/roomsView.ts
  modified:
    - ui/src/features/link/moderation/RoomsTab.svelte
    - ui/src/features/link/moderation/modApi.ts
    - ui/scripts/check-chat-moderation.mjs
decisions:
  - "Ошибку AUTHOR_REQUIRED сервер отдаёт как VALIDATION с details.message = AUTHOR_REQUIRED; клиент разбирает её в roomsView.isAuthorRequired (по details, запасной путь - по тексту message)"
  - "Конфликт состояния (другой администратор уже архивировал или вернул комнату) определяется по коду CONFLICT: info-тост и перечитывание списка"
  - "Порядок «активные, затем архив» закреплён и на клиенте (sortRooms), страницы подгружаются по offset"
  - "Выбор в combobox снимается при правке текста после выбора: засчитывается только выбранная строка"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 19: вкладка «Комнаты» Summary

Администратор управляет комнатами из интерфейса: видит таблицу, назначает Автора, архивирует и возвращает комнату из архива, при этом вернуть комнату без Автора нельзя.

## Что сделано

- **RoomsTab.** Колонки «Комната», «Автор» (ФИО или Badge warning «нет Автора»), «Участников», «Состояние» (Badge success «Активна» / default «В архиве»). Поиск «Название комнаты» (задержка 250 мс) и фильтр «Состояние» (Dropdown select flat: Все, Активные, В архиве). Страницы по 50 с автоподгрузкой, подвал «Показано N из M», ошибка загрузки с «Повторить», пусто «Комнат пока нет». ActionMenu ghost-sm с подписью «Действия: {название}» и правый клик по строке. Меню активной комнаты: «Назначить Автора», «Архивировать»; комнаты в архиве: «Вернуть из архива». Подтверждение «Архивировать комнату?» (Modal md, фокус на «Отмена», destructive «Архивировать», текст §7). Обновление при входе, после действий и по onWsResync. От режима расследования вкладка не зависит. Модалки на уровне вкладки.
- **Возврат из архива.** Комната без действующего Автора или без активных участников сразу открывает окно выбора; при Авторе возврат без подтверждения (тост «Комната возвращена из архива»); если сервер ответил AUTHOR_REQUIRED, открывается то же окно, а не ошибка.
- **AssignAuthorModal.** Dropdown variant="combobox" flat, «Начните вводить фамилию», серверный поиск через `modApi.peopleSearch` (фокус запускает поиск сразу, ввод с задержкой внутри Dropdown), секции «Участники комнаты» / «Другие сотрудники» (при возврате одна «Сотрудники»), подсказка 12px для неучастника, ошибка поиска под полем с role="alert", primary «Назначить» / «Вернуть из архива» disabled до выбора, закрытие заблокировано на время запроса, тосты «Автор назначен» и ошибки по §7.
- **roomsView.ts.** `menuItemsFor`, `needsAuthorOnUnarchive`, `sortRooms`, `stateParam`, `sectionOf`, `orderPeople`, `showNotMemberHint`, `pickerIntro`, `isAuthorRequired`, `isStateConflict`.
- **Гейт.** M20 исполняет roomsView по таблицам случаев (меню активной, архивной и без Автора; needsAuthorOnUnarchive: есть Автор, нет Автора, 0 участников; порядок; разбор ошибок; секции). M21 держит разметку окна и вкладки (combobox, плейсхолдер один раз, primary disabled, возврат передаёт выбранного Автора, фокус на «Отмена», AUTHOR_REQUIRED открывает окно, правый клик, нет зависимости от режима). M22: нет нативного select, variant="select" в окне Автора и слова «Создатель». Четыре новых мутанта краснеют (needsAuthor без «нет Автора», primary без disabled, variant select, «Создатель»); якорь старого мутанта «нативный select» перенесён с пропавшей рамки на `<div class="rooms-tab"`. Итого 59 мутантов.

## Verification

- `svelte-check`: 0 ошибок, 0 предупреждений. eslint и prettier по изменённым файлам и гейту чистые.
- `check-ws-resync-registry`, `check-link-section`, `check-tokens`, `check-chat-moderation` (боевой и `--selftest`, 59 мутантов), `check-lint-selftest-wiring` зелёные.
- Весь цикл `ui/scripts/check-*.mjs` (боевой и selftest) прошёл без единого FAIL; `check-privacy` зелёный.
- Полный `pnpm --dir ui lint` не запускался (правило фазы).

## Deviations from Plan

**1. [Rule 3 - Blocking] Поле `state` в `ModRoomsListRequest`.** Фильтр «Состояние» требует поля в TS-зеркале запроса (сервер принимает его с плана 52-17). `modApi.ts` не был в `files_modified`; правка одна строка с комментарием.

**2. Имя вызова поиска.** Key-link плана называет `chatmodPeopleSearch`; в `modApi` метод называется `peopleSearch` (маршрут `chatmod_people_search`), использован он.

**3. Ошибка AUTHOR_REQUIRED.** Сервер отдаёт её как `VALIDATION` с `details.message`, а не отдельным кодом; разбор вынесен в `isAuthorRequired` с проверкой исполнением в гейте.

## Auto-approved checkpoints

Нет.

## Deferred Issues

- Живая проверка не проводилась (стенд и десктоп не запускались): облик combobox внутри Modal (панель списка поверх модалки, фокус, прокрутка), правый клик по строке и поведение фильтра подтверждены только кодом, `svelte-check` и гейтом. Проверить на живой UAT плана 52-36, в том числе сценарии «Вернуть из архива» для комнаты без участников и гонку двух администраторов.
- Пустая выдача поиска людей показывается штатным «Ничего не найдено» Dropdown; отдельного текста для пустого списка в окне нет.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности сверх плана: T-52-19-01 (подтверждение с фокусом на «Отмена», гейт M21), T-52-19-02 (обязательный выбор Автора, primary disabled, сервер как арбитр), T-52-19-03 принят.

## Commits

- bebfb3eb: feat(52-19): вкладка «Комнаты»: таблица, назначение Автора, архив и возврат с выбором Автора (задачи 1 и 2 в одном коммите: RoomsTab импортирует окно выбора)
- e55fc2d6: test(52-19): гейт check-chat-moderation: правила M20-M22 для вкладки «Комнаты»

## Self-Check: PASSED
