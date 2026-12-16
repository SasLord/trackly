---
phase: 51-link
plan: 05
subsystem: im-server
tags: [mute, link-prefs, im, ws-signal]
requires: [51-01]
provides:
  - "POST /api/v1/im_mute {conversationId, muted}, сигнал im_state_changed scope=mute"
  - "muted в ImConversationDto (im_list, im_sync)"
  - "link_prefs_get/set: theme, notifEnabled, notifKind, notifMode, notifSound, notifReactions"
affects: [link-client, chat-package]
key-files:
  created: [crates/trackly-app/tests/im_mute.rs]
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - packages/chat/src/types.ts
key-decisions:
  - "prefs_set_on принимает PrefsPatch (Option-поля), prefs_get_on возвращает LinkPrefsRow"
  - "Пустой патч link_prefs_set по-прежнему даёт 400"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 05: заглушение беседы и расширенные prefs Summary

Серверное заглушение (im_members.muted, маршрут im_mute, сигнал scope=mute только владельцу) и расширенные link_prefs (тема и пять настроек уведомлений) с белыми списками и частичной записью.

## Commits
- 0506e278 repo: mute_set_on, PrefsPatch, LinkPrefsRow, muted в ImMemberRow
- 61aec3ae сервис, DTO, маршрут im_mute
- 62295c57 тесты и реестровые гейты

## Мутационная проверка
В реальном im_service.rs публикация scope=mute перенесена внутрь замыкания писателя (до возврата из .await); `im_changed_gate::gate_changed_is_published_after_the_writer_await_on_real_source` стал красным. Исходник возвращён из копии, гейт снова зелёный (35/35).

## Deviations from Plan
**1. [Rule 3] im_caller_active_gate** — новая функция mute с caller: добавлена в CALLER_FNS, TOTAL 30, CHECKED 29. Иначе гейт был бы красным.
**2. [Rule 3] packages/chat/src/types.ts** — добавлено `muted?: boolean`; гейт check-chat-messages M4 сверяет типы с golden-фикстурой.
**3.** Инфра-тест im_client_state обновлён под новые сигнатуры; добавлен тест mute_set_on. Сигнал mute в WS проверен в im_ws_fanout.rs (а не im_mute.rs), чтобы не дублировать WS-стенд.
Гейт im_changed_gate: счёт публикующих 15 -> 16.

## Known Stubs
None.

## Self-Check: PASSED
Зелёные: infra im_client_state; app_server im_mute, link_prefs, im_http, im_dto_golden, im_ws_fanout; app_gates im_changed_gate, im_caller_active_gate, http_route_parity; fmt, clippy -D warnings; check-chat-messages.
