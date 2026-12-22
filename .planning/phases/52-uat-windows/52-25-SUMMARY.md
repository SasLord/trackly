---
phase: 52-uat-windows
plan: 25
subsystem: chat-server-debt
tags: [sqlite, migration, chat, d-18, r-wr-04, s-wr-02]
requires: [52-22, 52-23]
provides:
  - "V073: таблица im_mention_unread и колонка im_read_advances.synthetic (DEFAULT 0), user_version = 73"
  - "Правка прочитанного сообщения, добавившая упоминание пользователя, пишет строку im_mention_unread"
  - "unread_mention_count_on считает такие строки вместе с обычными без двойного счёта"
  - "Маршрут im_mentions_seen (членство, только строки вызывающего, require_active_caller_on первым)"
  - "DTO сообщения: mentionUnseen (булево, истинно при строке im_mention_unread у читателя)"
affects: [52-26, 52-38]
key-files:
  created:
    - migrations/V073__im_mention_unread.sql
    - crates/trackly-infra/tests/im_mention_unread_migration.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
    - ui/scripts/fixtures/employee-allowed-commands.json
    - packages/chat/src/types.ts
requirements-completed: []
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 25: V073 и серверная часть R-WR-04 Summary

Миграция V073 (im_mention_unread, im_read_advances.synthetic) и серверный учёт упоминаний, добавленных правкой уже прочитанного сообщения: запись, счёт, снятие маршрутом im_mentions_seen, признак mentionUnseen в DTO. Требований план не закрывает (requirements-completed пуст); тесты поведения R-WR-04 и использование synthetic - в плане 52-38.

## Коммиты

- 682e4a82: миграция V073 и тест миграции (user_version, таблица, колонка, значения по умолчанию, ключ, аддитивность).
- 9a9016f2: серверная часть R-WR-04, маршрут, DTO, гейты.

## Что сделано

- `mention_unread_record_on` (im_ops): после правки для добавленных пользователей (id > 0, не автор, активный участник, seq в окне `visible_from_seq..=last_read_seq`) делает INSERT OR IGNORE. Реакции и закреп строк не создают, потому что функция вызывается только из пути правки и только с результатом `mentions_replace_on`.
- `mentions_replace_on` удаляет строку непросмотренного упоминания вместе со снятым упоминанием; `mentions_clear_on` (удаление сообщения) стирает все строки сообщения.
- `unread_mention_count_on`: обычный счёт по `seq > last_read_seq` плюс строки im_mention_unread с `seq <= last_read_seq` (непересекающиеся условия, двойного счёта нет; удалённые и стёртые не считаются).
- `mentions_seen` (сервис, `handler_mentions_seen`, `/api/v1/im_mentions_seen`): `require_active_caller_on` первым, проверка членства как у im_reactions_seen, стираются только строки текущего пользователя в беседе. Сигнал собственным сессиям - `im_state_changed scope=read` после коммита и только при стёртых строках (решение: scope=read уже перечитывает сводку на всех клиентах, нового scope клиент бы не знал).
- DTO `mentionUnseen` строится при сборке страницы (`mention_unseen_for_page_on`), `attention`/`attentionRev` не менялись.
- Гейты: вердикт и места вызова в im_changed_gate (публикующих 18, мест вызова +3), im_caller_active_gate (33/32), ROUTE_WITHOUT_CMD в http_route_parity, кейс в role_endpoint_matrix, im_http (30 маршрутов), employee-allowed-commands.json.

## Верификация

- `cargo test -p trackly-infra --test infra_tests -- im_`: 158 пройдено.
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring`: 71 пройдено.
- `cargo test -p trackly-app --test app_server -- im_http im_dto_golden im_mentions`: зелёные.
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`: чисто.
- Все `ui/scripts/check-*.mjs` (с --selftest): без падений; prettier по изменённым json/ts: чисто.
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix`: 55 пройдено, 1 красный `http_routes_covered_by_role_matrix` - не из-за этого плана (см. ниже).

## Отклонения от плана

**1. [Rule 3 - Blocking] types.ts и фикстуры для паритета.** Ключ `mentionUnseen` в golden-фикстуре требует поля в `packages/chat/src/types.ts` (гейт M4 check-chat-messages), добавлено `mentionUnseen?: boolean`. Клиентского использования нет (план 52-26).

**2. [Rule 1 - Bug] im_migration.rs, im_http.rs, employee-allowed-commands.json.** Тест схемы V067 сравнивал колонки im_read_advances без synthetic; im_http держит размер массива маршрутов (29 -> 30); список разрешённых команд employee обязан содержать im_mentions_seen. Обновлены.

**3. Сигнал.** Выбран scope=read вместо нового scope (см. выше).

## Отложено

- `role_endpoint_matrix::http_routes_covered_by_role_matrix` красный: «ROUTE_MATRIX_EXEMPT: link_enroll нет в роутере». Регулярка `"/api/v1/(\w+)"` не видит маршрут link_enroll в http/link.rs (путь не литералом). Файлы и логика не затронуты этим планом; не исправлялось (вне области), записать в deferred-items.

## Checkpoints

Нет.

## Known Stubs

Нет. Тесты поведения R-WR-04 и использование `synthetic` запланированы в 52-38.

## Self-Check: PASSED
