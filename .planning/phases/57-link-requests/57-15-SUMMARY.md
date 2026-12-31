---
phase: 57-link-requests
plan: 15
subsystem: packages
tags: [requests, form, labels, gates]
requires: ["57-14"]
provides:
  - "@trackly/requests/labels: тип, статус, тон для Link, группа «Активные», предмет"
  - "@trackly/requests/form/requestForm: FORM_TEXTS, список устройств, присоединение, проверки, подпись кнопки"
  - "@trackly/requests/form/submitRequest: createSubmitter"
  - "гейт check-request-form-rules"
affects: [57-19, 57-23]
tech-stack:
  added: []
  patterns:
    - "Итог отправки формы - значение; тост или плашку выбирает экран"
key-files:
  created:
    - packages/requests/src/form/requestForm.ts
    - packages/requests/src/form/submitRequest.ts
    - ui/scripts/check-request-form-rules.mjs
  modified:
    - packages/requests/src/labels.ts
    - packages/requests/src/chat/stateBar.ts
    - ui/src/features/requests/RequestFormModal.svelte
    - ui/scripts/check-request-create-idempotency.mjs
key-decisions:
  - "Trackly при ошибке показывает прежний текст (rawMessage), Link - тексты UI-SPEC §4.5 (text)"
  - "Непрочитанный ответ на создание ремонта считается обрывом: заявка могла создаться"
  - "Тело заявки берётся при нажатии и между повторами не меняется"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 15: Правила формы и подписи Summary

**Проверки, тексты и отправка формы «Новая заявка» и подписи заявок лежат в `@trackly/requests`; окно Trackly работает на них, Link возьмёт те же.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `c2457091` | тип, статус и предмет в `labels.ts`; список, карточка, тост и полоса состояния берут их оттуда |
| 2 | `31232c43` | `form/requestForm.ts`, `form/submitRequest.ts`, окно Trackly и его гейты |
| 2 | `7f092e63` | тост при ошибке без текста прежний |
| 3 | `4cd9d93d` | гейт `check-request-form-rules` |

## Результаты проверок

- `pnpm --dir ui lint:pool`: 308 из 308, 588 с.
- `pnpm --dir link-ui lint` зелёный.
- `svelte-check`: `ui` (1667 файлов) и `link-ui` (611) - 0 ошибок, 0 предупреждений.
- `vite build` в `ui` и `link-ui` проходит.
- `check-request-form-rules` (20 мутантов) и `check-request-create-idempotency` (12) зелёные под Node 20.11 и 24.21, с `--selftest` и без.
- Подпись `'Замена картриджа'` в `ui/src/features/requests` и `packages/requests/src` есть только в `labels.ts`.

**Сравнение с прежним окном.** Разовый скрипт (в репозиторий не вошёл) исполнил окно до и после плана на одинаковых действиях: три типа, пустая форма, успех, присоединение, пять видов ошибок, предзаполнение, поиск устройства. Сверялись текст, свойства полей, вызовы сервера и тосты: 2324 строки, различий нет. Первый прогон нашёл одно, у ошибки без текста; оно исправлено.

## Что держит `check-request-form-rules`

| Правило | Что |
|---|---|
| RF1 | обязательные поля, точные тексты §4.2, подписи кнопки |
| RF2 | «Другое» последним, устройства по типу и названию, поиск |
| RF3 | присоединение к открытому ремонту |
| RF4 | id повтора: тот же, новый после правки и в новой форме; тело не меняется между повторами |
| RF5 | ремонт отправлен один раз, `network_repair` |
| RF6 | 403 принтера, отказ по полю, сырые и английские тексты не попадают в `text` |
| RF7 | второй вызов во время отправки не создаёт запроса |
| RF8 | подписи типа, тон и группа статуса, предмет |

## Deviations from Plan

- **`joiningRequestId` заменён на `joinsOpenRepair` (да или нет).** Сервер отдаёт в списке устройств только `inRepair`, номера заявки там нет; он приходит в ответе на отправку. `submitLabel` поэтому принимает и список устройств.
- **Итог отправки шире, чем в плане:** `request` (нужен странице Trackly) и `rawMessage`. Trackly показывает сообщение ошибки как есть, а UI-SPEC требует для Link других текстов.
- **Тело заявки берётся при нажатии.** Прежде правка полей во время автоповтора уходила с прежним id. Это единственное изменение поведения Trackly.
- **В `FORM_TEXTS` вынесены и подписи, placeholder и подсказки**, не только ошибки: план 23 берёт их оттуда. Вид окна прежний.
- **RF8** сверх плана: тон, предмет и группу статуса иначе ничто не исполняло.
- **Строка списка Trackly** у ремонта по-прежнему показывает описание, а не устройство: `requestSubject` применён там только к картриджу.
- **Гейт повтора перенацелен во второй задаче**, а не в третьей, чтобы не был красным между коммитами. Прежние пять правил сохранены, добавлено I6: окно не отправляет в обход `createSubmitter`.
- **Другие гейты.** `check-request-investigation` и `check-request-search` берут слова из `labels.ts`; `check-request-flow`, `check-request-prefill`, `check-group-vocabulary`, `check-request-statebar` читают новые места. Из `check-device-status-labels` убрано лишнее освобождение `stateBar.ts`.
- `gate-coverage.baseline.json` не менялся: гейт покрытия зелёный без правок.
- `check-user-scoped-reset` принял таблицы `Map` и `Set` в `submitRequest.ts` за состояние. Они заменены неизменяемыми списками, гейт не тронут. Поэтому этот гейт красный на коммитах `31232c43` и `7f092e63`.
- `lint:pool` запущен отдельным процессом: он дольше предела одной команды. Конца дождались.

## Не проверено

- Живой запуск Trackly и Link. Сравнение окна шло в подставном DOM: раскладки и фокуса браузера там нет.

## Для следующих планов

- `createSubmitter()` - один на форму; `submit(state)` после `validateRequestForm(state)`, `reset()` при каждом открытии. `submit` не бросает исключений.
- `reset()` во время отправки не отменяет её: поздний ответ прежней формы экран Link должен отбросить сам. В Trackly кнопка остаётся занятой до ответа.
- В Link показывать `text`, никогда `rawMessage`. При `field` поле указано в `field`, при `printer_forbidden` это `printer`.
- Тексты «Не удалось загрузить список.» и «Нет связи с сервером. Введённое сохранится…» в `FORM_TEXTS` не внесены: в Trackly их нет.
- Свои словари типов остались в `packages/chat` (`RequestSearchResults`), `packages/chatmod` (`investigationView`) - их сверяют Q11 и R4 - и в `EmployeeDeviceViewModal`, который ничто не сверяет.
- LRQ-01 и LRQ-02 остаются Pending: окна в Link ещё нет.

## Self-Check: PASSED

Файлы и четыре коммита из этого документа на месте.
