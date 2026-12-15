---
phase: 50-message-operations
plan: 08
subsystem: chat-app
tags: [im, reactions, gate, visibility]
requires: [50-03, 50-06]
provides:
  - "POST /api/v1/im_react: ImService::react, im_ops::react_on (идемпотентный set, лимит 3)"
  - "SqliteImRepository::reactions_of_messages_on: карта реакций по id сообщений для зрителя"
  - "ImMessageDto.reactions наполняется во всех ответах (history, sync, send, edit, delete, react)"
affects: [50-11]
key-files:
  created:
    - crates/trackly-app/tests/im_react.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_visibility.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "react_on принимает окно видимости (VisibleWindow) аргументом: проверка живого сообщения в окне - message_live_in_window_on; чужая беседа, удалённое и вне окна - NotFound, не текстовое - Forbidden"
  - "Лимит D-14 - один DELETE по ORDER BY id DESC LIMIT -1 OFFSET REACTIONS_PER_USER_MAX сразу после вставки; новая реакция имеет максимальный id и не снимается; литерала 3 в SQL нет"
  - "Идемпотентность: если строка уже в нужном состоянии - ни снимка, ни бампа rev, ни сигнала; emoji_use_on только при реальной вставке"
  - "Вышедший читает реакции с rev <= left_seq (max_rev окна); живое сообщение остаётся живым за счёт снимка, который делается перед каждым бампом rev"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 08: Реакции im_react Summary

Реакция - идемпотентный set (`present`) в одной транзакции писателя: снимок, новый seq/rev, строка реакции, молчаливое снятие самой старой сверх трёх, учёт в «Часто используемых»; DTO сообщения отдаёт `reactions: {emoji, count, mine}` по окну зрителя.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. react_on, reactions_of_messages_on, ImService::react, маршрут, наполнение DTO | 2b892a69 |
| 2. Интеграционные тесты im_react (10) и сканер реакций удалённого | 8c66122b |
| 3. Гейт и реестры маршрута im_react, типы для clippy | 6b93bc61 |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_react im_visibility im_emoji_recent` - 23/23; вместе с `im_http im_delete im_edit` - 47/47
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` - 53/53
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -D warnings`, `cargo fmt --check` - зелёные
- Мутационные доказательства гейта для react_on: без снимка и снимок после бампа rev - оба красные (уникальный якорь `UPDATE im_messages SET rev = ?2 WHERE id = ?1`); контроль на реальном исходнике зелёный.
- Тесты покрывают: идемпотентность и неизменный rev при повторе, четвёртая реакция (остаются три новых), параллельные реакции (не более 3 строк), счётчик и `mine` у двоих, снятие и no-op, учёт в «частых» только при реальной вставке, архив и вышедший (403), удалённое/системное/вне окна, мусорное эмодзи (400), вышедший не видит реакций после выхода и сообщение остаётся живым, удаление стирает реакции, сканер: удалённое сообщение не отдаёт реакций ни в одном ответе.

## Deviations from Plan

**1. [Rule 3 - Blocking] Размеры реестров гейтов.** TOTAL/CHECKED в im_caller_active_gate (24->25, 23->24), число публикующих вердиктов в `gate_changed_inventory_is_not_vacuous` (12->13), `NEW_ROUTES` в im_http (21->22). Файлы тестов из `files_modified`.

**2. [Rule 3 - Blocking] clippy.** `type_complexity` для карты реакций (введены алиасы `ReactionCount`, `ReactionsByMessage`) и `too_many_arguments` для `react_on` (точечный `allow`, параметры - раскладка одной операции записи).

**3. Статус валидации эмодзи.** Мусорное эмодзи даёт 400 (`VALIDATION` в общей карте ошибок), а не 422.

**4. `pnpm --dir ui lint` не прогнан сплошным.** Прогон не укладывается в лимит фонового ожидания и был остановлен. Затрагивался только JSON-фикстура: прогнаны `prettier --check` по ней и оба скрипта, читающие её (`check-employee-api.mjs`, `check-chat-section.mjs`) - зелёные. Полный `pnpm lint` остаётся на границе волны.

## Known Stubs

Нет. `pinned_message` в сводке беседы по-прежнему `None` (закреп - другой план).

## Pending human verification

Нет: в плане нет human-verify чекпоинтов.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-24..27 закрыты кодом и тестами).

## Self-Check: PASSED

Коммиты 2b892a69, 8c66122b, 6b93bc61 и файл im_react.rs существуют.
