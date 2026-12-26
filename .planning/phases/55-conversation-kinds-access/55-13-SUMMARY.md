---
phase: 55-conversation-kinds-access
plan: 13
subsystem: ui
tags: [access-control, requests, websocket, svelte, gate]
gap_closure: true

requires:
  - phase: 55-conversation-kinds-access
    provides: события access_changed и request_removed (план 55-11), обновление личности сокета (план 55-12)
provides:
  - карточка заявки закрывается при FORBIDDEN, удалении и потере доступа; поздние ответы отбрасываются
  - перечитывание своей роли и блокировки в LAN-браузере без перезагрузки
  - гейт check-request-access
affects: [55-14]

tech-stack:
  added: []
  patterns:
    - решения по доступу вынесены в модуль без рун и исполняются гейтом через _rune-harness
    - поколения запросов для списка и выбранной заявки

key-files:
  created:
    - ui/src/features/requests/requestsAccess.ts
    - ui/src/lib/stores/sessionAccess.ts
    - ui/scripts/check-request-access.mjs
  modified:
    - ui/src/features/requests/RequestsPage.svelte
    - ui/src/features/requests/RequestDetail.svelte
    - ui/src/App.svelte
    - ui/src/main.ts
    - ui/src/features/requests/chat/unreadStore.svelte.ts
    - ui/src/features/employee/EmployeeDevicesPage.svelte
    - ui/scripts/check-request-flow.mjs
    - ui/scripts/check-ws-resync-registry.mjs
    - ui/package.json

key-decisions:
  - "Перечитывание выбранной заявки по access_changed и ресинку идёт без спиннера, чтобы не пересоздавать чат"
  - "Общий тост 403 не показывается для requests_get: отказ обрабатывает сама карточка"
  - "Событие, пришедшее после отправки auth_status, вызывает повторное чтение; вызовы одного тика делят один запрос"

requirements-completed: []

duration: 18min
completed: 2026-12-27
---

# Phase 55 Plan 13: реакция клиента на изменение доступа Summary

**Карточка заявки закрывается при потере доступа или удалении, список перечитывается по событиям, а смена роли и блокировка в LAN-браузере применяются без перезагрузки; в запущенном приложении это не проверялось.**

## Performance

- **Tasks:** 2 из 2
- **Files modified:** 12 (3 новых)

## Accomplishments

- `requestsAccess.ts`: FORBIDDEN и NOT_FOUND закрывают карточку; `request_removed` закрывает без повторного чтения; после `access_changed` карточка `ad_register` закрывается, если роль не admin.
- `sessionAccess.ts`: роль перечитывается из `auth_status`; с недоступного новой роли маршрута происходит переход на `#/`, при блокировке - на `#/login`.
- `RequestsPage`: поздние ответы списка и карточки отбрасываются; ресинк перечитывает и выбранную заявку; сводка «Мои заявки» обновляется.
- Счётчики непрочитанного и пометки на «Устройствах» реагируют на оба события.
- `RequestDetail` сбрасывает все модальные окна при смене или закрытии карточки. Без этого «Отклонить», «Удалить» и «Отменить» оставались на экране, а остальные открылись бы на следующей заявке.

## Task Commits

1. **Task 1 (RED):** `82f376ec` - test(55-13): add failing gate for request access reactions
2. **Task 1 (GREEN):** `30ce9df9` - feat(55-13): add access decisions and session role refresh
3. **Task 2:** `48701cfc` - feat(55-13): react to access changes on request screens

## Проверки

| Проверка | Результат |
|---|---|
| pnpm --dir ui svelte-check | 0 ошибок, 0 предупреждений |
| pnpm --dir ui lint | exit 0 |
| check-request-access --selftest (Node 24 и 20.11.0) | 12 мутантов красные, реальные модули зелёные |
| vite build (без prebuild и cargo) | собирается |

После полного прогона lint в гейт добавлена проверка `main.ts`; гейт, prettier, wiring и coverage перепрогнаны отдельно.

**UNVERIFIED:** поведение рун в `RequestsPage`, `RequestDetail` и `App` в запущенном приложении (браузер и десктоп). Гейт исполняет только два `.ts`-модуля, в компонентах проверяет наличие вызовов; сброс модальных окон не покрыт ничем. Это проверяется планом 55-14, поэтому RCH-02 и тест 4 из 55-HUMAN-UAT не отмечаются.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Общий тост «Недостаточно прав» поверх закрытия карточки**
- **Found during:** Task 2
- **Issue:** хук `onForbidden` в `main.ts` показывал бы этот тост на 403 от `requests_get`, в том числе в режиме ws, где тоста быть не должно.
- **Fix:** `requests_get` пропускается хуком; проверка и мутант добавлены в гейт.
- **Commit:** 48701cfc

**2. [Rule 3 - Blocking] check-request-flow закреплял прежнюю форму обработчика**
- **Found during:** Task 2
- **Issue:** проверка [E] и два мутанта искали `code === 'NOT_FOUND'` прямо в странице.
- **Fix:** проверка переписана под `selectedErrorAction`, текст тоста ищется в `requestsAccess.ts`.
- **Commit:** 48701cfc

**3. [Rule 2 - Missing functionality] Повторное чтение сессии и сброс модальных окон**
- **Found during:** Task 1, Task 2
- **Issue:** общий promise терял бы событие, пришедшее после отправки запроса. Модальные окна требовали правки `RequestDetail.svelte`, которого нет в `files_modified` (шаг 6 плана это предусматривает).
- **Fix:** флаг повторного чтения в `sessionAccess.ts`; эффект сброса по id заявки.
- **Commit:** 30ce9df9, 48701cfc

**Уточнение к порядку проверок:** `--selftest` гейта сначала требует зелёных реальных файлов, поэтому стал зелёным только после Task 2, а не после Task 1. Фикстуру `employee-allowed-commands.json` менять не пришлось (`auth_status` уже числится публичной).

**Total deviations:** 3.

## Issues Encountered

Нет.

## Known Stubs

Нет.

## Next Phase Readiness

План 55-14: `pnpm --dir ui build` (с prebuild), полный прогон и живая проверка: понижение и повышение роли, блокировка, присоединение к ремонту, удаление заявки с открытой карточкой и открытым модальным окном.

## Self-Check: PASSED

Новые файлы на месте; коммиты 82f376ec, 30ce9df9, 48701cfc есть в истории.
