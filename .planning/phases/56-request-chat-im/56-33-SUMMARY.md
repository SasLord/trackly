---
phase: 56-request-chat-im
plan: 33
subsystem: ui
tags: [chat, requests, moderation, investigation, gate]
requires:
  - phase: 56-17
    provides: "request, events и fileDeleted в ответе открытия"
  - phase: 56-39
    provides: "маршрут chatmod_requests_list и modApi.requestsList"
provides:
  - "«Беседы / Заявки» в «Расследовании» Trackly: список, карточка открытия, лента заявки"
  - "необязательные props ForeignFeedBody: requestHeader, events, stateBar, deleteNote, emptyText"
  - "гейт check-request-investigation"
affects: [56-34, 56-35, 56-36, 56-37]
tech-stack:
  added: []
  patterns:
    - "Лента расследования получает события и полосу готовыми моделями, общие сторы заявок не читает"
key-files:
  created:
    - ui/src/features/link/moderation/RequestsModList.svelte
    - ui/scripts/check-request-investigation.mjs
    - ui/scripts/fixtures/request-investigation/InputProbe.svelte
  modified:
    - packages/chatmod/src/ForeignFeedBody.svelte
    - packages/chatmod/src/RevisionsModal.svelte
    - packages/chatmod/src/foreignFeedView.ts
    - packages/chatmod/src/investigationView.ts
    - packages/chatmod/src/modApi.ts
    - packages/chatmod/src/texts.ts
    - ui/src/features/link/moderation/ForeignFeed.svelte
    - ui/src/features/link/moderation/InvestigationTab.svelte
    - ui/src/features/link/moderation/OpenConversationCard.svelte
    - ui/src/packages-compat.ts
    - ui/scripts/check-chat-moderation.mjs
    - ui/scripts/fixtures/gate-coverage.baseline.json
    - ui/package.json
key-decisions:
  - "События и полоса - снимок на момент открытия: перечитать их без новой записи в журнал нечем"
  - "Имя файла в событии - обычный текст: ссылку на скачивание сервер даёт только файлам сообщений"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 33: заявки в «Расследовании» Summary

**В «Расследовании» Trackly рядом с «Беседами» есть «Заявки»: список, карточка открытия и лента заявки с событиями и полосой состояния. Link не изменился.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `a2902321` | переключатель, список заявок, карточка, правило M29 в `check-chat-moderation` |
| 2 | `87eec26b` | шапка, события, полоса, переход к событию, «Файл удалён», гейт `check-request-investigation` |

## Проверки

| Проверка | Итог |
|---|---|
| `lint`: 292 шага пулом из 4 | 291 с кодом 0; `eslint` нашёл 4 неиспользуемые переменные в новом гейте. Исправлено; `eslint` целиком, `prettier` по изменённым файлам и новый гейт повторены: код 0 |
| `svelte-check` в `ui` и `link-ui` | 0 ошибок и предупреждений, в том числе на состоянии первого коммита |
| сборки `ui` и `link-ui`, `link-ui lint` | код 0 |
| `check-chat-moderation --selftest` | 94 мутанта пойманы (было 85) |
| `check-request-investigation --selftest` | 34 мутанта пойманы, около 7 секунд |
| `check-gate-coverage`, `check-tokens`, `check-lint-selftest-wiring` | проходят |
| Node 20.11.0: оба гейта модерации | проходят (без `--selftest`) |

Cargo не запускался: Rust в этом плане не менялся.

Угрозы: T-56-33-01 - случай R9 (режим выключился - на экране нет ни списка, ни событий, ни сообщений, ответ в пути
отброшен); T-56-33-02 - случай R8 (просмотр не шлёт ни `im_mark_read`, ни `request_chat_events_read`).

## Deviations from Plan

1. **`backLabel` не стал prop тела ленты.** Кнопка «назад» живёт в полосе клиента (`ForeignFeed`), там и выбирается
   «К списку заявок».
2. **Добавлен prop `emptyText`:** у ленты без сообщений, но с событиями, прежний текст был бы неверным.
3. **[Rule 2] Изменён `ui/src/packages-compat.ts`:** новые ручные типы сверяются с bindings при `svelte-check`.
4. **[Rule 1] Двойная точка после инициалов** в строке «Участники: …» карточки заявки убрана. У обычной беседы строка прежняя.
5. **Поведение проверяет отдельный гейт** `check-request-investigation`, а не `check-chat-moderation`: тот читает
   разметку и не исполняет компоненты.
6. **`foreignFeedStore.svelte.ts` не менялся:** события живут в props, их убирает закрытие ленты.

## Ограничения

- «Обновить» перечитывает только сообщения. События и полоса остаются такими, какими были при открытии; чтобы увидеть
  новые, ленту нужно открыть заново, а это новая запись в журнале.
- Имя файла в событии нельзя нажать. Файлы самих сообщений открываются, в том числе удалённые.
- «Устройство не указано» в полосе не показывается: сервер не сообщает, указано ли устройство.
- Закреплённое сообщение в ленте расследования не показывается: сервер его не отдаёт. Так же и у обычных бесед.

## Для следующих планов

- 34: `REQUEST_DELETED_BADGE` уже в `texts.ts`, `fileDeleted` - в `ModAttachmentDto`. В Link новые props не передавать;
  случай L1 нового гейта краснеет от слова `requestsList` в `link-ui/src`.
- 35, 37: вживую посмотреть переключатель и сохранение прокрутки, шапку с двумя метками, полосу и переход к событию, низкое окно.

## Не проверено

- Живое приложение, браузер и Windows. Прокрутка, фокус и вид на экране проверены только в стенде без вёрстки.
- RCH-06 не отмечено Complete: им заняты планы 34-37.

## Self-Check: PASSED

Три созданных файла и оба коммита на месте.
