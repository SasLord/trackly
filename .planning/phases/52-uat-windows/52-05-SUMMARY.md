---
phase: 52-uat-windows
plan: 05
subsystem: chat-moderation
tags: [purge, tombstone, delta, gate, adr]
requires: [52-04]
provides:
  - "purge_message_on(conn, conv, mid, now) -> PurgeOutcome {hashes_to_remove, effect} в im_ops.rs"
  - "ImMessageRow.purged и ImMessageDto.purged (camelCase purged), зеркало в packages/chat/src/types.ts"
  - "фильтры purged_at_utc IS NULL в страничных чтениях; дельта по rev надгробие отдаёт"
  - "im_changed_gate: PURGE_EXEMPT, check_purge_bodies, 7 тестов стирания"
  - "ADR 0003: раздел «Дополнения Фазы 52»"
affects: [52-07, 52-18]
key-files:
  created:
    - crates/trackly-infra/tests/im_purge.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
    - packages/chat/src/types.ts
    - docs/adr/0003-chat-model-fts-delivery.md
decisions:
  - "Параметр стирания назван mid, а вызов fts_delete_on(conn, mid): так якорь DELETE_FTS_CALL существующих мутаций delete_message_on остаётся уникальным"
  - "purge_message_on принимает только уже удалённое сообщение; чужая беседа даёт NotFound, не удалённое или уже стёртое Validation"
  - "Поиск и счётчики непрочитанного получили лишний purged_at_utc IS NULL (защита в глубину: удалённость уже исключала надгробие)"
  - "pinned_of_on не отдаёт закреп на стёртое сообщение (раньше закреп снимало только удаление)"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 05: стирание навсегда на уровне данных Summary

Сообщение стирается надгробием: строка остаётся ради дельты по `rev`, а текст, все версии, запись FTS и строки вложений удаляются; файл подлежит удалению только при нуле ссылок.

## Что сделано

- **Чтения.** В `MSG_COLS` и `ImMessageRow` добавлено `purged`. Окно, последняя страница, история (`history_exists_on`, `history_range_on`), окно вышедшего, закреп, поиск (оба пути), счётчики непрочитанного не видят надгробие (10 вхождений `purged_at_utc IS NULL`). `messages_after_rev_on`, `count_after_rev_on`, `last_rev_on` фильтра не имеют, в комментариях объяснено почему.
- **DTO.** `ImMessageDto.purged`, golden-фикстура получила шестую строку-надгробие и `purged` у остальных, зеркало `purged?: boolean` в `packages/chat/src/types.ts` (иначе падает M4 в `check-chat-messages`; обработку клиентом делает отдельный план).
- **`purge_message_on`.** Проверка беседы (T-50-19), предусловия, `bump_last_seq_on`, один `UPDATE im_messages` (метка, обнулённые автор, клиентский id, пересылка, ответ, новый `rev`), `DELETE FROM im_message_revisions`, `fts_delete_on`, `DELETE FROM attachments` сообщения, список хешей без оставшихся ссылок.
- **Гейт.** `PURGE_EXEMPT` (поимённо), ветка в `check_revisions` (вместо снимка и `fts_update_on` требует `fts_delete_on(` после записи, ровно одно место), под-гейт `check_purge_bodies`. Мутации на реальном исходнике: снимок внутри функции, без `fts_delete_on`, без `DELETE` ревизий, `DELETE FROM im_messages`, клон `purge_clone_on` без освобождения, дубль `UPDATE`; все красные. Отдельный тест страхует уникальность якорей.
- **Тесты.** 13 `im_purge` (фильтры, дельта, hasOlder, превью, окно вышедшего, стирание всех носителей, копия пересылки с общим хешем, чужая беседа, повтор, цитата на стёртое, доставка офлайн-клиенту, перезагрузка, снимок вышедшего).
- **ADR 0003.** Формат надгробия, D-11 «сильнее D-30», D-13, поведение Link не новее 0.0.8, доставка, гейт.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] types.ts в списке файлов не значился**
- **Found during:** Task 1, проверка M4 в `check-chat-messages.mjs`
- **Issue:** гейт сверяет каждое поле фикстуры с интерфейсом `ImMessage`; поле `purged` без зеркала красит `pnpm lint`.
- **Fix:** добавлено `purged?: boolean` в `packages/chat/src/types.ts`.
- **Commit:** 1b3b4d57

**2. Файл `crates/trackly-core/src/domain/im.rs` не менялся**
- `ImMessageRow` живёт в `trackly-infra` (`im_sqlite.rs`), в core менять нечего.

**3. Записи OPS_MUTATORS / OPS_CALL_SITES не внесены**
- Как предписано планом: вносятся в плане 07 вместе с первым местом вызова.

## Deferred Issues

- `pnpm --dir ui lint` красный до моих изменений в `check-chat-ui.mjs`: SELFTEST «якорь мутации не уникален (0): `<ChatPendingMessage item={p} {onRetry} {onToDraft} />`» (в исходнике другая разметка, строка 1683 скрипта). Файлы плана это не затрагивает; цепочка lint останавливается на нём, поэтому последующие проверки прогнаны отдельно: `check-chat-messages.mjs` OK, prettier по `types.ts` и фикстуре OK.
- `prettier --check` по `docs/adr/0003-...md` предупреждает; в `pnpm lint` каталог `docs/` не входит, ранее оформление ADR тоже не проверялось.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет. `purge_message_on` пока не вызывается из сервиса (маршрут и вызов в планах 07 и 18), её места вызова в гейте появятся там же.

## Threat Flags

Нет новой поверхности: T-52-05-01..04 закрыты тестами (все носители стираются, общий blob сохраняется, чужая беседа даёт NotFound). T-52-05-03 принят: в надгробии остаются id, seq, время и беседа.

## Self-Check: PASSED

- 1b3b4d57 feat(52-05): поле purged, фильтры страничных чтений и golden с надгробием
- a18a708c feat(52-05): purge_message_on, PURGE_EXEMPT и под-гейт стирания
- 4d670412 docs(52-05): тесты доставки надгробия и дополнения Фазы 52 к ADR 0003
- Прогнаны: `infra_tests -- im_purge` (13), `infra_tests -- im_ chat_` (143), `app_gates -- im_changed_gate` (47), `app_server -- im_dto_golden`, `app_server -- im_ chat` (321), `cargo fmt --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -D warnings`, `check-chat-messages.mjs`, `check-privacy`.
