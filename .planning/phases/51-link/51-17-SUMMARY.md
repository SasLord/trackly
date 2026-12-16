---
phase: 51-link
plan: 17
subsystem: chat
tags: [svelte, chat, reactions, read-tracker, gate]
requires: [51-10, 51-14]
provides:
  - "reactionSeen store: chatReactions, loadForConversation, noteConfirmed, nextTarget"
  - "кнопка «К непрочитанной реакции» в JumpButtons"
  - "setConfirmedListener в readTracker"
affects: [packages/chat, ui/scripts]
key-files:
  created:
    - packages/chat/src/stores/reactionSeen.svelte.ts
  modified:
    - packages/chat/src/stores/readTracker.svelte.ts
    - packages/chat/src/components/JumpButtons.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/components/ChatShell.svelte
    - ui/scripts/check-chat-read-tracker.mjs
    - ui/scripts/fixtures/employee-allowed-commands.json
    - crates/trackly-app/tests/role_endpoint_matrix.rs
key-decisions:
  - "Реакция гасится тем же ReadTracker: evaluate передаёт слушателю seq, прошедшие readDecision; второго наблюдателя нет"
  - "Переход из списка: щелчок по строке беседы с непрочитанной реакцией (значок остаётся нетронутым, кнопка внутри кнопки строки недопустима)"
requirements-completed: []
duration: ~1.5h
completed: 2026-12-17
---

# Phase 51 Plan 17: просмотр непрочитанных реакций Summary

Реакции гаснут по тому же правилу видимости, что и прочтение (доля, удержание, передний план), пакетом im_reactions_seen; кнопка «К непрочитанной реакции» ведёт к самой ранней и далее по кругу.

## Выполнено
1. reactionSeen.svelte.ts: загрузка im_reactions_unread, подписка на кадры scope reaction и ресинк, пакет seen 500 мс (потолок 200, уже отправленные id не повторяются), nextTarget, сброс при закрытии и смене пользователя, устаревшие ответы отбрасываются. В readTracker добавлен setConfirmedListener (пороги и im_mark_read не тронуты).
2. JumpButtons: круглая кнопка 32x32 над «↓», сердце, пилюля-счётчик, aria-label/title «К непрочитанной реакции». Feed: видимые seq считаются в measure(), переход через jumpToMessage (подсветка 2 с существующим механизмом). ChatShell: loadForConversation при открытии, переход к ранней реакции при открытии щелчком по строке с реакцией и при повторном щелчке.
3. Гейт check-chat-read-tracker: T10..T14 и 6 новых мутантов (всего 19, все красные), включая перестановку «погасить до проверки решения» (T11).

## Проверки
- `check-chat-read-tracker` (--selftest, обычный), `check-gate-coverage` — зелёные локально и под Node 20.11.0.
- svelte-check ui и link-ui: 0 ошибок. check-chat-shell, check-chat-feed (в т.ч. --selftest) зелёные. check-chat-section зелёный.
- `pnpm --dir ui lint`: см. итог в ответе оркестратору.
- Cargo не запускался (правка Rust-теста — одна строка списка команд).

## Deviations from Plan
**1. [Rule 3 - блокер] im_reactions_seen в реестрах сотрудника.** check-chat-section (C2/C3) требует команду из кода чата в фикстуре и в employee_ui_commands(). Добавлено в `ui/scripts/fixtures/employee-allowed-commands.json` и `crates/trackly-app/tests/role_endpoint_matrix.rs` (не запускался: полный cargo не гонялся).

**2. Щелчок «по значку».** Значок строки (из 51-14) остался нетронутым: вложенная кнопка внутри кнопки строки недопустима. Переход срабатывает при щелчке по строке беседы с unreadReactionCount > 0.

**3. Логика повторного щелчка вынесена в jumpToOpenedReaction**, чтобы не ломать текстовые якоря check-chat-shell (L4/WR-06).

## Known Stubs
Нет.

## Self-Check: PASSED
