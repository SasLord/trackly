---
phase: 50-message-operations
plan: 15
subsystem: chat-ui
tags: [forward, modal, gate]
requires: [50-12, 50-13]
provides:
  - "forwardPolicy.ts: FORWARD_MAX, forwardTargets, toggleTarget, targetDisabled, canSubmit, buildRequest"
  - "forward.svelte.ts: openForward, closeForward, submitForward поверх im_forward"
  - "ForwardModal.svelte: мультивыбор до 10 бесед, результат по целям"
  - "подпись «Переслано · автор: {имя}» в MessageGroup, пункт меню «Переслать»"
  - "тост чата с необязательной кнопкой-ссылкой"
affects: [50-19]
key-files:
  created:
    - packages/chat/src/policies/forwardPolicy.ts
    - packages/chat/src/stores/forward.svelte.ts
    - packages/chat/src/components/ForwardModal.svelte
    - ui/scripts/check-chat-forward.mjs
    - ui/scripts/fixtures/chat-forward/cases.json
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/ChatShell.svelte
    - packages/chat/src/components/ChatToastHost.svelte
    - packages/chat/src/toast.svelte.ts
    - ui/package.json
key-decisions:
  - "clientMsgId закрепляется за целью на время открытой модалки: повтор после сбоя сети сервер узнаёт как replay"
  - "Одна цель и успех: модалка закрывается, тост со ссылкой «Открыть беседу»; несколько целей или ошибка по элементу: модалка остаётся и показывает результат по целям"
  - "Убранные из списка беседы в im_list не приходят, отдельный фильтр не нужен; отфильтровываются readOnly и archived"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 15: Клиентская пересылка Summary

Модалка «Переслать сообщение» с мультивыбором до 10 бесед (D-18), без поля комментария (D-19), подпись исходного автора над пересланным сообщением (D-20) и пункт меню «Переслать», доступный и в беседе «только чтение» (D-23).

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, store, гейт check-chat-forward | bf12b1ce |
| 2. ForwardModal, подпись «Переслано», пункт меню | 166584d8 |

## Что сделано

- **Политика**: предел 10, фильтр бесед (не архив, не только чтение), поиск по названию и именам, запрос из сообщения и целей без поля комментария.
- **Store**: `im_forward`, стабильные `clientMsgId` на цель, разбор ответа по элементам, один тост ошибки при сбое.
- **Гейт** `check-chat-forward` (в `pnpm lint`, selftest и основной прогон): сценарии F1..F6 на настоящих политике и store, 9 мутантов, все обнаружены; `check-lint-selftest-wiring` видит 118 гейтов.
- **UI**: `ForwardModal` на LkModal 480, поиск, чекбоксы (при 10 остальные недоступны), счётчик «Выбрано: N из 10», результат по целям; подпись в `MessageGroup` текстовым узлом без `{@html}` (T-50-46); `ChatShell` монтирует модалку и открывает беседу по ссылке тоста.

## Deviations from Plan

**1. [Rule 3 - Blocking] Тост получил кнопку-ссылку.** План требует тост со ссылкой «Открыть беседу», а `showChatToast`/`ChatToastHost` действия не поддерживали (LkToast уже умеет). Добавлен необязательный параметр `action`; в `files_modified` эти два файла не значились.

**2. Критерий `grep -c "check-chat-forward.mjs" ui/package.json` >= 2.** Скрипт lint одной строкой, счётчик строк даёт 1; оба вызова (selftest и основной) в строке есть, подключение подтверждает `check-lint-selftest-wiring` (как в планах 11 и 13).

**3. Отклонение от UI-SPEC §7.11** (радио заменены чекбоксами) предусмотрено D-18 и подлежит показу пользователю на живой проверке плана 19.

## Known Stubs

Нет.

## Pending human verification

Живая проверка в приложении (UAT плана 19); svelte-check/eslint/build не ловят рантайм-ошибки рун, а гейт проверяет только политику и store:
- Правый клик по сообщению: пункт «Переслать» есть и в беседе «только чтение», нет у удалённого сообщения.
- Модалка: чекбоксы вместо радио, поиск, счётчик, при 10 выбранных остальные недоступны; в списке нет архивных и read-only бесед.
- Пересылка в одну беседу: модалка закрывается, тост «Сообщение переслано» с кнопкой «Открыть беседу», кнопка открывает беседу.
- Пересылка в несколько бесед: результат по целям, ошибка по одной цели не скрывает успех остальных.
- В целевой беседе над телом копии строка «Переслано · автор: {исходный автор}»; упоминания в копии рисуются чипами без новых уведомлений.
- Десктоп и LAN-браузер (после `pnpm --dir ui build`).

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-46 закрыт: подпись только текстовым узлом).
