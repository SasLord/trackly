---
phase: 56-request-chat-im
plan: 20
subsystem: ui
tags: [chat, requests, events, statebar, gate]
requires:
  - phase: 56-19
    provides: "типы ThreadEvent и StateBarModel, иконки и тона ДС Link"
  - phase: 56-38
    provides: "RequestChatEventDto в bindings.ts"
provides:
  - "eventView, eventCode (eventPresentation.ts): уровень, тон, иконка, статус по коду действия"
  - "eventText (historyLabels.ts): тексты ленты по UI-SPEC §2.3"
  - "toThreadEvents, eventKey (threadEvent.ts)"
  - "buildStateBar (stateBar.ts)"
  - "happenedAt, sinceWhen (packages/chat policies/dates.ts)"
  - "гейт check-request-statebar"
affects: [56-25, 56-26, 56-29, 56-33]
tech-stack:
  added: []
  patterns:
    - "Гейт читает коды аудита заявки прямо из исходников Rust: новый код без подписи красит lint"
key-files:
  created:
    - ui/src/features/requests/chat/threadEvent.ts
    - ui/src/features/requests/chat/stateBar.ts
    - ui/scripts/check-request-statebar.mjs
  modified:
    - ui/src/features/requests/chat/eventPresentation.ts
    - ui/src/features/requests/historyLabels.ts
    - packages/chat/src/policies/dates.ts
    - ui/scripts/check-history-labels.mjs
    - ui/package.json
key-decisions:
  - "У create в eventView статус open: полоса находит событие любого статуса одним правилом"
  - "Вид полосы берётся по статусу заявки, а не по последнему событию: после возврата из сервиса это «В работе» с иконкой play"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 20: События и полоса состояния заявки Summary

**Событие заявки превращается в готовую строку ленты, а заявка с ремонтом - в модель полосы чистыми функциями; тексты, выбор события и полноту кодов держит гейт.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `eef79059` | `eventView`, `eventText`, `toThreadEvents` |
| 2 | `2d1b6b27` | `buildStateBar`, `happenedAt`, `sinceWhen` |
| 3 | `276fcd35` | `check-request-statebar`, проверка H7 в `check-history-labels` |

## Проверки

- `check-request-statebar`: зелёный, 16 мутантов пойманы. `check-history-labels`: зелёный, 10 мутантов пойманы.
- Оба гейта в обеих формах под Node 20.11.0:

```
[check-request-statebar] SELFTEST PASS — реальные модули зелёные, 16 мутантов красные
[check-request-statebar] OK
[check-history-labels] selftest OK — 10 мутантов красные
[check-history-labels] OK
```

- Разовая порча Rust: `custom:repair_cancel` переименован в `repair_service.rs` - гейт покраснел на C1, файл возвращён.
- `check-lint-selftest-wiring`, `check-gate-coverage`, `check-chat-dates`, `check-chat-feed`, `check-chat-preview`, `check-workspace-boundaries`, `check-chat-ui`, `check-chat-effects`, `check-request-access` с `--selftest` и без: зелёные.
- `svelte-check`: 0 ошибок и предупреждений; eslint, prettier и сборка `ui`: чисто.

## Deviations from Plan

1. **`gate-coverage.baseline.json` не менялся.** В нём записаны только гейты на `_roots.mjs`; новый гейт работает на `_rune-harness.mjs`, и лишняя строка покрасила бы `check-gate-coverage` [C4].
2. **Изменён `packages/chat/src/policies/dates.ts`, его нет в списке плана:** там названия месяцев и счёт дней, вторая копия была бы лишней.
3. **«со 2 декабря», а не «с 2 декабря»:** в UI-SPEC этого случая нет, так правильно по-русски.
4. **`eventText` стоит в `historyLabels.ts`** и снимает `custom:` сам: `check-history-labels` исполняет этот файл отдельно, импортов в нём быть не может. В `eventPresentation.ts` снятие одно.
5. **`ad_register_approve` - явное исключение гейта:** у «Регистрации в AD» чата нет. Если сервер перестанет писать код, гейт потребует убрать исключение.
6. Если номера заявки в событии объединения нет, полоса пишет «объединена с другой заявкой», кнопки справа нет.

## Для следующих планов

- `toThreadEvents(events, { meId })` ждёт события в порядке сервера и полным списком: по соседу решается уровень возврата из сервиса.
- `buildStateBar({ request, repair, events, nowSec })`: `repair = null`, пока состояние ремонта не пришло; чужое (`requestId` другой) функция отбросит сама. `targetKey` равен `ThreadEvent.key`.
- «сегодня», «вчера» зависят от `nowSec`: его надо обновлять, иначе после полуночи подпись устареет.
- Новый код аудита заявки в Rust обязан получить ветку в `eventView` и `eventText`, иначе `lint` красный.
- План 29 удаляет `presentationFor`, `EventPresentation`, `IconKind`, старый `EventTone` и `chatEventText`; вместе с ними правятся `check-chat-dates` и H1-H3 в `check-history-labels`.

## Не проверено

- Вид на экране: функции пока никем не вызываются, подключение в следующих планах.
- Полный `pnpm --dir ui lint` (план 36), только перечисленные гейты. Rust не менялся, cargo не запускался.
- RCH-08 остаётся Pending: им заняты следующие планы.

## Self-Check: PASSED

Созданные файлы и три коммита на месте.
