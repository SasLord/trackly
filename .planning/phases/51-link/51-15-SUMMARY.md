---
phase: 51-link
plan: 15
subsystem: chat-notifier
tags: [notifier, svelte-runes, resync, gate]
requires: [51-04, 51-07, 51-14]
provides: [startNotifier, getNotifyStack, dismissNotify, removeNotifyForConversation]
affects: [packages/chat, ui/scripts]
key-files:
  created:
    - packages/chat/src/stores/notifier.svelte.ts
    - ui/scripts/check-chat-notifier-behavior.mjs
  modified:
    - ui/package.json
    - ui/scripts/fixtures/employee-allowed-commands.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
requirements: [ALR-01, ALR-02, ALR-05, ALR-06, ALR-08, ALR-10, ALR-11]
decisions:
  - "Реакция на списки через $effect.root внутри startNotifier (store бесед не менялся): курсоры, снятие по lastReadSeq и счёт бесед считаются в одном эффекте."
  - "Кадры im_changed во время догонки откладываются (pendingFrames) и обрабатываются после неё, чтобы не считать сообщения дважды."
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 15: Уведомитель чата Summary

Уведомитель превращает кадры im_changed, im_state_changed и дельты im_sync в стопку карточек, звук и счёт бесед через политику decideNotify. Поведение закреплено гейтом с 9 мутантами.

## Что сделано

- `notifier.svelte.ts`: курсоры {rev, lastSeq} по беседам, первая загрузка только ставит курсоры (Pitfall 3); новая беседа читается с rev 0, берётся лишь строка «добавили»; сообщения, удаление (снимает карточку), правка (обновляет текст без звука), правка с новым упоминанием (attentionRev больше курсора); реакции через im_reactions_unread; догонка после ресинка со сводкой и одним звуком, потолок 50 курсоров; снятие по lastReadSeq и по открытой беседе в фокусе; счёт бесед в sinks.onBadge только при изменении. Таймеров и логирования текстов нет; ошибки запросов тихие, catchingUp снимается в finally.
- `check-chat-notifier-behavior.mjs`: кейсы K1-K14 на настоящих notifier, conversations, realtime и политиках; selftest: 9 мутантов обнаружены (в т.ч. перестановка снятия catchingUp до сводки и удаление finally). Подключён в `pnpm lint` парой selftest/боевой.

## Проверки

- svelte-check: 0 ошибок, 0 предупреждений.
- check-chat-notifier-behavior (боевой и --selftest), check-ws-resync-registry, check-lint-selftest-wiring, check-gate-coverage, check-chat-section: зелёные.
- Node 20.11.0: check-chat-notifier-behavior (боевой и --selftest, 9 мутантов) и check-ws-resync-registry зелёные.
- cargo test -p trackly-app --test app_auth role_endpoint_matrix::employee_allowed_fixture_sound: зелёный.
- Живая проверка в окне Link и браузере не выполнялась (store без UI; звук и окно уведомления относятся к другим планам).

## Deviations from Plan

**1. [Rule 3 - Blocking] im_reactions_unread в реестрах команд сотрудника**
- Найдено: check-chat-section (C2/C3) красный: команда из кода чата отсутствовала в фикстуре и в employee_ui_commands().
- Исправление: добавлена в `ui/scripts/fixtures/employee-allowed-commands.json` и `crates/trackly-app/tests/role_endpoint_matrix.rs`; тест employee_allowed_fixture_sound зелёный (сотруднику команда доступна).

**2. Задачи 1 и 2 закоммичены одним коммитом** — обе правят один файл, разделить без промежуточно нерабочего состояния нельзя.

Регистрация в check-ws-resync-registry не потребовалась: подписка идёт через subscribeResync единого канала realtime.

## Known Stubs

Нет.

## Self-Check: PASSED
