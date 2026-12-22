---
phase: 52-uat-windows
plan: 22
subsystem: chat-server-debt
tags: [rust, chat, search, message-info, gin-01, d-18]
requires: [52-18]
provides:
  - "Search: признак scan_exhausted из репозитория; has_more короткого поиска true при упоре в потолок скана (S-IN-04)"
  - "ImMessageInfoDto.frozen: у вышедшего участника данные «Информации» заморожены"
  - "open_dialog_on отказывает системному пользователю (GIN-01)"
affects: [52-24, 52-36]
key-files:
  created:
    - crates/trackly-app/tests/im_search_has_more.rs
    - crates/trackly-app/tests/im_info_frozen.rs
    - crates/trackly-app/tests/im_system_admin_dialog.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
    - ui/scripts/check-chat-messages.mjs
    - packages/chat/src/types.ts
key-decisions:
  - "search_messages_on сохранён (обёртка), добавлен search_messages_scan_on: ~15 существующих вызовов и тестов репозитория не менялись"
  - "frozen = left.is_some() (вышедший участник), а не наличие left_at_utc: окно заморожено, даже если метки времени нет"
  - "GIN-01 исправлен кодом: проверка is_eligible_user_on(caller) после require_active_caller_on в open_dialog_on"
requirements-completed: []
duration: ~35 мин
completed: 2026-12-22
---

# Phase 52 Plan 22: серверная часть долга чата (D-18) Summary

Закрыты серверные позиции аудита: has_more короткого поиска, признак frozen в «Информации о сообщении» и GIN-01 (системный «Администратор» открывал диалог). Требований план не закрывает (`requirements-completed` пуст намеренно).

## Что сделано

- **S-IN-04.** `search_indexed_on` для короткого запроса (2 знака) считает, достиг ли просмотр `SEARCH_SHORT_SCAN_MAX` строк окна; `search_left_changed_on` - по числу кандидатов. `search_messages_scan_on` возвращает `(hits, scan_exhausted)`, сервис считает `has_more = hits > SEARCH_PAGE || scan_exhausted`. Обычный FTS-поиск (3+ знака) не затронут. Тесты `im_search_has_more`: совпадение за потолком скана даёт пустую страницу и `hasMore=true`; при полном просмотре - `false`.
- **frozen.** `ImMessageInfoDto.frozen` ставится по `left.is_some()`. Тест `im_info_frozen`: активный участник - `false`; вышедший - `true`, прочтение после выхода не видно, `unread` пуст. В golden-фикстуру добавлен ключ `messageInfoFrozen` (+ тест `message_info_frozen_serializes_as_fixture`); в `types.ts` поле `frozen?`, в `check-chat-messages.mjs` проверка паритета `ImMessageInfo`. Сам клиентский текст «Нет данных: вы больше не участник комнаты.» - план 24.
- **GIN-01: исправлено.** Тест `im_system_admin_dialog` был красным (системный открыл диалог), `open_dialog_on` теперь требует `is_eligible_user_on(caller)`. Тест также фиксирует: диалог с системным со стороны сотрудника, комната от системного и добавление системного участником - отказ.
- **GWR-04: подтверждено.** `im_text_hygiene` зелёный (защита от названия из невидимых символов, сообщение «Без названия комнату не создать» не регрессирует).

## Проверки

- `cargo test -p trackly-app --test app_server -- im_system_admin_dialog im_text_hygiene im_ chatmod`: 378 passed.
- `cargo test -p trackly-infra --test '*' im_`: 154 passed.
- `cargo test -p trackly-app --test app_gates -- suite_wiring im_changed_gate im_caller_active_gate`: 64 passed.
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`: чисто.
- `node ui/scripts/check-chat-messages.mjs --selftest` и без флага: PASS; prettier по JSON/types.ts/check-скрипту чист.
- Полный прогон `ui/scripts/check-*.mjs` не делался: правки UI ограничены одним полем типа и одной строкой паритета в `check-chat-messages.mjs` (оркестратор гоняет полный lint между планами).

## Deviations from Plan

**1. [Rule 1 - Bug] Время чтения в тесте frozen.** Прочтение и выход укладывались в одну секунду, поэтому «после выхода» не отличалось от «до». Времена выставляются SQL, как в существующем `im_message_info_leaver_sees_reads_frozen_at_leaving`. Продакшен-код не затронут.

**2. [Scope] Фикстура.** План ссылался на «ключ frozen» в `dto-visibility.json`; существующая фикстура описывает только сообщения/беседу, поэтому добавлен отдельный ключ `messageInfoFrozen`.

## Известные ограничения

- Короткий поиск при ровно `SEARCH_SHORT_SCAN_MAX` просмотренных строках даёт `hasMore=true` и без остатка (ложноположительный, допустимо: «Показать ещё» вернёт пусто). При нуле совпадений и упоре в потолок клиент не имеет `before_id` для продолжения; это поведение следует тексту плана, продолжение по пустой странице не реализовывалось.

## Checkpoints

Нет.

## Threat Flags

Нет новой поверхности. T-52-22-01 (системный в диалоге) - закрыт кодом и тестом; T-52-22-02 (данные вышедшего) - frozen + окно по `left_seq`, тест.

## Self-Check: PASSED

Файлы тестов и коммиты f6f2594e, 93786205, d9c056b7 существуют.
