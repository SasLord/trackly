---
phase: 48-ui
plan: 17
subsystem: chat-ui
tags: [chat, read-tracking, svelte-runes, gate]
requires: [48-14, 48-15, 48-16]
provides:
  - "readTracker.svelte.ts: chatRead, readTrackerApi, startTracking/stopTracking/noteVisible/noteHidden/evaluate/setForeground"
  - "readObserver.ts: attachReadObserver(root, tracker, opts) -> detach"
key-files:
  created:
    - packages/chat/src/stores/readTracker.svelte.ts
    - packages/chat/src/readObserver.ts
    - ui/scripts/check-chat-read-tracker.mjs
    - ui/scripts/fixtures/chat-read-tracker/cases.json
  modified:
    - ui/package.json
requirements: [CHT-07, CHT-08]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 17: Ядро прочтения и DOM-адаптер Summary

Ядро прочтения (D-05/D-06/D-07) в `readTracker.svelte.ts` плюс тонкий адаптер IntersectionObserver/фокуса в `readObserver.ts`. Гейт `check-chat-read-tracker` исполняет настоящие сторы с 10 мутантами.

## Что сделано

- Ядро: сообщение читается после `readDecision` (доля >= 0.6, удержание >= 300 мс, вкладка visible и окно в фокусе). Любая смена фона или фокуса обнуляет удержание. Падение доли ниже порога перезапускает отсчёт.
- Отправка идёт через `createReadBatcher` из Плана 14 (дебаунс 500 мс, монотонно). Ответ `im_mark_read` применяется через `upsertConversation`. Ответ устаревшей сессии игнорируется.
- Разделитель `dividerSeq` фиксируется в `startTracking` по `readSeqAtOpen` и не двигается при чтении. После возврата из фона он переставляется, только если пришли чужие текстовые сообщения (по старшему seq на момент ухода в фон). Беседа, открытая в фоне, учтена.
- Смена беседы и `resetUserScoped` сбрасывают состояние и отменяют таймер пакета.
- Адаптер: `data-seq`, пороги [0, 0.3, 0.6, 1], MutationObserver подхватывает новые узлы, `hasFocus` для фокуса, интервал 100 мс на `evaluate`. Решений о прочтении нет (`readDecision` в файле 0 раз).
- Гейт подключён в `pnpm lint` (selftest + прогон).

## Deviations from Plan

- Задачи 1 и 2: в первом коммите гейт собран без блока T7 (импорт readObserver), блок добавлен вторым коммитом вместе с адаптером, чтобы каждый коммит был зелёным.
- Критерий `grep -c "check-chat-read-tracker" ui/package.json >= 2` недостижим буквально: `lint` — одна строка, grep -c считает строки (результат 1). Фактически упоминаний два (selftest и прогон).
- Мутант «readDecision с true,true» помечен `equivalent`: второй слой (since не отсчитывается вне переднего плана) закрывает ту же угрозу; результат подтверждён неизменным.
- Lint: `performance`/`Element` не определены в eslint-окружении, использованы `Date.now()` и `Node`.

## Verification

- `check-chat-read-tracker.mjs` (selftest и прогон), `check-user-scoped-reset.mjs`: зелёные; под Node v20.11.0 и TZ=UTC тоже.
- `pnpm lint`, `pnpm svelte-check` (0 ошибок), `pnpm build`, `check-workspace-boundaries`, `check-gate-coverage`, `check-lint-selftest-wiring`, `check-privacy`: зелёные.
- Не запускались: Rust-тесты (код Rust не менялся), link-ui гейты (не затронуты).
- UNVERIFIED: IntersectionObserver, видимость и фокус в реальном WKWebView/браузере — проверка в Плане 33.

## Для следующих планов

- Вызывать `startTracking(id, chatMessages.readSeqAtOpen)` после `await openConversation(id)`, затем `attachReadObserver(listEl, readTrackerApi)` из `onMount`; отключение и `stopTracking()` при закрытии. Элементам сообщений нужен `data-seq` у всех сообщений, включая собственные.
- Вызовы стора из `$effect` обернуть в `untrack`.
- Разделитель в ленте рисовать по `chatRead.dividerSeq` (`placeNewDivider`/`firstUnreadSeq`).
- Начальный `foreground` = false, пока адаптер не вызвал `setForeground` (он делает это при подключении).

## Self-Check: PASSED
