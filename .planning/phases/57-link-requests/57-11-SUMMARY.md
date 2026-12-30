---
phase: 57-link-requests
plan: 11
subsystem: packages
tags: [monorepo, requests, refactor, gates]
requires: ["57-06", "57-10"]
provides:
  - "пакет @trackly/requests, подключён к ui и link-ui"
  - "подписи событий, вид событий, кадры чата, тексты уведомлений, правила повтора и вкладка карточки в пакете"
  - "[B7] для requests и запрет обратного импорта из chat"
affects: [57-12, 57-13, экраны заявок Link]
tech-stack:
  added: []
  patterns:
    - "Зависимость односторонняя: requests -> chat, kit, transport, attachments"
key-files:
  created:
    - packages/requests/package.json
  modified:
    - ui/scripts/check-workspace-boundaries.mjs
    - ui/scripts/check-employee-api.mjs
    - ui/scripts/fixtures/move-map.json
    - ui/scripts/fixtures/gate-coverage.baseline.json
key-decisions:
  - "Тосты kit в пакете запрещены гейтом заранее: клиент даст адаптер"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 11: Пакет `@trackly/requests` Summary

**Шесть файлов логики заявок переехали в общий пакет без изменения содержимого; в Trackly поменялись только импорты.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `7bae1a46` | пакет, зависимости `ui` и `link-ui`, `[B7]`, README, ADR 0001 |
| 2 | `a0054318` | переезд шести файлов кодмодом (совпадение 100%) |
| 3 | `3d982583` | гейты читают новые пути |

## Результаты проверок

- `pnpm --dir ui lint:pool`: 304 из 304 (второй прогон; первый поймал `check-employee-api`, см. отклонения).
- `pnpm --dir link-ui lint` зелёный.
- `svelte-check`: `ui` и `link-ui` - 0 ошибок, 0 предупреждений. Сборка Vite обоих приложений проходит.
- `check-workspace-boundaries --selftest`: 28 случаев, из них четыре новых: `--tr-*`, kit-тост, импорт из `chat`, пропавший `src`.
- В `pnpm-lock.yaml` добавился только внутренний пакет.

## Ручная порча переехавших файлов

Гейт запускался без `--selftest`, после каждой порчи файл возвращён.

| Гейт | Файл | Порча | Код |
|---|---|---|---|
| `check-history-labels` | `historyLabels.ts` | другой текст возврата из сервиса | H1, H7 |
| `check-request-flow` | `historyLabels.ts` | другой код в `mergedIntoId` | A |
| `check-request-statebar` | `historyLabels.ts` | нет подписи `attachment_restored` | C1 |
| `check-request-statebar` | `chat/eventPresentation.ts` | «Отклонена» серая | B1, B5, V1 |
| `check-request-create-idempotency` | `requestIdPolicy.ts` | правка тела не меняет id | Q2 |
| `check-request-chat-frames` | `chat/requestChatFrames.ts` | `origin: 'chat'` | F1, S1 |
| `check-request-notify` | `chat/requestNotifyText.ts` | заголовок без «№» | T1 |
| `check-request-chat-tab` | `chat/tabStore.svelte.ts` | `setTab` не меняет вкладку | упал: «чатов на экране 0, нужен один» |
| `check-chat-ui` | `chat/tabStore.svelte.ts` | другой ключ хранилища | C7 |
| `check-gate-coverage` | `chat/tabStore.svelte.ts` | файл убран | C1, C2, C7 |

`check-employee-api` проверен постоянным мутантом в `--selftest`: команда персонала в файле пакета красная.

## Deviations from Plan

- **[Rule 3] `check-employee-api` не был в списке плана.** Он обходит импорты и не знал нового пакета: 88 файлов при пороге 89. Порог не снижен: гейт теперь заходит в `@trackly/requests/*`. До переезда и после - 94 файла и 90 вызовов.
- **`check-request-flow` тоже сверх списка** (в исследовании он назван): читал `historyLabels.ts`.
- **Baseline правлен руками.** `snapshot-gate-coverage.mjs --per-gate` отказывается работать, когда переезды начались, а запуск без ключа затёр бы эталон. Изменён один путь в `pinned.chat-ui` и он же в спецификации скрипта. `perGate` не тронут: числа не упали.
- **Без правок:** `check-employee-status-toast`, `check-my-requests-compact`, `check-employee-tabs` переехавшие файлы по пути не читают; прогнаны, зелёные.
- Между коммитами задач часть гейтов красная: `[B7]` о пустом пакете после первого, старые пути после второго. План это допускает; типы на втором коммите и сборка проверены.
- Первый прогон `lint:pool` вышел за предел команды и доработал в фоне, второй сразу запущен в фоне; конца обоих дождались.

## Не проверено

- Живой запуск Trackly и Link. Link код пакета ещё не использует.

## Для следующих планов

- Новый файл пакета: импорт `@trackly/requests/<подпуть без .ts>`; внутри пакета - относительный.
- `check-device-status-labels` освобождает от проверки только `src/features/requests/`. Подписи с «В работе» после переезда в пакет покраснеют: нужна своя запись с причиной.
- `check-employee-api` при переезде `api.ts` найдёт обёртки в пакете, но пути в его мутантах (`requestChatApi.ts`) надо поправить.
- Тост в файле пакета только через адаптер клиента: импорт kit-тоста красит `[B7]`.
- LRQ-01 остаётся Pending: экранов в Link ещё нет.

## Self-Check: PASSED

Файлы и три коммита из этого документа на месте.
